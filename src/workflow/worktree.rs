use super::*;
pub(super) fn plan(app: &App, command: &str) -> Result<Review, String> {
    let (root, status) = inspect(&app.root)?;
    let (verb, arg) = command.split_once(' ').unwrap_or((command, ""));
    let git = |args: &[&str]| run_git(&root, args, None, 1 << 20);
    let guard = git(&["worktree", "list", "--porcelain", "-z"])?;
    let path = |s: &str| -> Result<String, String> {
        if s.is_empty() {
            return Err("Supply a worktree path.".into());
        }
        root.join(s)
            .to_str()
            .map(String::from)
            .ok_or("Use a UTF-8 absolute path.".into())
    };
    let mut args = vec!["worktree".to_owned()];
    let mut body = String::from_utf8_lossy(&git(&["worktree", "list", "--verbose"])?).into_owned();
    match verb {
        "worktree-add" | "worktree-new" => {
            let (name, dest) = arg.split_once(' ').ok_or("Supply BRANCH PATH.")?;
            if name.starts_with('-') || name == "HEAD" {
                return Err("Invalid branch.".into());
            }
            git(&["check-ref-format", &format!("refs/heads/{name}")])?;
            let dest = path(dest)?;
            if guard
                .split(|b| *b == 0)
                .any(|s| s == format!("branch refs/heads/{name}").as_bytes())
            {
                return Err("Branch is already checked out. See worktrees.".into());
            }
            args.push("add".into());
            let new = verb == "worktree-new";
            if new {
                args.extend(["-b".into(), name.into()])
            } else {
                git(&["show-ref", "--verify", &format!("refs/heads/{name}")])?;
            }
            body.push_str(&format!(
                "\nCreate worktree {dest} on {}branch {name}",
                if new { "new " } else { "" }
            ));
            args.extend(["--".into(), dest, if new { "HEAD" } else { name }.into()]);
        }
        "worktree-move" | "worktree-remove" => {
            let (from, to) = arg.split_once(" | ").unwrap_or((arg, ""));
            let target = PathBuf::from(path(from)?)
                .canonicalize()
                .map_err(|_| "Missing worktree. Check worktrees.")?;
            let target = target.to_str().ok_or("Invalid worktree path.")?;
            if root == std::path::Path::new(target)
                || !guard
                    .split(|b| *b == 0)
                    .any(|s| s == format!("worktree {target}").as_bytes())
            {
                return Err("Choose another registered worktree.".into());
            }
            if verb == "worktree-move" {
                let dest = path(to)?;
                body.push_str(&format!("\nMove {target} to {dest}"));
                args.extend(["move".into(), "--".into(), target.into(), dest]);
            } else {
                let changes = run_git(
                    std::path::Path::new(target),
                    &[
                        "status",
                        "--porcelain",
                        "--ignored",
                        "-z",
                        "--untracked-files=all",
                    ],
                    None,
                    1 << 20,
                )?;
                if !changes.is_empty() {
                    return Err("Worktree contains edits, untracked or ignored files. Keep it until those are saved.".into());
                }
                body.push_str(&format!(
                    "\nRemove clean worktree directory {target}. Its branch remains."
                ));
                args.extend(["remove".into(), "--".into(), target.into()]);
            }
        }
        "worktree-prune" => {
            if !guard.split(|b| *b == 0).any(|r| r.starts_with(b"prunable")) {
                return Err("No stale worktrees.".into());
            }
            body.push_str(&format!(
                "\nRemove stale registrations. Check disconnected volumes first.\n{}",
                "Only entries marked prunable are removed."
            ));
            args.extend(["prune".into(), "--expire=now".into()]);
        }
        _ => return Err("Unknown worktree command.".into()),
    }
    Ok(Review {
        root,
        status,
        title: command.into(),
        body,
        guard,
        steps: vec![Step::Git(
            args.into_iter().map(Into::into).collect(),
            vec![],
        )],
    })
}
