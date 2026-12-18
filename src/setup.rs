use std::{ffi::OsString, fs, path::Path};

pub fn create(path: &Path, flags: &[OsString]) -> Result<(), String> {
    for flag in flags {
        if !matches!(flag.to_str(), Some("--readme" | "--rust-ignore" | "--mit")) {
            return Err("Options are --readme --rust-ignore --mit.".into());
        }
    }
    fs::create_dir(path)
        .map_err(|_| "Choose a new folder under an existing writable directory.")?;
    crate::git::run_git(path, &["init", "--quiet"], None, 65536)?;
    for flag in flags {
        let (file, contents) = match flag.to_str() {
            Some("--readme") => (
                "README.md",
                format!(
                    "# {}\n",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ),
            ),
            Some("--rust-ignore") => (".gitignore", "/target/\n".into()),
            Some("--mit") => ("LICENSE", include_str!("mit.txt").into()),
            _ => unreachable!(),
        };
        fs::write(path.join(file), contents)
            .map_err(|_| format!("Cannot write {file}. Check the newly created directory."))?;
    }
    Ok(())
}

pub fn clone_repo(
    source: &str,
    dest: &Path,
    cancelled: impl FnMut() -> bool,
) -> Result<(), String> {
    clone_with_progress(CloneSource::Cli(source), dest, cancelled, |n| {
        if n == 100 {
            eprintln!("\rClone complete 100%   ");
        } else {
            eprint!("\rClone phase {n}%   ");
        }
    })
}

/// Keep the exact reviewed address private and out of diagnostics.
#[derive(Clone, PartialEq, Eq)]
pub struct CloneUrl {
    pub(crate) address: String,
    github: bool,
    pub folder: String,
}

impl CloneUrl {
    pub fn parse(input: &str) -> Result<Self, String> {
        const INVALID: &str = "Enter an HTTPS, SSH or file:/// repository URL without credentials, query or fragment.";
        if input.len() > 4096
            || input.contains(['?', '#', '\\'])
            || input.chars().any(char::is_control)
            || input.split('/').any(|s| matches!(s, "." | ".."))
        {
            return Err(INVALID.into());
        }
        // Parse Git's scp-style SSH syntax as a URL, but keep the original
        // spelling for Git because an SSH path can be relative to home.
        let ssh;
        let address = if let Some(rest) = input.strip_prefix("git@") {
            let (host, path) = rest.split_once(':').ok_or(INVALID)?;
            if host.contains('/') || path.starts_with(':') {
                return Err(INVALID.into());
            }
            ssh = format!("ssh://git@{host}/{path}");
            ssh.as_str()
        } else {
            input
        };
        let url = url::Url::parse(address).map_err(|_| INVALID)?;
        let (github, path) = if input.starts_with("file:///") {
            let file = url.to_file_path().map_err(|_| INVALID)?;
            let path = file.to_str().ok_or(INVALID)?;
            if path.chars().any(char::is_control) {
                return Err(INVALID.into());
            }
            (false, path.to_owned())
        } else {
            let (_, rest) = address.split_once("://").ok_or(INVALID)?;
            let host = url.host_str().ok_or(INVALID)?.to_ascii_lowercase();
            if !matches!(url.scheme(), "https" | "ssh")
                || host.starts_with('-')
                || rest.starts_with('/')
                || url.port() == Some(0)
                || address.chars().any(char::is_whitespace)
                || address.contains('@') && !address.starts_with("ssh://git@")
                || address.matches('@').count() > 1
                || url.password().is_some()
            {
                return Err(INVALID.into());
            }
            let host = host.trim_end_matches('.');
            let github =
                host == "github.com" || host.ends_with(".github.com") || host.ends_with(".ghe.com");
            (github, url.path().to_owned())
        };
        let path = path.trim_end_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let folder = path.rsplit('/').next().ok_or(INVALID)?;
        if matches!(folder, "" | "." | "..")
            || github && !crate::github::repository_name(path.trim_start_matches('/'))
        {
            return Err(INVALID.into());
        }
        Ok(Self {
            address: input.into(),
            github,
            folder: folder.into(),
        })
    }
}

#[test]
fn clone_url_suggests_a_folder_without_changing_the_reviewed_address() {
    for (input, folder, github) in [
        ("https://github.com/org/project.git", "project", true),
        ("git@github.com:org/project.git", "project", true),
        ("ssh://git@github.com/org/project", "project", true),
        ("https://team.ghe.com/org/kit/", "kit", true),
        ("ssh://git@code.invalid:2222/work/tools.git", "tools", false),
        (
            "https://code.invalid/team/subgroup/tools.git",
            "tools",
            false,
        ),
        (
            "file:///tmp/example%20project.git",
            "example project",
            false,
        ),
    ] {
        let parsed = CloneUrl::parse(input).unwrap();
        assert_eq!(parsed.address, input);
        assert_eq!(parsed.folder, folder);
        assert_eq!(parsed.github, github);
    }
}

