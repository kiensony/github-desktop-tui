mod clone;
pub use clone::{CloneDialog, CloneJob, ClonePage, CloneSelection, CloneUpdate};
mod fetch;
mod history;
pub use history::{Entry as HistoryEntry, History, HistoryPane};
mod image;
mod models;
pub use models::{ModelChange, ModelForm, ModelPreferences};
pub mod palette;
mod picker;
pub use picker::{Location, Picker};
mod session;
mod suggestions;
use crate::{
    git::{
        diff::{Kind, Options},
        status::{Change, Status},
    },
    ui::{Row, numbered},
};
pub use fetch::{FetchJob, Watch};
pub use session::{Saved, read_recent};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub id: u64,
    pub root: PathBuf,
    pub file: Change,
    pub kind: Kind,
    pub opts: Options,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffStyle {
    #[default]
    Git,
    Color,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DraftField {
    #[default]
    Summary,
    Description,
}

#[derive(Default)]
pub struct App {
    /// Preferred Changes sidebar width in terminal columns for this session.
    pub sidebar: Option<u16>,
    /// Preferred height of the commit panel under Changes, including its borders.
    pub commit_rows: Option<u16>,
    /// Preferred width of the old revision inside a side-by-side diff.
    pub old_width: Option<u16>,
    pub palette: palette::PaletteSettings,
    /// User configuration only. A worktree must never choose a provider URL.
    pub models_file: PathBuf,
    pub model_preferences: Option<ModelPreferences>,
    pub clone_dialog: Option<CloneDialog>,
    pub chooser: Option<crate::ai::Chooser>,
    pub generating: Option<crate::ai::Generation>,
    pub before_ai: Option<String>,
    pub menu: Option<crate::input::menu::Menu>,
    pub accounts: Option<crate::github::accounts::Accounts>,
    pub picker: Option<Picker>,
    pub images: [Vec<ratatui::text::Line<'static>>; 2],
    pub watches: Vec<Watch>,
    pub plain: bool,
    pub accessible: bool,
    pub notify: bool,
    pub twice: bool,
    pub armed: bool,
    pub split: bool,
    pub diff_style: DiffStyle,
    pub searching: bool,
    pub query: String,
    pub recent: Vec<Saved>,
    pub history_page: usize,
    pub history: Option<History>,
    pub review: Option<crate::workflow::Review>,
    pub page: usize,
    pub review_pan: u16,
    pub command: Option<String>,
    pub composing: bool,
    pub amend: bool,
    pub draft: String,
    /// Both fields can be empty at the same byte offset.
    pub draft_field: DraftField,
    pub caret: usize,
    /// In checked mode even an empty selection must never fall back to the index.
    pub checked: bool,
    pub marked: std::collections::BTreeSet<PathBuf>,
    /// A subset of marked paths. Each entry restricts a file to selected edits.
    pub partial: crate::git::selection::LineSelections,
    pub root: PathBuf,
    pub status: Option<Status>,
    pub visible: Vec<Change>,
    pub selected: usize,
    /// First visible file after scrolling or clicking within a long list.
    pub file_top: usize,
    pub filter: String,
    pub kind: Kind,
    pub opts: Options,
    pub loading: bool,
    pub rows: Vec<Row>,
    /// Original bytes (including line endings) for a selectable text diff.
    pub line_patch: Option<String>,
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

#[cfg(test)]
#[test]
fn reopening_a_draft_focuses_the_end_of_its_last_field() {
    let mut app = App::default();
    for (message, field) in [
        ("Summary", DraftField::Summary),
        ("Summary\n\nMore 雪", DraftField::Description),
        ("Existing\nBody", DraftField::Description),
        ("", DraftField::Summary),
    ] {
        app.applied("undo", Some(message.into()));
        assert_eq!(app.draft_field, field);
        assert_eq!(app.caret, message.len());
    }
}

#[cfg(test)]
#[test]
fn draft_fields_keep_multiline_descriptions_and_accept_existing_messages() {
    let mut app = App::default();
    for (message, summary, description) in [
        ("", "", ""),
        ("Summary", "Summary", ""),
        ("\n\nBody only", "", "Body only"),
        ("Résumé\nBody", "Résumé", "Body"),
        ("雪\r\n\r\nFirst\nSecond", "雪", "First\nSecond"),
        (
            "Title\n\n\nDetails\n\nTrailer",
            "Title",
            "\nDetails\n\nTrailer",
        ),
    ] {
        app.draft = message.into();
        assert_eq!(app.draft_fields(), (summary, description));
        assert_eq!(app.draft, message);
    }
}

impl App {
    pub fn focus_draft_end(&mut self) {
        self.draft_field = if self.draft.contains('\n') {
            DraftField::Description
        } else {
            DraftField::Summary
        };
        self.caret = self.draft.len();
    }

    /// Borrow the subject and body without changing a pasted or amended message.
    /// Only the first blank line separates fields. Later ones belong to the body.
    pub(crate) fn draft_fields(&self) -> (&str, &str) {
        let Some((summary, rest)) = self.draft.split_once('\n') else {
            return (&self.draft, "");
        };
        let description = rest
            .strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix('\n'))
            .unwrap_or(rest);
        (summary.strip_suffix('\r').unwrap_or(summary), description)
    }

    /// Insert sanitized editor input. Moving focus alone must never create a draft.
    pub(crate) fn insert_draft_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let (summary, description) = self.draft_fields();
        let end = summary.len();
        let start = self.draft.len() - description.len();
        let mut at = self
            .draft
            .floor_char_boundary(self.caret.min(self.draft.len()));
        match self.draft_field {
            DraftField::Summary => {
                at = at.min(end);
                self.draft.insert_str(at, text);
                self.caret = at + text.len();
                if let Some((title, body)) = text.split_once('\n') {
                    if !body.starts_with('\n') {
                        self.draft.insert(at + title.len() + 1, '\n');
                        self.caret += 1;
                    }
                    self.draft_field = DraftField::Description;
                }
            }
            DraftField::Description => {
                at = at.max(start);
                if matches!(&self.draft[end..start], "" | "\n" | "\r\n") {
                    self.draft.replace_range(end..start, "\n\n");
                    at = end + 2 + (at - start);
                }
                self.draft.insert_str(at, text);
                self.caret = at + text.len();
            }
        }
    }

    pub fn revision_width(&self, columns: u16) -> Option<u16> {
        if !self.split || columns < 74 {
            return None;
        }
        Some(
            self.old_width
                .unwrap_or_else(|| columns.div_ceil(2))
                .clamp(28, columns - 28),
        )
    }

    /// Keep the commit controls and at least 32 patch columns visible.
    /// A temporary terminal resize must not overwrite a chosen width.
    pub fn sidebar_width(&self, columns: u16) -> Option<u16> {
        if self.accessible || columns < 78 {
            return None;
        }
        let default = ((u32::from(columns) * 35 + 50) / 100) as u16;
        Some(self.sidebar.unwrap_or(default).clamp(27, columns - 32))
    }

    /// Keep both draft fields and at least three file rows between the borders.
    pub(crate) fn commit_height(&self, columns: u16, rows: u16) -> Option<u16> {
        if columns < 27 || rows < 12 {
            return None;
        }
        Some(self.commit_rows.unwrap_or(6).clamp(5, rows - 5))
    }

    /// Only replace the preference if the divider can actually move.
    pub(crate) fn set_commit_height(&mut self, columns: u16, rows: u16, desired: u16) -> bool {
        let before = self.commit_height(columns, rows);
        let previous = self.commit_rows.replace(desired);
        let next = self.commit_height(columns, rows);
        self.commit_rows = if next == before { previous } else { next };
        next != before
    }

    /// A completed account, clipboard or settings action leaves the current
    /// commit selection alone. Staging switches back to reviewing the index.
    pub fn applied(&mut self, command: &str, draft: Option<String>) {
        if matches!(
            command.split_whitespace().next(),
            Some("stage" | "unstage" | "discard" | "commit" | "amend" | "undo")
        ) {
            self.marked.clear();
            self.partial.clear();
            self.checked = false;
        }
        if let Some(draft) = draft {
            self.before_ai = None;
            self.draft = draft;
            self.focus_draft_end();
        }
    }
    pub fn update(&mut self, action: Action) -> Option<Request> {
        let previous = self.visible.get(self.selected).cloned();
        match action {
            Action::Loaded(req, result) => {
                if self.pending.as_ref() == Some(&req) {
                    self.pending = None;
                    self.loading = false;
                    let valid = result.is_ok();
                    let raw = result.unwrap_or_else(|e| e);
                    self.rows = numbered(&raw);
                    if valid && req.opts == Options::default() {
                        let path = &req.file.path;
                        if self
                            .partial
                            .get(path)
                            .is_some_and(|p| p.kind == req.kind && p.patch != raw)
                        {
                            self.partial.remove(path);
                            self.marked.remove(path);
                            self.notice = "Patch changed. Select lines again.".into();
                        }
                        // Unstaged changes on top of an existing index entry
                        // cannot be applied directly to HEAD. Offer the staged side.
                        if (req.kind == Kind::Staged || req.file.xy[0] == b'.')
                            && req.file.old.is_none()
                            && crate::git::diff::first_text_hunk(&raw, false).is_ok()
                        {
                            self.line_patch = Some(raw);
                        }
                    }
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
                    Action::Refresh(s) => {
                        if self.checked && !self.marked.is_empty() {
                            if self
                                .status
                                .as_ref()
                                .is_some_and(|old| old.branch != s.branch || old.oid != s.oid)
                            {
                                self.marked.clear();
                                self.notice="HEAD changed. Recheck files with Space or press i for staged changes.".into();
                            } else {
                                // A path can survive an external stage/unstage even
                                // though the patch the user checked no longer exists.
                                let paths: std::collections::HashSet<_> = s
                                    .files
                                    .iter()
                                    .filter(|file| {
                                        self.partial.get(&file.path).is_none_or(|pick| {
                                            !file.conflict
                                                && file.old.is_none()
                                                && match pick.kind {
                                                    Kind::Staged => file.xy[0] != b'.',
                                                    Kind::Unstaged => {
                                                        file.xy[0] == b'.' && file.xy[1] != b'.'
                                                    }
                                                }
                                        })
                                    })
                                    .map(|file| &file.path)
                                    .collect();
                                let count = self.marked.len();
                                self.marked.retain(|p| paths.contains(p));
                                if self.marked.len() != count {
                                    self.notice="A checked change disappeared. Review the remaining checks.".into();
                                }
                            }
                        }
                        self.partial.retain(|path, _| self.marked.contains(path));
                        self.status = Some(s);
                    }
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
        self.line_patch = None;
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
#[cfg(test)]
#[test]
fn external_staging_does_not_reinterpret_checks_as_edits_on_the_opposite_side() {
    use crate::git::{selection::SelectedLines, status::parse_status};
    let mut app = App::default();
    let mut status =
        parse_status(b"# branch.head main\0# branch.oid abc\x001 M. N... a b c d e f\0").unwrap();
    app.update(Action::Refresh(status.clone()));
    app.checked = true;
    app.marked.insert("f".into());
    app.partial.insert(
        "f".into(),
        SelectedLines {
            kind: Kind::Staged,
            rows: [1].into(),
            patch: "@@ -1 +1 @@\n-old\n+new\n".into(),
        },
    );
    status.files[0].xy = *b"MM";
    app.update(Action::Refresh(status.clone()));
    assert_eq!(app.partial.len(), 1);
    status.files[0].xy = *b".M";
    app.update(Action::Refresh(status));
    assert!(app.checked && app.partial.is_empty() && app.marked.is_empty());
}
#[cfg(test)]
#[test]
fn partial_checks_expire_when_their_patch_or_base_changes() {
    use crate::git::{selection::SelectedLines, status::parse_status};
    let mut app = App::default();
    let mut status = parse_status(b"# branch.head main\0# branch.oid abc\0? f\0").unwrap();
    let patch = "diff --git a/f b/f\nnew file mode 100644\n@@ -0,0 +1 @@\n+original\r\n";
    let request = app.update(Action::Refresh(status.clone())).unwrap();
    app.update(Action::Loaded(request, Ok(patch.into())));
    assert_eq!(app.line_patch.as_deref(), Some(patch));
    let pick = |app: &mut App| {
        app.checked = true;
        app.marked.insert("f".into());
        app.partial.insert(
            "f".into(),
            SelectedLines {
                kind: Kind::Unstaged,
                patch: patch.into(),
                rows: [3].into(),
            },
        );
    };
    pick(&mut app);
    let request = app.update(Action::Reload).unwrap();
    assert!(app.line_patch.is_none());
    app.update(Action::Loaded(request, Ok(patch.into())));
    assert_eq!(app.partial.len(), 1);
    let request = app.update(Action::Reload).unwrap();
    app.update(Action::Loaded(
        request,
        Ok(patch.replace("original", "different")),
    ));
    assert!(app.partial.is_empty() && app.marked.is_empty() && app.checked);
    pick(&mut app);
    status.oid = Some("new-base".into());
    app.update(Action::Refresh(status));
    assert!(app.partial.is_empty() && app.marked.is_empty() && app.checked);
    pick(&mut app);
    app.applied("commit", Some(String::new()));
    assert!(app.partial.is_empty() && app.marked.is_empty() && !app.checked);
}
#[cfg(test)]
#[test]
fn refresh_prunes_missing_checks_without_auto_committing_staged_files() {
    use crate::git::status::parse_status;
    let mut app = App::default();
    let s = parse_status(b"# branch.head main\0# branch.oid abc\0? a\0? b\0").unwrap();
    app.update(Action::Refresh(s.clone()));
    app.checked = true;
    app.marked.extend(["a".into(), "b".into()]);
    let mut fresh = s.clone();
    fresh.files.remove(0);
    app.update(Action::Refresh(fresh.clone()));
    assert!(app.checked);
    assert_eq!(app.marked.len(), 1);
    assert!(app.marked.contains(std::path::Path::new("b")));
    fresh.oid = Some("def".into());
    app.update(Action::Refresh(fresh));
    assert!(app.checked && app.marked.is_empty());
    assert!(app.notice.contains("check"));
}
#[cfg(test)]
#[test]
fn successful_actions_only_reset_selection_when_applied_to_files() {
    let mut app = App {
        draft: "message".into(),
        before_ai: Some("earlier".into()),
        checked: true,
        ..Default::default()
    };
    app.marked.insert("queued".into());
    for cmd in [
        "copy path",
        "login github.com",
        "account github.com/user",
        "fetch origin",
        "set local user.name New",
    ] {
        app.applied(cmd, None);
        assert!(app.checked && app.marked.len() == 1 && app.draft == "message");
    }
    app.applied("stage hunk", None);
    assert!(!app.checked && app.marked.is_empty());
    assert_eq!(app.draft, "message");
    app.applied("commit", Some(String::new()));
    assert!(app.draft.is_empty() && app.before_ai.is_none());
}
#[cfg(test)]
#[test]
fn clone_destination_resolves_relative_folders_and_rejects_existing_or_missing_parents() {
    let d = tempfile::tempdir().unwrap();
    let mut clone = CloneDialog {
        base: d.path().into(),
        destination: "new repo".into(),
        ..Default::default()
    };
    assert_eq!(
        clone.resolve().unwrap(),
        d.path().canonicalize().unwrap().join("new repo")
    );
    std::os::unix::fs::symlink("missing", d.path().join("link")).unwrap();
    for name in ["", ".", "..", "missing/child", "link"] {
        clone.destination = name.into();
        assert!(clone.resolve().is_err(), "{name}");
    }
}
