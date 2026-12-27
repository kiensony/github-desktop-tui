use super::Divider;
use crate::app::{App, DraftField, HistoryPane};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

/// Rebuilt from the last rendered frame. Later regions cover earlier ones.
#[derive(Default)]
pub struct Mouse {
    pub(crate) regions: Vec<(Rect, Target)>,
    pub(crate) viewport: Rect,
    pub(crate) drag: Option<DividerDrag>,
    pub(crate) pressed: Option<Rect>,
    pub(crate) hover: Option<Rect>,
}

#[derive(Clone, Copy)]
pub(crate) struct DividerDrag {
    pub kind: Divider,
    pub bounds: Rect,
    /// Distance from the grabbed cell to the right or lower border.
    offset: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Divider(Divider, Rect),
    Key(KeyCode),
    Control(char),
    Caret(DraftField, usize),
    Files(usize),
    Picker(usize),
    Recent(usize),
    ReviewRow(usize),
    History(HistoryPane, Option<usize>),
    Repository(usize),
    Account(usize),
    Provider(usize),
    ModelRow(usize),
    ModelField(usize, usize),
    PaletteField(usize),
    Patch,
    CheckLine(usize, bool),
    Menu(usize),
    MenuItem(usize),
}

pub enum Response {
    Ignore,
    Redraw,
    Key(KeyEvent),
    Move(isize),
}

impl Mouse {
    /// The footer's static shortcut labels share the keyboard bindings.
    /// Notices, editable text and confirmation buttons never use this path.
    pub(crate) fn shortcuts(&mut self, area: Rect, labels: &'static str) {
        use KeyCode::*;
        let mut x = area.x;
        for label in labels.split("  ") {
            if x >= area.right() || area.height == 0 {
                break;
            }
            let width = (ratatui::text::Line::from(label).width() as u16).min(area.right() - x);
            let rect = Rect::new(x, area.y, width, 1);
            x = rect.right().saturating_add(2);
            let key = label.split_whitespace().next().unwrap_or("");
            let target = match key {
                "Esc" => Target::Key(Esc),
                "Space" => Target::Key(Char(' ')),
                "Tab" => Target::Key(Tab),
                "Enter" => Target::Key(Enter),
                "Home" => Target::Key(Home),
                "←" => Target::Key(Left),
                "→" => Target::Key(Right),
                "Ctrl-A" => Target::Control('a'),
                "Ctrl-S" => Target::Control('s'),
                "Ctrl-G" => Target::Control('g'),
                "Ctrl-U" => Target::Control('u'),
                "↑↓" | "←→" | "j/k" => {
                    let (first, next) = match key {
                        "↑↓" => (Up, Down),
                        "j/k" => (Down, Up),
                        _ => (Left, Right),
                    };
                    self.regions
                        .push((Rect { width: 1, ..rect }, Target::Key(first)));
                    let step = if key == "j/k" { 2 } else { 1 };
                    if width > step {
                        self.regions
                            .push((Rect::new(rect.x + step, area.y, 1, 1), Target::Key(next)));
                    }
                    continue;
                }
                _ if key.len() == 1 => Target::Key(Char(key.as_bytes()[0] as char)),
                _ => continue,
            };
            self.regions.push((rect, target));
        }
    }

