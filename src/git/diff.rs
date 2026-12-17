use super::{run_git, status::Change};
use std::{ffi::OsStr, path::Path};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Staged,
    #[default]
    Unstaged,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub ignore_space: bool,
    pub full: bool,
}

pub fn patch(root: &Path, file: &Change, kind: Kind, opts: Options) -> Result<String, String> {
    const MAX: u64 = 1 << 20;
    if file.conflict {
        return Err(
            "Conflict. Resolve this path and stage it before reviewing the ordinary patch.".into(),
        );
    }
    let mut args: Vec<&OsStr> = [
        "diff",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--submodule=short",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        "--find-renames",
    ]
    .map(OsStr::new)
    .into();
    if opts.ignore_space {
        args.push(OsStr::new("-w"))
    }
    if opts.full {
        args.push(OsStr::new("-U100000000"))
    }
    if kind == Kind::Staged {
        args.push(OsStr::new("--cached"))
    }
    if file.xy[1] == b'?' {
        let meta = root
            .join(&file.path)
            .symlink_metadata()
            .map_err(|_| "File unavailable. Refresh.")?;
        if !meta.is_file() && !meta.is_symlink() {
            return Err("Special file. Preview unavailable.".into());
        }
        if meta.len() > MAX {
            return Err("File too large to preview (1 MiB limit).".into());
        }
        args.extend(["--no-index", "--", "/dev/null"].map(OsStr::new));
    } else {
        args.push(OsStr::new("--"));
        if let Some(old) = &file.old
            && kind == Kind::Staged
        {
            args.push(old.as_os_str());
        }
    }
    args.push(file.path.as_os_str());
    let bytes = run_git(root, &args, None, MAX)?;
    if bytes.is_empty() {
        return Err(
            "No visible patch. Check whitespace settings, submodule state or refresh.".into(),
        );
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Produce a single-file patch for git apply --recount. In reverse mode
/// omitted insertions are already in the target and must become context.
pub fn fragment(raw: &str, cursor: usize, hunk: bool, reverse: bool) -> Result<String, String> {
    let rows: Vec<_> = raw.split_inclusive('\n').collect();
    let header = |s: &&str| s.starts_with("@@ ");
    let first = rows.iter().position(header).ok_or("Select a text hunk.")?;
    if raw.contains('\u{fffd}')
        || rows[..first].iter().any(|s| {
            s.starts_with("rename ")
                || (s.starts_with("new file") && (reverse || !s.starts_with("new file mode 100")))
                || s.starts_with("deleted file")
                || s.starts_with("old mode")
        })
    {
        return Err(
            "Use whole-file actions for renames, mode changes, new, deleted or non-UTF8 files."
                .into(),
        );
    }
    let start = rows
        .get(..=cursor)
        .and_then(|r| r.iter().rposition(header))
        .ok_or("Move the desired hunk to the top of the patch.")?;
    let mut output = rows[..first].concat();
    output.push_str(rows[start]);
    let mut found = false;
    let mut keep = true;
    for (i, &row) in rows.iter().enumerate().skip(start + 1) {
        if row.starts_with("@@ ") || row.starts_with("diff --git ") {
            break;
        }
        if row.starts_with('\\') {
            if keep {
                output.push_str(row)
            }
            continue;
        }
        keep = true;
        if row.starts_with(['+', '-']) {
            if hunk || cursor == i {
                found = true
            } else if row.starts_with(if reverse { '+' } else { '-' }) {
                output.push(' ');
                output.push_str(&row[1..]);
                continue;
            } else {
                keep = false;
                continue;
            }
        }
        output.push_str(row);
    }
    if !found {
        return Err("Move a + or - line to the top of the patch.".into());
    }
    Ok(output)
}

#[cfg(test)]
#[test]
fn partial_patch_keeps_opposite_side_as_context() {
    let patch = "diff --git a/f b/f\nindex 123..456 100644\n--- a/f\n+++ b/f\n@@ -1,2 +1,2 @@\n-old\n+new\n end\n@@ -10 +10 @@\n-a\n+b\n";
    assert!(
        fragment(patch, 6, false, false)
            .unwrap()
            .ends_with(" old\n+new\n end\n")
    );
    assert!(
        fragment(patch, 5, false, true)
            .unwrap()
            .ends_with("-old\n new\n end\n")
    );
    assert!(
        fragment(patch, 9, true, false)
            .unwrap()
            .ends_with("-a\n+b\n")
    );
    assert!(fragment(patch, 2, true, false).is_err());
    assert!(fragment(patch, 7, false, false).is_err());
}
