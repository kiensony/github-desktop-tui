use crate::{
    app::App,
    git::status::Branch,
    input::{HELP, HINTS},
};
use ratatui::{
    prelude::*,
    widgets::{Block, Paragraph, Wrap},
};
pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let height = area.height;
    let [top, body, bottom] = Layout::vertical([
        Constraint::Length(if height >= 7 { 2 } else { 0 }),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    let hints = if app.composing {
        "Esc keep draft  Ctrl-S review  Ctrl-A co-author  Ctrl-U clear".into()
    } else if let Some(plan) = &app.review {
        if plan.steps.is_empty() {
            if plan.title.starts_with("history") {
                "Esc back  j/k select top  Enter details".into()
            } else {
                "Esc back  j/k scroll".into()
            }
        } else if height < 8 || area.width < 40 {
            "Esc cancel • enlarge terminal".into()
        } else {
            "Esc cancel  Ctrl-Y confirm  j/k scroll  PgUp/PgDn".into()
        }
    } else if let Some(cmd) = &app.command {
        format!(": {}▏", safe(cmd))
    } else if let Some(q) = &app.editing {
        format!(
            "{} › {}▏",
            if app.searching { "Find" } else { "Filter" },
            safe(q)
        )
    } else if app.help {
        "Esc close help".into()
    } else if !app.notice.is_empty() {
        format!("q quit  {}", safe(&app.notice))
    } else {
        HINTS.to_owned()
    };
    frame.render_widget(Paragraph::new(hints).black().on_cyan().bold(), bottom);
    let Some(status) = &app.status else { return };
    let branch = match &status.branch {
        Branch::Detached(id) => {
            format!("detached HEAD {}", id.chars().take(10).collect::<String>())
        }
        Branch::Unborn(name) => format!("{name} (no commits)"),
        Branch::Named(name) => name.clone(),
    };
    let name = app.root.file_name().unwrap_or_default().to_string_lossy();
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                format!(" {} ", safe(&name)).black().on_green().bold(),
                format!(
                    "  {}  {}  •  {} changed",
                    safe(&branch),
                    safe(&status.tracking),
                    status.files.len()
                )
                .bold(),
            ]),
            Line::from(format!(" {}", safe(&app.root.to_string_lossy()))).dark_gray(),
        ]),
        top,
    );
    if let Some(review) = &app.review {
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
        frame.render_widget(
            Paragraph::new(rows).wrap(Wrap { trim: false }).block(
                Block::bordered()
                    .title(format!(" {title} • {} ", safe(&review.title)))
                    .border_style(Style::new().yellow()),
            ),
            body,
        );
        return;
    }
    if app.composing {
        let mut lines: Vec<_> = app.draft.split('\n').map(|s| Line::from(safe(s))).collect();
        if let Some(last) = lines.last_mut() {
            last.push_span("▏".cyan());
        }
        let offset = lines
            .len()
            .saturating_sub(body.height.saturating_sub(2) as usize);
        frame.render_widget(
            Paragraph::new(lines)
                .scroll((offset as u16, 0))
                .wrap(Wrap { trim: false })
                .block(Block::bordered().title(if app.amend {
                    " Amend • summary then description "
                } else {
                    " Commit • summary then description "
                })),
            body,
        );
        return;
    }
    if app.help {
        frame.render_widget(
            Paragraph::new(format!(
                "{HINTS}\n{HELP}\nGitHub Desktop TUI v{}",
                env!("CARGO_PKG_VERSION")
            ))
            .wrap(Wrap { trim: true })
            .block(Block::bordered().title(" Keyboard ")),
            body,
        );
        return;
    }
    let wide = body.width >= 78;
    let [left, right] = if wide {
        Layout::horizontal([Constraint::Percentage(35), Constraint::Percentage(65)]).areas(body)
    } else {
        [body, body]
    };
    let block = |focused, title: String| {
        Block::bordered().title(title).border_style(if focused {
            Style::new().cyan()
        } else {
            Style::new().dark_gray()
        })
    };
    if wide || !app.focus_patch {
        let mut list = Vec::new();
        let offset = app
            .selected
            .saturating_sub(usize::from(left.height.saturating_sub(3)));
        for (i, file) in app
            .visible
            .iter()
            .enumerate()
            .skip(offset)
            .take(left.height.into())
        {
            let rename = file
                .old
                .as_ref()
                .map(|p| format!("{} → ", safe(&p.to_string_lossy())))
                .unwrap_or_default();
            let selected = i == app.selected;
            let label = format!(
                "{} {} {}  {rename}{}",
                if app.marked.contains(&file.path) {
                    "*"
                } else if selected {
                    "›"
                } else {
                    " "
                },
                file.xy[0] as char,
                file.xy[1] as char,
                safe(&file.path.to_string_lossy())
            );
            let line = Line::from(label);
            list.push(if selected {
                line.black().on_cyan().bold()
            } else if file.conflict {
                line.red()
            } else {
                line
            });
        }
        if list.is_empty() {
            list.push(Line::from(if status.files.is_empty() {
                "Working tree clean"
            } else {
                "No matches • Esc clear"
            }))
        }
        frame.render_widget(
            Paragraph::new(list).block(block(
                !app.focus_patch,
                format!(" Changes • I W {} ", safe(&app.filter)),
            )),
            left,
        );
    }
    if wide || app.focus_patch {
        let mut lines = Vec::new();
        if app.loading {
            lines.push(Line::from("Loading…"))
        }
        for row in app.rows.iter().skip(app.scroll).take(right.height.into()) {
            let num = |n: Option<usize>| n.map(|n| n.to_string()).unwrap_or_default();
            let prefix = format!("{:>4} {:>4} │ ", num(row.numbers.0), num(row.numbers.1));
            let text: String = row
                .text
                .chars()
                .skip(app.horizontal)
                .take(right.width.into())
                .collect();
            let text = safe(&text.replace('\t', &" ".repeat(app.tab_width.max(2))));
            let content = match row.text.as_bytes().first() {
                Some(b'+') => text.green(),
                Some(b'-') => text.red(),
                Some(b'@') => text.cyan().bold(),
                _ => text.into(),
            };
            lines.push(if row.numbers == (None, None) {
                Line::from(content)
            } else {
                Line::from(vec![prefix.dark_gray(), content])
            });
        }
        let label = app
            .visible
            .get(app.selected)
            .map(|f| safe(&f.path.to_string_lossy()))
            .unwrap_or_default();
        let mode = if app.opts.ignore_space { " -w" } else { "" };
        frame.render_widget(
            Paragraph::new(lines).block(block(
                app.focus_patch,
                format!(" {:?}{mode} • {label} ", app.kind),
            )),
            right,
        );
    }
}
#[derive(Debug, Clone)]
pub struct Row {
    pub text: String,
    pub numbers: (Option<usize>, Option<usize>),
}
pub fn numbered(patch: &str) -> Vec<Row> {
    let mut positions = None;
    patch
        .lines()
        .map(|line| {
            let mut numbers = (None, None);
            if line.starts_with("diff --git ") {
                positions = None
            }
            if let Some(header) = line.strip_prefix("@@ ") {
                let mut ranges = header
                    .split_whitespace()
                    .take(2)
                    .map(|s| s.get(1..)?.split(',').next()?.parse::<usize>().ok());
                positions = ranges.next().flatten().zip(ranges.next().flatten());
            } else if let Some((old, new)) = &mut positions {
                if line.starts_with([' ', '-']) {
                    numbers.0 = Some(*old);
                    *old = old.saturating_add(1)
                }
                if line.starts_with([' ', '+']) {
                    numbers.1 = Some(*new);
                    *new = new.saturating_add(1)
                }
            }
            Row {
                text: line.to_owned(),
                numbers,
            }
        })
        .collect()
}
pub fn safe(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        if c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}') {
            out.extend(c.escape_debug())
        } else {
            out.push(c)
        }
    }
    out
}
#[cfg(test)]
#[test]
fn terminal_controls_are_printable() {
    assert_eq!(safe("é\n\t\x1b]0;"), "é\\n\\t\\u{1b}]0;");
}
#[cfg(test)]
#[test]
fn numbers_restart_at_each_hunk() {
    let rows = numbered("--- a\n+++ b\n@@ -4,2 +9,2 @@\n-old\n+new\n same\n@@ -51 +1 @@\n+x");
    assert_eq!(rows[0].numbers, (None, None));
    assert_eq!(rows[3].numbers, (Some(4), None));
    assert_eq!(rows[4].numbers, (None, Some(9)));
    assert_eq!(rows[5].numbers, (Some(5), Some(10)));
    assert_eq!(rows[7].numbers, (None, Some(1)));
}
#[cfg(test)]
#[test]
fn narrow_view_keeps_focus_and_exit() {
    use crate::{app::Action, git::status::parse_status};
    use ratatui::{Terminal, backend::TestBackend};
    let mut app = App::default();
    app.root = "/tmp/example".into();
    let req = app
        .update(Action::Refresh(
            parse_status(
                b"# branch.head main\0# branch.oid (initial)\0? a very long path here here here\0",
            )
            .unwrap(),
        ))
        .unwrap();
    let draw = |a: &App, w, h| {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| render(f, a)).unwrap();
        format!("{}", t.backend())
    };
    assert!(draw(&app, 25, 8).contains("a very long"));
    app.focus_patch = true;
    let screen = draw(&app, 25, 8);
    assert!(screen.contains("Loading") && screen.contains("q quit"));
    app.update(Action::Loaded(req, Err("Unavailable".into())));
    let screen = draw(&app, 95, 15);
    assert!(
        screen.contains("Unavailable")
            && screen.contains("no commits")
            && screen.contains("/tmp/example")
    );
    assert!(draw(&app, 8, 1).contains("q quit"));
}
#[cfg(test)]
#[test]
fn review_shows_target_and_confirmation() {
    use crate::{
        git::status::parse_status,
        workflow::{Review, Step},
    };
    let mut app = App::default();
    app.root = "/tmp/work".into();
    let status = parse_status(b"# branch.head topic\0# branch.oid abc\0").unwrap();
    app.status = Some(status.clone());
    app.review = Some(Review {
        root: app.root.clone(),
        status,
        title: "discard".into(),
        body: "remove file.txt".into(),
        steps: vec![Step::Ignore("a".into())],
        guard: vec![],
    });
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    t.draw(|f| render(f, &app)).unwrap();
    let screen = format!("{}", t.backend());
    for target in ["topic", "/tmp/work", "file.txt", "Esc", "Ctrl-Y"] {
        assert!(screen.contains(target), "{target}");
    }
}
