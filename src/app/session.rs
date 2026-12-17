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
}
impl App {
    pub fn open_repository(&mut self, dir: &std::path::Path) -> Result<Option<Request>, String> {
        let (root, status) = crate::git::inspect(dir)?;
        let mut recent = std::mem::take(&mut self.recent);
        if !self.root.as_os_str().is_empty() {
            if let Some(current) = recent.iter_mut().find(|r| r.path == self.root) {
                current.draft = std::mem::take(&mut self.draft);
            } else {
                recent.insert(
                    0,
                    Saved {
                        path: self.root.clone(),
                        draft: std::mem::take(&mut self.draft),
                        ..Saved::default()
                    },
                );
            }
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
        recent.insert(0, entry);
        *self = Self {
            root,
            draft,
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
