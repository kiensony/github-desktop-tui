use super::*;
pub(super) fn rewrite(app: &App, command: &str) -> Result<Review, String> {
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

pub(super) fn browse(app: &App, command: &str) -> Result<Review, String> {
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
        "help" => include_str!("../../COMMANDS.md").to_owned(),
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
                "--no-show-signature",
                "--no-notes",
                "--decorate=short",
                "--max-count=500",
                &format!("--skip={skip}"),
                "--format=%H%x00%as %an%x00%s%d",
                "HEAD",
                "--",
            ])?;
            let local = read(&[
                "log",
                "--no-color",
                "--no-show-signature",
                "--no-notes",
                "--format=%H",
                "--max-count=500",
                &format!("--skip={skip}"),
                "HEAD",
                "--not",
                "--remotes",
            ])?;
            let ids: std::collections::HashSet<_> = local.lines().collect();
            // The browser indexes one record per line. NUL keeps names and
            // subjects separate from the object ID and local tracking state.
            log.lines()
                .map(|line| {
                    let oid = line.split('\0').next().unwrap_or_default();
                    let state = if ids.contains(oid) { "unpushed" } else { "" };
                    format!("{line}\0{state}\n")
                })
                .collect()
        }
        "show" => {
            let (id, path) = arg.split_once(' ').unwrap_or((arg, ""));
            let oid = resolve(if id.is_empty() { "HEAD" } else { id })?;
            let mut args = crate::git::history::SHOW.to_vec();
            args.extend(["--stat", "--patch", "--format=fuller", &oid, "--"]);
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
