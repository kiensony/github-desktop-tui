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
