use super::*;
const KEYS: &[&str] = &[
    "user.name",
    "desktop.restrictedBranches",
    "user.email",
    "init.defaultBranch",
    "desktop.editor",
    "desktop.shell",
    "desktop.appearance",
    "desktop.accessible",
    "desktop.notify",
    "desktop.confirm",
    "desktop.account",
];
pub(super) fn plan(app: &App, command: &str) -> Result<Review, String> {
    let (root, status) = inspect(&app.root)?;
    let git = |args: &[&str]| run_git(&root, args, None, 4 << 20);
    let mut steps = vec![];
    let mut body = String::new();
    let mut guard = vec![];
    match command {
        "diagnostics" => {
            let version = git(&["--version"])?;
            body = format!(
                "GitHub Desktop TUI {}\n{}Platform {} / {}\n{} changed paths • {} conflicts\nLocal inspection does not require an account.\nUse :help for the keyboard guide.",
                env!("CARGO_PKG_VERSION"),
                String::from_utf8_lossy(&version),
                std::env::consts::OS,
                std::env::consts::ARCH,
                status.files.len(),
                status.files.iter().filter(|f| f.conflict).count()
            )
        }
        "lfs" => {
            let files = git(&[
                "ls-files",
                "--cached",
                "--others",
                "--exclude-standard",
                "-z",
            ])?;
            let attrs = run_git(
                &root,
                &["check-attr", "--stdin", "-z", "filter"],
                Some(&files),
                8 << 20,
            )?;
            let fields: Vec<_> = attrs.split(|b| *b == 0).collect();
            for record in fields.chunks_exact(3) {
                if record[2] == b"lfs" {
                    body.push_str(&format!("{:?}\n", String::from_utf8_lossy(record[0])))
                }
            }
            if body.is_empty() {
                body = "No LFS paths found.".into()
            } else if git(&["lfs", "version"]).is_err() {
                body.insert_str(0,"Git LFS is missing. Install git-lfs and run git lfs install before checkout or publishing.\n")
            } else {
                body.insert_str(0, "Git LFS available. Managed paths\n")
            }
        }
        "settings" => {
            for key in KEYS {
                let value = git(&["config", "--get", key]).unwrap_or_default();
                body.push_str(&format!(
                    "{key}  {}\n",
                    String::from_utf8_lossy(&value).trim()
                ))
            }
            body.push_str("Use :set local KEY VALUE or :set global KEY VALUE.\nUse :account HOST/USER for GitHub.");
        }
        _ => {
            let mut parts = command.splitn(4, ' ');
            parts.next();
            let scope = match parts.next() {
                Some("local") => "--local",
                Some("global") => "--global",
                _ => return Err("Choose local or global scope.".into()),
            };
            let key = parts.next().ok_or("Choose a setting.")?;
            let value = parts.next().ok_or("Supply a value.")?;
            if value.trim().is_empty()
                || value.chars().any(char::is_control)
                || !KEYS.contains(&key)
                || key == "desktop.account"
            {
                return Err("Choose a supported setting and nonempty value.".into());
            }
            match key {
                "init.defaultBranch" => {
                    git(&["check-ref-format", "--branch", value])?;
                }
                "desktop.appearance" if !matches!(value, "color" | "plain") => {
                    return Err("Choose color or plain.".into());
                }
                "desktop.accessible" | "desktop.notify" if !matches!(value, "true" | "false") => {
                    return Err("Choose true or false.".into());
                }
                "desktop.confirm" if !matches!(value, "normal" | "twice") => {
                    return Err("Choose normal or twice.".into());
                }
                "desktop.shell" | "desktop.editor" if value.starts_with('-') => {
                    return Err("Specify an executable without options.".into());
                }
                _ => {}
            }
            guard = git(&["config", scope, "--get", key]).unwrap_or_default();
            body = format!(
                "Change {scope} Git configuration\n{key} = {value}\n{}",
                if scope == "--global" {
                    "Affects all repositories unless overridden locally."
                } else {
                    "Applies to this repository."
                }
            );
            steps.push(Step::Git(
                ["config", scope, key, value].map(Into::into).into(),
                vec![],
            ))
        }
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
