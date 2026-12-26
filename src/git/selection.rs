use super::{
    GitIndex,
    diff::{self, Kind},
    run_git, run_indexed,
    status::Status,
};
use std::{
    collections::BTreeSet,
    ffi::OsStr,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

/// Line numbers are offsets in the exact patch from which they were picked.
pub struct SelectedLines {
    pub kind: Kind,
    pub patch: String,
    pub rows: BTreeSet<usize>,
}

pub type LineSelections = std::collections::BTreeMap<PathBuf, SelectedLines>;

pub struct Selection {
    pub directory: tempfile::TempDir,
    pub paths: Vec<u8>,
    pub entries: Vec<u8>,
    pub sizes: Vec<u8>,
    pub diff: Vec<u8>,
}

/// Build from HEAD, never from the user's partial index. Paths come from
/// porcelain, including the old endpoint of a rename (but not of a copy).
pub fn prepare(
    root: &Path,
    status: &Status,
    checked: &BTreeSet<PathBuf>,
    preview: bool,
) -> Result<Selection, String> {
    prepare_with_lines(root, status, checked, &LineSelections::new(), preview)
}

pub(crate) fn prepare_with_lines(
    root: &Path,
    status: &Status,
    checked: &BTreeSet<PathBuf>,
    partial: &LineSelections,
    preview: bool,
) -> Result<Selection, String> {
    if checked.is_empty() {
        return Err("Check files with Space or press i to use staged changes.".into());
    }
    if status.files.iter().any(|f| f.conflict) {
        return Err("Resolve and stage conflicts first.".into());
    }
    let metadata = run_git(root, &["rev-parse", "--absolute-git-dir"], None, 65536)?;
    let git_dir = Path::new(OsStr::from_bytes(
        metadata
            .strip_suffix(b"\n")
            .ok_or("Missing Git directory.")?,
    ));
    for state in [
        "MERGE_HEAD",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
        "rebase-apply",
        "rebase-merge",
        "sequencer",
        "index.lock",
    ] {
        if git_dir
            .join(state)
            .try_exists()
            .map_err(|_| "Cannot check repository state.")?
        {
            return Err("Finish the current Git operation before committing checked files.".into());
        }
    }
    let mut allowed = BTreeSet::new();
    for change in status.files.iter().filter(|f| checked.contains(&f.path)) {
        allowed.insert(change.path.as_path());
        if change.xy.contains(&b'R')
            && let Some(old) = &change.old
        {
            allowed.insert(old);
        }
    }
    if checked.iter().any(|p| !allowed.contains(p.as_path()))
        || partial.keys().any(|p| !checked.contains(p))
    {
        return Err("A checked file changed. Refresh and review the selection.".into());
    }
    let mut paths = Vec::new();
    let mut whole = Vec::new();
    for path in &allowed {
        if root.join(path).symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Err(
                "Stage directories and submodules explicitly and use i for the index.".into(),
            );
        }
        // A staged selection leaves the original index entry intact. After
        // the commit its other edits are still staged relative to the new HEAD.
        if let Some(pick) = partial.get(*path) {
            if pick.kind == Kind::Staged {
                continue;
            }
        } else {
            whole.extend_from_slice(path.as_os_str().as_bytes());
            whole.push(0);
        }
        paths.extend_from_slice(path.as_os_str().as_bytes());
        paths.push(0);
    }
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .prefix("gdt-index-")
        .tempdir()
        .map_err(|_| "Cannot create a temporary Git index.")?;
    let objects = if preview {
        let raw = run_git(
            root,
            &[
                "rev-parse",
                "--path-format=absolute",
                "--git-path",
                "objects",
            ],
            None,
            65536,
        )?;
        let original = PathBuf::from(OsStr::from_bytes(
            raw.strip_suffix(b"\n").ok_or("Missing object directory.")?,
        ));
        let private = directory.path().join("objects");
        std::fs::create_dir(&private).map_err(|_| "Cannot isolate Git objects.")?;
        Some((private, original))
    } else {
        None
    };
    let index = GitIndex {
        file: directory.path().join("index"),
        objects,
    };
    let git = |args: &[&str], stdin: Option<&[u8]>| {
        run_indexed(root, args, stdin, 32 << 20, Some(&index))
    };
    git(
        &["read-tree", status.oid.as_deref().unwrap_or("--empty")],
        None,
    )?;
    if !whole.is_empty() {
        git(
            &[
                "add",
                "--all",
                "--pathspec-from-file=-",
                "--pathspec-file-nul",
            ],
            Some(&whole),
        )?;
    }
    for file in &status.files {
        let Some(pick) = partial.get(&file.path) else {
            continue;
        };
        if pick.kind == Kind::Unstaged && file.xy[0] != b'.' {
            return Err("This file also has staged edits. Use s to select staged lines or unstage the file first.".into());
        }
        let raw = diff::patch(root, file, pick.kind, Default::default())?;
        if raw != pick.patch {
            return Err(format!(
                "{:?} changed. Refresh and reselect its lines.",
                file.path
            ));
        }
        let piece = diff::selected_patch(&raw, &pick.rows, false)?;
        git(
            &["apply", "--cached", "--recount", "--whitespace=nowarn"],
            Some(piece.as_bytes()),
        )?;
    }
    let changed = git(
        &["diff", "--cached", "--name-only", "--no-renames", "-z"],
        None,
    )?;
    if changed.is_empty() {
        return Err("The checked working files match HEAD. Use i for staged versions.".into());
    }
    let changed: BTreeSet<_> = changed
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| Path::new(OsStr::from_bytes(s)))
        .collect();
    // Reconciliation must never reset a path that did not contribute
    // to the reviewed patch, even when other checked paths did change.
    if let Some(path) = allowed.difference(&changed).next() {
        return Err(format!(
            "{path:?} matches HEAD. Uncheck it or press i for the staged version."
        ));
    }
    if changed != allowed {
        return Err("The preview includes unexpected paths. Refresh and check files again.".into());
    }
    let entries = git(&["ls-files", "--stage", "-z"], None)?;
    let sizes = git(&["ls-files", "--format=%(objectsize) %(path)", "-z"], None)?;
    let diff = run_indexed(
        root,
        &[
            "diff",
            "--cached",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--submodule=short",
        ],
        None,
        4 << 20,
        Some(&index),
    )?;
    Ok(Selection {
        directory,
        paths,
        entries,
        sizes,
        diff,
    })
}

