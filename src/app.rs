impl App {
    pub fn compare_image(&mut self) -> Result<(), String> {
        use ratatui::{
            style::{Color, Stylize},
            text::{Line, Span},
        };
        use std::{
            ffi::OsString,
            io::{Cursor, Read},
        };
        let file = self
            .visible
            .get(self.selected)
            .ok_or("Select a changed image.")?;
        let status = self.status.as_ref().ok_or("Open a repository.")?;
        if file.conflict {
            return Err("Resolve this conflict first.".into());
        }
        let mut body = format!("{:?} • {:?}\n", self.kind, file.path);
        self.images = Default::default();
        const LIMIT: u64 = 8 << 20;
        for (i, label) in (if self.kind == Kind::Staged {
            ["HEAD", "Index"]
        } else {
            ["Index", "Worktree"]
        })
        .into_iter()
        .enumerate()
        {
            let bytes = if label == "Worktree" {
                let target = self.root.join(&file.path);
                if target.is_symlink() || !target.is_file() {
                    body.push_str("Worktree • no regular file\n");
                    continue;
                }
                let mut bytes = vec![];
                std::fs::File::open(target)
                    .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
                    .map_err(|_| "Cannot read image.")?;
                bytes
            } else {
                let mut object = OsString::from(if label == "HEAD" { "HEAD:" } else { ":" });
                object.push(if label == "HEAD" {
                    file.old.as_ref().unwrap_or(&file.path)
                } else {
                    &file.path
                });
                let Ok(bytes) = crate::git::run_git(
                    &self.root,
                    &[OsString::from("cat-file"), "blob".into(), object],
                    None,
                    LIMIT,
                ) else {
                    body.push_str(&format!("{label} • absent or over 8 MiB\n"));
                    continue;
                };
                bytes
            };
            if bytes.len() as u64 > LIMIT {
                body.push_str("Worktree • over 8 MiB\n");
                continue;
            }
            let mut reader = image::ImageReader::new(Cursor::new(&bytes))
                .with_guessed_format()
                .map_err(|_| "Unknown format.")?;
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(8192);
            limits.max_image_height = Some(8192);
            limits.max_alloc = Some(64 << 20);
            reader.limits(limits);
            let Ok(image) = reader.decode() else {
                body.push_str(&format!(
                    "{label} • {} bytes, unsupported format or dimensions\n",
                    bytes.len()
                ));
                continue;
            };
            body.push_str(&format!(
                "{label} • {}×{} • {} bytes\n",
                image.width(),
                image.height(),
                bytes.len()
            ));
            let thumb = image.thumbnail(36, 28).to_rgba8();
            let color = |x, y| {
                if y >= thumb.height() || thumb.get_pixel(x, y)[3] < 128 {
                    Color::Reset
                } else {
                    let [r, g, b, _] = thumb.get_pixel(x, y).0;
                    Color::Rgb(r, g, b)
                }
            };
            for y in (0..thumb.height()).step_by(2) {
                self.images[i].push(Line::from(
                    (0..thumb.width())
                        .map(|x| Span::raw("▀").fg(color(x, y)).bg(color(x, y + 1)))
                        .collect::<Vec<_>>(),
                ))
            }
        }
        self.page = 0;
        self.review = Some(crate::workflow::Review {
            root: self.root.clone(),
            status: status.clone(),
            title: "Image".into(),
            body,
            steps: vec![],
            guard: vec![],
        });
        Ok(())
    }
}
pub type FetchJob = std::thread::JoinHandle<(PathBuf, Result<(), String>)>;
impl App {
    pub fn next_fetch(&mut self) -> Option<FetchJob> {
        use crate::git::run_git;
        let now = std::time::Instant::now();
        let task = self.watches.iter_mut().find(|w| w.due <= now)?;
        task.due = now + std::time::Duration::from_secs(300);
        let task = task.clone();
        Some(std::thread::spawn(move || {
            let result = run_git(
                &task.root,
                &["remote", "get-url", &task.remote],
                None,
                65536,
            )
            .and_then(|url| {
                if url != task.url {
                    return Err("Remote destination changed.".into());
                }
                run_git(
                    &task.root,
                    &["fetch", "--no-recurse-submodules", &task.remote],
                    None,
                    1 << 20,
                )
                .map(|_| ())
            });
            (task.root, result)
        }))
    }
}
#[derive(Clone)]
pub struct Watch {
    pub root: PathBuf,
    pub remote: String,
    pub url: Vec<u8>,
    pub due: std::time::Instant,
}
impl App {
    pub fn watch(&mut self, plan: &crate::workflow::Review) -> Result<Option<String>, String> {
        let [crate::workflow::Step::Watch(remote)] = plan.steps.as_slice() else {
            return Err("Expected a background fetch plan.".into());
        };
        if plan != &crate::workflow::review(self, &plan.title)? {
            return Err("Remote or repository changed. Review again.".into());
        }
        self.watches.retain(|w| w.root != self.root);
        if remote != "off" {
            let url = crate::git::run_git(&self.root, &["remote", "get-url", remote], None, 65536)?;
            self.watches.push(Watch {
                root: self.root.clone(),
                remote: remote.clone(),
                url,
                due: std::time::Instant::now(),
            })
        }
        Ok(None)
    }
}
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
impl App {
    pub fn suggest(&mut self, command: &str) -> Result<(), String> {
        use crate::ui::safe;
        let status = self.status.as_ref().ok_or("Open a repository first.")?;
        if command == "suggest" {
            if !self.draft.is_empty() {
                return Err("Draft already exists. Edit it with c.".into());
            }
            let staged: Vec<_> = status
                .files
                .iter()
                .filter(|f| f.xy[0] != b'.' && !f.conflict)
                .collect();
            let file = staged.first().ok_or("Stage and review changes first.")?;
            let verb = match file.xy[0] {
                b'A' => "Add",
                b'D' => "Remove",
                b'R' => "Rename",
                _ => "Update",
            };
            let name = safe(&file.path.to_string_lossy());
            self.draft = if staged.len() == 1 {
                format!("{verb} {name}")
            } else {
                format!("Update {} files including {name}", staged.len())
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
            self.review = None;
            self.notice = "Space edits marks. Press a to review staging.".into();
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
#[derive(Default)]
pub struct Saved {
    pub path: PathBuf,
    pub alias: String,
    pub group: String,
    pub draft: String,
}
impl App {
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
                let (root, status) = inspect(&dir)?;
                if let Some(current) = self.recent.first_mut() {
                    current.draft = std::mem::take(&mut self.draft)
                }
                let mut recent = std::mem::take(&mut self.recent);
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
                return Ok(self.update(Action::Refresh(status)));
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
use crate::{
    git::{
        diff::{Kind, Options},
        status::{Change, Status},
    },
    ui::{Row, numbered},
};
use std::path::PathBuf;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub id: u64,
    pub root: PathBuf,
    pub file: Change,
    pub kind: Kind,
    pub opts: Options,
}
#[derive(Default)]
pub struct App {
    pub caret: usize,
    pub images: [Vec<ratatui::text::Line<'static>>; 2],
    pub watches: Vec<Watch>,
    pub plain: bool,
    pub accessible: bool,
    pub notify: bool,
    pub twice: bool,
    pub armed: bool,
    pub split: bool,
    pub searching: bool,
    pub query: String,
    pub recent: Vec<Saved>,
    pub back: Option<(crate::workflow::Review, usize)>,
    pub history_page: usize,
    pub review: Option<crate::workflow::Review>,
    pub page: usize,
    pub command: Option<String>,
    pub composing: bool,
    pub amend: bool,
    pub draft: String,
    pub marked: std::collections::BTreeSet<PathBuf>,
    pub root: PathBuf,
    pub status: Option<Status>,
    pub visible: Vec<Change>,
    pub selected: usize,
    pub filter: String,
    pub kind: Kind,
    pub opts: Options,
    pub loading: bool,
    pub rows: Vec<Row>,
    pub scroll: usize,
    pub horizontal: usize,
    pub focus_patch: bool,
    pub help: bool,
    pub notice: String,
    pub editing: Option<String>,
    pub tab_width: usize,
    pub pending: Option<Request>,
    generation: u64,
}
pub enum Action {
    Refresh(Status),
    Move(isize),
    Toggle,
    Filter(String),
    Reload,
    Loaded(Request, Result<String, String>),
}
impl App {
    pub fn update(&mut self, action: Action) -> Option<Request> {
        let previous = self.visible.get(self.selected).cloned();
        match action {
            Action::Loaded(req, result) => {
                if self.pending.as_ref() == Some(&req) {
                    self.pending = None;
                    self.loading = false;
                    self.rows = numbered(&result.unwrap_or_else(|e| e));
                }
                return None;
            }
            Action::Move(by) => {
                self.selected = self
                    .selected
                    .saturating_add_signed(by)
                    .min(self.visible.len().saturating_sub(1))
            }
            Action::Toggle => {
                self.kind = if self.kind == Kind::Staged {
                    Kind::Unstaged
                } else {
                    Kind::Staged
                }
            }
            Action::Reload => {}
            action => {
                match action {
                    Action::Refresh(s) => self.status = Some(s),
                    Action::Filter(q) => self.filter = q,
                    _ => unreachable!(),
                }
                let q = self.filter.to_lowercase();
                self.visible = self
                    .status
                    .iter()
                    .flat_map(|s| &s.files)
                    .filter(|f| {
                        let [x, y] = f.xy;
                        match q.as_str() {
                            ":staged" => x != b'.' && !f.conflict,
                            ":unstaged" => y != b'.',
                            ":conflict" => f.conflict,
                            _ if q.starts_with(':') && q.len() == 2 => {
                                f.xy.contains(&q.as_bytes()[1].to_ascii_uppercase())
                            }
                            _ => std::iter::once(&f.path)
                                .chain(&f.old)
                                .any(|p| p.to_string_lossy().to_lowercase().contains(&q)),
                        }
                    })
                    .cloned()
                    .collect();
                self.selected = self
                    .visible
                    .iter()
                    .position(|f| previous.as_ref().is_some_and(|p| p.path == f.path))
                    .unwrap_or(0);
            }
        }
        self.scroll = 0;
        self.horizontal = 0;
        self.rows.clear();
        self.pending = None;
        self.loading = false;
        let file = self.visible.get(self.selected)?.clone();
        if file.xy[0] == b'.' {
            self.kind = Kind::Unstaged
        } else if file.xy[1] == b'.' {
            self.kind = Kind::Staged
        }
        self.generation += 1;
        self.loading = true;
        self.pending = Some(Request {
            id: self.generation,
            root: self.root.clone(),
            file,
            kind: self.kind,
            opts: self.opts,
        });
        self.pending.clone()
    }
}
#[cfg(test)]
#[test]
fn reselects_paths_and_ignores_late_patches() {
    use crate::git::status::parse_status;
    let mut app = App::default();
    assert!(app.update(Action::Move(1)).is_none());
    let status =
        parse_status(b"# branch.head main\0# branch.oid abc\0? a\0\x001 MM N... a b c d e z\0")
            .unwrap();
    let old = app.update(Action::Refresh(status.clone())).unwrap();
    let current = app.update(Action::Move(1)).unwrap();
    assert_eq!(current.file.path, PathBuf::from("z"));
    app.update(Action::Loaded(old, Ok("obsolete".into())));
    assert!(app.loading && app.rows.is_empty());
    app.update(Action::Loaded(current, Ok("fresh".into())));
    assert_eq!(app.rows[0].text, "fresh");
    assert_eq!(app.update(Action::Toggle).unwrap().kind, Kind::Staged);
    let mut changed = status;
    changed.files.remove(0);
    let req = app.update(Action::Refresh(changed)).unwrap();
    assert_eq!(req.kind, Kind::Staged);
    assert_eq!(req.file.path, PathBuf::from("z"));
    assert!(app.update(Action::Filter("missing".into())).is_none());
    assert!(app.visible.is_empty());
    assert!(app.update(Action::Filter(":staged".into())).is_some());
}
