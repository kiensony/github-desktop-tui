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

#[cfg(test)]
#[test]
fn all_clone_sources_show_a_browsable_destination_and_keep_long_paths_visible() {
    use crossterm::event::KeyCode::Tab;
    for origin in [
        "github.com",
        "host.invalid",
        "https://code.invalid/org/project.git",
    ] {
        let (page, source) = if origin.starts_with("https://") {
            (
                ClonePage::Url,
                CloneSelection::Url(crate::setup::CloneUrl::parse(origin).unwrap()),
            )
        } else {
            (
                ClonePage::Repositories(origin.into()),
                CloneSelection::Repository {
                    host: origin.into(),
                    name: "org/project".into(),
                },
            )
        };
        let mut app = App::default();
        app.clone_dialog = Some(CloneDialog {
            page,
            source: Some(source),
            base: format!("/{}/my projects", "long".repeat(30)).into(),
            destination: format!("{}/my copy", "long".repeat(30)),
            notice: "Path occupied".into(),
            ..Default::default()
        });
        for (w, h) in [(110, 24), (34, 10)] {
            let mut terminal = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
            let mut mouse = Mouse::default();
            terminal
                .draw(|f| render_with_mouse(f, &app, &mut mouse))
                .unwrap();
            let text = format!("{}", terminal.backend());
            for label in [
                "Clone destination",
                "project",
                "my projects",
                "New folder",
                "my copy",
                "Path occupied",
                "Browse",
                "Tab",
                "Esc",
                "Enter",
            ] {
                assert!(text.contains(label), "{label}");
            }
            assert!(!text.contains("Ctrl-Y"));
            if w >= 80 {
                assert!(text.contains(origin));
            }
            assert!(
                mouse
                    .regions
                    .iter()
                    .any(|(r, t)| *t == Target::Key(Tab) && r.y < h - 1)
            );
        }
    }
}

fn render_destination(
    frame: &mut Frame,
    area: Rect,
    panel: &CloneDialog,
    source: Line,
    mouse: &mut Mouse,
) {
    use crossterm::event::KeyCode::Tab;
    let area = area.centered(Constraint::Length(80), Constraint::Length(13));
    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
    let help = if area.width < 50 {
        "Esc back  Enter review  Tab browse"
    } else {
        "Esc back  Enter review  Tab browse  Ctrl-U clear"
    };
    mouse.shortcuts(footer, help);
    frame.render_widget(Paragraph::new(help).bold().black().on_cyan(), footer);
    let block = Block::bordered()
        .border_type(ratatui::widgets::BorderType::Rounded)
        .title(Line::from(" Clone destination ").centered().bold())
        .border_style(Style::new().cyan());
    let inner = block
        .inner(body)
        .inner(Margin::new(if area.width > 42 { 2 } else { 0 }, 0));
    frame.render_widget(block, body);
    let gap = u16::from(inner.height >= 9);
    let [from, _, parent, path, _, label, field, status] = Layout::vertical([
        Constraint::Length(u16::from(inner.height >= 6)),
        Constraint::Length(gap),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Length(u16::from(inner.height >= 5)),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(inner);
    let pan = |line: &Line| {
        line.width()
            .saturating_sub(inner.width as usize)
            .min(u16::MAX as usize) as u16
    };
    let offset = pan(&source);
    frame.render_widget(Paragraph::new(source).scroll((0, offset)), from);
    let button = if inner.width >= 36 {
        "  Browse…  Tab  "
    } else {
        " Browse… "
    };
    let [heading, browse] = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(Line::from(button).width() as u16),
    ])
    .areas(parent);
    frame.render_widget(Line::from("Parent folder").bold(), heading);
    frame.render_widget(Line::from(button).black().on_green().bold(), browse);
    mouse.regions.push((browse, Target::Key(Tab)));
    let base = Line::from(safe(&panel.base.to_string_lossy()));
    let offset = pan(&base);
    frame.render_widget(Paragraph::new(base).scroll((0, offset)).gray(), path);
    let mut prompt = Line::from("New folder".bold());
    if label.width >= 53 {
        prompt.push_span("   Name, relative path or absolute path".gray());
    }
    frame.render_widget(prompt, label);
    let dest = if panel.replace_destination {
        Line::from(safe(&panel.destination))
            .black()
            .on_cyan()
            .bold()
    } else {
        Line::from(format!("{}▏", safe(&panel.destination)))
            .cyan()
            .bold()
    };
    let offset = pan(&dest);
    frame.render_widget(Paragraph::new(dest).scroll((0, offset)), field);
    let message = if !panel.notice.is_empty() {
        safe(&panel.notice).yellow()
    } else if panel.replace_destination {
        "Type to replace • → to append".gray()
    } else {
        "Choose a new folder. Its parent must already exist.".gray()
    };
    frame.render_widget(
        Paragraph::new(Line::from(message)).wrap(Wrap { trim: false }),
        status,
    );
}

