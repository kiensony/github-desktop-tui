use super::*;

#[cfg(test)]
#[test]
fn review_color_follows_wrapped_and_scrolled_diff_rows_only() {
    use crate::{git::status::parse_status, workflow::Review};
    let mut app = App::default();
    app.diff_style = DiffStyle::Color;
    app.review = Some(Review {
        title: "commit".into(),
        root: "/tmp/example".into(),
        status: parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap(),
        body: format!(
            "+draft\ndiff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,2 @@\n-const n = \"old\"\n+const n = \"new\" // {}\n const n = \"same\"\n\\ No newline at end of file\nWARNING",
            "a".repeat(39)
        ),
        steps: vec![],
        guard: vec![],
    });
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(48, 18)).unwrap();
    t.draw(|f| render(f, &app)).unwrap();
    let cells = t.backend().buffer();
    for y in 4..=8 {
        assert_eq!(cells[(1, y)].bg, Color::Reset);
    }
    assert_eq!(cells[(46, 9)].bg, REMOVED.bg.unwrap());
    for y in [10, 11] {
        assert_eq!(cells[(46, y)].bg, ADDED.bg.unwrap());
    }
    assert_eq!(cells[(46, 12)].bg, CODE.bg.unwrap());
    assert_eq!(cells[(1, 13)].bg, Color::Reset);
    assert_eq!(cells[(1, 14)].fg, Color::Red);
    for x in [2, 8, 12] {
        assert_eq!(cells[(x, 9)].fg, cells[(x, 10)].fg);
        assert_eq!(cells[(x, 9)].fg, cells[(x, 12)].fg);
    }
    assert_ne!(cells[(2, 10)].fg, cells[(8, 10)].fg);
    assert_ne!(cells[(12, 10)].fg, cells[(8, 10)].fg);
    let comment = cells[(18, 10)].fg;
    assert_ne!(comment, cells[(8, 10)].fg);
    assert_eq!(cells[(1, 11)].fg, comment);
    app.page = 6;
    app.review_pan = 32;
    t.draw(|f| render(f, &app)).unwrap();
    assert_eq!(t.backend().buffer()[(46, 4)].bg, ADDED.bg.unwrap());
    assert_eq!(t.backend().buffer()[(1, 4)].fg, comment);
    assert_eq!(t.backend().buffer()[(46, 5)].bg, CODE.bg.unwrap());
    app.diff_style = DiffStyle::Git;
    t.draw(|f| render(f, &app)).unwrap();
    assert_eq!(t.backend().buffer()[(1, 4)].fg, Color::Green);
    assert_eq!(t.backend().buffer()[(1, 4)].bg, Color::Reset);
}

pub(super) fn render_review(
    frame: &mut Frame,
    body: Rect,
    app: &App,
    review: &crate::workflow::Review,
    mouse: &mut Mouse,
) {
    let body =
        if review.title == "Image" && body.width >= 76 && body.height >= 12 && !app.plain {
            let [text, images] =
                Layout::vertical([Constraint::Length(6), Constraint::Min(0)]).areas(body);
            let panes = Layout::horizontal([Constraint::Percentage(50); 2]).areas::<2>(images);
            for (i, pane) in panes.into_iter().enumerate() {
                frame.render_widget(
                    Paragraph::new(app.images[i].clone())
                        .block(theme::panel(false).title(if i == 0 { "Before" } else { "After" })),
                    pane,
                );
            }
            text
        } else {
            body
        };
    let color = app.diff_style == DiffStyle::Color && !app.plain;
    let mut in_patch = false;
    let mut in_hunk = false;
    let rows: Vec<_> = review
        .body
        .lines()
        .map(|s| {
            if s.starts_with("diff --git ") {
                in_patch = true;
                in_hunk = false;
            } else if in_patch && s.starts_with("@@ -") {
                in_hunk = true;
            } else if !s.starts_with([' ', '+', '-', '\\']) {
                in_hunk = false;
            }
            (s, color && in_hunk)
        })
        .skip(app.page)
        .take(body.height.into())
        .map(|(s, highlight)| {
            if highlight && s.starts_with(['+', '-', ' ']) {
                let (sign, source) = s.split_at(1);
                let style = match sign {
                    "+" => ADDED,
                    "-" => REMOVED,
                    _ => CODE,
                };
                let mut line = Line::from(sign.bold());
                line.extend(code::spans(source, 0, source.len(), app.tab_width));
                return line.style(style);
            }
            let line = Line::from(safe(s));
            if s.starts_with('+') {
                line.green()
            } else if s.starts_with('-') || s.starts_with("WARNING") {
                line.red()
            } else {
                line
            }
        })
        .collect();
    let title = if review.steps.is_empty() {
        "View"
    } else {
        "Review"
    };
    let repos = review.steps.is_empty() && review.title.split_whitespace().next() == Some("repos");
    if repos || (color && in_patch) {
        let inner = body.inner(Margin::new(1, 1));
        let mut y = inner.y;
        for (offset, line) in rows.iter().enumerate() {
            if y >= inner.bottom() {
                break;
            }
            let height = if app.review_pan == 0 {
                Paragraph::new(line.clone())
                    .wrap(Wrap { trim: false })
                    .line_count(inner.width)
                    .min((inner.bottom() - y).into()) as u16
            } else {
                1
            };
            let rect = Rect { y, height, ..inner };
            if repos {
                mouse
                    .regions
                    .push((rect, Target::ReviewRow(app.page + offset)));
            } else if let Some(bg) = line.style.bg {
                // Fill the full wrapped row before Paragraph paints the syntax.
                frame.buffer_mut().set_style(rect, Style::new().bg(bg));
            }
            y += height;
        }
    }
    let preview = Paragraph::new(rows);
    let preview = if app.review_pan == 0 {
        preview.wrap(Wrap { trim: false })
    } else {
        preview.scroll((0, app.review_pan))
    };
    frame.render_widget(
        preview.block(
            theme::panel(true)
                .title(format!(" {title} • {} ", safe(&review.title)))
                .border_style(SURFACE.yellow())
                .title_style(SURFACE.yellow().bold()),
        ),
        body,
    );
    if body.height >= 2
        && matches!(
            review.title.split_whitespace().next(),
            Some(
                "commit"
                    | "amend"
                    | "undo"
                    | "ai"
                    | "stage"
                    | "unstage"
                    | "discard"
                    | "show"
                    | "range"
            )
        )
    {
        diff_switch(frame, body.inner(Margin::new(1, 0)), app, mouse);
    }
}
