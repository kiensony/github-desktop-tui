mod clone;
mod editor;
mod history;
pub mod menu;
pub mod mouse;
mod preferences;
use crate::app::{Action, App, ClonePage};
use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};
pub use menu::menu_event;

/// Only capture mouse and paste events while the TUI owns the terminal.
pub fn capture(enabled: bool) -> std::io::Result<()> {
    use crossterm::{
        cursor::Show,
        event::{
            DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        },
        execute,
    };
    let mut out = std::io::stdout();
    let mouse = std::env::var_os("GDT_NO_MOUSE").is_none();
    match (enabled, mouse) {
        (true, true) => execute!(out, EnableBracketedPaste, EnableMouseCapture),
        (true, false) => execute!(out, EnableBracketedPaste),
        (false, true) => execute!(out, DisableMouseCapture, DisableBracketedPaste, Show),
        (false, false) => execute!(out, DisableBracketedPaste, Show),
    }
}

pub const HINTS: &str = "q quit  ? help  Space check  c commit  g AI  Ctrl-A all  i staged  Tab focus  s staged/work  / filter";
pub const MOUSE_HINTS: &str =
    "Click controls and checkboxes, scroll panes or drag ◀▶ or ▲▼ to resize.
[ ] resize files • { } resize split diff • - + resize commit • \\ reset all";
pub const HELP: &str = "m or F10 menu • o open repository • l clone • A accounts • g AI draft • p Preferences\nEsc clear filter • / path or :M :A :D :R :? :conflict :staged :unstaged
I index • W worktree • M modified • A added • D deleted • R renamed
? untracked • U unresolved • . unchanged • T type change • C copied
PgUp/PgDn scroll patch • ←/→ pan • Home/End jump
f find • n/N next/previous • v split patch • z Color / Git diff\nw ignore whitespace • e full context • t tab width
Space check file • Ctrl-A toggle visible • i return to staged changes
x toggle next changed line • X toggle its hunk • click [ ] beside +, - or @@
a stage • u unstage • d discard unstaged • Esc clear
:stage / :unstage / :discard + optional all, hunk or line (top row)
:ignore [pattern] • c commit • C amend • :undo • Ctrl-S review draft
In a draft, Tab switches fields • Enter moves to Description or adds a line
h History / Changes • Enter files / diff • Home details • Esc back
b branches • :range BASE TIP • :compare REF
Review with j/k • Ctrl-Y confirm • Esc cancel";

