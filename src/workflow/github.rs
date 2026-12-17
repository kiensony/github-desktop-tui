use super::*;
pub(super) fn plan(app: &App, command: &str) -> Result<Review, String> {
    use crate::github::gh;
    let (root, status) = inspect(&app.root)?;
    let (verb, arg) = command.split_once(' ').unwrap_or((command, ""));
    let number = || {
        arg.parse::<u64>()
            .map(|n| n.to_string())
            .map_err(|_| "Supply a numeric pull request or run ID.")
    };
    let read = |args: &[&str]| {
        gh(
            &root,
            &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        )
    };
    let mut steps = vec![];
    let mut action =
        |args: &[&str]| steps.push(Step::Gh(args.iter().map(|s| s.to_string()).collect()));
    let git = |args: &[&str]| run_git(&root, args, None, 1 << 20);
    let mut guard = git(&["remote", "-v"])?;
    let selected = git(&["config", "--local", "--get", "desktop.account"]).unwrap_or_default();
    guard.extend(&selected);
    let mut body = match verb {
        "prs" => {
            let prs = read(&[
                "pr",
                "list",
                "--state",
                "open",
                "--limit",
                "200",
                "--json",
                "number,title,headRefName",
                "--jq",
                r#".[] | [.number,.headRefName,.title] | @tsv"#,
            ])?;
            prs.lines()
                .filter(|line| line.to_lowercase().contains(&arg.to_lowercase()))
                .collect::<Vec<_>>()
                .join("\n")
        }
        "pr" | "checks" => {
            let mut args = vec!["pr", "view"];
            let n;
            if !arg.is_empty() {
                n = number()?;
                args.push(&n)
            }
            if verb == "checks" {
                args.extend(["--json","statusCheckRollup","--jq",r#".statusCheckRollup[] | [(.name // .context),(.status // .state),.conclusion] | @tsv"#])
            } else {
                args.extend(["--json","number,title,baseRefName,headRefName,mergeable,files","--jq",r#"[.number,.title,.headRefName,.baseRefName,.mergeable],(.files[]|[.path,.additions,.deletions]) | @tsv"#])
            }
            let mut info = read(&args)?;
            if verb == "pr" {
                info.push('\n');
                info.push_str(&if arg.is_empty() {
                    read(&["pr", "diff"])?
                } else {
                    read(&["pr", "diff", arg])?
                })
            }
            info
        }
        "runs" => read(&["run", "list", "--limit", "50"])?,
        "run" => read(&["run", "view", &number()?, "--verbose"])?,
        "my-repos" => read(&["repo", "list", "--limit", "100"])?,
        "whoami" => read(&["api", "user", "--jq", ".login"])?,
        "switch-account" => {
            let (host, user) = arg.split_once('/').ok_or("Use switch-account HOST/USER.")?;
            if [host, user].iter().any(|s| {
                s.is_empty()
                    || s.starts_with('-')
                    || !s
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
            }) {
                return Err("Invalid account.".into());
            }
            action(&["auth", "switch", "--hostname", host, "--user", user]);
            format!(
                "Change the global gh account on {host} to {user}. Repository overrides remain active."
            )
        }
        "github-file" => {
            let path = app
                .visible
                .get(app.selected)
                .and_then(|f| f.path.to_str())
                .ok_or("Choose a UTF-8 path.")?;
            action(&["browse", "--", path]);
            format!("Open {path:?} on GitHub. Unpublished edits are unavailable online.")
        }
        "account" => {
            if arg == "default" {
                steps.push(Step::Git(
                    ["config", "--local", "--unset", "desktop.account"]
                        .map(Into::into)
                        .into(),
                    vec![],
                ))
            } else {
                let (host, user) = arg
                    .split_once('/')
                    .ok_or("Use account HOST/USER or account default.")?;
                if [host, user].iter().any(|s| {
                    s.is_empty()
                        || s.starts_with('-')
                        || !s
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
                }) {
                    return Err("Invalid gh account.".into());
                }
                steps.push(Step::Git(
                    ["config", "--local", "desktop.account", arg]
                        .map(Into::into)
                        .into(),
                    vec![],
                ));
            }
            format!("Use {arg} for gh in this repository. Git author settings stay unchanged.")
        }
        "worktree-pr" => {
            let (n, path) = arg.split_once(' ').ok_or("Use worktree-pr NUMBER PATH.")?;
            let id = n
                .parse::<u64>()
                .map_err(|_| "Supply a pull request number.")?
                .to_string();
            let dir = root.join(path);
            if dir.symlink_metadata().is_ok() || status.oid.is_none() {
                return Err("Choose a new folder and a repository with commits.".into());
            }
            let branch = format!("pr-{id}");
            if git(&["show-ref", "--verify", &format!("refs/heads/{branch}")]).is_ok() {
                return Err("Branch already exists. Use worktree-add instead.".into());
            }
            steps.push(Step::Git(
                vec![
                    "worktree".into(),
                    "add".into(),
                    "--detach".into(),
                    "--".into(),
                    dir.clone().into_os_string(),
                    "HEAD".into(),
                ],
                vec![],
            ));
            steps.push(Step::GhAt(
                dir.clone(),
                vec![
                    "pr".into(),
                    "checkout".into(),
                    id.clone(),
                    "--branch".into(),
                    branch.clone(),
                ],
            ));
            format!(
                "Create worktree {dir:?} and check out pull request #{id} as {branch}. If checkout fails the detached worktree remains. Inspect code from forks before running it."
            )
        }
        "pr-checkout" => {
            if !status.files.is_empty() {
                return Err("Stash or commit changes first.".into());
            }
            action(&[
                "pr",
                "checkout",
                &number()?,
                "--branch",
                &format!("pr-{arg}"),
            ]);
            format!(
                "Fetch PR #{arg}, possibly from a fork, and switch to pr-{arg}. Inspect untrusted code before running it."
            )
        }
        "pr-open" => {
            action(&["pr", "view", &number()?, "--web"]);
            format!("Open PR #{arg} in a browser.")
        }
        "issue-new" => {
            action(&["issue", "create", "--web"]);
            "Open the new issue form in your browser.".into()
        }
        "pr-new" => {
            let crate::git::status::Branch::Named(head) = &status.branch else {
                return Err("Publish a named branch first.".into());
            };
            if arg.is_empty() || arg.starts_with('-') {
                return Err("Use pr-new BASE.".into());
            }
            git(&["check-ref-format", &format!("refs/heads/{arg}")])?;
            let preview = integrate(app, &format!("merge {arg}"))?;
            let base = git(&["merge-base", arg, "HEAD"])?;
            let diff = git(&[
                "diff",
                "--stat",
                "--patch",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                String::from_utf8_lossy(&base).trim(),
                "HEAD",
                "--",
            ])?;
            action(&["pr", "create", "--web", "--base", arg, "--head", head]);
            format!(
                "Open PR form • {head} → {arg}. Verify both published tips first.\nLocal estimate\n{}\n{}",
                preview.body,
                String::from_utf8_lossy(&diff)
            )
        }
        "rerun" => {
            action(&["run", "rerun", &number()?, "--failed"]);
            format!("Request a rerun of failed jobs for run {arg}. Check with :run {arg}.")
        }
        "github" => {
            if arg.is_empty() {
                action(&["browse"])
            } else {
                let id = git(&[
                    "rev-parse",
                    "--verify",
                    "--end-of-options",
                    &format!("{arg}^{{commit}}"),
                ])?;
                action(&["browse", String::from_utf8_lossy(&id).trim()]);
            }
            format!("Open the repository or commit {arg} on GitHub.")
        }
        "publish" => {
            let mut parts = arg.splitn(3, ' ');
            let repo = parts.next().unwrap_or_default();
            let visibility = match parts.next() {
                Some("private") => "--private",
                Some("public") => "--public",
                _ => return Err("Use publish OWNER/NAME private|public DESCRIPTION.".into()),
            };
            let description = parts.next().ok_or("Enter a description.")?;
            if repo.split('/').count() != 2
                || repo.split('/').any(|s| {
                    s.is_empty()
                        || s.starts_with('-')
                        || !s
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                })
            {
                return Err("Supply OWNER/NAME.".into());
            }
            action(&[
                "repo",
                "create",
                repo,
                visibility,
                "--description",
                description,
                "--source=.",
                "--remote=github",
            ]);
            format!(
                "Create {repo} ({visibility}) and add remote github.\n{description}\nUse publish-branch github separately to send commits."
            )
        }
        _ => return Err("Unknown GitHub action.".into()),
    };
    if body.trim().is_empty() {
        body = "No results.".into()
    }
    if !steps.is_empty() {
        let account = if selected.is_empty() {
            "active gh account".to_owned()
        } else {
            String::from_utf8_lossy(&selected).trim().to_owned()
        };
        body.push_str(&format!("\nUsing {account}."));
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
