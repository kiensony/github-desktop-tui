use super::*;
pub(super) fn resolve(app: &App, command: &str) -> Result<Review, String> {
    let (root, status) = inspect(&app.root)?;
    let file = app
        .visible
        .get(app.selected)
        .filter(|f| f.conflict && status.files.contains(f))
        .ok_or("Select a conflicted file.")?;
    let (stage, flag) = match command {
        "resolve ours" => (":2:", "--ours"),
        "resolve theirs" => (":3:", "--theirs"),
        _ => return Err("Use resolve ours or resolve theirs.".into()),
    };
    let mut object = OsString::from(stage);
    object.push(&file.path);
    let proposed = run_git(
        &root,
        &[OsString::from("cat-file"), "blob".into(), object],
        None,
        1 << 20,
    )?;
    let path = root.join(&file.path);
    if proposed.contains(&0)
        || !path.is_file()
        || path.is_symlink()
        || path.metadata().map_err(|_| "Refresh first.")?.len() > 1 << 20
    {
        return Err("Review manually with your editor.".into());
    }
    let mut guard = std::fs::read(&path).map_err(|_| "Cannot read conflict.")?;
    let body = format!(
        "Replace the entire working file {:?} with {flag}. This discards manual edits. Rebase may swap the sides. Review and stage separately.\n\nCurrent\n{}\n\nProposed\n{}",
        file.path,
        String::from_utf8_lossy(&guard),
        String::from_utf8_lossy(&proposed)
    );
    guard.extend(proposed);
    let args = vec![
        "restore".into(),
        "--worktree".into(),
        flag.into(),
        "--".into(),
        file.path.clone().into_os_string(),
    ];
    Ok(Review {
        root,
        status,
        title: command.into(),
        body,
        guard,
        steps: vec![Step::Git(args, vec![])],
    })
}