#[cfg(test)]
#[test]
fn commit_size_keys_use_visible_rows_and_reset_restores_all_panes() {
    let mut app = App::default();
    let adjust = |a: &mut App, c, width, height| {
        let Intent::Resize(divider, delta) = key(a, Char(c).into()) else {
            panic!("expected resize for {c}");
        };
        divider.adjust(a, ratatui::layout::Size::new(width, height), delta);
    };
    adjust(&mut app, '+', 110, 24);
    assert_eq!(app.commit_rows, Some(7));
    adjust(&mut app, '+', 110, 24);
    // After a terminal resize the preference can differ from both visible panes.
    assert_eq!(app.commit_height(34, 12), Some(7));
    adjust(&mut app, '+', 34, 16);
    assert_eq!(app.commit_rows, Some(8));
    assert!(
        app.notice.contains("Commit 8 rows preferred"),
        "{}",
        app.notice
    );
    assert!(!app.notice.contains("Files 12"));
    adjust(&mut app, '-', 110, 24);
    adjust(&mut app, '-', 110, 24);
    assert_eq!(app.commit_rows, Some(6));
    app.commit_rows = Some(12);
    adjust(&mut app, '-', 34, 16);
    assert_eq!(app.commit_rows, Some(6));
    adjust(&mut app, '+', 34, 10);
    assert_eq!(app.commit_rows, Some(6));
    assert!(app.notice.contains("enlarge"));
    app.focus_patch = true;
    adjust(&mut app, '+', 34, 24);
    assert_eq!(app.commit_rows, Some(6));
    assert!(app.notice.contains("Tab"));
    app.sidebar = Some(45);
    app.old_width = Some(30);
    adjust(&mut app, '\\', 110, 24);
    assert_eq!(
        (app.commit_rows, app.sidebar, app.old_width),
        (None, None, None)
    );
    app.composing = true;
    for c in ['+', '-'] {
        assert!(matches!(
            workflow_key(&mut app, Char(c).into()),
            Workflow::Stay
        ));
    }
    assert_eq!(app.draft, "+-");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Divider {
    Files,
    Revisions,
    Commit,
}

impl Divider {
    /// Move relative to the drawn size so the first step always works,
    /// including after a terminal resize has clamped a previous choice.
    pub fn adjust(self, app: &mut App, size: ratatui::layout::Size, delta: i16) {
        let columns = size.width;
        if delta == 0 {
            app.sidebar = None;
            app.old_width = None;
            app.commit_rows = None;
        }
        let sidebar = app.sidebar_width(columns);
        match self {
            Self::Commit => {
                if sidebar.is_none() && app.focus_patch {
                    app.notice = "Tab to show Files".into();
                    return;
                }
                // Menu, repository, path and footer occupy four rows in Changes.
                let rows = size.height.saturating_sub(4);
                let width = sidebar.unwrap_or(columns);
                let Some(current) = app.commit_height(width, rows) else {
                    app.notice = "Please enlarge terminal".into();
                    return;
                };
                let previous = app
                    .commit_rows
                    .replace(current.saturating_add_signed(delta));
                let next = app.commit_height(width, rows);
                // Growing an already clamped panel must not shrink the saved preference.
                app.commit_rows = if next == Some(current) {
                    previous
                } else {
                    next
                };
                let height = app.commit_rows.unwrap_or(current);
                app.notice = format!("Commit {height} rows preferred    - + resize    \\ reset");
            }
            Self::Files => {
                let Some(current) = sidebar else {
                    app.notice = "Using a single pane • Tab switches panes".into();
                    return;
                };
                if delta != 0 {
                    app.sidebar = Some(current.saturating_add_signed(delta));
                    app.sidebar = app.sidebar_width(columns);
                }
                let width = app.sidebar.unwrap_or(current);
                app.notice = format!(
                    "Files {width} • Patch {}    [ ] resize    \\ reset",
                    columns - width
                );
            }
            Self::Revisions => {
                let patch = columns - sidebar.unwrap_or_default();
                if let Some(current) = app.revision_width(patch)
                    && (sidebar.is_some() || app.focus_patch)
                {
                    if delta != 0 {
                        app.old_width = Some(current.saturating_add_signed(delta));
                        app.old_width = app.revision_width(patch);
                    }
                    let width = app.old_width.unwrap_or(current);
                    app.notice = format!(
                        "Old {width} • New {}    {{ }} resize    \\ reset",
                        patch - width
                    );
                } else {
                    app.notice = "Use v with a patch at least 74 columns wide.".into();
                }
            }
        }
    }
}

pub enum Intent {
    Stay,
    Quit,
    Refresh,
    Resize(Divider, i16),
    Change(Action),
}
pub fn key(app: &mut App, event: KeyEvent) -> Intent {
    use Intent::*;
    let code = event.code;
    let jump = |app: &mut App, first: bool, back: bool| {
        let count = app.rows.len();
        let query = app.query.to_lowercase();
        let start = if first {
            app.scroll
        } else {
            app.scroll + if back { count.saturating_sub(1) } else { 1 }
        };
        let result = (0..count)
            .map(|n| {
                if back {
                    (start + count - n) % count
                } else {
                    (start + n) % count
                }
            })
            .find(|&n| app.rows[n].text.to_lowercase().contains(&query));
        if !query.is_empty() {
            if let Some(n) = result {
                app.scroll = n;
                app.focus_patch = true;
                app.horizontal = 0;
            } else {
                app.notice = "No patch matches".into()
            }
        }
    };
    if let Some(q) = &mut app.editing {
        match code {
            Char(c) => q.push(c),
            Backspace => {
                q.pop();
            }
            Esc => {
                app.editing = None;
                app.searching = false;
            }
            Enter if app.searching => {
                app.searching = false;
                app.query = app.editing.take().unwrap_or_default();
                jump(app, true, false);
            }
            Enter => return Change(Action::Filter(app.editing.take().unwrap_or_default())),
            _ => {}
        }
        return Stay;
    }
    if app.help {
        app.help = false;
        return Stay;
    }
    app.notice.clear();
    match code {
        Char('q') => return Quit,
        Char('c') if event.modifiers.contains(KeyModifiers::CONTROL) => return Quit,
        Char('?') => app.help = true,
        Char('r') => return Refresh,
        Char('[') => return Resize(Divider::Files, -4),
        Char(']') => return Resize(Divider::Files, 4),
        Char('{') => return Resize(Divider::Revisions, -4),
        Char('}') => return Resize(Divider::Revisions, 4),
        Char('-') => return Resize(Divider::Commit, -1),
        Char('+') => return Resize(Divider::Commit, 1),
        Char('\\') => return Resize(Divider::Files, 0),
        Char('v') => app.split ^= true,
        Char('f') => {
            app.searching = true;
            app.editing = Some(String::new())
        }
        Char('n' | 'N') => jump(app, false, code == Char('N')),
        Char('/') => app.editing = Some(String::new()),
        Esc => return Change(Action::Filter(String::new())),
        Tab => app.focus_patch = !app.focus_patch,
        Char('s') => return Change(Action::Toggle),
        Char('w') | Char('e') => {
            if code == Char('w') {
                app.opts.ignore_space ^= true
            } else {
                app.opts.full ^= true
            }
            return Change(Action::Reload);
        }
        Char('t') => {
            app.tab_width = match app.tab_width {
                2 => 4,
                4 => 8,
                _ => 2,
            }
        }
        Left => app.horizontal = app.horizontal.saturating_sub(8),
        Right => app.horizontal = app.horizontal.saturating_add(8),
        Up | Down | Char('j' | 'k') | Home | End | PageUp | PageDown => {
            let by = match code {
                Up | Char('k') => -1,
                Down | Char('j') => 1,
                Home => isize::MIN,
                End => isize::MAX,
                PageUp => -10,
                _ => 10,
            };
            if !app.focus_patch && !matches!(code, PageUp | PageDown) {
                return Change(Action::Move(by));
            }
            app.scroll = app
                .scroll
                .saturating_add_signed(by)
                .min(app.rows.len().saturating_sub(1))
        }
        _ => {}
    }
    Stay
}

pub enum Workflow {
    AddModel,
    SaveModel(crate::app::ModelChange),
    Clone(ClonePage),
    StartClone,
    Accounts(Option<crate::github::accounts::AuthChange>),
    Browse(std::path::PathBuf),
    Open(std::path::PathBuf),
    LoadAmend,
    Complete,
    Pass,
    Stay,
    Command(String),
    Confirm,
}
#[cfg(test)]
#[test]
fn checking_a_visible_row_uses_that_path_even_when_another_file_is_selected() {
    let mut app = App::default();
    app.update(Action::Refresh(
        crate::git::status::parse_status(
            b"# branch.head main\0# branch.oid abc\0? first\0? second\0? third\0",
        )
        .unwrap(),
    ));
    toggle_file(&mut app, 1);
    assert!(app.checked);
    assert_eq!(app.marked, ["second".into()].into());
    app.update(Action::Filter("second".into()));
    toggle_file(&mut app, 1);
    assert_eq!(app.marked, ["second".into()].into());
    toggle_file(&mut app, 0);
    assert!(app.checked && app.marked.is_empty());
}
fn toggle_file(app: &mut App, index: usize) {
    if let Some(f) = app.visible.get(index) {
        app.checked = true;
        app.notice.clear();
        app.partial.remove(&f.path);
        if !app.marked.remove(&f.path) {
            app.marked.insert(f.path.clone());
        }
    }
}

/// Keyboard actions use the first change at or below the top row. Mouse
/// actions pass the exact source row, including in a paired replacement.
fn toggle_lines(app: &mut App, clicked: Option<usize>, hunk: bool) {
    use crate::git::{diff::Kind, selection::SelectedLines};
    let Some(file) = app.visible.get(app.selected) else {
        return;
    };
    let Some(patch) = &app.line_patch else {
        app.notice = if app.loading {
            "Wait for the patch to load."
        } else if app.opts != Default::default() {
            "Turn off w and e before selecting lines."
        } else if app.kind == Kind::Unstaged && file.xy[0] != b'.' {
            "Use s to pick staged lines or unstage this file first."
        } else {
            "Use a whole file for this change."
        }
        .into();
        return;
    };
    let changed = |i: &usize| {
        let (old, new) = app.rows[*i].numbers;
        old.is_some() != new.is_some()
    };
    let from = clicked.unwrap_or(app.scroll);
    let Some(row) = (from..app.rows.len()).find(changed) else {
        app.notice = "No more changed lines. Home returns to the start.".into();
        return;
    };
    let range = if hunk {
        let header = |r: &crate::ui::Row| r.text.starts_with("@@ ");
        let start = app.rows[..row].iter().rposition(header).unwrap_or(0);
        let end = app.rows[row..]
            .iter()
            .position(header)
            .map_or(app.rows.len(), |n| row + n);
        start..end
    } else {
        row..row + 1
    };
    let path = &file.path;
    let whole = app.marked.contains(path) && !app.partial.contains_key(path);
    let selection = app
        .partial
        .entry(path.clone())
        .or_insert_with(|| SelectedLines {
            kind: app.kind,
            patch: patch.clone(),
            rows: if whole {
                (0..app.rows.len()).filter(changed).collect()
            } else {
                Default::default()
            },
        });
    let edits = range.filter(changed);
    if edits.clone().all(|i| selection.rows.contains(&i)) {
        for i in edits {
            selection.rows.remove(&i);
        }
    } else {
        selection.rows.extend(edits);
    }
    if selection.rows.is_empty() {
        app.partial.remove(path);
        app.marked.remove(path);
    } else {
        app.marked.insert(path.clone());
    }
    app.checked = true;
    app.notice.clear();
    app.focus_patch = true;
    if clicked.is_none() {
        app.scroll = row;
    }
}

pub fn workflow_key(app: &mut App, event: KeyEvent) -> Workflow {
    use Workflow::*;
    if app.model_preferences.is_some() {
        return preferences::key(app, event);
    }
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
    let code = event.code;
    if app.picker.is_some() {
        return picker_key(app, event);
    }
    if app.clone_dialog.is_some() {
        return clone::clone_key(app, event);
    }
    if let Some(job) = &app.generating {
        if code == Esc || (ctrl && code == Char('c')) {
            job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            app.notice = "Cancelling AI request…".into();
        }
        return Stay;
    }
    if let Some(chooser) = &mut app.chooser {
        use crate::ai::Choice;
        let last = chooser.choices().len().saturating_sub(1);
        match code {
            Esc | Char('q') => app.chooser = None,
            Char('a') => return AddModel,
            Char('p') => return Command("preferences".into()),
            Up | Char('k') => chooser.selected = chooser.selected.saturating_sub(1),
            Down | Char('j') => chooser.selected = (chooser.selected + 1).min(last),
            Home => chooser.selected = 0,
            End => chooser.selected = last,
            Enter => {
                let command = match chooser.choices().get(chooser.selected) {
                    Some(Choice::Copilot) if chooser.loading.is_none() && !chooser.unavailable => {
                        "ai copilot".into()
                    }
                    Some(Choice::Saved(i, _)) => format!("ai saved {}", i + 1),
                    Some(Choice::Local(id)) => format!("ai ollama {id}"),
                    _ => return Stay,
                };
                app.chooser = None;
                return Command(command);
            }
            _ => {}
        }
        return Stay;
    }
    if app.accounts.is_some() {
        return account_key(app, event);
    }
    if code == Char('z')
        && !ctrl
        && app.status.is_some()
        && !app.composing
        && app.command.is_none()
        && app.editing.is_none()
        && !app.help
    {
        use crate::app::DiffStyle;
        app.armed = false;
        if app.plain {
            app.notice = "Plain appearance disables color backgrounds.".into();
        } else {
            app.notice.clear();
            app.diff_style = match app.diff_style {
                DiffStyle::Git => DiffStyle::Color,
                DiffStyle::Color => DiffStyle::Git,
            };
        }
        return Stay;
    }
    if let Some(plan) = &app.review {
        let armed = std::mem::take(&mut app.armed);
        if let Some(view) = &mut app.history {
            if history::close_requested(view, &mut app.page, code) {
                if plan.title == "history" {
                    app.history_page = app.page;
                }
                app.page = 0;
                app.history = None;
                app.review = None;
            }
            return Stay;
        }
        if matches!(code, Esc | Home | Enter | Char('q')) || (ctrl && code == Char('y')) {
            app.review_pan = 0;
        }
        match code {
            Char('p') if plan.title == "settings" => return Command("preferences".into()),
            Right => app.review_pan = app.review_pan.saturating_add(16),
            Left => app.review_pan = app.review_pan.saturating_sub(16),
            Esc | Char('q') => {
                app.review = None;
                app.page = 0
            }
            Enter if plan.title.split_whitespace().next() == Some("repos") => {
                if let Some(saved) = plan
                    .body
                    .lines()
                    .nth(app.page)
                    .and_then(|row| row.split_whitespace().next())
                    .and_then(|s| s.parse::<usize>().ok())
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|i| app.recent.get(i))
                {
                    app.review = None;
                    app.page = 0;
                    return Open(saved.path.clone());
                }
            }
            Char('y') if ctrl && !plan.steps.is_empty() => {
                if app.twice && !armed {
                    app.armed = true;
                } else {
                    return Confirm;
                }
            }
            Down | Char('j') | PageDown | End => {
                app.page = app
                    .page
                    .saturating_add(match code {
                        PageDown => 10,
                        End => usize::MAX,
                        _ => 1,
                    })
                    .min(plan.body.lines().count().saturating_sub(1))
            }
            Up | Char('k') | PageUp | Home => {
                app.page = app.page.saturating_sub(match code {
                    PageUp => 10,
                    Home => usize::MAX,
                    _ => 1,
                })
            }
            _ => {}
        }
        return Stay;
    }
    if app.composing {
        return editor::key(app, code, ctrl);
    }
    if let Some(line) = &mut app.command {
        match code {
            Char(c) if !ctrl => line.push(c),
            Backspace => {
                line.pop();
            }
            Esc => app.command = None,
            Enter => return Command(app.command.take().unwrap_or_default().trim().to_owned()),
            _ => {}
        }
        return Stay;
    }
    if app.editing.is_some() || app.help {
        return Pass;
    }
    if app.status.is_none() && !matches!(code, Char('o' | 'l' | 'A' | 'p' | 'q' | '?' | ':') | Esc)
    {
        if code == Char('c') && ctrl {
            return Pass;
        }
        app.notice = "Open a repository with o or clone one with l.".into();
        return Stay;
    }
    match code {
        Char('l') => return Clone(ClonePage::Sources),
        Char('p') => return Command("preferences".into()),
        Char('A') => {
            app.accounts = Some(Default::default());
            return Accounts(None);
        }
        Char('o') => {
            return Browse(
                app.root
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new("."))
                    .to_path_buf(),
            );
        }
        Char('g') => return Command("ai".into()),
        Char('h') => return Command("history".into()),
        Char('b') => return Command("branches".into()),
        Char(':') => app.command = Some(String::new()),
        Char('x' | 'X') if !ctrl => toggle_lines(app, None, code == Char('X')),
        Char(' ') => toggle_file(app, app.selected),
        Char('a') if ctrl => {
            app.checked = true;
            app.notice.clear();
            let clear = app.visible.iter().all(|f| app.marked.contains(&f.path));
            for f in &app.visible {
                if clear {
                    app.marked.remove(&f.path);
                    app.partial.remove(&f.path);
                } else {
                    app.marked.insert(f.path.clone());
                }
            }
        }
        Char('i') => {
            app.marked.clear();
            app.partial.clear();
            app.checked = false;
            app.notice = "Commit will use staged changes.".into();
        }
        Char('c' | 'C') if !ctrl => {
            app.amend = code == Char('C');
            app.focus_draft_end();
            app.notice.clear();
            if app.amend && app.draft.is_empty() {
                return LoadAmend;
            }
            app.composing = true;
        }
        Char('a') => return Command("stage".into()),
        Char('u') => return Command("unstage".into()),
        Char('d') => return Command("discard".into()),
        Esc => {
            if app.filter.is_empty() {
                app.marked.clear();
                app.partial.clear();
                app.checked = false;
            }
            return Pass;
        }
        _ => return Pass,
    }
    Stay
}