#[cfg(test)]
#[test]
fn clone_review_scrolls_long_addresses_and_keeps_approval_separate() {
    use crate::input::{Workflow, workflow_key};
    use crossterm::event::{KeyCode::*, KeyEvent};
    let mut app = App::default();
    let url = crate::setup::CloneUrl::parse(&format!(
        "https://code.invalid/{}/project.git",
        "a".repeat(600)
    ))
    .unwrap();
    app.clone_dialog = Some(CloneDialog {
        page: ClonePage::Url,
        source: Some(CloneSelection::Url(url)),
        target: Some("/tmp/selected path".into()),
        ..Default::default()
    });
    let draw = |app: &App, width| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, 8)).unwrap();
        t.draw(|f| render(f, app)).unwrap();
        format!("{}", t.backend())
    };
    let first = draw(&app, 48);
    assert!(first.contains("https://code.invalid") && first.contains("↑↓"));
    assert!(!first.contains("selected path"));
    assert!(matches!(
        workflow_key(&mut app, KeyEvent::from(End)),
        Workflow::Stay
    ));
    let last = draw(&app, 48);
    for label in ["/tmp/selected path", "Ctrl-Y", "trust", "Esc"] {
        assert!(last.contains(label), "{label}");
    }
    workflow_key(&mut app, KeyEvent::from(Up));
    assert_ne!(draw(&app, 48), last);
    workflow_key(&mut app, KeyEvent::from(Home));
    assert_eq!(draw(&app, 48), first);
    assert!(!draw(&app, 36).contains("Ctrl-Y"));
    assert!(app.clone_dialog.unwrap().job.is_none());
}

pub(super) fn render_clone(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    panel: &CloneDialog,
    mouse: &mut Mouse,
) {
    let Some(source) = &panel.source else {
        return render_source_input(frame, area, panel, mouse);
    };
    let title = match source {
        CloneSelection::Repository { host, name } => format!("{}/{}", safe(host), safe(name)),
        CloneSelection::Url(url) => safe(&url.address),
    };
    let Some(target) = &panel.target else {
        return render_destination(frame, area, panel, Line::from(title).bold(), mouse);
    };
    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
    let mut lines = vec![
        Line::from(vec!["From  ".gray(), title.bold()]),
        Line::from(vec![
            "Into  ".gray(),
            safe(&target.to_string_lossy()).cyan(),
        ]),
    ];
    let heading = if let Some(job) = &panel.job {
        lines.insert(
            0,
            if job.cancel.load(std::sync::atomic::Ordering::Relaxed) {
                "Cancelling…".yellow().into()
            } else {
                Line::from(format!("Cloning • current phase {}%", job.shown)).green()
            },
        );
        " Cloning repository "
    } else {
        lines.push("Create a new folder and open the default branch.".into());
        if matches!(source, CloneSelection::Repository { .. }) {
            lines.push("Uses the active saved account on this host.".into());
        }
        lines.push("Only clone repositories you trust.".yellow().into());
        " Review clone "
    };
    let block = Block::bordered()
        .title(heading)
        .border_style(Style::new().yellow());
    let inner = block.inner(body);
    frame.render_widget(block, body);
    let review = Paragraph::new(lines).wrap(Wrap { trim: false });
    let max_scroll = review
        .line_count(inner.width)
        .saturating_sub(usize::from(inner.height))
        .min(u16::MAX as usize) as u16;
    let offset = if panel.job.is_some() {
        0
    } else {
        panel.review_scroll.get().min(max_scroll)
    };
    panel.review_scroll.set(offset);
    frame.render_widget(review.scroll((offset, 0)), inner);
    let help = if panel.job.is_some() {
        "Esc cancel clone • partial files may remain"
    } else if area.width < 40 || area.height < 8 {
        "Esc back  ↑↓ scroll  Enlarge to confirm"
    } else if max_scroll > 0 {
        "Esc back  ↑↓ scroll"
    } else {
        "Esc back"
    };
    mouse.shortcuts(footer, help);
    frame.render_widget(Paragraph::new(help).bold().black().on_cyan(), footer);
    if panel.job.is_none() && area.height >= 8 {
        confirmation(frame, footer, mouse, "clone and open", app.armed);
    }
}
