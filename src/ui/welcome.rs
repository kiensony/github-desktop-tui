use super::*;
use crossterm::event::KeyCode::Char;

#[test]
fn welcome_uses_the_saved_palette_and_describes_both_preferences_tabs() {
    use crate::app::palette::Palette;
    let mut app = App::default();
    app.palette.selected = Palette::Paper;
    let [surface, bar, _, muted, accent, selection, _, _] = app.palette.swatches().map(Color::from);
    let mut mouse = Mouse::default();
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(110, 24)).unwrap();
    t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
    let screen = format!("{}", t.backend());
    assert!(screen.contains("color palette") && screen.contains("AI models"));
    let cells = t.backend().buffer();
    assert_eq!(cells[(0, 1)].bg, surface);
    for (key, bg) in [('p', bar), ('o', selection)] {
        let (row, _) = mouse
            .regions
            .iter()
            .find(|(r, t)| r.height == 2 && *t == Target::Key(Char(key)))
            .unwrap();
        assert_eq!(cells[(row.x, row.y)].bg, bg);
        assert_eq!(cells[(row.x + 5, row.y + 1)].fg, muted);
        if key == 'p' {
            assert_eq!(cells[(row.x + 1, row.y)].fg, accent);
        }
    }
}

fn render_start_options(frame: &mut Frame, panel: Rect, mouse: &mut Mouse) {
    let detailed = panel.width >= 48 && panel.height >= 17;
    let framed = panel.width >= 32 && panel.height >= 8;
    let height = if detailed {
        17
    } else if framed {
        8
    } else {
        5
    };
    let area = panel.centered(Constraint::Length(54), Constraint::Length(height));
    let title = if area.width >= 32 {
        " Welcome to GitHub Desktop TUI "
    } else {
        "Welcome"
    };
    let title = Line::from(title).centered().fg(ACCENT).bold();
    let body = if framed {
        let block = theme::panel(true).style(SURFACE).title(title);
        let body = block
            .inner(area)
            .inner(Margin::new(if detailed { 2 } else { 1 }, 1));
        frame.render_widget(block, area);
        body
    } else {
        let [heading, body] = area.layout(&Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
        ]));
        frame.render_widget(title, heading);
        body
    };

    let actions = [
        (
            'o',
            "Open repository",
            "Open",
            "Browse folders or paste a path",
        ),
        (
            'l',
            "Clone repository",
            "Clone",
            "Use a GitHub account, URL or Enterprise",
        ),
        (
            'A',
            "GitHub accounts",
            "Accounts",
            "Sign in or switch accounts",
        ),
        (
            'p',
            "Preferences",
            "Preferences",
            "Set the color palette and AI models",
        ),
    ];
    let mut y = body.y;
    for (key, label, short, detail) in actions {
        if y >= body.bottom() {
            break;
        }
        let row = Rect::new(body.x, y, body.width, if detailed { 2 } else { 1 });
        let label = if body.width >= 21 { label } else { short };
        let mut line = Line::from(vec![
            Span::styled(format!(" {key} "), control(key == 'o').bold()),
            format!("  {label}").bold(),
        ]);
        if key == 'o' && body.width >= 28 {
            let space = usize::from(body.width) - line.width();
            line.push_span(format!("{:>space$}", "Ctrl-O").fg(ACCENT));
        }
        frame.render_widget(line, row);
        if detailed {
            frame.render_widget(
                Line::from(format!("     {detail}")).fg(MUTED),
                Rect::new(body.x, y + 1, body.width, 1),
            );
        }
        mouse.regions.push((row, Target::Key(Char(key))));
        y += if detailed { 3 } else { 1 };
    }
    if detailed {
        frame.render_widget(
            Line::from("Work locally without signing in.")
                .centered()
                .fg(ACCENT),
            Rect::new(body.x, y, body.width, 1),
        );
    }
}

pub(super) fn render_welcome(frame: &mut Frame, panel: Rect, app: &App, mouse: &mut Mouse) {
    if panel.is_empty() {
        return;
    }
    frame.buffer_mut().set_style(panel, SURFACE);
    if app.help {
        let help = Paragraph::new(vec![
            "Open a repository".bold().fg(ACCENT).into(),
            "Press o or Ctrl-O to browse.".into(),
            "Type or paste a folder path.".into(),
            "Arrows browse. Enter opens.".into(),
            Line::default(),
            "l opens the clone options.".into(),
            "A opens GitHub accounts.".into(),
            "p opens Preferences. Tab for colors.".into(),
        ])
        .centered()
        .wrap(Wrap { trim: true });
        frame.render_widget(help, panel.centered_vertically(Constraint::Length(8)));
        return;
    }
    if app.recent.is_empty() && app.notice.is_empty() {
        return render_start_options(frame, panel, mouse);
    }
    let message = if app.notice.is_empty() {
        Line::from("No repository open")
    } else {
        Line::from(safe(&app.notice)).yellow()
    };
    let mut lines = vec![(message, None)];
    if !app.recent.is_empty() {
        lines.push(("Recent repositories".fg(ACCENT).into(), None));
        for (i, repo) in app.recent.iter().take(5).enumerate() {
            lines.push((
                Line::from(safe(&repo.path.to_string_lossy())),
                Some(Target::Recent(i)),
            ));
        }
    }
    // Reserve room for recovery instructions before adding recent paths.
    let height = if panel.height >= 13 && panel.width >= 32 {
        8
    } else {
        5.min(panel.height)
    };
    let gap = u16::from(panel.height >= 10);
    let mut total = height + gap;
    let mut rows = Vec::new();
    for (line, action) in lines {
        let width = line.width().min(panel.width.into()) as u16;
        let paragraph = Paragraph::new(line).centered().wrap(Wrap { trim: false });
        let count = paragraph.line_count(panel.width).min(panel.height.into()) as u16;
        total = total.saturating_add(count);
        rows.push((paragraph, width, count, action));
        if total >= panel.height {
            break;
        }
    }
    let mut y = panel.y + panel.height.saturating_sub(total) / 2;
    render_start_options(frame, Rect { y, height, ..panel }, mouse);
    y += height + gap;
    for (paragraph, width, count, action) in rows {
        let height = count.min(panel.bottom() - y);
        if let Some(action) = action {
            let x = panel.x + panel.width / 2 - width / 2;
            mouse.regions.push((Rect::new(x, y, width, height), action));
        }
        frame.render_widget(paragraph, Rect { y, height, ..panel });
        y += height;
    }
}