#[cfg(test)]
#[test]
fn clone_paste_stays_in_the_active_field_and_rejects_credentials() {
    use crate::app::{CloneDialog, CloneSelection, Picker};
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::default();
    app.clone_dialog = Some(CloneDialog::default());
    paste(&mut app, "2");
    assert!(app.clone_dialog.as_ref().unwrap().filter.is_empty());
    app.clone_dialog.as_mut().unwrap().page = ClonePage::Url;
    for invalid in [
        "https://user:secret@host/repo",
        "git@host:test?secret",
        "https://host/a\nb",
    ] {
        paste(&mut app, invalid);
        let panel = app.clone_dialog.as_ref().unwrap();
        assert!(panel.filter.is_empty());
        assert!(!panel.notice.is_empty() && !panel.notice.contains("secret"));
    }
    let address = "git@github.com:owner/project.git";
    paste(&mut app, &format!("{address}\r\n"));
    let panel = app.clone_dialog.as_mut().unwrap();
    assert_eq!(panel.filter, address);
    assert!(panel.notice.is_empty() && panel.source.is_none());
    panel.page = ClonePage::Enterprise;
    panel.filter.clear();
    paste(&mut app, "token@company.invalid");
    assert!(app.clone_dialog.as_ref().unwrap().filter.is_empty());
    paste(&mut app, "company.invalid");
    let panel = app.clone_dialog.as_mut().unwrap();
    assert_eq!(panel.filter, "company.invalid");
    panel.source = Some(CloneSelection::Repository {
        host: panel.filter.clone(),
        name: "team/project".into(),
    });
    panel.destination = "project".into();
    panel.replace_destination = true;
    paste(&mut app, "new ");
    paste(&mut app, "folder\r");
    app.picker = Some(Picker::browse(dir.path(), &[]).unwrap());
    paste(&mut app, "another folder");
    assert_eq!(app.picker.as_ref().unwrap().typed, "another folder");
    app.picker = None;
    app.clone_dialog.as_mut().unwrap().target = Some(dir.path().join("new folder"));
    paste(&mut app, "unreviewed");
    assert_eq!(app.clone_dialog.as_ref().unwrap().destination, "new folder");
}

