pub mod accounts;
use crate::git::run_git;
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
};
pub(crate) fn gh(root: &Path, args: &[String]) -> Result<String, String> {
    let mut command = Command::new("gh");
    command
        .current_dir(root)
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("NO_COLOR", "1")
        .env("GH_PAGER", "cat")
        .env_remove("GH_DEBUG")
        .env_remove("GH_REPO")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if args.first().is_some_and(|s| s == "auth") {
        for key in [
            "GH_TOKEN",
            "GITHUB_TOKEN",
            "GH_ENTERPRISE_TOKEN",
            "GITHUB_ENTERPRISE_TOKEN",
        ] {
            command.env_remove(key);
        }
    } else if let Ok(setting) = run_git(
        root,
        &["config", "--local", "--get", "desktop.account"],
        None,
        512,
    ) {
        let setting = String::from_utf8_lossy(&setting);
        let (host, user) = setting
            .trim()
            .split_once('/')
            .ok_or("Use account HOST/USER.")?;
        if !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
            || host.is_empty()
            || user.is_empty()
        {
            return Err("Invalid gh account.".into());
        }
        let token = Command::new("gh")
            .current_dir(root)
            .args(["auth", "token", "--hostname", host, "--user", user])
            .env_remove("GH_TOKEN")
            .env_remove("GITHUB_TOKEN")
            .env_remove("GH_ENTERPRISE_TOKEN")
            .env_remove("GITHUB_ENTERPRISE_TOKEN")
            .stdin(Stdio::null())
            .output()
            .map_err(|_| "Install gh first.")?;
        if !token.status.success() {
            return Err("Account unavailable. Run gh auth login for the selected host.".into());
        }
        let token = std::str::from_utf8(&token.stdout)
            .map_err(|_| "Invalid gh account credentials.")?
            .trim();
        command.env("GH_HOST", host).env(
            if host == "github.com" {
                "GH_TOKEN"
            } else {
                "GH_ENTERPRISE_TOKEN"
            },
            token,
        );
    }
    let mut child = command
        .spawn()
        .map_err(|_| "Install gh and run gh auth login. Local features remain available.")?;
    let mut buffer = vec![];
    const LIMIT: u64 = 4 << 20;
    let result = child
        .stdout
        .take()
        .ok_or("Missing gh output.")?
        .take(LIMIT + 1)
        .read_to_end(&mut buffer);
    if result.is_err() || buffer.len() as u64 > LIMIT {
        let _ = child.kill();
        let _ = child.wait();
        return Err("gh output too large or unavailable. Narrow the request.".into());
    }
    let status = child.wait().map_err(|_| "Cannot wait for gh.")?;
    if !status.success() {
        return Err("gh failed. Check gh auth status, repository access, connectivity and the selected number.".into());
    }
    Ok(String::from_utf8_lossy(&buffer).into_owned())
}
#[cfg(test)]
#[test]
fn cli_unavailable_or_invalid_commands_get_sanitized_diagnostics() {
    let d = tempfile::tempdir().unwrap();
    let result = gh(d.path(), &["--version".into()]);
    if let Ok(v) = result {
        assert!(v.contains("gh version"))
    }
    let err = gh(d.path(), &["--invalid-flag-example".into()]).unwrap_err();
    assert!(!err.contains("invalid-flag-example") && err.contains("gh"));
}
#[cfg(test)]
#[test]
fn account_status_extracts_only_host_login_and_activity() {
    let text = "github.com\n  ✓ Logged in to github.com account test-user (keyring)\n  - Active account: true\n  - Token: DO_NOT_RENDER\n  - Token scopes: 'repo'\n  ✓ Logged in to github.com account second (keyring)\n  - Active account: false\nexample.invalid\n ✓ Logged in to example.invalid as user_org (oauth_token)\n ✓ Logged in to --unsafe account nope\n ✓ Logged in to github.com account bad/login\n";
    let parsed = accounts::parse(text);
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed[0].host, "github.com");
    assert_eq!(parsed[0].login, "test-user");
    assert!(parsed[0].active && !parsed[1].active && parsed[2].active);
    assert_eq!(parsed[2].login, "user_org");
    assert!(!format!("{parsed:?}").contains("DO_NOT_RENDER"));
    assert!(accounts::parse("You are not logged into any GitHub hosts.").is_empty());
}
