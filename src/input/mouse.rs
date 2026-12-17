use crate::app::App;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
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
}

pub enum Response {
    Ignore,
    Redraw,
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
                if let Some((area, Target::Divider)) = hit {
                    self.drag = Some(area.right() - 1 - pos.x);
                    return Response::Redraw;
                }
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
