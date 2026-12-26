use super::*;
impl App {
    pub fn suggest(&mut self, command: &str) -> Result<(), String> {
        use crate::ui::safe;
        let status = self.status.as_ref().ok_or("Open a repository first.")?;
        if command == "suggest" {
            if !self.draft.is_empty() {
                return Err("Draft already exists. Edit it with c.".into());
            }
            let included: Vec<_> = status
                .files
                .iter()
                .filter(|f| {
                    !f.conflict
                        && if self.checked {
                            self.marked.contains(&f.path)
                        } else {
                            f.xy[0] != b'.'
                        }
                })
                .collect();
            let file = included
                .first()
                .ok_or("Check files or stage changes first.")?;
            let kind = if self.checked && (file.xy[0] == b'.' || file.xy[1] == b'D') {
                file.xy[1]
            } else {
                file.xy[0]
            };
            let verb = match kind {
                b'A' | b'?' => "Add",
                b'D' => "Remove",
                b'R' => "Rename",
                _ => "Update",
            };
            let name = safe(&file.path.to_string_lossy());
            self.draft = if included.len() == 1 {
                format!("{verb} {name}")
            } else {
                format!("Update {} files including {name}", included.len())
            };
            self.caret = self.draft.len();
            self.composing = true;
            self.amend = false;
            return Ok(());
        }
        let mut groups = std::collections::BTreeMap::<_, Vec<PathBuf>>::new();
        for f in &status.files {
            if f.conflict || f.xy[1] == b'.' {
                continue;
            }
            let dir = f
                .path
                .parent()
                .and_then(|p| p.iter().next())
                .unwrap_or_else(|| std::ffi::OsStr::new("."));
            groups.entry(dir).or_default().push(f.path.clone())
        }
        if groups.is_empty() {
            return Err("No unstaged files to group.".into());
        }
        if let Some(number) = command.strip_prefix("mark-group ") {
            let i = number
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .ok_or("Use mark-group NUMBER.")?;
            let paths = groups.into_values().nth(i).ok_or("No such group.")?;
            self.marked = paths.into_iter().collect();
            self.partial.clear();
            self.checked = true;
            self.review = None;
            self.notice = "Space checks files. Press c to commit or a to stage.".into();
        } else {
            let mut body = String::from(
                "Suggested groups by folder. Use :mark-group NUMBER then Space to edit.\n",
            );
            for (i, (dir, paths)) in groups.iter().enumerate() {
                body.push_str(&format!("{} • {dir:?}\n", i + 1));
                for path in paths {
                    body.push_str(&format!("  {path:?}\n"))
                }
            }
            self.page = 0;
            self.review = Some(crate::workflow::Review {
                root: self.root.clone(),
                status: status.clone(),
                title: "Groups".into(),
                body,
                steps: vec![],
                guard: vec![],
            });
        }
        Ok(())
    }
}
impl App {
    pub fn complete(&mut self) -> Result<(), String> {
        let prefix = self
            .draft
            .rsplit(char::is_whitespace)
            .next()
            .unwrap_or_default();
        let history;
        let source = match prefix.as_bytes().first() {
            Some(b':') => {
                ":fire: :bug: :sparkles: :memo: :rocket: :art: :wrench: :white_check_mark: :recycle: :tada:"
            }
            Some(b'#' | b'@') => {
                history = crate::git::run_git(
                    &self.root,
                    &["log", "-100", "--format=%B", "--no-color"],
                    None,
                    1 << 20,
                )?;
                std::str::from_utf8(&history).map_err(|_| "History is not UTF-8.")?
            }
            _ => return Err("Type #, @ or : to complete.".into()),
        };
        let token = source
            .split_whitespace()
            .map(|s| s.trim_matches(['(', ')', '[', ']', ',', '.', ';']))
            .find(|s| {
                if !s.starts_with(prefix) || s.len() <= prefix.len() {
                    return false;
                }
                match s.as_bytes()[0] {
                    b'#' => s[1..].bytes().all(|c| c.is_ascii_digit()),
                    b'@' => s[1..]
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-'),
                    _ => true,
                }
            })
            .ok_or("No local completion.")?;
        self.draft.push_str(&token[prefix.len()..]);
        Ok(())
    }
}

impl App {
    /// Apply a result only if both the destination and the patch still match.
    pub fn finish_generation(&mut self) -> bool {
        if !self
            .generating
            .as_ref()
            .is_some_and(|job| job.worker.is_finished())
        {
            return false;
        }
        let Some(job) = self.generating.take() else {
            return false;
        };
        let result = job
            .worker
            .join()
            .unwrap_or_else(|_| Err("AI worker stopped.".into()));
        if job.cancel.load(std::sync::atomic::Ordering::Relaxed) {
            self.notice = "AI request cancelled. Draft kept.".into();
            return true;
        }
        match result {
            Err(e) => self.notice = e,
            Ok(_)
                if !crate::workflow::review(self, &job.reviewed.title)
                    .is_ok_and(|current| current == job.reviewed) =>
            {
                self.notice = "The model or patch changed during generation. Draft kept.".into();
            }
            Ok(message) => {
                self.before_ai = Some(std::mem::replace(&mut self.draft, message));
                self.caret = self.draft.len();
                self.amend = false;
                self.composing = true;
                self.notice = "AI draft • Ctrl-Z restore previous draft".into();
            }
        }
        true
    }
}
