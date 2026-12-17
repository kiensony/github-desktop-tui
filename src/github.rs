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
#[cfg(test)]
#[test]
fn clone_sources_are_trusted_owner_and_repo_names_without_credentials() {
    for name in ["org/name", "test-org/project_1", "a/.github"] {
        assert!(repository_name(name));
    }
    for name in [
        "--flag/x",
        "a/.",
        "a/..",
        "a/",
        "/tmp/example",
        "file://host/path",
        "a:b/c",
        "user@host/org/repo",
        "foo/bar\n",
        "foo/bar#other",
        "a/b/c",
    ] {
        assert!(!repository_name(name), "{name}");
    }
}

/// Accept only a GitHub owner and repository for the in-app chooser.
/// URLs, local paths, option-like owners and embedded credentials stay out.
pub fn repository_name(value: &str) -> bool {
    let Some((owner, repo)) = value.split_once('/') else {
        return false;
    };
    !owner.is_empty()
        && !owner.starts_with('-')
        && owner.len() <= 100
        && owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        && !matches!(repo, "" | "." | "..")
        && repo.len() <= 100
        && repo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
#[cfg(test)]
#[test]
fn repository_picker_receives_only_account_repository_names() {
    use std::os::unix::fs::PermissionsExt;
    if std::env::var_os("GDT_TEST_CLONE_LIST").is_some() {
        assert_eq!(
            owned_repositories("github.com").unwrap(),
            ["owner/repo", "owner/project"]
        );
        assert!(owned_repositories("--bad").is_err());
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("gh");
    std::fs::write(
        &path,
        r#"#!/bin/sh
test "$GH_HOST" = github.com && test -z "$GH_TOKEN" || exit 1
test "$*" = 'repo list --limit 200 --json nameWithOwner --jq .[].nameWithOwner' || exit 2
echo owner/repo
echo invalid/extra/path
echo owner/project
"#,
    )
    .unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        Command::new(std::env::current_exe().unwrap())
            .env("PATH", temp.path())
            .env("GH_TOKEN", "override")
            .env("GDT_TEST_CLONE_LIST", "1")
            .arg("repository_picker_receives_only")
            .output()
            .unwrap()
            .status
            .success()
    );
}

/// List repositories for the active stored account on this host. The
/// current worktree (and its account override) can be entirely absent.
pub fn owned_repositories(host: &str) -> Result<Vec<String>, String> {
    accounts::AuthChange::Login(host.into()).args()?;
    let mut gh = accounts::auth_command(&[
        "repo",
        "list",
        "--limit",
        "200",
        "--json",
        "nameWithOwner",
        "--jq",
        ".[].nameWithOwner",
    ]);
    let output = gh
        .env("GH_HOST", host)
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "Install GitHub CLI (gh) to list repositories.")?;
    if !output.status.success() {
        return Err(
            "Cannot list repositories. Check sign-in in Accounts or enter OWNER/REPO.".into(),
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|s| repository_name(s))
        .take(200)
        .map(str::to_owned)
        .collect())
}
