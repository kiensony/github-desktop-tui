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

#[cfg(test)]
#[test]
fn clone_source_fields_show_protocols_saved_hosts_and_the_end_of_long_input() {
    let draw = |panel, w, h| {
        let mut app = App::default();
        app.clone_dialog = Some(panel);
        let mut terminal = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        format!("{}", terminal.backend())
    };
    for (w, h) in [(110, 24), (34, 10)] {
        let url = draw(
            CloneDialog {
                page: ClonePage::Url,
                filter: format!("https://code.invalid/{}/project.git", "x".repeat(120)),
                ..Default::default()
            },
            w,
            h,
        );
        for label in [
            "Repository URL",
            "HTTPS",
            "SSH",
            "file:///",
            "project.git",
            "Esc",
            "Enter",
        ] {
            assert!(url.contains(label), "{label}");
        }
        assert!(!url.contains("OWNER/REPO to clone"));
        let hosts = draw(
            CloneDialog {
                page: ClonePage::Enterprise,
                items: vec!["team.invalid".into()],
                ..Default::default()
            },
            w,
            h,
        );
        for label in [
            "GitHub Enterprise",
            "Hostname",
            "team.invalid",
            "Esc",
            "Enter",
        ] {
            assert!(hosts.contains(label), "{label}");
        }
        let error = draw(
            CloneDialog {
                page: ClonePage::Url,
                notice: "Invalid address".into(),
                ..Default::default()
            },
            w,
            h,
        );
        assert!(error.contains("Invalid address"));
    }
}

fn render_source_input(frame: &mut Frame, area: Rect, panel: &CloneDialog, mouse: &mut Mouse) {
    let (title, label, empty, height) = match &panel.page {
        ClonePage::Sources => return render_sources(frame, area, panel.selected, mouse),
        ClonePage::Url => (" Repository URL ".into(), "URL", "Type or paste a URL", 11),
        ClonePage::Enterprise => (
            " GitHub Enterprise ".into(),
            "Hostname",
            "github.example.com",
            13,
        ),
        ClonePage::Repositories(host) => (
            format!(" Clone repository • {} ", safe(host)),
            "Search",
            "Filter or enter OWNER/REPO",
            19,
        ),
    };
    let area = area.centered(Constraint::Length(86), Constraint::Length(height));
    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
    let help = if panel.page == ClonePage::Url {
        "Esc back  Enter continue  Ctrl-U clear"
    } else {
        "Esc back  Enter choose  ↑↓ select  Ctrl-U clear"
    };
    mouse.shortcuts(footer, help);
    frame.render_widget(Paragraph::new(help).bold().black().on_cyan(), footer);
    let block = Block::bordered()
        .border_type(ratatui::widgets::BorderType::Rounded)
        .title(Line::from(title).centered().bold())
        .border_style(Style::new().cyan());
    let inner = block
        .inner(body)
        .inner(Margin::new(u16::from(body.width > 40), 0));
    frame.render_widget(block, body);
    let [filter, list, info] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(2),
    ])
    .areas(inner);
    let mut field = Line::from(format!(" {label}  {}▏", safe(&panel.filter))).cyan();
    let pan = field
        .width()
        .saturating_sub(filter.width as usize)
        .min(u16::MAX as usize);
    if panel.filter.is_empty() {
        field.push_span(format!(" {empty}").dark_gray());
    }
    frame.render_widget(Paragraph::new(field).scroll((0, pan as u16)), filter);
    if panel.page == ClonePage::Url {
        let lines = if !panel.notice.is_empty() {
            Paragraph::new(safe(&panel.notice))
                .yellow()
                .wrap(Wrap { trim: false })
        } else if inner.width >= 52 && list.height >= 4 {
            Paragraph::new(vec![
                " HTTPS   https://github.com/OWNER/REPO.git".into(),
                " SSH     git@github.com:OWNER/REPO.git".into(),
                " Local   file:///path/to/repository".into(),
                Line::default(),
                " Leave out passwords, tokens and query strings."
                    .yellow()
                    .into(),
            ])
        } else {
            Paragraph::new(" HTTPS • SSH • file:///\n No passwords or tokens.")
        };
        frame.render_widget(
            lines,
            list.union(info)
                .inner(Margin::new(0, u16::from(list.height >= 3))),
        );
        return;
    }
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
    } else if panel.page == ClonePage::Enterprise {
        if panel.listing.is_some() {
            "Looking for saved Enterprise accounts…".cyan()
        } else if choices.is_empty() {
            "Enter a hostname. Sign in through Accounts if needed.".yellow()
        } else {
            "Choose a host or enter another hostname. Uses its active account.".dark_gray()
        }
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

pub(super) fn render_clone(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    panel: &CloneDialog,
    mouse: &mut Mouse,
) {
    if panel.source.is_none() {
        return render_source_input(frame, area, panel, mouse);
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
    } else {
        "Esc back  Enter review  Ctrl-U clear destination"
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
    }
}
