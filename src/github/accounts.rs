#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub host: String,
    pub login: String,
    pub active: bool,
}

/// Some supported gh versions do not have JSON output for auth status.
/// Discard everything except known identity fields, including token lines.
pub fn parse(output: &str) -> Vec<Account> {
    let mut accounts: Vec<Account> = Vec::new();
    let mut current = None;
    for line in output.lines() {
        let line = line.trim().trim_start_matches(['✓', '✔', '-']).trim_start();
        if let Some(value) = line.strip_prefix("Active account: ") {
            if let Some(account) = current.take().and_then(|i: usize| accounts.get_mut(i)) {
                account.active = value == "true";
            }
            continue;
        }
        let Some(detail) = line.strip_prefix("Logged in to ") else {
            continue;
        };
        current = None;
        let mut words = detail.split_whitespace();
        let (Some(host), Some(kind @ ("as" | "account")), Some(login)) =
            (words.next(), words.next(), words.next())
        else {
            continue;
        };
        if host.starts_with('-')
            || !host
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
            || login.starts_with('-')
            || !login
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
        {
            continue;
        }
        current = Some(accounts.len());
        accounts.push(Account {
            host: host.into(),
            login: login.into(),
            active: kind == "as",
        });
    }
    accounts
}
#[cfg(test)]
#[test]
fn account_actions_strip_credential_overrides_and_trace_flags() {
    let command = auth_command(&["auth", "login", "--hostname", "github.com", "--web"]);
    assert_eq!(command.get_program(), "gh");
    let vars: std::collections::BTreeMap<_, _> = command.get_envs().collect();
    for name in [
        "GH_TOKEN",
        "GITHUB_TOKEN",
        "GH_ENTERPRISE_TOKEN",
        "GITHUB_ENTERPRISE_TOKEN",
        "GH_PROMPT_DISABLED",
        "GH_DEBUG",
        "GH_HOST",
        "GH_REPO",
    ] {
        assert_eq!(vars.get(std::ffi::OsStr::new(name)), Some(&None));
    }
}

/// Manage stored accounts explicitly, even in shells configured for CI.
pub(crate) fn auth_command(args: &[impl AsRef<std::ffi::OsStr>]) -> std::process::Command {
    let mut gh = std::process::Command::new("gh");
    for key in [
        "GH_TOKEN",
        "GITHUB_TOKEN",
        "GH_ENTERPRISE_TOKEN",
        "GITHUB_ENTERPRISE_TOKEN",
        "GH_PROMPT_DISABLED",
        "GH_DEBUG",
        "GH_HOST",
        "GH_REPO",
        "GH_FORCE_TTY",
        "CLICOLOR_FORCE",
    ] {
        gh.env_remove(key);
    }
    gh.args(args)
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("LC_ALL", "C")
        .env("NO_COLOR", "1")
        .env("GH_PAGER", "cat");
    gh
}
#[cfg(test)]
#[test]
fn identities_handle_signed_out_and_stderr_only_gh_replies() {
    if std::env::var_os("GDT_TEST_AUTH_STATUS").is_some() {
        let rows = identities().unwrap();
        if std::env::var_os("GDT_TEST_AUTH_EMPTY").is_some() {
            assert!(rows.is_empty());
            return;
        }
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].login, "reader");
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let cli = d.path().join("gh");
    std::fs::write(&cli,r#"#!/bin/sh
case "$*" in
  'auth status --help') echo '--no-refresh' ;;
  'auth status --no-refresh')
    if [ -n "$GDT_TEST_AUTH_EMPTY" ]; then echo 'You are not logged into any GitHub hosts.' >&2; exit 1; fi
    echo '✓ Logged in to github.com account reader (keyring)' >&2
    echo '  - Active account: true' >&2
    echo '  - Token: OMIT' >&2 ;;
  *) exit 2 ;;
esac
"#).unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut check = std::process::Command::new(std::env::current_exe().unwrap());
    let result = check
        .env("PATH", d.path())
        .env("GDT_TEST_AUTH_STATUS", "1")
        .arg("identities_handle_signed_out_and_stderr_only_gh_replies")
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(
        check
            .env("GDT_TEST_AUTH_EMPTY", "1")
            .output()
            .unwrap()
            .status
            .success()
    );
}

