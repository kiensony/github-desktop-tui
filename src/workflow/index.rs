use super::*;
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
    if app.checked && amend {
        return Err("Amend uses staged changes. Press i to return to the index first.".into());
    }
    let mut selected = None;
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
        if app.checked {
            selected = Some(crate::git::selection::prepare_with_lines(
                &root,
                &status,
                &app.marked,
                &app.partial,
                true,
            )?);
            let count = app.marked.len();
            let noun = if count == 1 { "file" } else { "files" };
            if app.partial.is_empty() {
                body.push_str(&format!("Commit {count} checked {noun} with all working edits. Other staged changes stay staged.\n"));
            } else {
                body.push_str(&format!(
                    "Commit {count} checked {noun}. Other staged changes stay staged.\n"
                ));
                for (path, pick) in &app.partial {
                    body.push_str(&format!(
                        "Selected lines only • {:?} • {} edits • {path:?}\n",
                        pick.kind,
                        pick.rows.len()
                    ));
                }
            }
        }
        let staged: Vec<_> = status
            .files
            .iter()
            .filter(|f| {
                if app.checked {
                    app.marked.contains(&f.path)
                } else {
                    f.xy[0] != b'.'
                }
            })
            .collect();
        if staged.is_empty() && !amend {
            return Err("Stage changes first.".into());
        }
        if app.checked {
            for file in staged
                .iter()
                .filter(|f| !f.xy.contains(&b'.') && !app.partial.contains_key(&f.path))
            {
                body.push_str(&format!("WARNING • {:?} has staged and working edits. Committing the working file replaces the staged version.\n",file.path));
            }
        }
        let visible: std::collections::HashSet<_> = app.visible.iter().map(|f| &f.path).collect();
        let hidden = staged.iter().filter(|f| !visible.contains(&f.path)).count();
        if hidden > 0 {
            body.push_str(&format!(
                "WARNING • {hidden} {} paths hidden by your filter.\n",
                if app.checked { "checked" } else { "staged" }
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
        let sizes = if let Some(s) = &mut selected {
            std::mem::take(&mut s.sizes)
        } else {
            git(&["ls-files", "--format=%(objectsize) %(path)", "-z"])?
        };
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
        let diff = if let Some(s) = &mut selected {
            std::mem::take(&mut s.diff)
        } else {
            git(&[
                "diff",
                "--cached",
                "--no-color",
                "--no-ext-diff",
                "--no-textconv",
                "--submodule=short",
            ])?
        };
        guard.extend(&diff);
        body.push_str(if app.checked {
            "Checked changes relative to HEAD\n"
        } else {
            "Index changes relative to HEAD\n"
        });
        body.push_str(&String::from_utf8_lossy(&diff));
    }
    Ok(Review {
        root,
        status,
        title: command.into(),
        body,
        steps: vec![match selected {
            Some(s) => Step::Checked {
                entries: s.entries,
                message: input,
            },
            None => Step::Git(args, input),
        }],
        guard,
    })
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
    if scope.is_empty() && app.checked && app.marked.is_empty() {
        return Err("No files checked. Use Space or press i to use the highlighted file.".into());
    }
    if scope.is_empty() && !app.partial.is_empty() {
        return Err(
            "Lines selected. Use c to commit them or i to clear checks before a whole-file action."
                .into(),
        );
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
