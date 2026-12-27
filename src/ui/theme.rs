use crate::app::palette::{PaletteSettings, Swatches};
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

#[test]
fn matching_custom_text_stays_readable_but_literal_samples_and_diff_colors_are_preserved() {
    use crate::app::palette::Palette;
    use ratatui::layout::Rect;
    for gray in [0, 120, 255] {
        let palette = PaletteSettings {
            selected: Palette::Custom,
            custom: Some([[gray; 3]; 8]),
        };
        let exact = Color::Rgb(gray, gray, gray);
        let mut buf = Buffer::empty(Rect::new(0, 0, 8, 1));
        let styles = [
            SURFACE,
            BAR.fg(MUTED),
            SURFACE.fg(ACCENT),
            SELECTED,
            HOVERED,
            SURFACE.fg(exact),
            SURFACE.fg(OUTLINE),
            super::ADDED,
        ];
        for (cell, style) in buf.content.iter_mut().zip(styles) {
            cell.set_style(style);
        }
        apply(&mut buf, palette, false);
        for cell in &buf.content[..5] {
            assert_eq!(cell.bg, exact);
            assert_eq!(
                cell.fg,
                if gray == 0 {
                    Color::Rgb(255, 255, 255)
                } else {
                    Color::Rgb(0, 0, 0)
                }
            );
        }
        assert_eq!(buf[(5, 0)].fg, exact);
        assert_eq!(buf[(6, 0)].fg, exact);
        assert_eq!(Some(buf[(7, 0)].bg), super::ADDED.bg);
        assert_eq!(Some(buf[(7, 0)].fg), super::ADDED.fg);
    }
    let mut buf = Buffer::empty(Rect::new(0, 0, 3, 1));
    for (cell, color) in buf
        .content
        .iter_mut()
        .zip([Color::Yellow, Color::Red, Color::Green])
    {
        cell.set_style(SURFACE.fg(color));
    }
    apply(
        &mut buf,
        PaletteSettings {
            selected: Palette::Paper,
            ..Default::default()
        },
        false,
    );
    assert!(
        buf.content
            .iter()
            .all(|c| matches!(c.fg, Color::Rgb(r,g,b) if r < 180 && g < 180 && b < 180))
    );
    assert_ne!(buf[(0, 0)].fg, buf[(1, 0)].fg);
    assert_ne!(buf[(1, 0)].fg, buf[(2, 0)].fg);
}

struct TextColors {
    text: Color,
    muted: Color,
    accent: Color,
    warning: Color,
    error: Color,
    success: Color,
}

/// Compute contrast once per background. Keep the configured RGB values for
/// swatches and storage, even when a label needs a fallback to remain legible.
fn readable_text(swatches: Swatches, background: [u8; 3]) -> TextColors {
    let luminance = |rgb: [u8; 3]| {
        let [r, g, b] = rgb.map(|channel| {
            let v = f32::from(channel) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let bg = luminance(background) + 0.05;
    let light = bg / 0.05 > 1.05 / bg;
    let readable = |rgb| {
        let fg = luminance(rgb) + 0.05;
        if fg.max(bg) / fg.min(bg) >= 3.0 {
            Color::from(rgb)
        } else if light {
            Color::Rgb(0, 0, 0)
        } else {
            Color::Rgb(255, 255, 255)
        }
    };
    let [_, _, text, muted, accent, ..] = swatches;
    TextColors {
        text: readable(text),
        muted: readable(muted),
        accent: readable(accent),
        warning: readable(if light { [128, 68, 0] } else { [255, 213, 130] }),
        error: readable(if light {
            [156, 39, 39]
        } else {
            [255, 146, 146]
        }),
        success: readable(if light {
            [40, 104, 68]
        } else {
            [122, 220, 177]
        }),
    }
}

pub(super) fn apply(buffer: &mut Buffer, palette: PaletteSettings, plain: bool) {
    if plain {
        for cell in &mut buffer.content {
            cell.fg = Color::Reset;
            cell.bg = Color::Reset;
        }
        return;
    }
    let swatches = palette.swatches();
    let text = swatches.map(|bg| readable_text(swatches, bg));
    let colors = swatches.map(Color::from);
    let resolve = |color| match color {
        Color::Indexed(index) if index >= FIRST => colors[usize::from(index - FIRST)],
        other => other,
    };
    for cell in &mut buffer.content {
        cell.fg = if let Color::Indexed(index) = cell.bg
            && index >= FIRST
        {
            let ink = &text[usize::from(index - FIRST)];
            match cell.fg {
                TEXT => ink.text,
                MUTED | Color::Gray => ink.muted,
                ACCENT | Color::Cyan => ink.accent,
                Color::Yellow => ink.warning,
                Color::Red => ink.error,
                Color::Green => ink.success,
                color => resolve(color),
            }
        } else {
            resolve(cell.fg)
        };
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