/// Bracketed pastes are data. Never translate pasted keys into actions.
pub fn paste(app: &mut App, value: &str) {
    if let Some(panel) = &mut app.model_preferences {
        panel.insert(value);
        return;
    }
    if app.chooser.is_some()
        || app.generating.is_some()
        || app.menu.is_some()
        || app.review.is_some()
    {
        return;
    }
    if app.composing {
        let clean: String = value
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .chars()
            .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
            .collect();
        app.insert_draft_text(&clean);
    } else if let Some(picker) = &mut app.picker {
        picker.error.clear();
        picker
            .typed
            .extend(value.chars().filter(|c| !c.is_control()));
    } else if let Some(panel) = &mut app.clone_dialog {
        if panel.target.is_some() || panel.job.is_some() {
            return;
        }
        panel.notice.clear();
        if panel.source.is_some() {
            let clean: String = value.chars().filter(|c| !c.is_control()).collect();
            if !clean.is_empty() && std::mem::take(&mut panel.replace_destination) {
                panel.destination.clear();
            }
            panel.destination.push_str(&clean);
            return;
        }
        let candidate = format!("{}{}", panel.filter, value.trim());
        match panel.page {
            ClonePage::Sources => return,
            ClonePage::Url => {
                if let Err(e) = crate::setup::CloneUrl::parse(&candidate) {
                    panel.notice = e;
                    return;
                }
            }
            ClonePage::Enterprise => {
                if let Err(e) = crate::github::accounts::AuthChange::Login(candidate.clone()).args()
                {
                    panel.notice = e;
                    return;
                }
            }
            ClonePage::Repositories(_) => {
                if !candidate
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
                {
                    panel.notice = "Use OWNER/REPO without a URL or credentials.".into();
                    return;
                }
            }
        }
        panel.filter = candidate;
        panel.selected = 0;
    } else if let Some(accounts) = &mut app.accounts {
        if let Some(host) = &mut accounts.enterprise {
            host.extend(value.chars().filter(|c| !c.is_control()))
        }
    } else if let Some(line) = app.command.as_mut().or(app.editing.as_mut()) {
        line.extend(value.chars().filter(|c| !c.is_control()))
    }
}

#[cfg(test)]
#[test]
fn dialog_consumes_quit_and_movement() {
    let mut app = App::default();
    let send = |a: &mut App, k| key(a, KeyEvent::from(k));
    send(&mut app, Char('/'));
    assert!(matches!(send(&mut app, Char('q')), Intent::Stay));
    assert_eq!(app.editing.as_deref(), Some("q"));
    assert!(matches!(send(&mut app,Enter),Intent::Change(Action::Filter(q)) if q=="q"));
    send(&mut app, Tab);
    assert!(app.focus_patch);
    assert!(matches!(send(&mut app, Char('q')), Intent::Quit));
}
#[cfg(test)]
#[test]
fn only_explicit_confirmation_accepts_writes() {
    use crate::{
        git::status::parse_status,
        workflow::{Review, Step},
    };
    let mut app = App::default();
    let panel = Review {
        root: "/tmp".into(),
        status: parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap(),
        title: "discard".into(),
        body: "x".into(),
        steps: vec![Step::Ignore("x".into())],
        guard: vec![],
    };
    let send = |a: &mut App, k| workflow_key(a, KeyEvent::from(k));
    app.status = Some(panel.status.clone());
    app.review = Some(panel.clone());
    assert!(matches!(send(&mut app, Enter), Workflow::Stay));
    assert!(matches!(send(&mut app, Esc), Workflow::Stay));
    assert!(app.review.is_none());
    app.review = Some(panel);
    assert!(matches!(
        workflow_key(&mut app, KeyEvent::new(Char('y'), KeyModifiers::CONTROL)),
        Workflow::Confirm
    ));
    app.review = None;
    send(&mut app, Char('c'));
    send(&mut app, Char('q'));
    send(&mut app, Enter);
    send(&mut app, Char('b'));
    assert!(
        matches!(workflow_key(&mut app,KeyEvent::new(Char('s'),KeyModifiers::CONTROL)),Workflow::Command(s) if s=="commit")
    );
    assert_eq!(app.draft, "q\n\nb");
}

