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
            let parents = git(&["show", "-s", "--format=%P", "HEAD"])?;
            if String::from_utf8_lossy(&parents).split_whitespace().count() != 1 {
                return Err("Undo requires a single parent.".into());
            }
            body.push_str("Move HEAD back one commit and keep the entire index staged.\n");
            body.push_str(&String::from_utf8_lossy(&git(&[
                "show",
                "--format=",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "HEAD",
            ])?));
            args = vec!["reset".into(), "--soft".into(), "HEAD^".into()];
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
        if matches!(branch.as_str(), "main" | "master") {
            body.push_str("Default branch may restrict direct pushes. Verify branch rules before publishing.\n")
        }
        let sizes = git(&["ls-files", "--format=%(objectsize)", "-z"])?;
        if sizes.split(|b| *b == 0).any(|n| {
            String::from_utf8_lossy(n)
                .trim()
                .parse::<u64>()
                .is_ok_and(|s| s >= 50 << 20)
        }) {
            body.push_str("WARNING • Index contains files of at least 50 MiB. Consider Git LFS.\n")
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