    pub fn event(&mut self, app: &mut App, event: MouseEvent) -> Response {
        use MouseEventKind::*;
        let pos = Position::new(event.column, event.row);
        let hit = self
            .regions
            .iter()
            .rev()
            .find(|(area, _)| area.contains(pos))
            .copied();
        // A button release from another screen (or the end of a resize)
        // must never accept a review. Dragging away cancels the press.
        if let Some(button) = self.pressed.take() {
            if hit == Some((button, Target::Control('y'))) {
                match event.kind {
                    Drag(MouseButton::Left) => {
                        self.pressed = Some(button);
                        return Response::Ignore;
                    }
                    Up(MouseButton::Left) => {
                        return Response::Key(KeyEvent::new(
                            KeyCode::Char('y'),
                            KeyModifiers::CONTROL,
                        ));
                    }
                    _ => {}
                }
            }
            return Response::Redraw;
        }
        match event.kind {
            Moved => return self.hover(app, pos, hit),
            Down(MouseButton::Left) => {
                self.drag = None;
                self.hover = None;
                let Some((area, target)) = hit else {
                    return if app.menu.take().is_some() {
                        Response::Redraw
                    } else {
                        Response::Ignore
                    };
                };
                match target {
                    Target::Divider(kind, bounds) => {
                        self.drag = Some(DividerDrag {
                            kind,
                            bounds,
                            offset: if kind == Divider::Commit {
                                area.bottom() - 1 - pos.y
                            } else {
                                area.right() - 1 - pos.x
                            },
                        });
                        app.notice.clear();
                    }
                    Target::Key(code) => return Response::Key(code.into()),
                    Target::Caret(field, byte) => {
                        if !app.composing {
                            app.composing = true;
                            app.amend = false;
                            app.notice.clear();
                        }
                        app.draft_field = field;
                        app.caret = app.draft.floor_char_boundary(byte.min(app.draft.len()));
                    }
                    Target::Control('y') => self.pressed = Some(area),
                    Target::Control(c) => {
                        return Response::Key(KeyEvent::new(
                            KeyCode::Char(c),
                            KeyModifiers::CONTROL,
                        ));
                    }
                    Target::Files(top) => {
                        let index = top + usize::from(pos.y - area.y);
                        app.focus_patch = false;
                        if index < app.visible.len() {
                            let checkbox = (1..=3).contains(&(pos.x - area.x));
                            app.file_top = top;
                            app.notice.clear();
                            if checkbox {
                                super::toggle_file(app, index);
                            } else if app.sidebar_width(self.viewport.width).is_none() {
                                app.focus_patch = true;
                            }
                            if index != app.selected {
                                return Response::Move(index as isize - app.selected as isize);
                            }
                        }
                    }
                    Target::Patch => app.focus_patch = true,
                    Target::CheckLine(index, hunk) => super::toggle_lines(app, Some(index), hunk),
                    Target::ReviewRow(index) => {
                        app.page = index;
                        return Response::Key(KeyCode::Enter.into());
                    }
                    Target::History(pane, row) => {
                        let Some(view) = &mut app.history else {
                            return Response::Ignore;
                        };
                        if pane != view.focus {
                            view.pan = 0;
                            view.focus = pane;
                        }
                        if let Some(index) = row {
                            match pane {
                                HistoryPane::Commits => app.page = index,
                                HistoryPane::Files => view.file = index,
                                HistoryPane::Patch => return Response::Ignore,
                            }
                            return Response::Key(KeyCode::Enter.into());
                        }
                    }
                    Target::Recent(index) => {
                        app.command = Some(format!("open {}", index + 1));
                        return Response::Key(KeyCode::Enter.into());
                    }
                    Target::Account(index) => {
                        if let Some(panel) = &mut app.accounts {
                            let choose = index < 2 || panel.selected == index;
                            panel.selected = index;
                            if choose {
                                return Response::Key(KeyCode::Enter.into());
                            }
                        }
                    }
                    Target::Repository(index) => {
                        if let Some(panel) = &mut app.clone_dialog {
                            panel.selected = index;
                            return Response::Key(KeyCode::Enter.into());
                        }
                    }
                    Target::Provider(index) => {
                        if let Some(chooser) = &mut app.chooser {
                            chooser.selected = index;
                            return Response::Key(KeyCode::Enter.into());
                        }
                    }
                    Target::ModelRow(index) => {
                        if let Some(panel) = &mut app.model_preferences
                            && panel.palette.is_none()
                            && !panel.removing
                            && panel.form.is_none()
                            && index <= panel.models.saved.len()
                        {
                            panel.selected = index;
                            panel.notice.clear();
                        }
                    }
                    Target::PaletteField(field) => {
                        if let Some(panel) = &mut app.model_preferences {
                            panel.focus_color(Some(field));
                        }
                    }
                    Target::ModelField(field, offset) => {
                        if let Some(panel) = &mut app.model_preferences
                            && let Some(form) = &mut panel.form
                            && let Some(value) = form.values.get(field)
                        {
                            form.field = field;
                            form.caret = offset
                                .saturating_add(usize::from(pos.x - area.x))
                                .min(value.len());
                            panel.notice.clear();
                        }
                    }
                    Target::Picker(index) => {
                        if let Some(picker) = &mut app.picker {
                            picker.selected = index;
                            picker.typed.clear();
                            return Response::Key(KeyCode::Enter.into());
                        }
                    }
                    Target::Menu(column) => {
                        let close = app.menu.as_ref().is_some_and(|m| m.column == column);
                        app.menu = (!close).then_some(super::menu::Menu { column, row: 0 });
                        app.notice.clear();
                    }
                    Target::MenuItem(row) => {
                        if let Some(menu) = &mut app.menu {
                            menu.row = row;
                            return Response::Key(KeyCode::Enter.into());
                        }
                    }
                }
                return Response::Redraw;
            }
            ScrollUp | ScrollDown | ScrollLeft | ScrollRight if self.drag.is_none() => {
                return Self::wheel(app, event, hit);
            }
            Drag(MouseButton::Left) | Up(MouseButton::Left) => {
                return self.resize(app, pos, matches!(event.kind, Up(_)));
            }
            _ => {}
        }
        Response::Ignore
    }

    fn resize(&mut self, app: &mut App, pos: Position, released: bool) -> Response {
        let Some(drag) = self.drag else {
            return Response::Ignore;
        };
        let columns = drag.bounds.width;
        let desired = pos
            .x
            .saturating_sub(drag.bounds.x)
            .saturating_add(drag.offset);
        let changed = match drag.kind {
            Divider::Commit => {
                let rows = drag.bounds.height;
                let desired = drag
                    .bounds
                    .bottom()
                    .saturating_sub(pos.y.saturating_add(drag.offset));
                app.set_commit_height(columns, rows, desired)
            }
            Divider::Files => {
                let before = app.sidebar_width(columns);
                if before != Some(desired) {
                    app.sidebar = Some(desired);
                    app.sidebar = app.sidebar_width(columns);
                }
                before != app.sidebar_width(columns)
            }
            Divider::Revisions => {
                let before = app.revision_width(columns);
                if before != Some(desired) {
                    app.old_width = Some(desired);
                    app.old_width = app.revision_width(columns);
                }
                before != app.revision_width(columns)
            }
        };
        if released {
            self.drag = None;
        }
        if released || changed {
            Response::Redraw
        } else {
            Response::Ignore
        }
    }

    fn hover(&mut self, app: &App, pos: Position, hit: Option<(Rect, Target)>) -> Response {
        // Motion with no button down also recovers from a lost release.
        let released = self.drag.take().is_some();
        let next = match hit {
            None | Some((_, Target::Patch | Target::History(_, None))) => None,
            Some((_, Target::Caret(..))) if app.composing => None,
            Some((rows, Target::Files(top))) => {
                let index = top + usize::from(pos.y - rows.y);
                if index >= app.visible.len() {
                    None
                } else if (1..=3).contains(&(pos.x - rows.x)) {
                    Some(Rect::new(rows.x + 1, pos.y, 3.min(rows.width - 1), 1))
                } else {
                    Some(Rect {
                        y: pos.y,
                        height: 1,
                        ..rows
                    })
                }
            }
            Some((area, _)) => Some(area),
        };
        if !released && next == self.hover {
            return Response::Ignore;
        }
        self.hover = next;
        Response::Redraw
    }

