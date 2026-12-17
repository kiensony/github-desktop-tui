use crate::app::App;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

/// Rebuilt from the last rendered frame. Later regions cover earlier ones.
#[derive(Default)]
pub struct Mouse {
    pub(crate) regions: Vec<(Rect, Target)>,
    pub(crate) viewport: Rect,
    /// Distance from the grabbed border cell to the start of the patch.
    pub(crate) drag: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Divider,
    Key(KeyCode),
    Control(char),
    Files(usize),
    Patch,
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
    pub fn event(&mut self, app: &mut App, event: MouseEvent) -> Response {
        use MouseEventKind::*;
        let pos = Position::new(event.column, event.row);
        let hit = self
            .regions
            .iter()
            .rev()
            .find(|(area, _)| area.contains(pos))
            .copied();
        match event.kind {
            Down(MouseButton::Left) => {
                self.drag = None;
                let Some((area, target)) = hit else {
                    return if app.menu.take().is_some() {
                        Response::Redraw
                    } else {
                        Response::Ignore
                    };
                };
                match target {
                    Target::Divider => self.drag = Some(area.right() - 1 - pos.x),
                    Target::Key(code) => return Response::Key(code.into()),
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
            ScrollUp | ScrollDown if app.menu.is_some() => {
                let code = if event.kind == ScrollUp {
                    KeyCode::Up
                } else {
                    KeyCode::Down
                };
                return Response::Key(code.into());
            }
            Drag(MouseButton::Left) | Up(MouseButton::Left) => {
                let Some(offset) = self.drag else {
                    return Response::Ignore;
                };
                let columns = self.viewport.width;
                if let Some(width) = app.sidebar_width(columns) {
                    let desired = pos.x.saturating_sub(self.viewport.x).saturating_add(offset);
                    if desired != width {
                        app.sidebar = Some(desired);
                        app.sidebar = app.sidebar_width(columns);
                    }
                }
                if matches!(event.kind, Up(_)) {
                    self.drag = None;
                }
                return Response::Redraw;
            }
            _ => {}
        }
        Response::Ignore
    }
}