#[test]
fn clone_url_rejects_credentials_ambiguous_paths_and_remote_helpers() {
    for input in [
        "",
        "org/repo",
        "-h",
        "https://github.com",
        "https://github.com/only",
        "https://github.com/org/repo/issues",
        "https://code.invalid/.git",
        "https://name:secret@code.invalid/repo",
        "https://token@code.invalid/repo",
        "ssh://git:secret@code.invalid/repo",
        "git@host:bad@code.invalid/repo",
        "https://code.invalid/repo#ref",
        "https://code.invalid/repo?token=value",
        "https://code.invalid/../repo",
        "https://code.invalid/a\\b",
        "https://code.invalid/project\n",
        "git@-bad:org/repo",
        "ext::anything",
        "file://host/path",
        "file:///tmp/a%00b",
        "file:///tmp/%0Aname",
    ] {
        assert!(CloneUrl::parse(input).is_err());
    }
}

pub enum CloneSource<'a> {
    Cli(&'a str),
    Url(&'a CloneUrl),
    Account { host: &'a str, name: &'a str },
}

pub fn clone_with_progress(
    source: CloneSource<'_>,
    dest: &Path,
    mut cancelled: impl FnMut() -> bool,
    mut progress: impl FnMut(u8) + Send + 'static,
) -> Result<(), String> {
    use std::{
        io::{BufRead, BufReader},
        os::unix::process::CommandExt,
        process::{Command, Stdio},
        thread,
        time::Duration,
    };
    if dest.symlink_metadata().is_ok() {
        return Err("Choose a new destination. Existing folders are never overwritten.".into());
    }
    let target = std::path::absolute(dest).map_err(|_| "Cannot resolve destination.")?;
    let parent = target
        .parent()
        .ok_or("Choose a folder inside a writable directory.")?;
    let git_clone = |address: &str| {
        let mut cmd = Command::new("git");
        cmd.args(["clone", "--no-local", "--progress", "--", address])
            .arg(&target);
        cmd
    };
    let mut cmd = match source {
        CloneSource::Url(url) if url.github => {
            let mut cmd = crate::github::accounts::auth_command(&["repo", "clone", &url.address]);
            cmd.arg(&target).args(["--", "--progress"]);
            cmd
        }
        CloneSource::Url(url) => git_clone(&url.address),
        CloneSource::Account { host, name } => {
            use crate::github::accounts::{AuthChange, auth_command};
            AuthChange::Login(host.into()).args()?;
            if !crate::github::repository_name(name) {
                return Err("Use OWNER/REPO.".into());
            }
            let mut cmd = auth_command(&["repo", "clone", name]);
            cmd.env("GH_HOST", host)
                .arg(&target)
                .args(["--", "--progress"]);
            cmd
        }
        CloneSource::Cli(source)
            if Path::new(source).is_absolute() || source.starts_with("file:///") =>
        {
            git_clone(source)
        }
        CloneSource::Cli(source) => {
            if source.starts_with('-')
                || source.contains(['?', '#', '\n'])
                || source.contains('@') && !source.starts_with("git@")
                || source.contains("::")
                || !source.contains('/')
            {
                return Err("Use OWNER/NAME or a credential-free GitHub URL.".into());
            }
            let mut cmd = Command::new("gh");
            cmd.args(["repo", "clone", source])
                .arg(&target)
                .args(["--", "--progress"]);
            cmd
        }
    };
    for key in [
        "GIT_DIR",
        "GIT_INDEX_FILE",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_PREFIX",
        "GIT_TRACE",
        "GIT_TRACE_PACKET",
        "GIT_TRACE_CURL",
        "GIT_TRACE2",
        "GIT_TRACE2_EVENT",
        "GIT_TRACE2_PERF",
    ] {
        cmd.env_remove(key);
    }
    if cancelled() {
        return Err("Clone cancelled.".into());
    }
    let mut child = cmd
        .current_dir(parent)
        .process_group(0)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .env_remove("GH_DEBUG")
        .env_remove("GH_REPO")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "Install Git and gh, then check the destination parent.")?;
    let stream = child.stderr.take().ok_or("Clone progress unavailable.")?;
    let reader = thread::spawn(move || {
        for line in BufReader::new(stream).split(b'\r').map_while(Result::ok) {
            if let Some(pos) = line.iter().position(|&b| b == b'%') {
                let digits = &line[pos.saturating_sub(3)..pos];
                if let Ok(n) = String::from_utf8_lossy(digits).trim().parse::<u8>() {
                    progress(n.min(99));
                }
            }
        }
        progress
    });
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|_| "Cannot monitor clone.")? {
            break status;
        }
        if cancelled() {
            if let Some(pid) = rustix::process::Pid::from_raw(child.id() as i32) {
                let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::TERM);
            }
            let _ = child.kill();
            let _ = child.wait();
            return Err(
                "Clone cancelled. Check the destination for partial files before retrying.".into(),
            );
        }
        thread::sleep(Duration::from_millis(80));
    };
    let mut progress = reader
        .join()
        .map_err(|_| "Clone progress stopped. Check the destination.")?;
    if !status.success() {
        return Err("Clone failed. Check the source, access and any partial destination. Retry with a new path.".into());
    }
    progress(100);
    Ok(())
}

