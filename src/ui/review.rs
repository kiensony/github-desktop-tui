use super::*;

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
                        .block(Block::bordered().title(if i == 0 { "Before" } else { "After" })),
                    pane,
                );
            }
            text
        } else {
            body
        };
    let rows: Vec<_> = review
        .body
        .lines()
        .skip(app.page)
        .take(body.height.into())
        .map(|s| {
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
    if review.steps.is_empty()
        && matches!(
            review.title.split_whitespace().next(),
            Some("history" | "repos")
        )
    {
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
            mouse.regions.push((
                Rect { y, height, ..inner },
                Target::ReviewRow(app.page + offset),
            ));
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
            Block::bordered()
                .title(format!(" {title} • {} ", safe(&review.title)))
                .border_style(Style::new().yellow()),
        ),
        body,
    );
}
