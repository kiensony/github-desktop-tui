use super::*;
pub(super) fn plan(app: &App, command: &str) -> Result<Review, String> {
    use std::os::unix::ffi::OsStrExt;
    let (root, status) = inspect(&app.root)?;
    let (verb, arg) = command.split_once(' ').unwrap_or((command, ""));
    let git = |args: &[&str]| run_git(&root, args, None, 65536);
    let pref = |name: &str, env: &str, fallback: &str| {
        git(&["config", "--get", name])
            .ok()
            .and_then(|s| String::from_utf8(s).ok())
            .map(|s| s.trim().to_string())
            .or_else(|| std::env::var(env).ok())
            .unwrap_or_else(|| fallback.to_string())
    };
    let mut steps = vec![];
    let body = if verb == "copy" {
        let (what, value) = arg.split_once(' ').unwrap_or((arg, ""));
        let bytes = match what {
            "path" => root.as_os_str().as_bytes().to_vec(),
            "name" => root.file_name().unwrap_or_default().as_bytes().to_vec(),
            "file" => root
                .join(&app.visible.get(app.selected).ok_or("Select a file.")?.path)
                .as_os_str()
                .as_bytes()
                .to_vec(),
            "branch" if value.is_empty() => git(&["symbolic-ref", "--short", "HEAD"])?,
            "branch" | "tag" => {
                let kind = if what == "branch" { "heads" } else { "tags" };
                git(&["show-ref", "--verify", &format!("refs/{kind}/{value}")])?;
                value.as_bytes().to_vec()
            }
            "sha" => git(&[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!(
                    "{}^{{commit}}",
                    if value.is_empty() { "HEAD" } else { value }
                ),
            ])?,
            _ => return Err("Copy name, path, file, branch, tag NAME or sha [REF].".into()),
        };
        let bytes = if what == "sha" || what == "branch" && value.is_empty() {
            bytes.strip_suffix(b"\n").unwrap_or(&bytes).to_vec()
        } else {
            bytes
        };
        let body = format!(
            "Send to the terminal clipboard using OSC 52. Your terminal must permit clipboard writes.\n{:?}",
            std::ffi::OsStr::from_bytes(&bytes)
        );
        steps.push(Step::Copy(bytes));
        body
    } else {
        let args: Vec<OsString> = match verb {
            "edit" | "editor" => {
                let path = if verb == "edit" {
                    root.join(
                        &app.visible
                            .get(app.selected)
                            .ok_or("Select a working file.")?
                            .path,
                    )
                } else {
                    root.clone()
                };
                if !path.exists() || path.is_symlink() {
                    return Err("Choose an existing regular path.".into());
                }
                vec![
                    pref("desktop.editor", "EDITOR", "vi").into(),
                    path.into_os_string(),
                ]
            }
            "shell" => vec![pref("desktop.shell", "SHELL", "/bin/sh").into()],
            "folder" => vec![
                if cfg!(target_os = "macos") {
                    "open"
                } else {
                    "xdg-open"
                }
                .into(),
                root.clone().into_os_string(),
            ],
            "login" => {
                if arg.is_empty()
                    || arg.starts_with('-')
                    || !arg
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
                {
                    return Err("Use login HOST.".into());
                }
                ["gh", "auth", "login", "--hostname", arg, "--web"]
                    .map(Into::into)
                    .into()
            }
            _ => return Err("Unknown tool.".into()),
        };
        let body = format!(
            "Leave the TUI temporarily and run\n{args:?}\nReturn by closing the program. Only run trusted executables."
        );
        steps.push(Step::Interactive(args));
        body
    };
    Ok(Review {
        root,
        status,
        title: command.into(),
        body,
        steps,
        guard: vec![],
    })
}
