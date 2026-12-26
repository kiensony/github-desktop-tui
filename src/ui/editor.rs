use super::*;
use crate::app::DraftField::{Description, Summary};
use unicode_segmentation::UnicodeSegmentation;

#[cfg(test)]
#[test]
fn commit_editor_separates_fields_and_marks_focus_in_plain_and_short_windows() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    app.composing = true;
    app.plain = true;
    app.draft = "Title\n\nFirst\nLast".into();
    for (width, height) in [(110, 24), (34, 10), (32, 8)] {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
        for field in [Summary, Description] {
            app.draft_field = field;
            app.caret = if field == Summary { 5 } else { app.draft.len() };
            t.draw(|f| render(f, &app)).unwrap();
            let screen = format!("{}", t.backend());
            let focused = if field == Summary {
                "› Summary"
            } else {
                "› Description"
            };
            assert!(screen.contains(focused), "{screen}");
            assert!(
                screen.contains("Description") && screen.contains("Title"),
                "{screen}"
            );
            assert!(screen.contains("Esc") && screen.contains("Ctrl-S"));
            let cursor = t.get_cursor_position().unwrap();
            let text = if field == Summary { "Title" } else { "Last" };
            let line: String = (1..cursor.x)
                .map(|x| t.backend().buffer()[(x, cursor.y)].symbol())
                .collect();
            assert_eq!(line, text, "{screen}");
        }
    }
}

/// Use a real terminal caret so moving it never shifts the clicked text.
/// Wrap only between graphemes and map display cells back to draft bytes.
pub(super) fn render_editor(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    scope: &str,
    mouse: &mut Mouse,
) {
    use ratatui::widgets::Borders;
    let title = if app.amend { "Amend" } else { "Commit" };
    let (summary, description) = app.draft_fields();
    let limit = usize::from(area.width.saturating_sub(3).max(1));
    let cells = |g: &str| {
        if g.len() == 1 && !g.as_bytes()[0].is_ascii_control() {
            1
        } else {
            Span::raw(safe(g)).width()
        }
    };
    let mut remaining = area;
    for (field, label, text, offset) in [
        (Summary, "Summary", summary, 0),
        (
            Description,
            "Description (optional)",
            description,
            app.draft.len() - description.len(),
        ),
    ] {
        let focused = app.draft_field == field;
        if area.height < 4 && !focused {
            continue;
        }
        let cursor = if focused {
            text.floor_char_boundary(app.caret.saturating_sub(offset).min(text.len()))
        } else {
            0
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

        // Give wrapped summaries extra rows while keeping the description visible.
        let mut pane = remaining;
        if field == Summary && area.height >= 4 {
            pane.height = if area.height < 6 {
                2
            } else {
                (rows.len().min(usize::from(area.height / 3)) as u16 + 2).min(area.height - 3)
            };
            remaining.y += pane.height;
            remaining.height -= pane.height;
        }
        let style = if focused {
            Style::new().cyan().bold()
        } else {
            Style::new().gray()
        };
        let caption = Line::from(format!(" {}{label} ", if focused { "› " } else { "" }));
        let caption_width = caption.width();
        let mut block = Block::bordered()
            .border_style(style)
            .title_style(style)
            .title(caption);
        if pane.height < 3 {
            block = block.borders(Borders::LEFT | Borders::RIGHT | Borders::TOP);
        }
        if field == Summary || area.height < 4 {
            let scope = Line::from(format!(" {title} • {scope} ")).right_aligned();
            if scope.width() + caption_width + 2 < usize::from(pane.width) {
                block = block.title(scope);
            } else if pane.height >= 3 {
                block = block.title_bottom(scope);
            }
        }
        let inner = if pane.height == 1 {
            pane
        } else {
            let inner = block.inner(pane);
            frame.render_widget(block, pane);
            inner
        };
        if inner.is_empty() {
            continue;
        }
        let caret = |byte| Target::Caret(field, offset + byte);
        mouse.regions.push((pane, caret(text.len())));
        let current = rows
            .partition_point(|row| row.start <= cursor)
            .saturating_sub(1);
        let first = (current + 1).saturating_sub(inner.height.into());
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
            if focused && row == &rows[current] {
                let prefix = &text[row.start..cursor.min(row.end)];
                let column = Line::from(safe(prefix))
                    .width()
                    .min(usize::from(inner.width - 1));
                frame.set_cursor_position((inner.x + column as u16, y));
            }
        }
    }
}
