use super::*;
use crate::app::{CloneDialog, ClonePage, CloneSelection};

#[cfg(test)]
#[test]
fn source_menu_lists_three_numbered_mouse_actions_in_order_on_small_and_large_screens() {
    use crossterm::event::KeyCode::Char;
    let mut app = App::default();
    app.clone_dialog = Some(CloneDialog {
        selected: 1,
        ..Default::default()
    });
    for (w, h) in [(110, 24), (34, 10), (26, 6)] {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        let mut mouse = Mouse::default();
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let text = format!("{}", t.backend());
        let mut last = 0;
        for (key, label) in [
            ('1', "GitHub account"),
            ('2', "URL"),
            ('3', "GitHub Enterprise"),
        ] {
            let at = text
                .find(label)
                .unwrap_or_else(|| panic!("missing {label}"));
            assert!(at > last);
            last = at;
            assert!(
                mouse
                    .regions
                    .iter()
                    .any(|(r, t)| *t == Target::Key(Char(key)) && !r.is_empty())
            );
        }
        assert!(text.contains("Clone repository") && text.contains("Esc"));
        assert!(text.contains("› 2") && !text.contains("Loading"));
    }
}

fn render_sources(frame: &mut Frame, area: Rect, selected: usize, mouse: &mut Mouse) {
    use crossterm::event::KeyCode::Char;
    let detailed = area.width >= 50 && area.height >= 13;
    let area = area.centered(
        Constraint::Length(58),
        Constraint::Length(if detailed { 13 } else { 8 }),
    );
    let [card, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
    let block = Block::bordered()
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::new().cyan())
        .title(Line::from(" Clone repository ").centered().bold());
    let rows = block
        .inner(card)
        .inner(Margin::new(if detailed { 2 } else { 0 }, 0))
        .centered_vertically(Constraint::Length(if detailed { 8 } else { 3 }));
    frame.render_widget(block, card);
    let choices = [
        ('1', "GitHub account", "Browse repositories on GitHub.com"),
        ('2', "URL", "Enter an HTTPS, SSH or file URL"),
        (
            '3',
            "GitHub Enterprise",
            "Choose a saved host or enter a hostname",
        ),
    ];
    for (i, (key, name, detail)) in choices.into_iter().enumerate() {
        let y = rows.y + i as u16 * if detailed { 3 } else { 1 };
        if y >= rows.bottom() {
            break;
        }
        let row = Rect::new(rows.x, y, rows.width, if detailed { 2 } else { 1 });
        let active = selected == i;
        let label = Line::from(format!("{} {key}  {name}", if active { "›" } else { " " })).bold();
        frame.render_widget(
            if active {
                label.black().on_cyan()
            } else {
                label
            },
            row,
        );
        if detailed {
            frame.render_widget(
                Line::from(format!("     {detail}")).gray(),
                Rect::new(row.x, y + 1, row.width, 1),
            );
        }
        mouse.regions.push((row, Target::Key(Char(key))));
    }
    let hints = if area.width < 34 {
        "Esc back  Enter select"
    } else {
        "Esc cancel  Enter select  ↑↓ move"
    };
    mouse.shortcuts(footer, hints);
    frame.render_widget(Paragraph::new(hints).bold().black().on_cyan(), footer);
}

