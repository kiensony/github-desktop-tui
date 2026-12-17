use crate::{
    app::App,
    git::{
        diff::{Kind, Options, fragment, patch},
        inspect, run_git,
        status::Status,
    },
    ui::{numbered, safe},
};
use std::{ffi::OsString, path::PathBuf};
#[derive(Clone, PartialEq, Eq)]
pub enum Step {
    Git(Vec<OsString>, Vec<u8>),
    Ignore(String),
}
#[derive(Clone, PartialEq, Eq)]
pub struct Review {
    pub root: PathBuf,
    pub status: Status,
    pub title: String,
    pub body: String,
    pub steps: Vec<Step>,
    pub guard: Vec<u8>,
}
pub fn changes(app: &App, command: &str) -> Result<Review, String> {
    let (root, status) = inspect(&app.root)?;
    if Some(&status) != app.status.as_ref() || app.root != root {
        return Err("Repository changed. Refresh before continuing.".into());
    }
    let (verb, scope) = command.split_once(' ').unwrap_or((command, ""));
    let unstage = verb == "unstage";
    let discard = verb == "discard";
    if !matches!(verb, "stage" | "unstage" | "discard")
        || !matches!(scope, "" | "all" | "line" | "hunk")
    {
        return Err("Use stage, unstage or discard with all, line, hunk or no argument.".into());
    }
    let partial = matches!(scope, "line" | "hunk");
    let kind = if unstage {
        Kind::Staged
    } else {
        Kind::Unstaged
    };
    let mut body = if discard {
        "Permanently discard unstaged edits and selected untracked files. The index is preserved.\n"
            .to_owned()
    } else {
        String::new()
    };
    let mut paths = Vec::new();
    let mut remove = Vec::new();
    let mut steps = vec![];
    let mut guard = Vec::new();
    for f in &status.files {
        let chosen = if partial || app.marked.is_empty() {
            app.visible.get(app.selected) == Some(f)
        } else {
            app.marked.contains(&f.path)
        };
        if scope != "all" && !chosen {
            continue;
        }
        if f.conflict && (discard || unstage || partial || scope == "all") {
            return Err("Resolve conflicts individually before continuing.".into());
        }
        if !f.conflict && f.xy[usize::from(!unstage)] == b'.' {
            continue;
        }
        let raw = if f.conflict {
            "Mark this conflict resolved with the current file contents.".into()
        } else {
            patch(&root, f, kind, Options::default())?
        };
        body.push_str(&format!("\n{:?}\n", f.path));
        if partial {
            if kind != app.kind
                || app.loading
                || app.opts != Options::default()
                || !numbered(&raw)
                    .iter()
                    .map(|r| &r.text)
                    .eq(app.rows.iter().map(|r| &r.text))
            {
                return Err(
                    "Show the current ordinary patch with default context and whitespace first."
                        .into(),
                );
            }
            let piece = fragment(&raw, app.scroll, scope == "hunk", unstage || discard)?;
            let mut args = vec![
                "apply".into(),
                "--recount".into(),
                "--whitespace=nowarn".into(),
            ];
            if !discard {
                args.push("--cached".into())
            }
            if unstage || discard {
                args.push("-R".into())
            }
            body.push_str(&piece);
            steps.push(Step::Git(args, piece.into_bytes()));
            continue;
        }
        body.push_str(&raw);
        if body.len() > 4 << 20 {
            return Err("Review too large. Select fewer paths.".into());
        }
        if !unstage && f.xy[1] != b'D' {
            let target = root.join(&f.path);
            if target.is_symlink() {
                guard.extend(std::os::unix::ffi::OsStrExt::as_bytes(
                    target
                        .read_link()
                        .map_err(|_| "Cannot read link")?
                        .as_os_str(),
                ))
            } else if target.is_file() {
                guard.extend(run_git(
                    &root,
                    &[
                        std::ffi::OsStr::new("hash-object"),
                        "--no-filters".as_ref(),
                        "--".as_ref(),
                        f.path.as_os_str(),
                    ],
                    None,
                    256,
                )?)
            } else if discard {
                return Err("Cannot discard a directory or special file.".into());
            }
        }
        if discard && f.xy[1] == b'?' {
            remove.push(f.path.clone().into_os_string());
            continue;
        }
        if unstage
            && f.xy[0] == b'R'
            && let Some(old) = &f.old
        {
            paths.push(old.clone().into_os_string())
        }
        paths.push(f.path.clone().into_os_string());
    }
    if !paths.is_empty() {
        let mut args: Vec<OsString> = if discard {
            vec!["restore", "--worktree", "--"]
        } else if unstage && status.oid.is_none() {
            vec!["rm", "--cached", "-f", "--"]
        } else if unstage {
            vec!["restore", "--staged", "--"]
        } else {
            vec!["add", "--"]
        }
        .into_iter()
        .map(Into::into)
        .collect();
        args.extend(paths);
        steps.push(Step::Git(args, vec![]));
    }
    if !remove.is_empty() {
        let mut args = vec!["clean".into(), "-f".into(), "--".into()];
        args.extend(remove);
        steps.push(Step::Git(args, vec![]));
    }
    if steps.is_empty() {
        return Err("No applicable changes in this selection.".into());
    }
    Ok(Review {
        root,
        status,
        title: safe(command),
        body,
        steps,
        guard,
    })
}