pub(super) fn integrate(app: &App, command: &str) -> Result<Review, String> {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let (root, status) = inspect(&app.root)?;
    let (verb, arg) = command.split_once(' ').unwrap_or((command, ""));
    let git = |args: &[&str]| run_git(&root, args, None, 4 << 20);
    let text = |args: &[&str]| git(args).map(|s| String::from_utf8_lossy(&s).trim_end().to_owned());
    let default;
    let (verb, arg) = if verb == "update" {
        default = if arg.is_empty() {
            text(&["symbolic-ref", "--short", "refs/remotes/upstream/HEAD"])
                .or_else(|_| text(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]))
                .map_err(|_| "Use update REMOTE/BRANCH to choose the contribution branch.")?
        } else {
            arg.into()
        };
        ("merge", default.as_str())
    } else {
        (verb, arg)
    };
    let (arg, message) = if verb == "squash-merge" {
        arg.split_once(' ').unwrap_or((arg, ""))
    } else {
        (arg, "")
    };
    let mut body = String::new();
    let mut guard = git(&["ls-files", "--stage", "-z"])?;
    let mut args = vec![];
    let git_dir = git(&["rev-parse", "--absolute-git-dir"])?;
    let dir = PathBuf::from(OsStr::from_bytes(
        git_dir
            .strip_suffix(b"\n")
            .ok_or("Git directory unavailable")?,
    ));
    let active = [
        ("rebase-merge", "rebase"),
        ("rebase-apply", "rebase"),
        ("CHERRY_PICK_HEAD", "cherry-pick"),
        ("REVERT_HEAD", "revert"),
        ("MERGE_HEAD", "merge"),
    ]
    .into_iter()
    .find(|(marker, _)| dir.join(marker).exists());
    if matches!(verb, "continue" | "abort") {
        let (_, op) = active.ok_or("No interrupted merge, rebase, revert or cherry-pick.")?;
        if verb == "continue" && status.files.iter().any(|f| f.conflict) {
            return Err("Resolve conflicts, then stage each path before continuing.".into());
        }
        body.push_str(&format!("{verb} the current {op}.\n"));
        if verb == "abort" {
            body.push_str("WARNING • This may discard edits made during conflict resolution.\n")
        }
        for file in &status.files {
            body.push_str(&format!("{:?}\n", file.path))
        }
        body.push_str(&text(&["diff", "--stat", "--no-ext-diff", "HEAD", "--"])?);
        guard.extend(git(&[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--binary",
            "--",
        ])?);
        args.extend([op.to_owned(), format!("--{verb}")]);
    } else {
        if active.is_some() {
            return Err("Use continue or abort for the interrupted operation.".into());
        }
        if !status.files.is_empty() {
            return Err("Commit or stash edits before integrating history.".into());
        }
        let mut ids = vec![];
        for name in arg.split_whitespace() {
            let id = text(&[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{name}^{{commit}}"),
            ])?;
            body.push_str(&format!("{name} → {id}\n"));
            ids.push(id);
        }
        if ids.is_empty() || verb != "pick" && ids.len() != 1 {
            return Err("Select a valid commit or branch.".into());
        }
        let target = &ids[0];
        if matches!(verb, "reset" | "rebase") {
            body.push_str("WARNING • Rewrites history. Collaborators may need to rebase. Check remote-tracking refs before proceeding.\n");
            let published = text(&[
                "for-each-ref",
                "--contains=HEAD",
                "--format=%(refname:short)",
                "refs/remotes",
            ])?;
            if !published.is_empty() {
                body.push_str(&format!("Published at {published}\n"))
            }
        }
        match verb {
            "pick" | "revert" => {
                for id in &ids {
                    body.push_str(&text(&[
                        "show",
                        "--stat",
                        "--no-color",
                        "--no-ext-diff",
                        id,
                        "--",
                    ])?);
                    body.push('\n')
                }
                if verb == "pick" {
                    args.push("cherry-pick".into())
                } else {
                    args.extend(["revert".into(), "--no-edit".into()])
                }
            }
            "reset" => {
                git(&["merge-base", "--is-ancestor", target, "HEAD"])?;
                body.push_str("Move this branch back. Keep removed changes unstaged.\n");
                body.push_str(&text(&[
                    "diff",
                    "--stat",
                    "--no-ext-diff",
                    target,
                    "HEAD",
                    "--",
                ])?);
                args.extend(["reset".into(), "--mixed".into()]);
            }
            "merge" | "squash-merge" | "rebase" => {
                let base = text(&["merge-base", "HEAD", target])?;
                let local = git(&[
                    "diff",
                    "--no-ext-diff",
                    "--name-only",
                    "-z",
                    &base,
                    "HEAD",
                    "--",
                ])?;
                let remote = git(&[
                    "diff",
                    "--no-ext-diff",
                    "--name-only",
                    "-z",
                    &base,
                    target,
                    "--",
                ])?;
                let ours: std::collections::HashSet<_> = local.split(|b| *b == 0).collect();
                let overlap: Vec<_> = remote
                    .split(|b| *b == 0)
                    .filter(|f| !f.is_empty() && ours.contains(f))
                    .map(|f| format!("{:?}", OsStr::from_bytes(f)))
                    .collect();
                if overlap.is_empty() {
                    body.push_str("No overlapping paths detected. Integration can still fail.\n")
                } else {
                    body.push_str(&format!("Possible conflicts • {}\n", overlap.join(", ")))
                }
                body.push_str(&text(&[
                    "diff",
                    "--no-ext-diff",
                    "--stat",
                    &base,
                    target,
                    "--",
                ])?);
                if verb == "rebase" {
                    args.push("rebase".into())
                } else {
                    args.extend(["merge".into(), "--no-edit".into()]);
                    if verb == "squash-merge" {
                        args.push("--squash".into())
                    }
                }
            }
            _ => return Err("Unknown integration.".into()),
        }
        args.extend(ids);
    }
    let mut steps = vec![Step::Git(
        args.into_iter().map(Into::into).collect(),
        vec![],
    )];
    if verb == "squash-merge" {
        let msg = if message.is_empty() {
            format!("Squash merge {arg}")
        } else {
            message.into()
        };
        body.push_str(&format!("\nCreate one commit with message\n{msg}\nIf conflicts or hooks interrupt this operation, review and commit manually."));
        steps.push(Step::Git(
            ["commit", "-F", "-"].map(Into::into).into(),
            msg.into_bytes(),
        ));
    }
    Ok(Review {
        root,
        status,
        title: command.into(),
        body,
        guard,
        steps,
    })
}