#[cfg(test)]
#[test]
fn history_moves_between_commits_files_and_patch_without_editing_changes() {
    use crate::{
        app::{History, HistoryEntry, HistoryPane::*},
        git::{
            history::{Commit, File},
            status::parse_status,
        },
        workflow::Review,
    };
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    let send = |a: &mut App, k| workflow_key(a, KeyEvent::from(k));
    assert!(matches!(send(&mut app,Char('h')),Workflow::Command(c) if c=="history"));
    app.review = Some(Review {
        root: "/tmp".into(),
        status: parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap(),
        title: "history".into(),
        body: "aaa1111 a\nbbb2222 b".into(),
        steps: vec![],
        guard: vec![],
    });
    let mut history = History::default();
    history.entries = ["a", "b"]
        .map(|s| HistoryEntry {
            oid: s.repeat(40),
            author_date: "Test".into(),
            subject: s.into(),
            unpushed: false,
        })
        .into();
    history.detail = Some(Commit {
        oid: "b".repeat(40),
        author: "Test".into(),
        message: "subject".into(),
        merge: false,
        files: ["a", "b"]
            .map(|p| File {
                kind: 'M',
                path: p.into(),
                old: None,
            })
            .into(),
    });
    history.rows = crate::ui::numbered("-old\n+new");
    app.history = Some(history);
    app.draft = "keep".into();
    app.scroll = 12;
    let focus = |app: &App| app.history.as_ref().unwrap().focus;
    send(&mut app, Down);
    assert!(matches!(send(&mut app, Enter), Workflow::Stay));
    assert_eq!(focus(&app), Files);
    send(&mut app, End);
    assert_eq!(app.history.as_ref().unwrap().file, 1);
    send(&mut app, Tab);
    assert_eq!(focus(&app), Patch);
    send(&mut app, PageDown);
    send(&mut app, Right);
    send(&mut app, Char('z'));
    assert_eq!(app.diff_style, crate::app::DiffStyle::Color);
    let view = app.history.as_ref().unwrap();
    assert!(view.pan > 0 && view.scroll > 0);
    for c in ['a', 'c', 'd', 'u', ' '] {
        assert!(matches!(send(&mut app, Char(c)), Workflow::Stay));
    }
    send(&mut app, Esc);
    assert_eq!(focus(&app), Files);
    send(&mut app, Esc);
    assert_eq!(focus(&app), Commits);
    assert_eq!(app.page, 1);
    assert_eq!(app.review.as_ref().unwrap().title, "history");
    send(&mut app, Esc);
    assert!(app.review.is_none() && app.history.is_none());
    assert_eq!(app.history_page, 1);
    assert_eq!((app.draft.as_str(), app.scroll), ("keep", 12));
}
#[cfg(test)]
#[test]
fn empty_history_stays_on_commits_and_h_returns_to_changes() {
    use crate::{
        app::{History, HistoryPane},
        git::status::parse_status,
        workflow::Review,
    };
    let mut app = App::default();
    app.review = Some(Review {
        root: "/tmp".into(),
        status: parse_status(b"# branch.head main\0# branch.oid (initial)\0").unwrap(),
        title: "history".into(),
        body: "No commits yet.".into(),
        steps: vec![],
        guard: vec![],
    });
    app.history = Some(History::default());
    for k in [Enter, Tab, Down, End] {
        workflow_key(&mut app, k.into());
        assert_eq!(app.history.as_ref().unwrap().focus, HistoryPane::Commits);
        assert_eq!(app.page, 0);
    }
    workflow_key(&mut app, Char('h').into());
    assert!(app.review.is_none() && app.history.is_none());
}
#[cfg(test)]
#[test]
fn search_wraps_between_patch_matches() {
    let mut app = App::default();
    app.rows = crate::ui::numbered("+match\n context\n-match\n");
    let send = |a: &mut App, k| key(a, KeyEvent::from(k));
    send(&mut app, Char('f'));
    for c in "match".chars() {
        send(&mut app, Char(c));
    }
    send(&mut app, Enter);
    assert_eq!(app.scroll, 0);
    send(&mut app, Char('n'));
    assert_eq!(app.scroll, 2);
    send(&mut app, Char('n'));
    assert_eq!(app.scroll, 0);
    send(&mut app, Char('N'));
    assert_eq!(app.scroll, 2);
    send(&mut app, Char('v'));
    assert!(app.split);
}
#[cfg(test)]
#[test]
fn compose_edits_unicode_inside_a_draft() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    let send = |app: &mut App, k| workflow_key(app, KeyEvent::from(k));
    for k in [
        Char('c'),
        Char('a'),
        Char('é'),
        Char('b'),
        Left,
        Backspace,
        Char('雪'),
        Home,
        Delete,
        End,
        Enter,
        Char('c'),
    ] {
        send(&mut app, k);
    }
    assert_eq!(app.draft, "雪b\n\nc");
    send(&mut app, Esc);
    assert!(!app.composing);
    send(&mut app, Char('c'));
    assert_eq!(app.draft, "雪b\n\nc");
}
#[cfg(test)]
#[test]
fn paste_respects_the_active_commit_field_and_separates_a_full_message() {
    use crate::app::DraftField::{Description, Summary};
    let mut app = App::default();
    app.composing = true;
    paste(&mut app, "Résumé\r\nFirst\r\nSecond");
    assert_eq!(app.draft, "Résumé\n\nFirst\nSecond");
    assert_eq!(app.draft_field, Description);
    assert_eq!(app.caret, app.draft.len());
    app.caret = "Résumé\n\n".len();
    paste(&mut app, "More\n");
    assert_eq!(app.draft_fields(), ("Résumé", "More\nFirst\nSecond"));
    app.draft_field = Summary;
    app.caret = 0;
    paste(&mut app, "New ");
    assert_eq!(app.draft_fields(), ("New Résumé", "More\nFirst\nSecond"));

    app.draft = "Title".into();
    app.draft_field = Description;
    app.caret = app.draft.len();
    paste(&mut app, "\u{19}");
    assert_eq!(app.draft, "Title");
    paste(&mut app, "雪\n\nCo-authored-by: Alex");
    assert_eq!(app.draft, "Title\n\n雪\n\nCo-authored-by: Alex");
    assert_eq!(app.caret, app.draft.len());
}

#[cfg(test)]
#[test]
fn pasting_control_keys_never_dispatches_a_write() {
    let mut app = App::default();
    paste(&mut app, ":discard all\r\u{19}");
    assert!(app.command.is_none() && app.review.is_none());
    app.command = Some("stage".into());
    paste(&mut app, " all\n\u{19}");
    assert_eq!(app.command.as_deref(), Some("stage all"));
    assert!(app.review.is_none());
    app.command = None;
    app.composing = true;
    app.draft = "X".into();
    app.caret = 0;
    paste(&mut app, "Title\r\n\r\nBody \u{19}");
    assert_eq!(app.draft, "Title\n\nBody X");
    assert_eq!(app.caret, 12);
}
#[cfg(test)]
#[test]
fn line_shortcuts_select_edits_and_hunks_without_falling_back_to_staged_files() {
    use std::path::Path;
    let mut app = App::default();
    let req = app
        .update(Action::Refresh(
            crate::git::status::parse_status(
                b"# branch.head main\0# branch.oid abc\x001 .M N... a b c d e f\0? other\0",
            )
            .unwrap(),
        ))
        .unwrap();
    let key = |a: &mut App, c| workflow_key(a, Char(c).into());
    key(&mut app, 'x');
    assert!(!app.checked && app.marked.is_empty());
    let patch = "--- a/f\n+++ b/f\n@@ -1 +1 @@\n-one\n+ONE\n@@ -15 +15 @@\n-two\n+TWO\n";
    app.update(Action::Loaded(req, Ok(patch.into())));
    key(&mut app, 'x');
    assert!(app.checked && app.focus_patch);
    let path = Path::new("f");
    assert_eq!(app.partial[path].rows, [3].into());
    assert_eq!(app.scroll, 3);
    key(&mut app, 'X');
    assert_eq!(app.partial[path].rows, [3, 4].into());
    app.scroll = 7;
    key(&mut app, 'x');
    assert_eq!(app.partial[path].rows, [3, 4, 7].into());
    app.scroll = 3;
    key(&mut app, 'X');
    assert_eq!(app.partial[path].rows, [7].into());
    app.scroll = 7;
    key(&mut app, 'x');
    assert!(app.checked && app.marked.is_empty() && app.partial.is_empty());
    key(&mut app, ' ');
    key(&mut app, 'x');
    assert_eq!(app.partial[path].rows, [3, 4, 6].into());
    key(&mut app, ' ');
    assert!(app.partial.is_empty() && app.marked.is_empty());
    key(&mut app, 'x');
    key(&mut app, 'i');
    assert!(app.partial.is_empty() && app.marked.is_empty() && !app.checked);
}