#[cfg(test)]
#[test]
fn creation_only_populates_a_new_directory() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("new project");
    assert!(create(&p, &["--bad".into()]).is_err());
    assert!(!p.exists());
    create(
        &p,
        &["--readme".into(), "--rust-ignore".into(), "--mit".into()],
    )
    .unwrap();
    assert!(crate::git::inspect(&p).unwrap().1.oid.is_none());
    assert_eq!(
        std::fs::read_to_string(p.join(".gitignore")).unwrap(),
        "/target/\n"
    );
    assert!(p.join("README.md").is_file() && p.join("LICENSE").is_file());
    assert!(create(&p, &[]).is_err());
}
#[cfg(test)]
#[test]
fn clone_into_unused_path_or_cancel_with_recovery() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("source");
    create(&src, &[]).unwrap();
    let dest = tmp.path().join("checkout");
    assert!(clone_repo("https://fake:fake@example.invalid/r", &dest, || false).is_err());
    assert!(!dest.exists());
    assert!(clone_repo(src.to_str().unwrap(), &dest, || true).is_err());
    let target = tmp.path().join("second");
    clone_repo(src.to_str().unwrap(), &target, || false).unwrap();
    assert!(crate::git::inspect(&target).is_ok());
    assert!(clone_repo(src.to_str().unwrap(), &target, || false).is_err());
}
#[cfg(test)]
#[test]
fn reviewed_urls_use_gh_for_github_and_git_for_other_remotes() {
    use std::{os::unix::fs::PermissionsExt, process::Command};
    if std::env::var_os("GDT_TEST_CLONE_URL").is_some() {
        let base = tempfile::tempdir().unwrap();
        for address in [
            "https://github.com/example/project.git",
            "git@github.com:example/project.git",
            "ssh://git@code.invalid:2222/group/project.git",
            "https://code.invalid/group/project.git",
        ] {
            let url = CloneUrl::parse(address).unwrap();
            clone_with_progress(
                CloneSource::Url(&url),
                &base.path().join("test folder"),
                || false,
                |_| {},
            )
            .unwrap();
        }
        return;
    }
    let bin = tempfile::tempdir().unwrap();
    for (name, script) in [
        (
            "gh",
            r#"#!/bin/sh
test "$1 $2" = "repo clone" && test "$5 $6" = "-- --progress" &&
test -z "$GH_TOKEN$GH_HOST" && test "$GH_PROMPT_DISABLED" = 1 || exit 1
case "$3" in
  https://github.com/example/project.git|git@github.com:example/project.git) exit 0 ;;
  *) exit 1 ;;
esac
"#,
        ),
        (
            "git",
            r#"#!/bin/sh
test "$1 $2 $3 $4" = "clone --no-local --progress --" &&
test "$GIT_TERMINAL_PROMPT" = 0 || exit 1
case "$5" in
  ssh://git@code.invalid:2222/group/project.git|https://code.invalid/group/project.git) exit 0 ;;
  *) exit 1 ;;
esac
"#,
        ),
    ] {
        let target = bin.path().join(name);
        fs::write(&target, script).unwrap();
        fs::set_permissions(target, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let result = Command::new(std::env::current_exe().unwrap())
        .env("PATH", bin.path())
        .env("GH_TOKEN", "override")
        .env("GH_HOST", "other.invalid")
        .env("GDT_TEST_CLONE_URL", "1")
        .arg("reviewed_urls_use_gh")
        .output()
        .unwrap();
    assert!(result.status.success());
}

#[cfg(test)]
#[test]
fn account_clones_bind_the_reviewed_host_and_ignore_environment_tokens() {
    use std::{os::unix::fs::PermissionsExt, process::Command};
    if std::env::var_os("GDT_TEST_CLONE_HOST").is_some() {
        let base = tempfile::tempdir().unwrap();
        let target = base.path().join("clone");
        let run = |name: &str| {
            clone_with_progress(
                CloneSource::Account {
                    host: "example.invalid",
                    name,
                },
                &target,
                || false,
                |_| {},
            )
        };
        assert!(run("../local").is_err());
        run("org/repo").unwrap();
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("gh");
    std::fs::write(
        &bin,
        r#"#!/bin/sh
test "$GH_HOST" = example.invalid && test -z "$GH_TOKEN" &&
test "$1 $2 $3" = "repo clone org/repo" && test "$5" = --
"#,
    )
    .unwrap();
    std::fs::set_permissions(bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        Command::new(std::env::current_exe().unwrap())
            .env("PATH", dir.path())
            .env("GH_TOKEN", "override")
            .env("GDT_TEST_CLONE_HOST", "1")
            .arg("account_clones_bind")
            .output()
            .unwrap()
            .status
            .success()
    );
}
