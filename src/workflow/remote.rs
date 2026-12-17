use super::*;
pub(super) fn plan(app: &App, command: &str) -> Result<Review, String> {
    use crate::git::status::Branch;
    let (root, status) = inspect(&app.root)?;
    let (verb, arg) = command.split_once(' ').unwrap_or((command, ""));
    let (name, tail) = arg.split_once(' ').unwrap_or((arg, ""));
    let git = |args: &[&str]| run_git(&root, args, None, 1 << 20);
    let read =
        |args: &[&str]| git(args).map(|v| String::from_utf8_lossy(&v).trim_end().to_string());
    let redacted = |url: &str| {
        let url = url.split(['?', '#']).next().unwrap_or_default();
        if let Some((scheme, rest)) = url.split_once("://") {
            format!("{scheme}://{}", rest.rsplit('@').next().unwrap_or_default())
        } else {
            url.rsplit('@').next().unwrap_or_default().to_owned()
        }
    };
    let remotes = read(&["remote"])?;
    let exists = remotes.lines().any(|s| s == name);
    if !matches!(verb, "remotes" | "pull" | "track")
        && (name.is_empty()
            || name.starts_with('-')
            || name.chars().any(char::is_whitespace)
            || !exists && verb != "remote" && command != "auto-fetch off")
    {
        return Err("Select a configured remote by name. See remotes.".into());
    }
    if verb == "pull" && !arg.is_empty() {
        return Err("Pull follows the configured tracking branch.".into());
    }
    let mut guard = vec![];
    let mut body = String::new();
    let mut steps = vec![];
    let mut add =
        |args: &[&str]| steps.push(Step::Git(args.iter().map(Into::into).collect(), vec![]));
    for remote in remotes.lines().filter(|s| !s.starts_with('-')) {
        let url = read(&["remote", "get-url", remote])?;
        let push = read(&["remote", "get-url", "--push", "--all", remote])?;
        guard.extend(format!("{remote}\0{url}\0{push}\0").as_bytes());
        if verb == "remotes" || name == remote || verb == "pull" {
            body.push_str(&format!("{remote} • {}\n", redacted(&url)));
            if push != url {
                for dest in push.lines() {
                    body.push_str(&format!("Push to {}\n", redacted(dest)))
                }
            }
        }
        if remote == name
            && push.lines().count() > 1
            && matches!(
                verb,
                "push" | "publish-branch" | "push-tag" | "lease" | "delete-remote"
            )
        {
            return Err("Multiple push URLs. Select a single destination first.".into());
        }
    }
    match verb {
        "auto-fetch" => {
            body.push_str(if name=="off"{"Disable background fetch for this repository."}else{"Fetch this remote now and every five minutes in this session, including while viewing other repositories. Use auto-fetch off to stop."});
            steps.push(Step::Watch(name.into()))
        }
        "remotes" => {
            let last = read(&[
                "rev-parse",
                "--path-format=absolute",
                "--git-path",
                "FETCH_HEAD",
            ])?;
            let age = std::fs::metadata(last)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .map(|t| format!("{} minutes ago", t.as_secs() / 60))
                .unwrap_or_else(|| "unknown".into());
            body.push_str(&format!("Tracking {} • last fetch {age}", status.tracking));
        }
        "remote" => {
            if tail.is_empty()
                || tail.starts_with('-')
                || tail.contains(['?', '#', '\n'])
                || tail.contains('@') && !tail.starts_with("git@")
                || tail.contains("::")
            {
                return Err("Supply a credential-free URL or local path.".into());
            }
            git(&["check-ref-format", &format!("refs/remotes/{name}/main")])?;
            body.push_str(&format!("Set {name} to {tail}"));
            add(&["remote", if exists { "set-url" } else { "add" }, name, tail]);
        }
        "target" => {
            body.push_str(&format!("Set the default push remote to {name}"));
            add(&["config", "--local", "remote.pushDefault", name]);
        }
        "track" => {
            if arg.starts_with('-') || !arg.contains('/') {
                return Err("Use track REMOTE/BRANCH.".into());
            }
            git(&["show-ref", "--verify", &format!("refs/remotes/{arg}")])?;
            body.push_str(&format!("Set upstream to {arg}"));
            add(&["branch", "--set-upstream-to", arg]);
        }
        "fetch" => {
            body.push_str(&format!(
                "Fetch refs from {name}. Working files stay unchanged."
            ));
            add(&["fetch", name]);
        }
        "pull" => {
            if !status.files.is_empty() || status.tracking.is_empty() {
                return Err("Use track REMOTE/BRANCH and commit or stash changes first.".into());
            }
            body.push_str(&format!(
                "Fast-forward from {}. If diverged, compare then merge or rebase explicitly.",
                status.tracking
            ));
            add(&["pull", "--ff-only", "--no-rebase"]);
        }
        "push" | "publish-branch" | "push-tag" | "lease" | "delete-remote" => {
            if matches!(verb, "push" | "publish-branch") && !tail.is_empty() {
                return Err("Supply only a remote. The current branch is the destination.".into());
            }
            if read(&[
                "config",
                "--bool",
                "--get",
                &format!("remote.{name}.mirror"),
            ])
            .is_ok_and(|s| s == "true")
            {
                return Err(
                    "Mirror remotes may overwrite unrelated refs. Select a non-mirror remote."
                        .into(),
                );
            }
            let branch = match &status.branch {
                Branch::Named(b) => b.as_str(),
                _ => return Err("Switch to a local branch with commits.".into()),
            };
            let dest = match verb {
                "push-tag" => format!("refs/tags/{tail}"),
                "delete-remote" => format!("refs/heads/{tail}"),
                _ => format!("refs/heads/{branch}"),
            };
            git(&["check-ref-format", &dest])?;
            let mut args = vec!["push", "--no-follow-tags", "--recurse-submodules=no"];
            let lease;
            if verb == "lease" || verb == "delete-remote" {
                let target = if verb == "lease" { branch } else { tail };
                let expected = read(&[
                    "show-ref",
                    "--verify",
                    "--hash",
                    &format!("refs/remotes/{name}/{target}"),
                ])?;
                if verb == "lease" && tail != expected {
                    return Err(format!(
                        "Separate confirmation required. Check the remote tip and type lease {name} {expected}"
                    ));
                }
                lease = format!("--force-with-lease={dest}:{expected}");
                args.push(&lease);
                body.push_str(&format!("WARNING • Rewrite or delete published history at {expected}. Collaborators may lose commits.\n"));
            }
            if verb == "publish-branch" {
                args.push("--set-upstream")
            }
            if verb == "publish-branch" {
                body.push_str(&format!("Set upstream to {name}/{branch}.\n"))
            }
            let src = if verb == "delete-remote" {
                String::new()
            } else {
                let id = read(&["show-ref", "--verify", "--hash", &dest])?;
                body.push_str(&format!("Publish {id}\n"));
                dest.clone()
            };
            let spec = format!("{src}:{dest}");
            body.push_str(&format!("Update {name} {dest} • {spec}\nCheck branch restrictions and secrets before sending."));
            args.extend([name, &spec]);
            add(&args);
        }
        _ => return Err("Unknown remote action.".into()),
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
