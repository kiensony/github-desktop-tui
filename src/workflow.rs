mod ai;
mod external;
mod settings;

mod github;
mod remote;
mod worktree;

mod history;
mod index;
mod integration;
mod refs;
use crate::{
    app::App,
    git::{
        diff::{Kind, Options, fragment, patch},
        inspect, run_git,
        status::Status,
    },
    ui::{numbered, safe},
};
use history::{browse, rewrite};
pub use index::{changes, commit_review};
use integration::{integrate, resolve};
use refs::refs;
use std::{ffi::OsString, path::PathBuf};

#[derive(Clone, PartialEq, Eq)]
pub enum Step {
    Generate {
        provider: crate::ai::Provider,
        patch: String,
    },
    GhAt(PathBuf, Vec<String>),
    Watch(String),
    Copy(Vec<u8>),
    Interactive(Vec<OsString>),
    Gh(Vec<String>),
    Git(Vec<OsString>, Vec<u8>),
    Checked {
        entries: Vec<u8>,
        message: Vec<u8>,
    },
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

pub fn review(app: &App, command: &str) -> Result<Review, String> {
    let (verb, arg) = command.split_once(' ').unwrap_or((command, ""));
    match verb {
        "ai" => ai::plan(app, command),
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
            Step::Generate { .. } => {
                return Err("Use the AI draft worker after confirming the patch.".into());
            }
            Step::Watch(_) => return Err("Configure fetch from the session.".into()),
            Step::Interactive(args) => {
                let mut process = if args[0] == "gh" && args.get(1).is_some_and(|arg| arg == "auth")
                {
                    crate::github::accounts::auth_command(&args[1..])
                } else {
                    let mut cmd = std::process::Command::new(&args[0]);
                    cmd.args(&args[1..]);
                    cmd
                };
                interactive(process.current_dir(&plan.root))?;
            }

            Step::GhAt(dir, args) => {
                crate::github::gh(&dir, &args).map_err(
                    |_| "PR checkout failed. Inspect the new worktree before removing it.",
                )?;
            }
            Step::Gh(args) => {
                crate::github::gh(&plan.root, &args)?;
            }
            Step::Checked { entries, message } => {
                crate::git::selection::commit(
                    &plan.root,
                    &plan.status,
                    &app.marked,
                    &entries,
                    &message,
                )?;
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
#[cfg(test)]
#[test]
fn external_program_requires_an_active_terminal_session() {
    let mut command = std::process::Command::new("unused");
    assert!(interactive(&mut command).unwrap_err().contains("terminal"));
}

pub(crate) fn interactive(process: &mut std::process::Command) -> Result<(), String> {
    use std::io::IsTerminal;
    if !std::io::stdin().is_terminal()
        || !std::io::stdout().is_terminal()
        || !crossterm::terminal::is_raw_mode_enabled().unwrap_or(false)
    {
        return Err("This action requires an active terminal.".into());
    }
    use crossterm::{
        cursor::Show,
        execute,
        terminal::{EnterAlternateScreen, enable_raw_mode},
    };
    let mut out = std::io::stdout();
    execute!(out, crossterm::event::DisableBracketedPaste, Show)
        .and_then(|_| ratatui::try_restore())
        .map_err(|_| "Cannot restore terminal.")?;
    let result = process.status();
    enable_raw_mode()
        .and_then(|_| {
            execute!(
                out,
                EnterAlternateScreen,
                crossterm::event::EnableBracketedPaste
            )
        })
        .map_err(|_| "Cannot reopen terminal.")?;
    if !result.is_ok_and(|s| s.success()) {
        return Err("External command failed. Check executable and permissions.".into());
    }
    Ok(())
}
