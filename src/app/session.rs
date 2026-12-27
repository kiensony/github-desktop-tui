use super::*;
impl App {
    pub fn preferences(&mut self) {
        let settings = crate::git::run_git(
            &self.root,
            &[
                "config",
                "--get-regexp",
                r"^desktop\.(appearance|accessible|notify|confirm)$",
            ],
            None,
            4096,
        )
        .unwrap_or_default();
        self.plain = std::env::var_os("NO_COLOR").is_some();
        self.notify = false;
        self.accessible = false;
        self.twice = false;
        self.armed = false;
        for entry in String::from_utf8_lossy(&settings).lines() {
            let Some((name, value)) = entry.split_once(' ') else {
                continue;
            };
            match name {
                "desktop.appearance" => self.plain = value == "plain",
                "desktop.accessible" => self.accessible = value == "true",
                "desktop.notify" => self.notify = value == "true",
                "desktop.confirm" => self.twice = value == "twice",
                _ => {}
            }
        }
    }
}

#[derive(Default)]
pub struct Saved {
    pub path: PathBuf,
    pub alias: String,
    pub group: String,
    pub draft: String,
    pub before_ai: Option<String>,
    pub checks: Option<Checks>,
}
pub struct Checks {
    lines: crate::git::selection::LineSelections,
    branch: crate::git::status::Branch,
    oid: Option<String>,
    paths: std::collections::BTreeSet<PathBuf>,
}
impl App {
    pub fn open_repository(&mut self, dir: &std::path::Path) -> Result<Option<Request>, String> {
        let saved = self.recent.iter().any(|repo| repo.path == dir);
        let (root, status) = crate::git::inspect_worktree(dir, saved)?;
        let mut recent = std::mem::take(&mut self.recent);
        if !self.root.as_os_str().is_empty() {
            let row = recent
                .iter()
                .position(|r| r.path == self.root)
                .unwrap_or_else(|| {
                    recent.insert(
                        0,
                        Saved {
                            path: self.root.clone(),
                            ..Saved::default()
                        },
                    );
                    0
                });
            let current = &mut recent[row];
            current.draft = std::mem::take(&mut self.draft);
            current.before_ai = self.before_ai.take();
            current.checks = if self.checked {
                self.status.as_ref().map(|s| Checks {
                    branch: s.branch.clone(),
                    oid: s.oid.clone(),
                    paths: std::mem::take(&mut self.marked),
                    lines: std::mem::take(&mut self.partial),
                })
            } else {
                None
            };
        }
        let mut entry = if let Some(i) = recent.iter().position(|r| r.path == root) {
            recent.remove(i)
        } else {
            Saved {
                path: root.clone(),
                ..Saved::default()
            }
        };
        let draft = std::mem::take(&mut entry.draft);
        let before_ai = entry.before_ai.take();
        let checked = entry.checks.is_some();
        let mut notice = String::new();
        let (marked, partial) = match entry.checks.take() {
            Some(checks) if checks.branch == status.branch && checks.oid == status.oid => {
                (checks.paths, checks.lines)
            }
            Some(_) => {
                notice =
                    "HEAD changed. Recheck files with Space or press i for staged changes.".into();
                Default::default()
            }
            None => Default::default(),
        };
        recent.insert(0, entry);
        *self = Self {
            sidebar: self.sidebar,
            commit_rows: self.commit_rows,
            old_width: self.old_width,
            diff_style: self.diff_style,
            palette: self.palette,
            models_file: std::mem::take(&mut self.models_file),
            root,
            draft,
            before_ai,
            checked,
            marked,
            partial,
            notice,
            recent,
            watches: std::mem::take(&mut self.watches),
            generation: self.generation,
            ..Self::default()
        };
        self.preferences();
        Ok(self.update(Action::Refresh(status)))
    }

    pub fn workspace(&mut self, command: &str) -> Result<Option<Request>, String> {
        use crate::{git::inspect, workflow::Review};
        let (verb, arg) = command.split_once(' ').unwrap_or((command, ""));
        if self.recent.is_empty() && !self.root.as_os_str().is_empty() {
            self.recent.push(Saved {
                path: self.root.clone(),
                ..Saved::default()
            })
        }
        let index = |value: &str| {
            value
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .ok_or("Choose a repository number.")
        };
        match verb {
            "open" => {
                if arg.is_empty() {
                    return Err("Supply a path, alias or repository number.".into());
                }
                let dir = index(arg)
                    .ok()
                    .and_then(|i| self.recent.get(i))
                    .or_else(|| self.recent.iter().find(|r| r.alias == arg))
                    .map(|r| r.path.clone())
                    .unwrap_or_else(|| self.root.join(arg));
                return self.open_repository(&dir);
            }
            "repos" => {
                let mut body = String::new();
                for (i, r) in self.recent.iter().enumerate() {
                    let row = format!(
                        "{}  [{}] {}  {:?} {}\n",
                        i + 1,
                        r.group,
                        r.alias,
                        r.path,
                        if r.path.is_dir() { "" } else { "missing" }
                    );
                    if row.to_lowercase().contains(&arg.to_lowercase()) {
                        body.push_str(&row)
                    }
                }
                if body.is_empty() {
                    body = "No matches.".into()
                }
                self.page = 0;
                self.review = Some(Review {
                    root: self.root.clone(),
                    status: self.status.clone().ok_or("Open a repository.")?,
                    body,
                    title: command.into(),
                    steps: vec![],
                    guard: vec![],
                });
            }
            "alias" | "group" => {
                if verb == "alias"
                    && !arg.is_empty()
                    && (arg.parse::<usize>().is_ok()
                        || self.recent.iter().skip(1).any(|r| r.alias == arg))
                {
                    return Err("Choose a unique nonnumeric alias.".into());
                }
                let current = self.recent.first_mut().ok_or("Open a repository.")?;
                if verb == "alias" {
                    current.alias = arg.into()
                } else {
                    current.group = arg.into()
                }
                self.notice = "Updated session list.".into()
            }
            "forget" | "locate" => {
                let (number, path) = arg.split_once(' ').unwrap_or((arg, ""));
                let i = index(number)?;
                if i == 0 || i >= self.recent.len() {
                    return Err("Choose another entry from repos.".into());
                }
                if verb == "forget" {
                    if !self.recent[i].draft.is_empty() {
                        return Err("Reopen and clear its draft first.".into());
                    }
                    self.recent.remove(i);
                } else {
                    if path.is_empty() || self.recent[i].path.exists() {
                        return Err("Use locate NUMBER PATH for a missing entry.".into());
                    }
                    self.recent[i].path = inspect(&self.root.join(path))?.0;
                }
                self.notice = "Updated session list.".into();
            }
            _ => return Err("Unknown repository command.".into()),
        }
        Ok(None)
    }
}
#[cfg(test)]
#[test]
fn recent_paths_ignore_corrupt_relative_duplicate_and_truncated_records() {
    use std::os::unix::ffi::OsStrExt;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("repositories");
    assert!(read_recent(&file).unwrap().is_empty());
    std::fs::write(&file, b"/alpha\0not absolute\0/alpha\0/next\n\xff\0/cut").unwrap();
    let saved = read_recent(&file).unwrap();
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[1].path.as_os_str().as_bytes(), b"/next\n\xff");
    assert!(saved.iter().all(|s| s.draft.is_empty()));
}

