pub mod diff;
pub mod history;
pub mod selection;

pub mod status;

use std::{os::unix::ffi::OsStrExt, path::PathBuf};

use std::{
    ffi::OsStr,
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
};

pub fn inspect(dir: &Path) -> Result<(PathBuf, status::Status), String> {
    inspect_worktree(dir, false)
}

/// A saved path names the worktree root itself. If the worktree moved,
/// reject Git's discovery of a different repository before reading status.
pub(crate) fn inspect_worktree(
    dir: &Path,
    require_root: bool,
) -> Result<(PathBuf, status::Status), String> {
    let raw = run_git(dir, &["rev-parse", "--show-toplevel"], None, 65536)?;
    let root = PathBuf::from(OsStr::from_bytes(
        raw.strip_suffix(b"\n").ok_or("Missing worktree path")?,
    ));
    if require_root && root != dir {
        return Err("Git found a different worktree. Check the saved folder.".into());
    }
    let bytes = run_git(
        &root,
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--renames",
            "--untracked-files=all",
        ],
        None,
        32 << 20,
    )?;
    Ok((root, status::parse_status(&bytes)?))
}

pub fn run_git(
    root: &Path,
    args: &[impl AsRef<OsStr>],
    input: Option<&[u8]>,
    limit: u64,
) -> Result<Vec<u8>, String> {
    run_indexed(root, args, input, limit, None)
}

/// Preview writes can use a private index and object directory. During
/// confirmation, objects must go into the worktree's normal object database.
pub(crate) struct GitIndex {
    pub file: PathBuf,
    pub objects: Option<(PathBuf, PathBuf)>,
}

pub(crate) fn run_indexed(
    root: &Path,
    args: &[impl AsRef<OsStr>],
    input: Option<&[u8]>,
    limit: u64,
    index: Option<&GitIndex>,
) -> Result<Vec<u8>, String> {
    if !root.is_dir() {
        return Err("Choose an existing repository directory.".into());
    }
    let mut cmd = Command::new("git");
    cmd.current_dir(root)
        .args(["--no-optional-locks", "--literal-pathspecs", "--no-pager"])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env("LC_ALL", "C")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for var in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_PREFIX",
    ] {
        cmd.env_remove(var);
    }
    if let Some(index) = index {
        cmd.env("GIT_INDEX_FILE", &index.file);
        if let Some((objects, original)) = &index.objects {
            let alternate = std::env::join_paths([original])
                .map_err(|_| "Cannot isolate the Git object directory for this path.")?;
            cmd.env("GIT_OBJECT_DIRECTORY", objects)
                .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", alternate);
        }
    }
    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "Install Git and add git to PATH."
        } else {
            "Cannot start Git. Check directory permissions."
        }
    })?;
    let stderr = child.stderr.take();
    let error = thread::spawn(move || {
        let mut msg = Vec::new();
        if let Some(mut stream) = stderr {
            let _ = stream.by_ref().take(8192).read_to_end(&mut msg);
            let _ = std::io::copy(&mut stream, &mut std::io::sink());
        }
        String::from_utf8_lossy(&msg).into_owned()
    });
    let writer = child.stdin.take().zip(input).map(|(mut pipe, data)| {
        let data = data.to_owned();
        thread::spawn(move || pipe.write_all(&data))
    });
    let mut output = Vec::new();
    let read = child
        .stdout
        .take()
        .ok_or("Git output unavailable")?
        .take(limit.saturating_add(1))
        .read_to_end(&mut output);
    if read.is_err() || output.len() as u64 > limit {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|_| "Git did not exit normally")?;
    let message = error.join().unwrap_or_default();
    if output.len() as u64 > limit {
        return Err("Too large to display safely. Narrow the selection.".into());
    }
    read.map_err(|_| "Cannot read Git output")?;
    if !status.success()
        && !(status.code() == Some(1)
            && args.first().is_some_and(|a| a.as_ref() == "diff")
            && args
                .iter()
                .take_while(|a| a.as_ref() != "--")
                .any(|a| a.as_ref() == "--no-index"))
    {
        let hint = if message.contains("not a git repository") || message.contains("work tree") {
            "Open a Git repository or a directory inside its worktree."
        } else if message.contains("identity unknown") {
            "Set user.name and user.email in Git."
        } else if message.contains("index.lock") {
            "Repository busy. Wait for other Git operations to finish."
        } else if message.contains("would be overwritten") {
            "Commit or stash local edits first."
        } else if message.contains("Push cannot contain secrets")
            || message.contains("push protection")
        {
            "Secret protection blocked this action. Remove the secret from affected commits and rotate exposed credentials."
        } else if message.contains("GH013") || message.contains("protected branch") {
            "Branch rules rejected the update. Check required reviews and checks or publish a separate branch."
        } else if message.contains("non-fast-forward") || message.contains("stale info") {
            "Remote tip changed. Fetch and compare upstream commits before trying again."
        } else if message.contains("rejected") {
            "Check branch rules, secrets and upstream changes before retrying."
        } else {
            "Check repository state, permissions, conflicts and hooks."
        };
        return Err(format!(
            "Git {} failed. {hint}",
            args.first()
                .map(|a| a.as_ref().to_string_lossy())
                .unwrap_or_default()
        ));
    }
    if let Some(w) = writer {
        w.join()
            .map_err(|_| "Git input interrupted")?
            .map_err(|_| "Git rejected input")?;
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reports_invalid_repo_and_limits_output() {
        let dir = tempfile::tempdir().unwrap();
        let run = |args: &[&str]| run_git(dir.path(), args, None, 32);
        assert!(run(&["status"]).unwrap_err().contains("repository"));
        assert!(run(&["--version"]).unwrap().starts_with(b"git version"));
        assert!(
            run_git(dir.path(), &["--version"], None, 2)
                .unwrap_err()
                .contains("large")
        );
    }
}
#[cfg(test)]
#[test]
fn isolates_preview_objects_and_index() {
    let repo = tempfile::tempdir().unwrap();
    let preview = tempfile::tempdir().unwrap();
    let root = repo.path();
    run_git(root, &["init", "-b", "main"], None, 4096).unwrap();
    let idx = GitIndex {
        file: preview.path().join("index"),
        objects: Some((preview.path().to_owned(), root.join(".git/objects"))),
    };
    std::fs::write(root.join("new"), "sample").unwrap();
    run_indexed(root, &["add", "--", "new"], None, 4096, Some(&idx)).unwrap();
    assert!(idx.file.exists());
    let oid = run_indexed(root, &["rev-parse", ":new"], None, 128, Some(&idx)).unwrap();
    assert!(
        run_git(
            root,
            &["cat-file", "-t", String::from_utf8_lossy(&oid).trim()],
            None,
            256
        )
        .is_err()
    );
    assert!(!root.join(".git/index").exists());
}
