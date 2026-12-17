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
