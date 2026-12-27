use std::process::Command;
#[test]
fn startup_errors_precede_terminal_setup() {
    let d = tempfile::tempdir().unwrap();
    for (path, hint) in [
        ("/nonexistent", "Install Git"),
        ("/usr/bin:/bin", "repository"),
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_github-desktop-tui"))
            .env("PATH", path)
            .current_dir(d.path())
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).contains(hint));
    }
}
#[cfg(test)]
#[test]
fn help_explains_launch_and_desktop_shortcuts_without_opening_git() {
    let out = Command::new(env!("CARGO_BIN_EXE_github-desktop-tui"))
        .env("PATH", "/missing")
        .arg("--help")
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    for term in [
        "last repository",
        "welcome screen",
        "github-desktop-tui .",
        "GDT_NO_RECENTS=1",
        "F10",
        "h History",
        "open repository",
        "clone",
        "accounts",
        "AI",
        "Tab for Color palette",
        "Space",
        "Ctrl-S",
        "Ctrl-Y",
        "drag ◀▶",
        "[ ] resize files",
        "{ } resize split diff",
        "- + resize commit",
        "\\ reset all",
        "GDT_NO_MOUSE=1",
    ] {
        assert!(text.contains(term), "{term}");
    }
}