/// Run only after approval. Keep the user's index untouched through the
/// commit (including failing hooks), then reconcile only the checked paths.
pub fn commit(
    root: &Path,
    status: &Status,
    checked: &BTreeSet<PathBuf>,
    expected: &[u8],
    message: &[u8],
) -> Result<(), String> {
    commit_with_lines(
        root,
        status,
        checked,
        &LineSelections::new(),
        expected,
        message,
    )
}

pub(crate) fn commit_with_lines(
    root: &Path,
    status: &Status,
    checked: &BTreeSet<PathBuf>,
    partial: &LineSelections,
    expected: &[u8],
    message: &[u8],
) -> Result<(), String> {
    let read_index = || run_git(root, &["ls-files", "--stage", "-z"], None, 32 << 20);
    let read_ref = || run_git(root, &["symbolic-ref", "HEAD"], None, 65536);
    let original_ref = read_ref()?;
    let original = read_index()?;
    let selected = prepare_with_lines(root, status, checked, partial, false)?;
    let (current, fresh) = super::inspect(root)?;
    if current != root
        || fresh != *status
        || selected.entries != expected
        || original != read_index()?
    {
        return Err("Checked files or Git state changed. Refresh and review again.".into());
    }
    let index = GitIndex {
        file: selected.directory.path().join("index"),
        objects: None,
    };
    let tree = run_indexed(root, &["write-tree"], None, 256, Some(&index))?;
    run_indexed(
        root,
        &["commit", "-F", "-"],
        Some(message),
        8 << 20,
        Some(&index),
    )?;
    const RECOVER: &str =
        "Commit created. The index needs review. Check history and staged paths before retrying.";
    // A hook or another Git client may have moved HEAD or changed the
    // committed tree. Only reconcile against the exact approved snapshot.
    let log = run_git(root, &["log", "-1", "--format=%H %T %P"], None, 512).map_err(|_| RECOVER)?;
    let mut ids = std::str::from_utf8(&log)
        .map_err(|_| RECOVER)?
        .split_whitespace();
    let new_tip = ids.next().ok_or(RECOVER)?;
    if ids.next() != Some(std::str::from_utf8(&tree).map_err(|_| RECOVER)?.trim())
        || ids.next() != status.oid.as_deref()
        || ids.next().is_some()
        || read_ref().map_err(|_| RECOVER)? != original_ref
        || read_index().map_err(|_| RECOVER)? != original
    {
        return Err(RECOVER.into());
    }
    if selected.paths.is_empty() {
        // Only staged lines were chosen. The real index already has the
        // desired contents, including any lines left for a later commit.
        return Ok(());
    }
    run_git(
        root,
        &[
            "reset",
            "--quiet",
            "--no-refresh",
            new_tip,
            "--pathspec-from-file=-",
            "--pathspec-file-nul",
        ],
        Some(&selected.paths),
        65536,
    )
    .map_err(|_| RECOVER)?;
    Ok(())
}
