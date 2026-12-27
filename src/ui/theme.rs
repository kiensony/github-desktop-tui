use ratatui::{
    style::{Color, Style},
    widgets::{Block, BorderType},
};

pub(super) const TEXT: Color = Color::Rgb(240, 246, 252);
pub(super) const MUTED: Color = Color::Rgb(153, 172, 195);
pub(super) const ACCENT: Color = Color::Rgb(130, 195, 255);
pub(super) const OUTLINE: Color = Color::Rgb(70, 88, 110);
pub(super) const SURFACE: Style = Style::new().fg(TEXT).bg(Color::Rgb(17, 24, 34));
pub(super) const BAR: Style = Style::new()
    .fg(Color::Rgb(201, 213, 226))
    .bg(Color::Rgb(24, 33, 46));
pub(super) const HOVER: Style = Style::new().fg(TEXT).bg(Color::Rgb(46, 69, 97));

/// The frame owns the border and title. Patch and image contents keep their own colors.
pub(super) fn panel(focused: bool) -> Block<'static> {
    let border = if focused { ACCENT } else { OUTLINE };
    let title = if focused { ACCENT } else { MUTED };
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(SURFACE.fg(border))
        .title_style(SURFACE.fg(title).bold())
}
