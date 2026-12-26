use super::run_git;
use std::{
    ffi::OsStr,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

pub(crate) const SHOW: &[&str] = &[
    "show",
    "--root",
    "--diff-merges=first-parent",
    "--find-renames",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--no-notes",
    "--no-show-signature",
    "--ignore-submodules=none",
];

#[derive(Debug)]
pub struct Commit {
    pub oid: String,
    pub author: String,
    pub message: String,
    pub merge: bool,
    pub files: Vec<File>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub kind: char,
    pub path: PathBuf,
    pub old: Option<PathBuf>,
}

/// Limit a large commit one file at a time, including both sides of a rename.
pub fn patch(root: &Path, oid: &str, file: &File) -> Result<String, String> {
    if !matches!(oid.len(), 40 | 64) || !oid.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Select a commit in History.".into());
    }
    let mut args: Vec<_> = SHOW.iter().map(OsStr::new).collect();
    args.extend(["--format=", "--patch", "--submodule=short", oid, "--"].map(OsStr::new));
    if let Some(old) = &file.old {
        args.push(old.as_os_str());
    }
    args.push(file.path.as_os_str());
    let data = run_git(root, &args, None, 1 << 20)?;
    if data.is_empty() {
        return Err("No patch available for this file.".into());
    }
    Ok(String::from_utf8_lossy(&data).into_owned())
}

/// Read a single immutable commit. Keep names as bytes all the way to the patch request.
pub fn commit(root: &Path, oid: &str) -> Result<Commit, String> {
    const BAD: &str = "Cannot read this commit. Reopen History to refresh.";
    if !matches!(oid.len(), 40 | 64) || !oid.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(BAD.into());
    }
    let mut args = SHOW.to_vec();
    args.extend([
        "--format=%H%x00%P%x00%an <%ae> • %ai%x00%B",
        "--name-status",
        "-z",
        oid,
        "--",
    ]);
    let data = run_git(root, &args, None, 8 << 20)?;
    let mut fields = data.strip_suffix(&[0]).ok_or(BAD)?.split(|&b| b == 0);
    if fields.next() != Some(oid.as_bytes()) {
        return Err(BAD.into());
    }
    let merge = fields.next().ok_or(BAD)?.contains(&b' ');
    let author = String::from_utf8_lossy(fields.next().ok_or(BAD)?).into_owned();
    let message = String::from_utf8_lossy(fields.next().ok_or(BAD)?)
        .trim_end_matches('\n')
        .to_owned();
    let mut files = Vec::new();
    while let Some(status) = fields.next() {
        // Git inserts a line break between the pretty format and the first status.
        let kind = *status
            .strip_prefix(b"\n")
            .unwrap_or(status)
            .first()
            .ok_or(BAD)? as char;
        let mut path = || {
            fields
                .next()
                .filter(|p| !p.is_empty())
                .map(|p| PathBuf::from(OsStr::from_bytes(p)))
                .ok_or(BAD)
        };
        let old = matches!(kind, 'R' | 'C').then(&mut path).transpose()?;
        files.push(File {
            kind,
            old,
            path: path()?,
        });
    }
    Ok(Commit {
        oid: oid.into(),
        author,
        message,
        merge,
        files,
    })
}