    fn wheel(app: &mut App, event: MouseEvent, hit: Option<(Rect, Target)>) -> Response {
        use MouseEventKind::*;
        let back = matches!(event.kind, ScrollUp | ScrollLeft);
        let horizontal = matches!(event.kind, ScrollLeft | ScrollRight)
            || event.modifiers.contains(KeyModifiers::SHIFT);
        if let Some(panel) = &app.model_preferences {
            if horizontal || panel.form.is_some() || panel.removing {
                return Response::Ignore;
            }
            return Response::Key(if back { KeyCode::Up } else { KeyCode::Down }.into());
        }
        if let Some(view) = &mut app.history {
            let Some((_, Target::History(pane, _))) = hit else {
                return Response::Ignore;
            };
            if view.focus != pane {
                view.focus = pane;
                view.pan = 0;
            }
        }
        if app.review.is_some() || matches!(hit, Some((_, Target::Patch | Target::CheckLine(..)))) {
            if app.review.is_none() {
                app.focus_patch = true;
                if !horizontal {
                    app.scroll = app
                        .scroll
                        .saturating_add_signed(if back { -3 } else { 3 })
                        .min(app.rows.len().saturating_sub(1));
                    return Response::Redraw;
                }
            }
            if horizontal {
                return Response::Key(if back { KeyCode::Left } else { KeyCode::Right }.into());
            }
        }
        if horizontal {
            return Response::Ignore;
        }
        if let Some((area, Target::Files(top))) = hit {
            app.focus_patch = false;
            let by = if back { -3 } else { 3 };
            let last = app.visible.len().saturating_sub(1);
            app.file_top = top
                .saturating_add_signed(by)
                .min(app.visible.len().saturating_sub(area.height.into()));
            if app.selected.saturating_add_signed(by).min(last) != app.selected {
                return Response::Move(by);
            }
            return Response::Redraw;
        }
        let list = app.menu.is_some()
            || app.review.is_some()
            || app.chooser.is_some()
            || app.picker.as_ref().is_some_and(|p| p.typed.is_empty())
            || app
                .clone_dialog
                .as_ref()
                .is_some_and(|p| p.source.is_none() || p.target.is_some() && p.job.is_none())
            || app
                .accounts
                .as_ref()
                .is_some_and(|p| p.pending.is_none() && p.enterprise.is_none());
        if list {
            return Response::Key(if back { KeyCode::Up } else { KeyCode::Down }.into());
        }
        Response::Ignore
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::Action, git::status::parse_status, ui::render_with_mouse};
    use MouseEventKind::*;
    use ratatui::{Terminal, backend::TestBackend, style::Modifier};

    fn send(
        app: &mut App,
        mouse: &mut Mouse,
        kind: MouseEventKind,
        column: u16,
        row: u16,
    ) -> Response {
        let mut terminal = Terminal::new(TestBackend::new(100, 18)).unwrap();
        terminal
            .draw(|frame| render_with_mouse(frame, app, mouse))
            .unwrap();
        mouse.event(
            app,
            MouseEvent {
                kind,
                column,
                row,
                modifiers: KeyModifiers::NONE,
            },
        )
    }

    #[test]
    fn model_preferences_wheel_navigates_the_list_only() {
        let mut app = App::default();
        let mut mouse = Mouse::default();
        app.model_preferences = Some(Default::default());
        for (kind, code) in [(ScrollUp, KeyCode::Up), (ScrollDown, KeyCode::Down)] {
            assert!(
                matches!(send(&mut app,&mut mouse,kind,5,6),Response::Key(key) if key.code == code)
            );
        }
        app.chooser = Some(Default::default());
        app.model_preferences.as_mut().unwrap().form = Some(Default::default());
        assert!(matches!(
            send(&mut app, &mut mouse, ScrollDown, 5, 6),
            Response::Ignore
        ));
        let panel = app.model_preferences.as_mut().unwrap();
        panel.form = None;
        panel.removing = true;
        assert!(matches!(
            send(&mut app, &mut mouse, ScrollUp, 5, 6),
            Response::Ignore
        ));
        app.model_preferences.as_mut().unwrap().removing = false;
        assert!(matches!(
            send(&mut app, &mut mouse, ScrollLeft, 5, 6),
            Response::Ignore
        ));
        assert_eq!(app.chooser.unwrap().selected, 0);
    }

    #[test]
    fn model_row_click_only_selects_and_field_clicks_include_horizontal_scroll() {
        use crate::app::{ModelForm, ModelPreferences};
        let mut app = App::default();
        let mut prefs = ModelPreferences::default();
        prefs.models.saved.push(crate::ai::models::Model {
            id: "custom".into(),
            ..Default::default()
        });
        app.model_preferences = Some(prefs);
        let click = |app: &mut App, target, x| {
            let mut mouse = Mouse::default();
            mouse.regions.push((Rect::new(8, 4, 40, 1), target));
            mouse.event(
                app,
                MouseEvent {
                    kind: Down(MouseButton::Left),
                    column: x,
                    row: 4,
                    modifiers: KeyModifiers::NONE,
                },
            )
        };
        assert!(matches!(
            click(&mut app, Target::ModelRow(1), 10),
            Response::Redraw
        ));
        let panel = app.model_preferences.as_mut().unwrap();
        assert_eq!(panel.selected, 1);
        assert_eq!(panel.models.preferred, None);
        panel.form = Some(ModelForm {
            values: [
                String::new(),
                "https://localhost:1234/v1".into(),
                String::new(),
            ],
            ..Default::default()
        });
        click(&mut app, Target::ModelField(1, 5), 12);
        let form = app
            .model_preferences
            .as_ref()
            .unwrap()
            .form
            .as_ref()
            .unwrap();
        assert_eq!((form.field, form.caret), (1, 9));
        click(&mut app, Target::ModelField(2, 0), 18);
        let form = app
            .model_preferences
            .as_ref()
            .unwrap()
            .form
            .as_ref()
            .unwrap();
        assert_eq!((form.field, form.caret), (2, 0));
    }