#[cfg(test)]
#[test]
fn diff_style_switch_keeps_patch_position_and_leaves_text_input_alone() {
    use crate::app::DiffStyle;
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    app.scroll = 12;
    app.split = true;
    assert_eq!(app.diff_style, DiffStyle::Git);
    let press = |app: &mut App| workflow_key(app, Char('z').into());
    assert!(matches!(press(&mut app), Workflow::Stay));
    assert_eq!(app.diff_style, DiffStyle::Color);
    assert!(app.split && app.scroll == 12);
    app.composing = true;
    press(&mut app);
    assert_eq!(app.draft, "z");
    app.composing = false;
    app.command = Some(String::new());
    press(&mut app);
    assert_eq!(app.command.take().as_deref(), Some("z"));
    assert_eq!(app.diff_style, DiffStyle::Color);
    press(&mut app);
    assert_eq!(app.diff_style, DiffStyle::Git);
    app.plain = true;
    press(&mut app);
    assert_eq!(app.diff_style, DiffStyle::Git);
    assert!(app.notice.contains("Plain"));
}
#[cfg(test)]
#[test]
fn file_checkboxes_keep_empty_selection_and_survive_filtering() {
    let mut app = App::default();
    app.update(Action::Refresh(
        crate::git::status::parse_status(
            b"# branch.head main\0# branch.oid abc\0? first\0? second\0",
        )
        .unwrap(),
    ));
    let press = |app: &mut App, c, m| workflow_key(app, KeyEvent::new(Char(c), m));
    press(&mut app, ' ', KeyModifiers::NONE);
    assert!(app.checked && app.marked.contains(std::path::Path::new("first")));
    press(&mut app, ' ', KeyModifiers::NONE);
    assert!(app.checked && app.marked.is_empty());
    press(&mut app, 'a', KeyModifiers::CONTROL);
    assert_eq!(app.marked.len(), 2);
    app.update(Action::Filter("second".into()));
    press(&mut app, 'a', KeyModifiers::CONTROL);
    assert_eq!(app.marked.len(), 1);
    workflow_key(&mut app, KeyEvent::new(Esc, KeyModifiers::NONE));
    assert_eq!(app.marked.len(), 1);
    press(&mut app, 'i', KeyModifiers::NONE);
    assert!(!app.checked && app.marked.is_empty());
}
#[cfg(test)]
#[test]
fn picker_keys_open_paths_browse_and_cancel_without_changing_worktree() {
    use crate::app::{Picker, Saved};
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::default();
    app.root = dir.path().join("original");
    app.recent.push(Saved {
        path: dir.path().join("repo"),
        ..Saved::default()
    });
    let send = |app: &mut App, k| workflow_key(app, KeyEvent::from(k));
    assert!(matches!(send(&mut app, Char('o')), Workflow::Browse(_)));
    app.picker = Some(Picker::browse(dir.path(), &app.recent).unwrap());
    assert!(matches!(send(&mut app,Enter),Workflow::Open(p) if p==app.recent[0].path));
    assert!(matches!(send(&mut app,Right),Workflow::Browse(p) if p==app.recent[0].path));
    paste(&mut app, "new folder\r");
    assert!(matches!(send(&mut app,Enter),Workflow::Open(p) if p==dir.path().join("new folder")));
    send(&mut app, Esc);
    assert!(app.picker.is_none());
    assert_eq!(app.root, dir.path().join("original"));
}

#[cfg(test)]
#[test]
fn clone_picker_browses_repositories_as_folders_and_only_applies_an_explicit_choice() {
    use crate::app::{CloneDialog, CloneSelection, Picker, Saved};
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path().canonicalize().unwrap();
    let child = parent.join(OsStr::from_bytes(b"project \xff"));
    crate::setup::create(&child, &[]).unwrap();
    let mut app = App::default();
    app.root = parent.join("original");
    app.recent.push(Saved::default());
    app.clone_dialog = Some(CloneDialog {
        page: ClonePage::Repositories("github.com".into()),
        base: parent.clone(),
        source: Some(CloneSelection::Repository {
            host: "github.com".into(),
            name: "team/repo".into(),
        }),
        destination: "/older/final name".into(),
        ..Default::default()
    });
    let send = |app: &mut App, k| workflow_key(app, KeyEvent::from(k));
    app.picker = Some(Picker::browse(&parent, &[]).unwrap());
    paste(&mut app, "custom folder");
    assert!(
        matches!(send(&mut app, Enter), Workflow::Browse(p) if p == parent.join("custom folder"))
    );
    send(&mut app, End);
    assert!(matches!(send(&mut app, Enter), Workflow::Browse(p) if p == child));
    app.picker = Some(Picker::browse(&child, &[]).unwrap());
    assert!(matches!(send(&mut app, Left), Workflow::Browse(p) if p == parent));
    send(&mut app, Esc);
    assert!(app.picker.is_none());
    let panel = app.clone_dialog.as_ref().unwrap();
    assert_eq!(panel.base, parent);
    assert_eq!(panel.destination, "/older/final name");

    app.picker = Some(Picker::browse(&child, &[]).unwrap());
    send(&mut app, Tab);
    assert!(matches!(send(&mut app, Enter), Workflow::Stay));
    assert!(app.picker.is_none());
    let panel = app.clone_dialog.as_ref().unwrap();
    assert_eq!(panel.base, child);
    assert_eq!(panel.resolve().unwrap(), child.join("final name"));
    assert!(!child.join("final name").exists());
    assert_eq!(app.root, parent.join("original"));
    assert_eq!(app.recent.len(), 1);
}

