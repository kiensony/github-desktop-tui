use super::*;
use crate::app::DraftField::{Description, Summary};
use unicode_segmentation::UnicodeSegmentation;

/// Use a real terminal caret so moving it never shifts the clicked text.
/// Wrap only between graphemes and map display cells back to draft bytes.
pub(super) fn render_editor(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    scope: &str,
    mouse: &mut Mouse,
) {
    let title = if app.amend { "Amend" } else { "Commit" };
    let block = Block::bordered()
        .title(format!(" {title} • {scope} • summary then description "))
        .border_style(Style::new().cyan());
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }

    let text = &app.draft;
    let cursor = text.floor_char_boundary(app.caret.min(text.len()));
    let limit = usize::from(inner.width.saturating_sub(1).max(1));
    let cells = |g: &str| {
        if g.len() == 1 && !g.as_bytes()[0].is_ascii_control() {
            1
        } else {
            Span::raw(safe(g)).width()
        }
    };
    let mut start = 0;
    let mut used = 0;
    let mut rows = Vec::new();
    for (i, g) in text.grapheme_indices(true) {
        if matches!(g, "\n" | "\r\n") {
            rows.push(start..i);
            start = i + g.len();
            used = 0;
            continue;
        }
        let width = cells(g);
        if used > 0 && used + width > limit {
            rows.push(start..i);
            start = i;
            used = 0;
        }
        used += width;
    }
    rows.push(start..text.len());
    let current = rows
        .partition_point(|row| row.start <= cursor)
        .saturating_sub(1);
    let first = (current + 1).saturating_sub(inner.height.into());
    let summary_end = app.draft_fields().0.len();
    let caret = |byte| {
        Target::Caret(
            if byte <= summary_end {
                Summary
            } else {
                Description
            },
            byte,
        )
    };
    mouse.regions.push((inner, caret(text.len())));
    for (row, y) in rows[first..].iter().zip(inner.y..inner.bottom()) {
        let value = &text[row.clone()];
        let line = Rect::new(inner.x, y, inner.width, 1);
        frame.render_widget(Line::from(safe(value)), line);
        mouse.regions.push((line, caret(row.end)));
        let mut x = inner.x;
        for (i, g) in value.grapheme_indices(true) {
            let width = cells(g).min((inner.right() - x).into()) as u16;
            if width > 0 {
                mouse
                    .regions
                    .push((Rect::new(x, y, width, 1), caret(row.start + i)));
                x += width;
            }
        }
        if row == &rows[current] {
            let prefix = &text[row.start..cursor.min(row.end)];
            let column = Line::from(safe(prefix))
                .width()
                .min(usize::from(inner.width - 1));
            frame.set_cursor_position((inner.x + column as u16, y));
        }
    }
}