    #[test]
    fn commit_divider_drags_in_changes_without_activating_draft_or_file_actions() {
        let mut app = App::default();
        app.update(Action::Refresh(
            parse_status(b"# branch.head main\0# branch.oid abc\0? example\0").unwrap(),
        ));
        app.draft = "Summary\n\nFirst\nSecond\nThird".into();
        let mut mouse = Mouse::default();
        let left = MouseButton::Left;
        send(&mut app, &mut mouse, Down(left), 32, 10);
        assert!(matches!(mouse.drag, Some(drag) if drag.kind == Divider::Commit));
        send(&mut app, &mut mouse, Drag(left), 40, 8);
        send(&mut app, &mut mouse, Up(left), 40, 8);
        assert_eq!(app.commit_rows, Some(8));
        assert!(!app.composing && !app.checked);
        assert!(matches!(send(&mut app, &mut mouse, Down(left), 6, 8),
                         Response::Key(k) if k.code == KeyCode::Char(' ')));
        send(&mut app, &mut mouse, Down(left), 25, 9);
        assert!(mouse.drag.is_some());
        let mut t = Terminal::new(TestBackend::new(34, 16)).unwrap();
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        assert!(mouse.drag.is_none());
        assert_eq!(t.backend().buffer()[(31, 8)].symbol(), "▼");
        send(&mut app, &mut mouse, Up(left), 20, 3);
        assert_eq!(app.commit_rows, Some(8));
        send(&mut app, &mut mouse, Down(left), 4, 14);
        assert!(app.composing && app.draft_field == DraftField::Description);
        send(&mut app, &mut mouse, Down(left), 32, 8);
        assert!(mouse.drag.is_none());
        assert_eq!(app.draft, "Summary\n\nFirst\nSecond\nThird");
    }

