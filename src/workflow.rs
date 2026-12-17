mod external;
mod settings;
fn resolve(app: &App, command: &str) -> Result<Review, String> {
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
mod github;
mod remote;
mod worktree;
fn rewrite(app: &App, command: &str) -> Result<Review, String> {
    let (root, status) = inspect(&app.root)?;
    if !matches!(status.branch, crate::git::status::Branch::Named(_)) || !status.files.is_empty() {
        return Err("Switch to a clean local branch first.".into());
    }
    let text = |args: &[&str]| {
        run_git(&root, args, None, 1 << 20)
            .map(|s| String::from_utf8_lossy(&s).trim_end().to_owned())
    };
    let (verb, args) = command
        .split_once(' ')
        .ok_or("Use reorder OLD NEW ... or squash COUNT MESSAGE.")?;
    let squash = verb == "squash";
    let (count, message) = if squash {
        let (n, msg) = args.split_once(' ').ok_or("Enter squash COUNT MESSAGE.")?;
        if msg.trim().is_empty() {
            return Err("Supply the combined message.".into());
        }
        (n.parse().map_err(|_| "Enter a commit count.")?, msg)
    } else {
        (args.split_whitespace().count(), "")
    };
    if !(2..=100).contains(&count) {
        return Err("Choose 2–100 consecutive non-root commits ending at HEAD.".into());
    }
    let base = text(&["rev-parse", "--verify", &format!("HEAD~{count}")])?;
    let range = format!("{base}..HEAD");
    let old = text(&["rev-list", "--reverse", "--parents", &range])?;
    if old.lines().count() != count || old.lines().any(|l| l.split_whitespace().count() != 2) {
        return Err("Only linear history can be rewritten.".into());
    }
    let original: Vec<_> = old
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    let mut ids = vec![];
    if squash {
        ids.extend(original.iter().map(|s| s.to_string()))
    } else {
        for name in args.split_whitespace() {
            let id = text(&[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{name}^{{commit}}"),
            ])?;
            if ids.contains(&id) || !original.contains(&id.as_str()) {
                return Err("List every selected commit exactly once, oldest first.".into());
            }
            ids.push(id)
        }
    }
    let published = text(&[
        "for-each-ref",
        &format!("--contains={}", original[0]),
        "--format=%(refname:short)",
        "refs/remotes",
    ])?;
    let mut body =
        format!("WARNING • Rewrites history after {base}. Collaborators may need to rebase.\n");
    if !published.is_empty() {
        body.push_str(&format!("Published at {published}\n"))
    }
    let mut todo = String::new();
    for (i, id) in ids.iter().enumerate() {
        // The editor command may contain only verified hexadecimal object IDs and fixed verbs.
        if !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Invalid object id.".into());
        }
        let op = if squash && i > 0 { "fixup" } else { "pick" };
        todo.push_str(&format!("{op} {id}\\n"));
        body.push_str(&format!(
            "{op} {}\n",
            text(&["show", "--no-patch", "--format=%h %s", id])?
        ))
    }
    let editor = format!("sequence.editor=sh -c 'printf \"{todo}\" > \"$1\"' editor");
    let args = vec![
        "-c",
        &editor,
        "rebase",
        "--interactive",
        "--no-autosquash",
        "--no-update-refs",
        "--no-autostash",
        &base,
    ];
    let mut steps = vec![Step::Git(
        args.into_iter().map(Into::into).collect(),
        vec![],
    )];
    if squash {
        body.push_str(&format!("Combined message\n{message}\nIf rebase stops, finish it and amend the message manually."));
        steps.push(Step::Git(
            ["commit", "--amend", "-F", "-"].map(Into::into).into(),
            message.as_bytes().into(),
        ))
    }
    Ok(Review {
        root,
        status,
        title: command.into(),
        body,
        steps,
        guard: vec![],
    })
}
fn integrate(app: &App, command: &str) -> Result<Review, String> {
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
fn refs(app: &App, command: &str) -> Result<Review, String> {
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
fn browse(app: &App, command: &str) -> Result<Review, String> {
    let (root, status) = inspect(&app.root)?;
    let (verb, arg) = command.split_once(' ').unwrap_or((command, ""));
    let read = |args: &[&str]| {
        run_git(&root, args, None, 8 << 20).map(|b| String::from_utf8_lossy(&b).into_owned())
    };
    let resolve = |name: &str| {
        read(&[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{name}^{{commit}}"),
        ])
        .map(|s| s.trim().to_owned())
    };
    let mut body = match verb {
        "help" => include_str!("../COMMANDS.md").to_owned(),
        "history" if status.oid.is_none() => "No commits yet.".into(),
        "history" => {
            let skip = if arg.is_empty() {
                0
            } else {
                arg.parse::<usize>()
                    .map_err(|_| "Use history [number to skip].")?
            };
            let log = read(&[
                "log",
                "--no-color",
                "--decorate=short",
                "--max-count=500",
                &format!("--skip={skip}"),
                "--format=%h %as %an • %s %d",
            ])?;
            let local = read(&[
                "log",
                "--no-color",
                "--format=%h",
                "--max-count=500",
                &format!("--skip={skip}"),
                "HEAD",
                "--not",
                "--remotes",
            ])?;
            let ids: std::collections::HashSet<_> = local.lines().collect();
            log.lines()
                .map(|line| {
                    if ids.contains(line.split_whitespace().next().unwrap_or_default()) {
                        format!("{line} • unpushed\n")
                    } else {
                        format!("{line}\n")
                    }
                })
                .collect()
        }
        "show" => {
            let (id, path) = arg.split_once(' ').unwrap_or((arg, ""));
            let oid = resolve(if id.is_empty() { "HEAD" } else { id })?;
            let mut args = vec![
                "show",
                "--no-color",
                "--no-textconv",
                "--no-ext-diff",
                "--stat",
                "--patch",
                "--format=fuller",
                &oid,
                "--",
            ];
            if !path.is_empty() {
                args.push(path)
            }
            read(&args)?
        }
        "range" => {
            let (a, b) = arg.split_once(' ').ok_or("Use range BASE TIP.")?;
            read(&[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "--stat",
                "--patch",
                &resolve(a)?,
                &resolve(b)?,
                "--",
            ])?
        }
        "branches" | "tags" => {
            let refs = if verb == "branches" {
                vec!["refs/heads", "refs/remotes"]
            } else {
                vec!["refs/tags"]
            };
            let mut args = vec![
                "for-each-ref",
                "--sort=-committerdate",
                "--format=%(HEAD) %(refname:short) %(objectname:short) %(committerdate:short) %(upstream:track) %(symref:short)",
            ];
            args.extend(refs);
            read(&args)?
                .lines()
                .filter(|s| s.to_lowercase().contains(&arg.to_lowercase()))
                .collect::<Vec<_>>()
                .join("\n")
        }
        "compare" => {
            let other = resolve(arg)?;
            let log = read(&[
                "log",
                "--left-right",
                "--oneline",
                "--no-color",
                &format!("HEAD...{other}"),
                "--",
            ])?;
            let delta = read(&[
                "diff",
                "--stat",
                "--no-ext-diff",
                "--no-color",
                "HEAD",
                &other,
                "--",
            ])?;
            format!("< current branch   > {arg}\n{log}\n{delta}")
        }
        "stashes" => read(&["stash", "list", "--no-color"])?,
        "stash-show" => read(&[
            "stash",
            "show",
            "--include-untracked",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--stat",
            "--patch",
            &format!(
                "stash@{{{}}}",
                arg.parse::<usize>().map_err(|_| "Use stash-show NUMBER.")?
            ),
        ])?,
        "worktrees" => read(&["worktree", "list", "--verbose"])?,
        _ => return Err("Unknown view.".into()),
    };
    if body.is_empty() {
        body = "No matches.".into()
    }
    Ok(Review {
        root,
        status,
        title: command.into(),
        body,
        steps: vec![],
        guard: vec![],
    })
}
/// Called only after explicit confirmation. Compare the complete plan,
/// including non-displayed object IDs, before the first mutation.
pub fn execute(app: &App, shown: &Review) -> Result<Option<String>, String> {
    use std::{fs::OpenOptions, io::Write};
    let plan = review(app, &shown.title)?;
    if plan != *shown {
        return Err("Review expired. Refresh and check the updated selection.".into());
    }
    let draft = if plan.title == "undo" {
        Some(
            String::from_utf8_lossy(&run_git(
                &plan.root,
                &["log", "-1", "--format=%B"],
                None,
                1 << 20,
            )?)
            .trim_end()
            .into(),
        )
    } else if matches!(plan.title.as_str(), "amend" | "commit") {
        Some(String::new())
    } else {
        None
    };
    for step in plan.steps {
        match step {
            Step::Copy(data) => {
                use base64::Engine;
                use std::io::IsTerminal;
                if !std::io::stdout().is_terminal() {
                    return Err("Clipboard requires a terminal.".into());
                }
                let encoded = base64::engine::general_purpose::STANDARD.encode(data);
                write!(std::io::stdout(), "\x1b]52;c;{encoded}\x07")
                    .and_then(|_| std::io::stdout().flush())
                    .map_err(|_| "Clipboard request failed.")?;
            }
            Step::Watch(_) => return Err("Configure fetch from the session.".into()),
            Step::Interactive(args) => {
                use crossterm::{
                    cursor::Show,
                    execute,
                    terminal::{EnterAlternateScreen, enable_raw_mode},
                };
                let mut out = std::io::stdout();
                execute!(out, Show)
                    .and_then(|_| ratatui::try_restore())
                    .map_err(|_| "Cannot restore terminal.")?;
                let result = std::process::Command::new(&args[0])
                    .args(&args[1..])
                    .current_dir(&plan.root)
                    .status();
                enable_raw_mode()
                    .and_then(|_| execute!(out, EnterAlternateScreen))
                    .map_err(|_| "Cannot reopen terminal.")?;
                if !result.is_ok_and(|s| s.success()) {
                    return Err("External command failed. Check executable and permissions.".into());
                }
            }

            Step::GhAt(dir, args) => {
                crate::github::gh(&dir, &args).map_err(
                    |_| "PR checkout failed. Inspect the new worktree before removing it.",
                )?;
            }
            Step::Gh(args) => {
                crate::github::gh(&plan.root, &args)?;
            }
            Step::Git(args, input) => {
                run_git(
                    &plan.root,
                    &args,
                    (!input.is_empty()).then_some(input.as_slice()),
                    8 << 20,
                )?;
            }
            Step::Ignore(rule) => {
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(plan.root.join(".gitignore"))
                    .and_then(|mut file| file.write_all(rule.as_bytes()))
                    .map_err(|_| "Cannot update .gitignore. Check permissions.")?;
            }
        }
    }
    Ok(draft)
}
pub fn review(app: &App, command: &str) -> Result<Review, String> {
    let (verb, arg) = command.split_once(' ').unwrap_or((command, ""));
    match verb {
        "copy" | "edit" | "editor" | "shell" | "folder" | "login" => external::plan(app, command),
        "diagnostics" | "lfs" | "settings" | "set" => settings::plan(app, command),
        "resolve" => resolve(app, command),
        "prs" | "pr" | "checks" | "runs" | "run" | "my-repos" | "whoami" | "account"
        | "worktree-pr" | "pr-checkout" | "pr-open" | "issue-new" | "pr-new" | "rerun"
        | "github-file" | "switch-account" | "github" | "publish" => github::plan(app, command),
        "auto-fetch" | "remotes" | "remote" | "target" | "track" | "fetch" | "pull" | "push"
        | "publish-branch" | "push-tag" | "lease" | "delete-remote" => remote::plan(app, command),
        "worktree-add" | "worktree-new" | "worktree-move" | "worktree-remove"
        | "worktree-prune" => worktree::plan(app, command),
        "help" => browse(app, command),
        "reorder" | "squash" => rewrite(app, command),
        "update" | "merge" | "squash-merge" | "rebase" | "pick" | "reset" | "revert" | "abort"
        | "continue" => integrate(app, command),
        "new" | "switch" | "switch-stash" | "detach" | "rename" | "delete" | "tag" | "untag"
        | "stash" | "restore-stash" | "drop" => refs(app, command),
        "history" | "show" | "range" | "branches" | "tags" | "compare" | "stashes"
        | "stash-show" | "worktrees" => browse(app, command),
        "commit" | "amend" | "undo" if arg.is_empty() => commit_review(app, command),
        "stage" | "unstage" | "discard" => changes(app, command),
        "ignore" => {
            let (root, status) = inspect(&app.root)?;
            let path = root.join(".gitignore");
            if root != app.root || path.is_symlink() || path.exists() && !path.is_file() {
                return Err("Choose a regular .gitignore file in this worktree.".into());
            }
            let mut rule = arg.to_owned();
            if arg.is_empty() {
                let f = app
                    .visible
                    .get(app.selected)
                    .ok_or("Select a file or supply a pattern.")?;
                if f.xy[1] != b'?' {
                    return Err("Choose an untracked file or enter an ignore pattern.".into());
                }
                rule.push('/');
                for c in f.path.to_str().ok_or("Type a UTF-8 pattern.")?.chars() {
                    if "\\*?[] ".contains(c) {
                        rule.push('\\')
                    }
                    rule.push(c)
                }
            }
            if rule.chars().any(char::is_control) {
                return Err("Use a single line ignore pattern.".into());
            }
            let guard = if path.exists() {
                std::fs::read(path).map_err(|_| "Cannot read .gitignore")?
            } else {
                vec![]
            };
            let prefix = if guard.is_empty() || guard.ends_with(b"\n") {
                ""
            } else {
                "\n"
            };
            let body = format!("Append to .gitignore\n+{rule}");
            Ok(Review {
                root,
                status,
                title: command.into(),
                body,
                steps: vec![Step::Ignore(format!("{prefix}{rule}\n"))],
                guard,
            })
        }
        _ => Err("Unknown command. Press ? for help.".into()),
    }
}
pub fn commit_review(app: &App, command: &str) -> Result<Review, String> {
    use crate::git::status::Branch;
    let (root, status) = inspect(&app.root)?;
    if root != app.root || Some(&status) != app.status.as_ref() {
        return Err("Refresh the repository before committing.".into());
    }
    let branch = match &status.branch {
        Branch::Detached(_) => return Err("Switch to a branch first.".into()),
        Branch::Named(b) | Branch::Unborn(b) => b,
    };
    if status.files.iter().any(|f| f.conflict) {
        return Err("Resolve and stage conflicts first.".into());
    }
    let git = |args: &[&str]| run_git(&root, args, None, 4 << 20);
    let amend = command == "amend";
    let undo = command == "undo";
    let mut body = String::new();
    let mut guard = git(&["ls-files", "--stage", "-z"])?;
    let mut args: Vec<OsString> = vec!["commit".into(), "-F".into(), "-".into()];
    let mut input = app.draft.as_bytes().to_owned();
    if amend || undo {
        if status.oid.is_none() {
            return Err("No commit yet.".into());
        }
        let published = git(&[
            "for-each-ref",
            "--contains=HEAD",
            "--format=%(refname:short)",
            "refs/remotes",
        ])?;
        if !published.is_empty() {
            if undo {
                return Err("Published commit. Use revert instead.".into());
            }
            body.push_str("WARNING • Published history rewrite. Collaborators may need to reconcile their branches.\n");
        }
        body.push_str(
            "Publication checks use local remote-tracking refs. Fetch first if uncertain.\n",
        );
        let previous = git(&["show", "-s", "--format=%H %s%nAuthor: %an <%ae>", "HEAD"])?;
        body.push_str(&String::from_utf8_lossy(&previous));
        if undo {
            if !app.draft.is_empty() {
                return Err("Keep or clear the current draft before undoing a commit.".into());
            }
            let parents = git(&["show", "-s", "--format=%P", "HEAD"])?;
            match String::from_utf8_lossy(&parents).split_whitespace().count() {
                0 => {
                    if git(&["rev-parse", "--is-shallow-repository"])?.starts_with(b"true") {
                        return Err("Cannot undo a shallow boundary.".into());
                    }
                    let head = status.oid.as_ref().ok_or("No commit.")?;
                    let target = format!("refs/heads/{branch}");
                    body.push_str(&format!("Remove the initial ref {target} at {head}. This returns the branch to no commits and keeps the index staged. The branch reflog may be lost.\n"));
                    args = vec!["update-ref".into(), "-d".into(), target.into(), head.into()];
                }
                1 => {
                    body.push_str("Move HEAD back one commit and keep the entire index staged.\n");
                    args = vec!["reset".into(), "--soft".into(), "HEAD^".into()];
                }
                _ => return Err("Use a deliberate history operation for a merge commit.".into()),
            }
            body.push_str(&String::from_utf8_lossy(&git(&[
                "show",
                "--format=",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "HEAD",
            ])?));

            input.clear();
        } else {
            args.push("--amend".into());
        }
    }
    if !undo {
        if app.draft.lines().next().is_none_or(|s| s.trim().is_empty()) {
            return Err("Enter a summary first.".into());
        }
        let author = git(&["var", "GIT_AUTHOR_IDENT"])?;
        body.push_str(&format!(
            "{} {}\n{}\n\n",
            if amend {
                "Committer (original author retained)"
            } else {
                "Author"
            },
            String::from_utf8_lossy(&author)
                .trim()
                .rsplitn(3, ' ')
                .last()
                .unwrap_or_default(),
            app.draft
        ));
        let staged: Vec<_> = status.files.iter().filter(|f| f.xy[0] != b'.').collect();
        if staged.is_empty() && !amend {
            return Err("Stage changes first.".into());
        }
        let hidden = staged.iter().filter(|f| !app.visible.contains(f)).count();
        if hidden > 0 {
            body.push_str(&format!(
                "WARNING • {hidden} staged paths hidden by your filter.\n"
            ))
        }
        let rules = git(&["config", "--get", "desktop.restrictedBranches"]).unwrap_or_default();
        if String::from_utf8_lossy(&rules)
            .split(',')
            .any(|s| s.trim() == branch)
        {
            body.push_str(&format!("WARNING • {branch} is marked restricted locally. Check branch rules before publishing.\n"))
        } else if matches!(branch.as_str(), "main" | "master") {
            body.push_str("Default branch may restrict direct pushes. Verify branch rules before publishing.\n")
        }
        let sizes = git(&["ls-files", "--format=%(objectsize) %(path)", "-z"])?;
        let included: std::collections::HashSet<_> = staged
            .iter()
            .map(|f| f.path.as_os_str().as_encoded_bytes())
            .collect();
        for record in sizes.split(|b| *b == 0) {
            let Some(pos) = record.iter().position(|&b| b == b' ') else {
                continue;
            };
            let path = &record[pos + 1..];
            if included.contains(path)
                && String::from_utf8_lossy(&record[..pos])
                    .trim()
                    .parse::<u64>()
                    .is_ok_and(|s| s >= 50 << 20)
            {
                body.push_str(&format!(
                    "WARNING • {:?} is at least 50 MiB. Consider Git LFS.\n",
                    String::from_utf8_lossy(path)
                ))
            }
        }
        let diff = git(&[
            "diff",
            "--cached",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--submodule=short",
        ])?;
        guard.extend(&diff);
        body.push_str("Index changes relative to HEAD\n");
        body.push_str(&String::from_utf8_lossy(&diff));
    }
    Ok(Review {
        root,
        status,
        title: command.into(),
        body,
        steps: vec![Step::Git(args, input)],
        guard,
    })
}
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
    GhAt(PathBuf, Vec<String>),
    Watch(String),
    Copy(Vec<u8>),
    Interactive(Vec<OsString>),
    Gh(Vec<String>),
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