fn picker_key(app: &mut App, event: KeyEvent) -> Workflow {
    use crate::app::Location;
    use Workflow::*;
    let Some(picker) = &mut app.picker else {
        return Stay;
    };
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
    let last = picker.entries.len().saturating_sub(1);
    picker.error.clear();
    match event.code {
        Esc => app.picker = None,
        Char('u') if ctrl => picker.typed.clear(),
        Char(c) if !ctrl && !c.is_control() => picker.typed.push(c),
        Backspace if !picker.typed.is_empty() => {
            picker.typed.pop();
        }
        Left | Backspace => {
            return Browse(
                picker
                    .directory
                    .parent()
                    .unwrap_or(&picker.directory)
                    .into(),
            );
        }
        Up | Down | PageDown | PageUp | Home | End | Tab | BackTab => {
            picker.typed.clear();
            picker.selected = match event.code {
                Up => picker.selected.saturating_sub(1),
                Down => (picker.selected + 1).min(last),
                PageUp => picker.selected.saturating_sub(10),
                PageDown => (picker.selected + 10).min(last),
                Home => 0,
                End => last,
                _ if app.clone_dialog.is_none() && picker.selected < app.recent.len() => {
                    app.recent.len().min(last)
                }
                _ => 0,
            }
        }
        Right | Enter => {
            if !picker.typed.is_empty() {
                let typed = std::path::Path::new(&picker.typed);
                let dir = if let Ok(tail) = typed.strip_prefix("~")
                    && let Some(home) = std::env::var_os("HOME")
                {
                    std::path::PathBuf::from(home).join(tail)
                } else {
                    picker.directory.join(typed)
                };
                return if app.clone_dialog.is_some() || event.code == Right {
                    Browse(dir)
                } else {
                    Open(dir)
                };
            }
            if let Some(entry) = picker.entries.get(picker.selected) {
                if let Some(panel) = &mut app.clone_dialog {
                    if event.code == Enter && entry.kind == Location::Here {
                        panel.base = picker.directory.clone();
                        // A previous absolute path must not override the chosen parent.
                        panel.destination = std::path::Path::new(&panel.destination)
                            .file_name()
                            .and_then(|name| name.to_str())
                            .filter(|name| *name != "~")
                            .unwrap_or_default()
                            .to_owned();
                        panel.notice.clear();
                        app.picker = None;
                        return Stay;
                    }
                    return Browse(entry.path.clone());
                }
                return if event.code == Right
                    || matches!(entry.kind, Location::Folder | Location::Parent)
                {
                    Browse(entry.path.clone())
                } else {
                    Open(entry.path.clone())
                };
            }
        }
        _ => {}
    }
    Stay
}
#[cfg(test)]
#[test]
fn accounts_with_or_without_a_worktree_require_confirmation() {
    use crate::github::accounts::{Account, AuthChange};
    let mut app = App::default();
    let key = |app: &mut App, k| workflow_key(app, KeyEvent::from(k));
    assert!(matches!(key(&mut app, Char('A')), Workflow::Accounts(None)));
    assert!(app.accounts.is_some());
    assert!(matches!(key(&mut app, Enter), Workflow::Stay));
    let screen = app.accounts.as_ref().unwrap();
    assert_eq!(screen.pending, Some(AuthChange::Login("github.com".into())));
    key(&mut app, Esc);
    assert!(app.accounts.as_ref().unwrap().pending.is_none());
    key(&mut app, Char('e'));
    paste(&mut app, "--bad");
    key(&mut app, Enter);
    assert!(app.accounts.as_ref().unwrap().pending.is_none());
    key(&mut app, Esc);
    let acc = Account {
        host: "github.com".into(),
        login: "example".into(),
        active: true,
    };
    app.accounts.as_mut().unwrap().list.push(acc.clone());
    key(&mut app, End);
    key(&mut app, Char('d'));
    assert_eq!(
        app.accounts.as_ref().unwrap().pending,
        Some(AuthChange::Logout(acc))
    );
    assert!(matches!(key(&mut app, Enter), Workflow::Stay));
    assert!(matches!(
        workflow_key(&mut app, KeyEvent::new(Char('y'), KeyModifiers::CONTROL)),
        Workflow::Accounts(Some(AuthChange::Logout(_)))
    ));
}

