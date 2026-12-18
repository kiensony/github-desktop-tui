use super::*;
use crossterm::event::KeyCode::Char;
use ratatui::widgets::BorderType;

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
    let title = Line::from(title).centered().cyan().bold();
    let body = if framed {
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().cyan())
            .title(title);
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
            "Download a project from GitHub",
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
            "Choose AI models for commit messages",
        ),
    ];
    let mut y = body.y;
    for (key, label, short, detail) in actions {
        if y >= body.bottom() {
            break;
        }
        let row = Rect::new(body.x, y, body.width, if detailed { 2 } else { 1 });
        let color = if key == 'o' {
            Color::Green
        } else {
            Color::Cyan
        };
        let label = if body.width >= 21 { label } else { short };
        let mut line = Line::from(vec![
            format!(" {key} ").black().bg(color).bold(),
            format!("  {label}").bold(),
        ]);
        if key == 'o' && body.width >= 28 {
            let space = usize::from(body.width) - line.width();
            line.push_span(format!("{:>space$}", "Ctrl-O").cyan());
        }
        frame.render_widget(line, row);
        if detailed {
            frame.render_widget(
                Line::from(format!("     {detail}")).gray(),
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
                .cyan(),
            Rect::new(body.x, y, body.width, 1),
        );
    }
}

pub(super) fn render_welcome(frame: &mut Frame, panel: Rect, app: &App, mouse: &mut Mouse) {
    if app.recent.is_empty() && !app.help {
        return render_start_options(frame, panel, mouse);
    }
    let mut lines = vec![
        ("GitHub Desktop TUI".bold().cyan().into(), None),
        ("No repository open".bold().into(), None),
        (Line::default(), None),
    ];
    for (key, label, color) in [
        ('o', "Open repository  Ctrl-O", Color::Green),
        ('A', "GitHub accounts", Color::Cyan),
        ('l', "Clone repository", Color::Cyan),
    ] {
        let line = Line::from(vec![
            format!(" {key}  ").black().bg(color).bold(),
            format!("  {label}").bold(),
        ]);
        lines.push((line, Some(Target::Key(Char(key)))));
    }
    if app.help {
        lines.push((
            "Type or paste a path, or use arrows to browse. Enter opens a worktree.".into(),
            None,
        ));
        lines.push(("Esc closes a dialog. Press q to quit.".into(), None));
    } else if !app.recent.is_empty() {
        lines.push((Line::default(), None));
        lines.push(("Recent repositories".cyan().into(), None));
        for (i, repo) in app.recent.iter().take(5).enumerate() {
            lines.push((
                Line::from(safe(&repo.path.to_string_lossy())),
                Some(Target::Recent(i)),
            ));
        }
    }
    if !app.notice.is_empty() {
        lines.push((Line::from(safe(&app.notice)).yellow(), None));
    }

    let mut y = panel.y + panel.height.saturating_sub(lines.len() as u16) / 3;
    for (line, action) in lines {
        if y >= panel.bottom() {
            break;
        }
        let width = line.width().min(panel.width.into()) as u16;
        let paragraph = Paragraph::new(line).centered().wrap(Wrap { trim: false });
        let height = paragraph
            .line_count(panel.width)
            .min((panel.bottom() - y).into()) as u16;
        if !app.help
            && let Some(action) = action
        {
            let x = panel.x + panel.width / 2 - width / 2;
            mouse.regions.push((Rect::new(x, y, width, height), action));
        }
        frame.render_widget(paragraph, Rect { y, height, ..panel });
        y += height;
    }
}