/// Called on demand from the Accounts screen, never during local navigation.
pub fn identities() -> Result<Vec<Account>, String> {
    let help = auth_command(&["auth", "status", "--help"])
        .output()
        .map_err(|_| "Install GitHub CLI (gh) to sign in.")?;
    let mut cmd = auth_command(&["auth", "status"]);
    if String::from_utf8_lossy(&help.stdout).contains("--no-refresh") {
        cmd.arg("--no-refresh");
    }
    let out = cmd
        .output()
        .map_err(|_| "Cannot check GitHub accounts. Check gh on PATH.")?;
    if out.stdout.len() + out.stderr.len() > 1 << 20 {
        return Err("Unexpected gh account response.".into());
    }
    let data = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let accounts = parse(&data);
    if accounts.is_empty() && !data.contains("not logged in") && !data.contains("not logged into") {
        return Err(
            "No verified accounts. Check network access and gh auth status, or sign in.".into(),
        );
    }
    Ok(accounts)
}
#[cfg(test)]
#[test]
fn reviewed_auth_targets_are_single_validated_arguments() {
    let login = AuthChange::Login("github.com".into());
    assert_eq!(
        login.args().unwrap(),
        ["auth", "login", "--hostname", "github.com", "--web"]
    );
    for host in [
        "",
        "--user",
        "bad name",
        "evil/path",
        "https://example.invalid",
        "host:443",
        "foo..bar",
        "token@example.invalid",
    ] {
        assert!(AuthChange::Login(host.into()).args().is_err(), "{host}");
    }
    let account = Account {
        host: "enterprise.invalid".into(),
        login: "reader_team".into(),
        active: false,
    };
    assert_eq!(
        AuthChange::Switch(account.clone()).args().unwrap(),
        [
            "auth",
            "switch",
            "--hostname",
            "enterprise.invalid",
            "--user",
            "reader_team"
        ]
    );
    assert_eq!(
        AuthChange::Logout(account).args().unwrap(),
        [
            "auth",
            "logout",
            "--hostname",
            "enterprise.invalid",
            "--user",
            "reader_team"
        ]
    );
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthChange {
    Login(String),
    Switch(Account),
    Logout(Account),
}

impl AuthChange {
    pub fn args(&self) -> Result<Vec<&str>, String> {
        let host = match self {
            Self::Login(h) => h,
            Self::Switch(a) | Self::Logout(a) => &a.host,
        };
        if host.len() > 253
            || host.split('.').any(|s| {
                s.is_empty()
                    || s.len() > 63
                    || s.starts_with('-')
                    || s.ends_with('-')
                    || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
        {
            return Err("Use a hostname like github.com without a URL, port or path.".into());
        }
        match self {
            Self::Login(_) => Ok(vec!["auth", "login", "--hostname", host, "--web"]),
            Self::Switch(account) | Self::Logout(account) => {
                let user = &account.login;
                if user.is_empty()
                    || user.starts_with('-')
                    || !user
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                {
                    return Err("Invalid GitHub login.".into());
                }
                let verb = if matches!(self, Self::Switch(_)) {
                    "switch"
                } else {
                    "logout"
                };
                Ok(vec!["auth", verb, "--hostname", host, "--user", user])
            }
        }
    }
}
#[cfg(test)]
#[test]
fn sign_out_is_explicitly_local_and_does_not_revoke_the_token() {
    use std::os::unix::fs::PermissionsExt;
    if std::env::var_os("GDT_TEST_LOGOUT").is_some() {
        let account = Account {
            host: "example.invalid".into(),
            login: "reader".into(),
            active: false,
        };
        AuthChange::Switch(account.clone()).perform().unwrap();
        AuthChange::Logout(account).perform().unwrap();
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let cli = d.path().join("gh");
    std::fs::write(
        &cli,
        r#"#!/bin/sh
case "$*" in
  'auth logout --help') echo '--no-revoke' ;;
  'auth logout --hostname example.invalid --user reader --no-revoke') exit 0 ;;
  'auth switch --hostname example.invalid --user reader') exit 0 ;;
  *) exit 2 ;;
esac
"#,
    )
    .unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        std::process::Command::new(std::env::current_exe().unwrap())
            .env("PATH", d.path())
            .env("GDT_TEST_LOGOUT", "1")
            .arg("sign_out_is_explicitly_local")
            .output()
            .unwrap()
            .status
            .success()
    );
}

impl AuthChange {
    /// Only the account confirmation dialog calls this method.
    pub fn perform(&self) -> Result<(), String> {
        use std::process::Stdio;
        let mut cmd = auth_command(&self.args()?);
        if matches!(self, Self::Login(_)) {
            return crate::workflow::interactive(&mut cmd)
                .map_err(|_| "Sign-in cancelled or failed. Check gh and browser access.".into());
        }
        if matches!(self, Self::Logout(_)) {
            // Newer gh can revoke the OAuth token by default. Only allow
            // local sign-out, including versions predating revocation.
            let help = auth_command(&["auth", "logout", "--help"])
                .output()
                .map_err(|_| "Install gh first.")?;
            let flags = String::from_utf8_lossy(&help.stdout);
            if flags.contains("--no-revoke") {
                cmd.arg("--no-revoke");
            } else if !flags.contains("does not invalidate authentication tokens") {
                return Err(
                    "Cannot verify local-only sign-out. Check gh auth logout --help.".into(),
                );
            }
        }
        let outcome = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|_| "Install gh first.")?;
        if !outcome.success() {
            return Err("Account change failed. Refresh accounts and check gh auth status.".into());
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Accounts {
    pub list: Vec<Account>,
    pub selected: usize,
    pub enterprise: Option<String>,
    pub pending: Option<AuthChange>,
    pub notice: String,
    pub pinned: Option<String>,
    pub env_override: bool,
    pub query: Option<std::thread::JoinHandle<Result<Vec<Account>, String>>>,
}