fn account_key(app: &mut App, event: KeyEvent) -> Workflow {
    use crate::github::accounts::AuthChange;
    use Workflow::*;
    let Some(panel) = &mut app.accounts else {
        return Stay;
    };
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
    if let Some(change) = &panel.pending {
        let armed = std::mem::take(&mut app.armed);
        match event.code {
            Esc => panel.pending = None,
            Char('y') if ctrl => {
                if app.twice && !armed {
                    app.armed = true;
                } else {
                    return Accounts(Some(change.clone()));
                }
            }
            _ => {}
        }
        return Stay;
    }
    if let Some(host) = &mut panel.enterprise {
        panel.notice.clear();
        match event.code {
            Esc => panel.enterprise = None,
            Backspace => {
                host.pop();
            }
            Enter => {
                let change = AuthChange::Login(host.trim().into());
                match change.args() {
                    Ok(_) => {
                        panel.pending = Some(change);
                        panel.enterprise = None;
                    }
                    Err(e) => panel.notice = e,
                }
            }
            Char(c) if !ctrl && !c.is_control() => host.push(c),
            _ => {}
        }
        return Stay;
    }
    let last = panel.list.len() + 1;
    let selected = panel
        .selected
        .checked_sub(2)
        .and_then(|i| panel.list.get(i));
    match event.code {
        Esc | Char('q') => app.accounts = None,
        Char('r') if panel.query.is_none() => return Accounts(None),
        Home => panel.selected = 0,
        End => panel.selected = last,
        Down | Char('j') => panel.selected = (panel.selected + 1).min(last),
        Up | Char('k') => panel.selected = panel.selected.saturating_sub(1),
        Char('L') => {
            let host = selected
                .map(|account| account.host.clone())
                .unwrap_or_else(|| "github.com".into());
            app.accounts = None;
            return Clone(ClonePage::Repositories(host));
        }
        Char('e') => panel.enterprise = Some(String::new()),
        Char('l') => panel.pending = Some(AuthChange::Login("github.com".into())),
        Enter if panel.selected == 0 => {
            panel.pending = Some(AuthChange::Login("github.com".into()))
        }
        Enter if panel.selected == 1 => panel.enterprise = Some(String::new()),
        Enter | Char('s' | 'd' | 'p') if selected.is_some() => {
            if let Some(account) = selected {
                if event.code == Char('p') && app.status.is_some() {
                    let command = format!("account {}/{}", account.host, account.login);
                    app.accounts = None;
                    return Command(command);
                }
                if event.code != Char('p') {
                    panel.pending = Some(if event.code == Char('d') {
                        AuthChange::Logout(account.clone())
                    } else {
                        AuthChange::Switch(account.clone())
                    });
                }
            }
        }
        Char('u') if panel.pinned.is_some() && app.status.is_some() => {
            app.accounts = None;
            return Command("account default".into());
        }
        _ => {}
    }
    Stay
}
#[cfg(test)]
#[test]
fn menu_routes_shortcuts_and_prompts_but_never_steals_modal_keys() {
    let mut app = App::default();
    let step = |app: &mut App, c| menu_event(app, KeyEvent::from(c)).map(|k| k.code);
    assert_eq!(step(&mut app, F(10)), None);
    assert_eq!(step(&mut app, Enter), Some(Char('o')));
    assert!(app.menu.is_none());
    step(&mut app, Char('m'));
    step(&mut app, Right);
    assert!(step(&mut app, Enter).is_none());
    assert!(app.menu.is_some());
    step(&mut app, Esc);
    assert!(app.menu.is_none());
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    menu_event(&mut app, KeyEvent::new(Char('b'), KeyModifiers::ALT));
    assert!(app.menu.is_some());
    step(&mut app, Down);
    assert!(step(&mut app, Enter).is_none());
    assert_eq!(app.command.as_deref(), Some("new "));
    assert_eq!(step(&mut app, Char('m')), Some(Char('m')));
    assert!(app.menu.is_none());
    app.command = None;
    app.composing = true;
    assert_eq!(step(&mut app, Char('m')), Some(Char('m')));
}
#[cfg(test)]
#[test]
fn ai_picker_returns_to_editor_and_routes_only_selected_provider_for_review() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    let send = |app: &mut App, c| workflow_key(app, KeyEvent::from(c));
    assert!(matches!(send(&mut app,Char('g')),Workflow::Command(c) if c=="ai"));
    app.composing = true;
    app.draft = "original".into();
    assert!(
        matches!(workflow_key(&mut app,KeyEvent::new(Char('g'),KeyModifiers::CONTROL)),Workflow::Command(c) if c=="ai")
    );
    app.chooser = Some(Default::default());
    send(&mut app, Esc);
    assert!(app.chooser.is_none() && app.composing);
    app.chooser = Some(crate::ai::Chooser {
        local: vec!["tiny:4b".into()],
        ..Default::default()
    });
    send(&mut app, Down);
    assert!(matches!(send(&mut app,Enter),Workflow::Command(c) if c=="ai ollama tiny:4b"));
    assert!(app.chooser.is_none() && app.review.is_none());
    app.chooser = Some(Default::default());
    assert!(matches!(send(&mut app,Enter),Workflow::Command(c) if c=="ai copilot"));
    app.before_ai = Some("restore this".into());
    workflow_key(&mut app, KeyEvent::new(Char('z'), KeyModifiers::CONTROL));
    assert_eq!(app.draft, "restore this");
    assert!(app.before_ai.is_none());
}
#[cfg(test)]
#[test]
fn clone_dialog_requires_name_destination_review_and_separate_confirmation() {
    use crate::app::CloneDialog;
    let mut app = App::default();
    let dir = tempfile::tempdir().unwrap();
    let send = |a: &mut App, k| workflow_key(a, KeyEvent::from(k));
    assert!(matches!(
        send(&mut app, Char('l')),
        Workflow::Clone(ClonePage::Sources)
    ));
    app.clone_dialog = Some(CloneDialog {
        base: dir.path().into(),
        page: crate::app::ClonePage::Repositories("github.com".into()),
        items: vec!["demo/one".into(), "demo/two".into()],
        ..Default::default()
    });
    paste(&mut app, "https://bad@example.invalid/name");
    assert!(app.clone_dialog.as_ref().unwrap().filter.is_empty());
    send(&mut app, Down);
    send(&mut app, Enter);
    assert_eq!(app.clone_dialog.as_ref().unwrap().destination, "two");
    workflow_key(&mut app, KeyEvent::new(Char('u'), KeyModifiers::CONTROL));
    paste(&mut app, "new folder\r");
    send(&mut app, Enter);
    assert_eq!(
        app.clone_dialog.as_ref().unwrap().target.as_ref().unwrap(),
        &dir.path().canonicalize().unwrap().join("new folder")
    );
    assert!(matches!(send(&mut app, Enter), Workflow::Stay));
    assert!(matches!(
        workflow_key(&mut app, KeyEvent::new(Char('y'), KeyModifiers::CONTROL)),
        Workflow::StartClone
    ));
    send(&mut app, Esc);
    send(&mut app, Esc);
    send(&mut app, Esc);
    assert_eq!(app.clone_dialog.as_ref().unwrap().page, ClonePage::Sources);
    send(&mut app, Esc);
    assert!(app.clone_dialog.is_none());
    assert!(!dir.path().join("new folder").exists());
}
#[cfg(test)]
#[test]
fn welcome_blocks_worktree_shortcuts_without_entering_an_invisible_editor() {
    let mut app = App::default();
    let press = |app: &mut App, c| workflow_key(app, KeyEvent::from(Char(c)));
    for c in ['c', 'C', '/', 'f', 'd', 's'] {
        assert!(matches!(press(&mut app, c), Workflow::Stay));
        assert!(!app.composing && app.editing.is_none());
    }
    assert!(matches!(press(&mut app, 'o'), Workflow::Browse(_)));
    assert!(matches!(press(&mut app, 'q'), Workflow::Pass));
}

#[test]
fn saved_and_autodetected_model_rows_open_only_their_own_reviews() {
    use crate::ai::{
        Chooser,
        models::{Model, Models},
    };
    let mut app = App::default();
    let make = || Chooser {
        models: Models {
            saved: vec![
                Model {
                    id: "chat".into(),
                    endpoint: "https://models.invalid/v1/chat/completions".into(),
                    ..Default::default()
                },
                Model {
                    id: "local".into(),
                    ..Default::default()
                },
            ],
            preferred: Some(0),
        },
        local: vec!["local".into(), "second".into()],
        ..Default::default()
    };
    app.composing = true;
    app.draft = "in progress".into();
    for (keys, command) in [
        (vec![Down], "ai saved 1"),
        (vec![End, Up], "ai saved 2"),
        (vec![End, Down], "ai ollama second"),
    ] {
        app.chooser = Some(make());
        for code in keys {
            assert!(matches!(
                workflow_key(&mut app, code.into()),
                Workflow::Stay
            ));
        }
        assert!(matches!(workflow_key(&mut app,Enter.into()),Workflow::Command(c) if c==command));
        assert!(app.chooser.is_none() && app.review.is_none() && app.generating.is_none());
        assert_eq!(app.draft, "in progress");
    }
}

#[test]
fn preference_paste_is_single_field_data_and_never_changes_a_draft_or_dispatches_keys() {
    use crate::app::{ModelForm, ModelPreferences};
    let mut app = App::default();
    app.composing = true;
    app.draft = "in progress".into();
    app.chooser = Some(Default::default());
    app.model_preferences = Some(ModelPreferences {
        form: Some(ModelForm::default()),
        ..Default::default()
    });
    paste(&mut app, "org/model");
    paste(&mut app, "new\n\u{13}quit");
    let panel = app.model_preferences.as_mut().unwrap();
    let form = panel.form.as_mut().unwrap();
    assert_eq!(form.values[0], "org/model");
    assert!(!panel.notice.is_empty());
    form.field = 1;
    form.caret = 0;
    paste(&mut app, "https://example.invalid/v1?secret=value");
    paste(&mut app, "https://example.invalid/v1");
    let form = app
        .model_preferences
        .as_mut()
        .unwrap()
        .form
        .as_mut()
        .unwrap();
    assert_eq!(form.values[1], "https://example.invalid/v1");
    form.field = 2;
    form.caret = 0;
    paste(&mut app, "sk-fake-sample");
    paste(&mut app, "MODEL_KEY");
    let form = app
        .model_preferences
        .as_mut()
        .unwrap()
        .form
        .as_mut()
        .unwrap();
    assert_eq!(form.values[2], "MODEL_KEY");
    form.caret = 6;
    paste(&mut app, "API_");
    let panel = app.model_preferences.as_mut().unwrap();
    assert_eq!(panel.form.as_ref().unwrap().values[2], "MODEL_API_KEY");
    panel.form = None;
    paste(&mut app, "ignore");
    assert_eq!(app.draft, "in progress");
    assert!(app.review.is_none() && app.generating.is_none());
}
