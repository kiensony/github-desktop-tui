use crate::app::palette::PaletteSettings;
use ratatui::{
    buffer::Buffer,
    style::{Color, Style},
    text::Line,
    widgets::{Block, BorderType},
};

// Reserve the last eight indexed colors as internal roles in COLOR_LABELS order.
// Resolve them before presenting the frame, leaving literal RGB pixels, samples
// and diff colors intact even when they happen to match a built-in swatch.
const FIRST: u8 = 248;
const PANEL: Color = Color::Indexed(FIRST);
const TOOLBAR: Color = Color::Indexed(FIRST + 1);
pub(super) const TEXT: Color = Color::Indexed(FIRST + 2);
pub(super) const MUTED: Color = Color::Indexed(FIRST + 3);
pub(super) const ACCENT: Color = Color::Indexed(FIRST + 4);
const SELECTION: Color = Color::Indexed(FIRST + 5);
const HOVER: Color = Color::Indexed(FIRST + 6);
pub(super) const OUTLINE: Color = Color::Indexed(FIRST + 7);
pub(super) const SURFACE: Style = Style::new().fg(TEXT).bg(PANEL);
pub(super) const BAR: Style = Style::new().fg(TEXT).bg(TOOLBAR);
pub(super) const SELECTED: Style = Style::new().fg(TEXT).bg(SELECTION).bold();
pub(super) const HOVERED: Style = Style::new().fg(TEXT).bg(HOVER);

pub(super) fn apply(buffer: &mut Buffer, palette: PaletteSettings, plain: bool) {
    let colors = palette.swatches().map(Color::from);
    let resolve = |color| match color {
        _ if plain => Color::Reset,
        Color::Indexed(index) if index >= FIRST => colors[usize::from(index - FIRST)],
        other => other,
    };
    for cell in &mut buffer.content {
        cell.fg = resolve(cell.fg);
        cell.bg = resolve(cell.bg);
    }
}

/// A control shows its active value with the selection color. The other
/// options use the toolbar color and the same accent as keyboard shortcuts.
pub(super) fn control(active: bool) -> Style {
    if active { SELECTED } else { BAR.fg(ACCENT) }
}

/// Keep keyboard selection as wide as the mouse target, even for short names.
pub(super) fn selected_row(mut line: Line<'_>, width: u16) -> Line<'_> {
    let padding = usize::from(width).saturating_sub(line.width());
    line.push_span(" ".repeat(padding));
    line.style(SELECTED)
}

/// The frame owns the border and title. Patch and image contents keep their own colors.
pub(super) fn panel(focused: bool) -> Block<'static> {
    let border = if focused { ACCENT } else { OUTLINE };
    let title = if focused { ACCENT } else { MUTED };
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(SURFACE.fg(border))
        .title_style(SURFACE.fg(title).bold())
}