const RECENT_LIMIT: usize = 32;

/// Loading the picker never probes or opens paths from disk.
pub fn read_recent(file: &std::path::Path) -> Result<Vec<Saved>, String> {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let mut saved: Vec<Saved> = Vec::new();
    const ERROR: &str = "Cannot read the recent repositories list.";
    match file.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(saved),
        Ok(meta) if meta.is_file() && meta.len() <= 1 << 20 => {}
        _ => return Err(ERROR.into()),
    }
    let data = std::fs::read(file).map_err(|_| ERROR)?;
    let end = data.iter().rposition(|&b| b == 0).unwrap_or(0);
    for bytes in data[..end].split(|&b| b == 0) {
        let path = PathBuf::from(OsStr::from_bytes(bytes));
        if path.is_absolute() && !saved.iter().any(|s| s.path == path) {
            saved.push(Saved {
                path,
                ..Saved::default()
            });
            if saved.len() == RECENT_LIMIT {
                break;
            }
        }
    }
    Ok(saved)
}
#[cfg(test)]
#[test]
fn persist_only_paths_in_a_private_recent_list() {
    use std::os::unix::fs::PermissionsExt;
    let base = tempfile::tempdir().unwrap();
    let file = base.path().join("gdt/repos");
    let mut app = App::default();
    app.recent.push(Saved {
        path: "/example path".into(),
        draft: "unfinished".into(),
        group: "Work".into(),
        alias: "demo".into(),
        ..Saved::default()
    });
    app.save_recent(&file).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"/example path\0");
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    app.recent.clear();
    app.save_recent(&file).unwrap();
    assert!(read_recent(&file).unwrap().is_empty());
}

impl App {
    pub fn save_recent(&self, file: &std::path::Path) -> Result<(), String> {
        use std::{
            io::Write,
            os::unix::{ffi::OsStrExt, fs::DirBuilderExt},
        };
        const ERROR: &str = "Recent repositories are available for this session only. Check state directory permissions.";
        let parent = file.parent().ok_or(ERROR)?;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(parent)
            .map_err(|_| ERROR)?;
        let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|_| ERROR)?;
        for r in self
            .recent
            .iter()
            .filter(|r| r.path.is_absolute())
            .take(RECENT_LIMIT)
        {
            temp.write_all(r.path.as_os_str().as_bytes())
                .and_then(|_| temp.write_all(&[0]))
                .map_err(|_| ERROR)?;
        }
        temp.persist(file).map_err(|_| ERROR)?;
        Ok(())
    }
}
#[cfg(test)]
#[test]
fn picker_lists_recents_parent_and_repository_folders_without_opening_them() {
    use super::{Location, Picker};
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    for dir in ["z nested", "a repo", "repo2", ".git"] {
        std::fs::create_dir(p.join(dir)).unwrap();
    }
    std::fs::create_dir(p.join("a repo/.git")).unwrap();
    std::fs::write(p.join("repo2/.git"), "gitdir: somewhere").unwrap();
    std::fs::write(p.join("notes"), "").unwrap();
    let saved = Saved {
        path: p.join("missing"),
        ..Saved::default()
    };
    let picker = Picker::browse(p, &[saved]).unwrap();
    assert_eq!(picker.entries.len(), 6);
    assert_eq!(picker.entries[0].kind, Location::Recent);
    assert_eq!(picker.entries[1].kind, Location::Here);
    assert_eq!(picker.entries[2].kind, Location::Parent);
    assert_eq!(picker.entries[3].path, p.join("a repo"));
    assert_eq!(picker.entries[3].kind, Location::Repository);
    assert_eq!(picker.entries[4].kind, Location::Repository);
    assert_eq!(picker.entries[5].kind, Location::Folder);
    assert!(Picker::browse(&p.join("notes"), &[]).is_err());
}