    #[test]
    fn dragging_above_a_short_window_does_not_shrink_the_preferred_commit_panel() {
        let mut app = App::default();
        app.status = Some(parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
        app.commit_rows = Some(12);
        let mut mouse = Mouse::default();
        let left = MouseButton::Left;
        send(&mut app, &mut mouse, Down(left), 32, 8);
        assert!(mouse.drag.is_some());
        send(&mut app, &mut mouse, Up(left), 32, 1);
        assert_eq!(app.commit_height(35, 20), Some(12));
    }

    #[test]
    fn commit_drag_tracks_the_grabbed_row_and_clamps_both_ends() {
        for row in [16, 17] {
            let mut app = App::default();
            let mut mouse = Mouse::default();
            mouse.regions.push((
                Rect::new(0, 16, 39, 2),
                Target::Divider(Divider::Commit, Rect::new(0, 3, 39, 20)),
            ));
            let mut send = |app: &mut App, kind, column, row| {
                mouse.event(
                    app,
                    MouseEvent {
                        kind,
                        column,
                        row,
                        modifiers: KeyModifiers::NONE,
                    },
                )
            };
            let left = MouseButton::Left;
            assert!(matches!(
                send(&mut app, Down(left), 35, row),
                Response::Redraw
            ));
            assert!(matches!(
                send(&mut app, Drag(left), 1, row),
                Response::Ignore
            ));
            assert_eq!(app.commit_rows, None);
            assert!(matches!(
                send(&mut app, Drag(left), 60, row - 3),
                Response::Redraw
            ));
            assert_eq!(app.commit_rows, Some(9));
            send(&mut app, Drag(left), 10, 0);
            assert_eq!(app.commit_rows, Some(15));
            assert!(matches!(
                send(&mut app, Drag(left), 10, 0),
                Response::Ignore
            ));
            send(&mut app, Up(left), 10, 23);
            assert_eq!(app.commit_rows, Some(5));
            assert!(mouse.drag.is_none());
            assert_eq!((app.sidebar, app.old_width), (None, None));
        }
    }

    #[test]
    fn divider_drag_only_redraws_on_a_width_change_or_release() {
        let mut app = App::default();
        let mut mouse = Mouse::default();
        app.status = Some(parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
        for (split, start, edge) in [(false, 35, 99), (true, 50, 0)] {
            app.split = split;
            app.accessible = split;
            app.focus_patch = split;
            let left = MouseButton::Left;
            let mut drag = |kind, x, y| send(&mut app, &mut mouse, kind, x, y);
            assert!(matches!(drag(Down(left), start, 8), Response::Redraw));
            assert!(matches!(drag(Drag(left), start, 9), Response::Ignore));
            assert!(matches!(drag(Drag(left), edge, 9), Response::Redraw));
            assert!(matches!(drag(Drag(left), edge, 7), Response::Ignore));
            assert!(matches!(drag(Up(left), edge, 7), Response::Redraw));
            assert!(mouse.drag.is_none());
        }
    }

    #[test]
    fn file_pane_shortcuts_check_a_file_and_clear_the_filter_safely() {
        let mut app = App::default();
        let mut mouse = Mouse::default();
        app.update(Action::Refresh(
            parse_status(b"# branch.head main\0# branch.oid abc\0? a\0? b\0").unwrap(),
        ));
        let left = Down(MouseButton::Left);
        let response = send(&mut app, &mut mouse, left, 6, 10);
        assert!(matches!(response,Response::Key(k) if k.code==KeyCode::Char(' ')));
        super::super::workflow_key(&mut app, KeyCode::Char(' ').into());
        app.update(Action::Filter("b".into()));
        assert!(matches!(send(&mut app,&mut mouse,left,6,10),
                         Response::Key(k) if k.code==KeyCode::Esc));
        assert_eq!(app.marked, ["a".into()].into());
    }

    #[test]
    fn hovering_highlights_targets_without_activating_or_repainting_each_cell() {
        let mut app = App::default();
        let mut mouse = Mouse::default();
        app.update(Action::Refresh(
            parse_status(b"# branch.head main\0# branch.oid abc\0? a\0? b\0").unwrap(),
        ));
        assert!(matches!(
            send(&mut app, &mut mouse, Moved, 2, 0),
            Response::Redraw
        ));
        assert!(matches!(
            send(&mut app, &mut mouse, Moved, 3, 0),
            Response::Ignore
        ));
        assert!(app.menu.is_none());
        let mut t = Terminal::new(TestBackend::new(100, 18)).unwrap();
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let bar = t.backend().buffer();
        assert!(!bar[(2, 0)].modifier.contains(Modifier::UNDERLINED));
        assert_ne!(bar[(2, 0)].bg, bar[(7, 0)].bg);
        let highlight = bar[(2, 0)].bg;
        assert!(matches!(
            send(&mut app, &mut mouse, Moved, 3, 5),
            Response::Redraw
        ));
        assert!(app.marked.is_empty() && app.selected == 0);
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let files = t.backend().buffer();
        assert_eq!(files[(2, 0)].bg, files[(7, 0)].bg);
        for x in 2..=4 {
            assert_eq!(files[(x, 5)].bg, highlight);
            assert!(!files[(x, 5)].modifier.contains(Modifier::UNDERLINED));
        }
        assert_ne!(files[(5, 5)].bg, highlight);
        assert!(matches!(
            send(&mut app, &mut mouse, Moved, 54, 5),
            Response::Redraw
        ));
        assert!(matches!(
            send(&mut app, &mut mouse, Moved, 54, 7),
            Response::Ignore
        ));
        assert!(!app.focus_patch);
        send(&mut app, &mut mouse, Down(MouseButton::Left), 35, 4);
        send(&mut app, &mut mouse, Moved, 72, 4);
        send(&mut app, &mut mouse, Drag(MouseButton::Left), 73, 5);
        assert_eq!(app.sidebar, None);
    }

    #[test]
    fn menu_hover_keeps_keyboard_selection_and_disabled_items_distinct() {
        let mut app = App::default();
        app.menu = Some(Default::default());
        let mut mouse = Mouse::default();
        let mut t = Terminal::new(TestBackend::new(100, 18)).unwrap();
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let before = t.backend().buffer().clone();
        // File menu on Welcome. Open has focus, Clone is enabled and Recent is disabled.
        for (x, y) in [(4, 3), (4, 4), (2, 17)] {
            send(&mut app, &mut mouse, Moved, x, y);
            t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
            let after = t.backend().buffer();
            assert_eq!(after[(4, 2)], before[(4, 2)]);
            assert_eq!(after[(4, 4)], before[(4, 4)]);
            if y != 4 {
                let cell = &after[(x, y)];
                assert!(!cell.modifier.contains(Modifier::UNDERLINED));
                assert_ne!(cell.bg, before[(x, y)].bg);
                assert_ne!(cell.bg, after[(4, 2)].bg);
            }
        }
        assert_eq!(app.menu.as_ref().unwrap().row, 0);
    }

    #[test]
    fn plain_hover_uses_reverse_video_without_underlining() {
        let mut app = App::default();
        app.plain = true;
        let mut mouse = Mouse::default();
        let mut t = Terminal::new(TestBackend::new(100, 18)).unwrap();
        for (x, y) in [(2, 0), (4, 3)] {
            send(&mut app, &mut mouse, Moved, x, y);
            t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
            let modifiers = t.backend().buffer()[(x, y)].modifier;
            assert!(!modifiers.contains(Modifier::UNDERLINED));
            assert!(modifiers.contains(Modifier::REVERSED));
            app.menu = Some(Default::default());
        }
    }

    #[test]
    fn confirmation_hover_keeps_the_warning_distinct_from_a_press() {
        use crate::workflow::{Review, Step};
        let mut app = App::default();
        app.review = Some(Review {
            root: "/work".into(),
            status: parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap(),
            title: "ignore".into(),
            body: "Ignore a generated path".into(),
            steps: vec![Step::Ignore("build/".into())],
            guard: vec![],
        });
        let mut mouse = Mouse::default();
        let mut t = Terminal::new(TestBackend::new(100, 18)).unwrap();
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let warning = t.backend().buffer()[(95, 17)].clone();
        send(&mut app, &mut mouse, Moved, 95, 17);
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let hover = &t.backend().buffer()[(95, 17)];
        assert!(
            !hover
                .modifier
                .intersects(Modifier::UNDERLINED | Modifier::REVERSED)
        );
        assert_eq!(hover.bg, warning.bg);
        assert_ne!(hover.fg, warning.fg);
        assert!(mouse.pressed.is_none());
        send(&mut app, &mut mouse, Down(MouseButton::Left), 95, 17);
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        assert!(
            t.backend().buffer()[(95, 17)]
                .modifier
                .contains(Modifier::REVERSED)
        );
        assert!(app.review.is_some());
    }

    #[test]
    fn sidebar_commit_previews_open_the_selected_field() {
        let mut app = App::default();
        app.status = Some(parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
        let mut mouse = Mouse::default();
        for draft in ["", "Summary only", "Title\n\nBody"] {
            app.draft = draft.into();
            for (y, field, end) in [
                (13, DraftField::Summary, app.draft_fields().0.len()),
                (14, DraftField::Description, draft.len()),
            ] {
                send(&mut app, &mut mouse, Down(MouseButton::Left), 4, y);
                assert!(app.composing);
                assert_eq!((app.draft_field, app.caret), (field, end));
                super::super::workflow_key(&mut app, KeyCode::Esc.into());
                assert_eq!(app.draft, draft);
            }
        }
    }

    #[test]
    fn a_commit_click_can_focus_either_empty_field_and_preserves_an_open_amend() {
        use crate::app::DraftField::{Description, Summary};
        let mut app = App::default();
        let mut mouse = Mouse::default();
        app.amend = true;
        for (field, amend) in [(Description, false), (Summary, true)] {
            mouse
                .regions
                .push((Rect::new(0, 4, 30, 1), Target::Caret(field, 0)));
            let response = mouse.event(
                &mut app,
                MouseEvent {
                    kind: Down(MouseButton::Left),
                    column: 1,
                    row: 4,
                    modifiers: KeyModifiers::NONE,
                },
            );
            assert!(matches!(response, Response::Redraw));
            assert!(app.composing && app.draft.is_empty());
            assert_eq!((app.draft_field, app.caret, app.amend), (field, 0, amend));
            app.amend = true;
        }
    }

    #[test]
    fn draft_clicks_map_terminal_cells_to_utf8_offsets_in_visible_lines() {
        let mut app = App::default();
        app.status = Some(parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
        app.composing = true;
        app.draft = "a雪e\u{301}b\n\nxyz\tend".into();
        app.caret = app.draft.len();
        let mut mouse = Mouse::default();
        for (x, y, expected) in [
            (3, 4, 1), // Second cell of the wide character.
            (4, 4, 4), // Base and combining mark share a single cell.
            (5, 4, 7),
            (75, 4, 8),
            (1, 5, 8), // Summary's bottom border.
            (2, 7, 11),
            (6, 7, 14), // Tab displayed as the two printable characters "\\t".
        ] {
            send(&mut app, &mut mouse, Down(MouseButton::Left), x, y);
            assert_eq!(app.caret, expected, "{x}, {y}");
            assert_eq!(app.draft_field == DraftField::Summary, y < 6);
        }
        app.draft = format!("{}{}", "previous\n".repeat(26), "a".repeat(110));
        app.caret = app.draft.len();
        send(&mut app, &mut mouse, Down(MouseButton::Left), 2, 15);
        assert!(app.draft.len() - app.caret < 15);
        assert!(app.draft.len() - app.caret > 5);
        super::super::workflow_key(&mut app, KeyCode::Char('Z').into());
        assert_eq!(app.draft.as_bytes()[app.caret - 1], b'Z');
    }

    #[test]
    fn header_controls_use_display_columns_and_stay_inactive_in_the_editor() {
        let mut app = App::default();
        app.status = Some(parse_status(b"# branch.head topic\0# branch.oid abc\0").unwrap());
        app.root = "/work/雪屋".into();
        let mut mouse = Mouse::default();
        let click =
            |a: &mut App, m: &mut Mouse, x, y| match send(a, m, Down(MouseButton::Left), x, y) {
                Response::Key(k) => Some(k.code),
                _ => None,
            };
        assert_eq!(click(&mut app, &mut mouse, 4, 1), Some(KeyCode::Char('o')));
        assert_eq!(click(&mut app, &mut mouse, 11, 1), Some(KeyCode::Char('b')));
        assert_eq!(click(&mut app, &mut mouse, 39, 2), Some(KeyCode::Char('o')));
        assert_eq!(click(&mut app, &mut mouse, 24, 2), Some(KeyCode::Char('h')));
        app.composing = true;
        assert_eq!(click(&mut app, &mut mouse, 4, 1), None);
        assert_eq!(click(&mut app, &mut mouse, 11, 1), None);
        assert_eq!(click(&mut app, &mut mouse, 24, 2), None);
    }

    #[test]
    fn wrapped_and_panned_recent_rows_follow_their_source_index() {
        let mut app = App::default();
        let mut mouse = Mouse::default();
        let status = parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap();
        app.review = Some(crate::workflow::Review {
            title: "repos".into(),
            status,
            root: "/work".into(),
            steps: vec![],
            guard: vec![],
            body: format!("010101 first\n222222 {}\n333333 third", "w".repeat(130)),
        });
        app.page = 1;
        let choose = |app: &mut App, mouse: &mut Mouse, y| match send(
            app,
            mouse,
            Down(MouseButton::Left),
            5,
            y,
        ) {
            Response::Key(k) if k.code == KeyCode::Enter => app.page,
            _ => usize::MAX,
        };
        let mut t = Terminal::new(TestBackend::new(100, 18)).unwrap();
        t.draw(|frame| crate::ui::render(frame, &app)).unwrap();
        let third = (4..16)
            .find(|&y| t.backend().buffer()[(1, y)].symbol() == "3")
            .unwrap();
        assert!(third > 5);
        assert_eq!(choose(&mut app, &mut mouse, third - 1), 1);
        assert_eq!(choose(&mut app, &mut mouse, third), 2);
        app.page = 1;
        app.review_pan = 16;
        assert_eq!(choose(&mut app, &mut mouse, 5), 2);
        app.review.as_mut().unwrap().title = "discard".into();
        assert_eq!(choose(&mut app, &mut mouse, 4), usize::MAX);
    }

    #[test]
    fn compact_welcome_bar_only_binds_complete_shortcuts() {
        let mut app = App::default();
        let mut mouse = Mouse::default();
        for width in [34, 32, 26, 18] {
            let mut t = Terminal::new(TestBackend::new(width, 10)).unwrap();
            t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
            let bar: String = (0..width)
                .map(|x| t.backend().buffer()[(x, 0)].symbol())
                .collect();
            let click = |column| MouseEvent {
                kind: Down(MouseButton::Left),
                column,
                row: 0,
                modifiers: KeyModifiers::NONE,
            };
            for (label, key, visible) in [
                ("F10", 'm', true),
                ("o Open", 'o', width >= 26),
                ("A Accounts", 'A', width >= 32),
            ] {
                assert_eq!(bar.contains(label), visible, "{bar}");
                if let Some(x) = bar.find(label) {
                    assert!(
                        matches!(mouse.event(&mut app, click(x as u16)), Response::Key(k) if k.code == KeyCode::Char(key))
                    );
                }
            }
            if width < 32 {
                assert!(matches!(
                    mouse.event(&mut app, click(width - 1)),
                    Response::Ignore
                ));
            }
        }
    }

    #[test]
    fn first_launch_action_labels_use_their_displayed_shortcuts() {
        let mut app = App::default();
        let mut mouse = Mouse::default();
        for (width, height) in [(100, 22), (34, 10)] {
            let mut t = Terminal::new(TestBackend::new(width, height)).unwrap();
            t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
            for (label, key) in [
                ("Open repository", 'o'),
                ("Clone repository", 'l'),
                ("GitHub accounts", 'A'),
                ("Preferences", 'p'),
            ] {
                let (column, row) = (1..height - 1)
                    .find_map(|y| {
                        let line: String = (0..width)
                            .map(|x| t.backend().buffer()[(x, y)].symbol())
                            .collect();
                        line.find(label)
                            .map(|i| (line[..i].chars().count() as u16, y))
                    })
                    .unwrap_or_else(|| panic!("Missing {label} at {width}×{height}"));
                let event = MouseEvent {
                    kind: Down(MouseButton::Left),
                    column,
                    row,
                    modifiers: KeyModifiers::NONE,
                };
                assert!(
                    matches!(mouse.event(&mut app, event), Response::Key(k) if k.code == KeyCode::Char(key))
                );
            }
        }
    }

    #[test]
    fn welcome_buttons_and_wrapped_paths_open_the_visible_choice() {
        use crate::app::Saved;
        let mut app = App::default();
        app.recent.push(Saved {
            path: format!("/{}", "a".repeat(140)).into(),
            ..Saved::default()
        });
        app.recent.push(Saved {
            path: "/work/test".into(),
            ..Saved::default()
        });
        let mut mouse = Mouse::default();
        let click =
            |app: &mut App, m: &mut Mouse, y| match send(app, m, Down(MouseButton::Left), 49, y) {
                Response::Key(k) => Some(k.code),
                _ => None,
            };
        // At 100×18 the compact actions start at row 4. The first path
        // spans rows 13 and 14, both of which should open the same entry.
        assert_eq!(click(&mut app, &mut mouse, 4), Some(KeyCode::Char('o')));
        assert_eq!(click(&mut app, &mut mouse, 5), Some(KeyCode::Char('l')));
        assert_eq!(click(&mut app, &mut mouse, 6), Some(KeyCode::Char('A')));
        assert_eq!(click(&mut app, &mut mouse, 7), Some(KeyCode::Char('p')));
        assert_eq!(click(&mut app, &mut mouse, 13), Some(KeyCode::Enter));
        assert_eq!(app.command.take().as_deref(), Some("open 1"));
        assert_eq!(click(&mut app, &mut mouse, 14), Some(KeyCode::Enter));
        assert_eq!(app.command.take().as_deref(), Some("open 1"));
        assert_eq!(click(&mut app, &mut mouse, 15), Some(KeyCode::Enter));
        assert_eq!(app.command.take().as_deref(), Some("open 2"));
    }

    #[test]
    fn resizing_cancels_pointer_gestures_and_hides_clipped_confirmations() {
        use crate::workflow::{Review, Step};
        let mut app = App::default();
        let mut mouse = Mouse::default();
        let status = parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap();
        app.status = Some(status.clone());
        let draw = |app: &App, mouse: &mut Mouse, w, h| {
            let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
            t.draw(|frame| render_with_mouse(frame, app, mouse))
                .unwrap();
        };
        let left = MouseButton::Left;
        send(&mut app, &mut mouse, Down(left), 35, 7);
        assert!(mouse.drag.is_some());
        draw(&app, &mut mouse, 77, 12);
        assert!(mouse.drag.is_none());
        send(&mut app, &mut mouse, Up(left), 43, 8);
        assert_eq!(app.sidebar, None);
        app.review = Some(Review {
            root: "/work".into(),
            status,
            title: "ignore".into(),
            body: "Ignore a generated path".into(),
            steps: vec![Step::Ignore("build/".into())],
            guard: vec![],
        });
        send(&mut app, &mut mouse, Down(left), 95, 17);
        assert!(mouse.pressed.is_some());
        for (width, height) in [
            (99, 18),
            (40, 8),
            (39, 8),
            (40, 7),
            (10, 2),
            (1, 1),
            (100, 18),
        ] {
            draw(&app, &mut mouse, width, height);
            assert!(mouse.pressed.is_none());
            let confirm = mouse
                .regions
                .iter()
                .find(|(_, action)| *action == Target::Control('y'));
            assert_eq!(confirm.is_some(), width >= 40 && height >= 8);
            if let Some((rect, _)) = confirm {
                assert_eq!((rect.right(), rect.bottom()), (width, height));
            }
        }
        assert!(matches!(
            send(&mut app, &mut mouse, Up(left), 95, 17),
            Response::Ignore
        ));
        assert!(app.review.is_some());
    }

    #[test]
    fn confirming_requires_down_and_up_inside_the_same_button() {
        let mut app = App::default();
        let mut mouse = Mouse::default();
        mouse
            .regions
            .push((Rect::new(80, 17, 20, 1), Target::Control('y')));
        let mut confirm = |kind, column| {
            let event = MouseEvent {
                kind,
                column,
                row: 17,
                modifiers: KeyModifiers::NONE,
            };
            matches!(mouse.event(&mut app, event), Response::Key(k)
                if k == KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL))
        };
        let left = MouseButton::Left;
        assert!(!confirm(Up(left), 82));
        assert!(!confirm(Down(left), 82));
        assert!(!confirm(Up(left), 40));
        assert!(!confirm(Down(left), 82));
        assert!(!confirm(Drag(left), 79));
        assert!(!confirm(Up(left), 82));
        assert!(!confirm(Down(left), 82));
        assert!(confirm(Up(left), 85));
        assert!(!confirm(Up(left), 85));
    }

    #[test]
    fn footer_only_dispatches_visible_static_controls_for_the_active_dialog() {
        use KeyCode::{Char, Esc};
        let mut app = App::default();
        app.status = Some(parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
        let mut mouse = Mouse::default();
        let click = |a: &mut App, m: &mut Mouse, x| match send(a, m, Down(MouseButton::Left), x, 17)
        {
            Response::Key(k) => Some(k),
            _ => None,
        };
        assert_eq!(click(&mut app, &mut mouse, 22), Some(Char(' ').into()));
        assert_eq!(click(&mut app, &mut mouse, 32), Some(Char('c').into()));
        assert_eq!(
            click(&mut app, &mut mouse, 49),
            Some(KeyEvent::new(Char('a'), KeyModifiers::CONTROL))
        );
        app.composing = true;
        assert_eq!(click(&mut app, &mut mouse, 2), Some(Esc.into()));
        assert_eq!(
            click(&mut app, &mut mouse, 17),
            Some(KeyEvent::new(Char('s'), KeyModifiers::CONTROL))
        );
        app.notice = "Ctrl-Y confirm  Ctrl-G AI".into();
        assert_eq!(click(&mut app, &mut mouse, 26), None);
        assert_eq!(click(&mut app, &mut mouse, 46), None);
        app.composing = false;
        app.command = Some("Ctrl-Y confirm".into());
        assert_eq!(click(&mut app, &mut mouse, 4), None);
    }

    #[test]
    fn patch_checkboxes_target_original_rows_in_both_diff_styles_and_split_panes() {
        use crate::app::DiffStyle;
        use std::path::Path;
        let mut app = App::default();
        let req = app
            .update(Action::Refresh(
                parse_status(b"# branch.head main\0# branch.oid abc\0? file\0").unwrap(),
            ))
            .unwrap();
        let patch = "--- a/file\n+++ b/file\n@@ -1 +1,2 @@\n-old\n+new\n+extra\n same\n";
        app.update(Action::Loaded(req, Ok(patch.into())));
        let mut mouse = Mouse::default();
        let path = Path::new("file");
        let click = Down(MouseButton::Left);
        send(&mut app, &mut mouse, click, 37, 5);
        assert!(!app.checked);
        send(&mut app, &mut mouse, click, 37, 7);
        assert!(app.checked && app.focus_patch);
        assert_eq!(app.partial[path].rows, [3].into());
        assert_eq!(app.scroll, 0);
        app.diff_style = DiffStyle::Color;
        app.split = true;
        app.accessible = true;
        send(&mut app, &mut mouse, click, 52, 7);
        assert_eq!(app.partial[path].rows, [3, 4].into());
        send(&mut app, &mut mouse, click, 2, 8);
        assert_eq!(app.partial[path].rows, [3, 4].into());
        send(&mut app, &mut mouse, click, 2, 6);
        assert_eq!(app.partial[path].rows, [3, 4, 5].into());
        send(&mut app, &mut mouse, click, 52, 6);
        assert!(app.partial.is_empty() && app.marked.is_empty());
        send(&mut app, &mut mouse, ScrollDown, 52, 7);
        assert_eq!(app.scroll, 3);
        send(&mut app, &mut mouse, click, 52, 5);
        assert_eq!(app.partial[path].rows, [5].into());
        app.command = Some(String::new());
        send(&mut app, &mut mouse, click, 52, 5);
        assert_eq!(app.partial[path].rows, [5].into());
    }

    #[test]
    fn wheel_uses_the_pane_under_the_pointer_and_respects_overlays() {
        let mut app = App::default();
        let mut mouse = Mouse::default();
        let mut status = String::from("# branch.head main\0# branch.oid abc\0");
        for row in 0..22 {
            status.push_str(&format!("? item-{row}\0"));
        }
        let request = app
            .update(Action::Refresh(parse_status(status.as_bytes()).unwrap()))
            .unwrap();
        app.update(Action::Loaded(request, Ok("a\nb\nc\nd\ne\n".into())));
        send(&mut app, &mut mouse, ScrollDown, 73, 8);
        assert!(app.focus_patch);
        assert_eq!(app.scroll, 3);
        assert_eq!(app.selected, 0);
        send(&mut app, &mut mouse, ScrollDown, 73, 8);
        assert_eq!(app.scroll, 4);
        send(&mut app, &mut mouse, ScrollUp, 73, 8);
        assert_eq!(app.scroll, 1);
        let outcome = send(&mut app, &mut mouse, ScrollDown, 12, 6);
        assert!(matches!(outcome, Response::Move(3)));
        app.update(Action::Move(3));
        assert!(!app.focus_patch);
        assert_eq!(app.file_top, 3);
        send(&mut app, &mut mouse, Down(MouseButton::Left), 3, 4);
        assert_eq!(app.marked, ["item-3".into()].into());
        app.command = Some("discard".into());
        assert!(matches!(
            send(&mut app, &mut mouse, ScrollDown, 12, 6),
            Response::Ignore
        ));
        assert_eq!(app.file_top, 3);
    }
}
