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