pub(super) fn render_clone(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    panel: &CloneDialog,
    mouse: &mut Mouse,
) {
    if panel.page == ClonePage::Sources {
        return render_sources(frame, area, panel.selected, mouse);
    }
    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
    let label = match &panel.page {
        ClonePage::Sources => "Choose a source",
        ClonePage::Repositories(host) => host,
        ClonePage::Url => "URL",
        ClonePage::Enterprise => "GitHub Enterprise",
    };
    let block = Block::bordered()
        .title(format!(" Clone repository • {} ", safe(label)))
        .border_style(Style::new().cyan());
    let inner = block.inner(body);
    frame.render_widget(block, body);
    let help = if panel.job.is_some() {
        "Esc cancel clone • partial files may remain"
    } else if panel.target.is_some() {
        if area.width < 40 || area.height < 8 {
            "Esc back • enlarge terminal"
        } else {
            "Esc back"
        }
    } else if panel.source.is_some() {
        "Esc back  Enter review  Ctrl-U clear destination"
    } else {
        "Esc cancel  Enter choose  ↑↓ select  Ctrl-U clear  Type to filter or enter OWNER/REPO"
    };
    mouse.shortcuts(footer, help);
    frame.render_widget(Paragraph::new(help).bold().black().on_cyan(), footer);
    if panel.target.is_some() && panel.job.is_none() && area.height >= 8 {
        confirmation(frame, footer, mouse, "clone and open", app.armed);
    }
    if let Some(source) = &panel.source {
        let title = Line::from(match source {
            CloneSelection::Repository { host, name } => format!("{}/{}", safe(host), safe(name)),
            CloneSelection::Url(url) => safe(&url.address),
        })
        .bold();
        if let Some(target) = &panel.target {
            let mut lines = vec![
                title,
                Line::from(format!("Into  {}", safe(&target.to_string_lossy()))).cyan(),
            ];
            if let Some(job) = &panel.job {
                lines.push(if job.cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    "Cancelling…".yellow().into()
                } else {
                    Line::from(format!("Cloning • current phase {}%", job.shown)).green()
                });
            } else {
                lines.push("Create a new folder and open the default branch.".into());
                lines.push("Only clone repositories you trust.".yellow().into());
            }
            frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
        } else {
            let [head, field, notice] = Layout::vertical([
                Constraint::Length(3),
                Constraint::Length(1),
                Constraint::Min(0),
            ])
            .areas(inner);
            frame.render_widget(
                Paragraph::new(vec![
                    title,
                    Line::from(format!("Base  {}", safe(&panel.base.to_string_lossy())))
                        .dark_gray(),
                    "New folder • absolute or relative path".into(),
                ]),
                head,
            );
            let dest = Line::from(format!("{}▏", safe(&panel.destination))).cyan();
            let pan = dest
                .width()
                .saturating_sub(field.width as usize)
                .min(u16::MAX as usize);
            frame.render_widget(Paragraph::new(dest).scroll((0, pan as u16)), field);
            frame.render_widget(
                Paragraph::new(safe(&panel.notice))
                    .yellow()
                    .wrap(Wrap { trim: false }),
                notice,
            );
        }
        return;
    }
    let [filter, list, info] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(2),
    ])
    .areas(inner);
    frame.render_widget(
        Paragraph::new(format!(" Search  {}▏", safe(&panel.filter))).cyan(),
        filter,
    );
    let choices = panel.choices();
    let offset = panel
        .selected
        .saturating_sub(usize::from(list.height.saturating_sub(1)));
    let lines: Vec<_> = choices
        .iter()
        .enumerate()
        .skip(offset)
        .take(list.height as usize)
        .map(|(i, s)| {
            let row = Rect::new(list.x, list.y + (i - offset) as u16, list.width, 1);
            mouse.regions.push((row, Target::Repository(i)));
            if panel.selected == i {
                Line::from(format!("› {}", safe(s)))
                    .black()
                    .on_cyan()
                    .bold()
            } else {
                Line::from(format!("  {}", safe(s)))
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), list);
    let status = if !panel.notice.is_empty() {
        safe(&panel.notice).yellow()
    } else if panel.listing.is_some() {
        "Loading repositories for the active account…".cyan()
    } else if choices.is_empty() {
        "No matches. Enter OWNER/REPO to clone directly.".yellow()
    } else {
        "Showing up to 200 owned repositories. Type OWNER/REPO to clone another.".dark_gray()
    };
    frame.render_widget(
        Paragraph::new(Line::from(status)).wrap(Wrap { trim: false }),
        info,
    );
}
