use super::*;
use crossterm::event::KeyCode::Char;

pub(super) fn render_welcome(frame: &mut Frame, panel: Rect, app: &App, mouse: &mut Mouse) {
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
