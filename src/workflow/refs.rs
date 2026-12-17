use super::*;
pub(super) fn refs(app: &App, command: &str) -> Result<Review, String> {
    let (root, status) = inspect(&app.root)?;
    let (verb, arg) = command.split_once(' ').unwrap_or((command, ""));
    let (name, tail) = arg.split_once(' ').unwrap_or((arg, ""));
    let git = |args: &[&str]| run_git(&root, args, None, 4 << 20);
    let resolve = |refname: &str| {
        git(&[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{refname}^{{commit}}"),
        ])
        .map(|v| String::from_utf8_lossy(&v).trim().to_owned())
    };
    let validate = |s: &str| -> Result<(), String> {
        if s.starts_with('-') || s == "HEAD" || s.contains("@{") || s.is_empty() {
            return Err("Supply a valid branch or tag name.".into());
        }
        git(&["check-ref-format", &format!("refs/heads/{s}")])?;
        Ok(())
    };
    let mut steps = vec![];
    // Stash uses internal pathspecs to clean untracked paths.
    let mut add = |args: &[&str]| {
        steps.push(Step::Git(
            (args.first() == Some(&"stash"))
                .then_some("--no-literal-pathspecs")
                .into_iter()
                .chain(args.iter().copied())
                .map(OsString::from)
                .collect(),
            vec![],
        ))
    };
    let mut guard = git(&["for-each-ref", "--format=%(refname) %(objectname)"])?;
    let mut body = format!("Current ref • {:?}\n", status.branch);
    if !status.files.is_empty() {
        body.push_str("Local changes\n");
        for f in &status.files {
            body.push_str(&format!("{:?}\n", f.path))
        }
    }
    match verb {
        "new" => {
            validate(name)?;
            let base = resolve(if tail.is_empty() { "HEAD" } else { tail })?;
            body.push_str(&format!(
                "Create branch {name} at {base}. Stay on the current branch."
            ));
            add(&["branch", name, &base]);
        }
        "switch" | "switch-stash" | "detach" => {
            validate(arg)?;
            if verb == "switch-stash" && !status.files.is_empty() {
                body.push_str("Stash tracked and untracked edits on the starting branch first. If switching fails the stash remains.\n");
                add(&[
                    "stash",
                    "push",
                    "-u",
                    "-m",
                    &format!("Before switching to {name}"),
                ]);
            } else if !status.files.is_empty() {
                body.push_str("Git will carry local edits when safe. Use switch-stash NAME to leave a stash instead.\n")
            }
            if verb == "detach" {
                let id = resolve(arg)?;
                body.push_str(&format!("Detach HEAD at {id}. Use :switch BRANCH to return or :new NAME to save commits."));
                add(&["switch", "--detach", &id]);
            } else {
                body.push_str(&format!("Switch to {arg}. Git refuses overlapping edits."));
                add(&["switch", arg]);
            }
        }
        "rename" => {
            validate(name)?;
            validate(tail)?;
            body.push_str(&format!("Rename local branch {name} to {tail}."));
            add(&["branch", "-m", name, tail]);
        }
        "delete" | "untag" => {
            validate(arg)?;
            let tag = verb == "untag";
            if !tag && matches!(&status.branch,crate::git::status::Branch::Named(n) if n==arg) {
                return Err("Switch branches before deleting this branch.".into());
            }
            let kind = if tag { "tags" } else { "heads" };
            let id = resolve(&format!("refs/{kind}/{arg}"))?;
            body.push_str(&format!(
                "Delete local refs/{kind}/{arg} at {id}. Remote refs stay unchanged."
            ));
            add(&[if tag { "tag" } else { "branch" }, "-d", arg]);
        }
        "tag" => {
            validate(name)?;
            let (target, message) = tail.split_once(' ').ok_or("Use tag NAME REF MESSAGE.")?;
            let id = resolve(target)?;
            body.push_str(&format!("Create annotated tag {name} at {id}\n{message}"));
            add(&["tag", "-a", name, "-m", message, &id]);
        }
        "stash" => {
            if status.files.is_empty() {
                return Err("Nothing to stash.".into());
            }
            body.push_str(
                "Save index, worktree and untracked edits in a new stash. Older entries remain.\n",
            );
            add(&[
                "stash",
                "push",
                "-u",
                "-m",
                if arg.is_empty() { "Desktop TUI" } else { arg },
            ]);
        }
        "restore-stash" | "drop" => {
            let n = arg.parse::<usize>().map_err(|_| "Select a stash number.")?;
            let stash = format!("stash@{{{n}}}");
            let id = resolve(&stash)?;
            guard.extend(id.as_bytes());
            body.push_str(&format!(
                "{} {stash} ({id})\n",
                if verb == "drop" {
                    "Permanently remove"
                } else {
                    "Apply and keep"
                }
            ));
            body.push_str(&browse(app, &format!("stash-show {n}"))?.body);
            if verb == "drop" {
                add(&["stash", "drop", &stash])
            } else {
                add(&["stash", "apply", "--index", &stash])
            }
        }
        _ => return Err("Unknown ref operation.".into()),
    }
    Ok(Review {
        root,
        status,
        title: command.into(),
        body,
        steps,
        guard,
    })
}
