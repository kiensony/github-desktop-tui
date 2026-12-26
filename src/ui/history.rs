use super::*;
use crate::app::{History, HistoryPane::*};

pub(super) fn render_history(
    frame: &mut Frame,
    body: Rect,
    footer: Rect,
    app: &App,
    view: &History,
    mouse: &mut Mouse,
) {
    if view.entries.is_empty() {
        let message = app.review.as_ref().map_or("", |log| log.body.as_str());
        frame.render_widget(
            Paragraph::new(safe(message)).block(Block::bordered().title(" Commits ")),
            body,
        );
        return navigation_footer(frame, footer, mouse, "Esc Changes");
    }
    let hints = match (view.focus, footer.width < 24) {
        (Commits, true) => "Esc  Enter files",
        (Files, true) => "Esc  Enter diff",
        (Commits, _) => "Esc Changes  Enter files  ↑↓ select  Tab focus  ←→ pan  ↑ unpushed",
        (Files, _) => "Esc commits  Enter diff  ↑↓ select  Tab focus  ←→ pan",
        (Patch, true) => "Esc  Home details",
        (Patch, _) => "Esc files  Home details  ↑↓ scroll  ←→ pan  Tab commits",
    };
    navigation_footer(frame, footer, mouse, hints);

    let (commits, files, patch) = match app.sidebar_width(body.width) {
        Some(width) if body.height >= 8 => {
            let [left, patch] =
                Layout::horizontal([Constraint::Length(width), Constraint::Min(0)]).areas(body);
            let [commits, files] =
                Layout::vertical([Constraint::Percentage(55), Constraint::Min(0)]).areas(left);
            (commits, files, patch)
        }
        _ => match view.focus {
            Commits => (body, Rect::ZERO, Rect::ZERO),
            Files => (Rect::ZERO, body, Rect::ZERO),
            Patch => (Rect::ZERO, Rect::ZERO, body),
        },
    };
    let changed = view.detail.as_ref().map_or(&[][..], |c| c.files.as_slice());
    for (area, pane, label, selected, total) in [
        (commits, Commits, "Commits", app.page, view.entries.len()),
        (files, Files, "Changed files", view.file, changed.len()),
    ] {
        if area.is_empty() {
            continue;
        }
        mouse.regions.push((area, Target::History(pane, None)));
        let active = pane == view.focus;
        let border = if active {
            Style::new().cyan()
        } else {
            Style::new().dark_gray()
        };
        let count = if total == 0 {
            String::new()
        } else {
            format!(" • {}/{total}", selected + 1)
        };
        let block = Block::bordered()
            .border_style(border)
            .title(format!(" {label}{count} "));
        let inner = block.inner(area);
        let step = if pane == Commits && inner.height >= 2 {
            2
        } else {
            1
        };
        let capacity = usize::from(inner.height / step);
        let start = selected
            .saturating_sub(capacity / 2)
            .min(total.saturating_sub(capacity));
        let pan = if active { usize::from(view.pan) } else { 0 };
        let clip = |s: &str| {
            safe(s)
                .chars()
                .skip(pan)
                .take(inner.width.into())
                .collect::<String>()
        };
        let selection = |i: usize| {
            if i != selected {
                (" ", Style::new())
            } else if active {
                ("›", Style::new().black().on_cyan().bold())
            } else {
                ("•", Style::new().cyan().bold())
            }
        };
        let mut lines = Vec::new();
        if pane == Commits {
            for (i, entry) in view.entries.iter().enumerate().skip(start).take(capacity) {
                let (mark, style) = selection(i);
                let row = Rect::new(inner.x, inner.y + lines.len() as u16, inner.width, step);
                mouse.regions.push((row, Target::History(pane, Some(i))));
                lines.push(Line::from(format!("{mark} {}", clip(&entry.subject))).style(style));
                if step == 2 {
                    let state = if entry.unpushed { "↑" } else { " " };
                    let short = entry.oid.chars().take(8).collect::<String>();
                    let text = format!("{state} {short}  {}", entry.author_date);
                    lines.push(Line::from(clip(&text)).style(if i == selected {
                        style
                    } else {
                        style.dark_gray()
                    }));
                }
            }
        } else {
            for (i, file) in changed.iter().enumerate().skip(start).take(capacity) {
                let (mark, style) = selection(i);
                let row = Rect::new(inner.x, inner.y + lines.len() as u16, inner.width, step);
                mouse.regions.push((row, Target::History(pane, Some(i))));
                let old = file
                    .old
                    .as_ref()
                    .map(|p| format!("{} → ", p.to_string_lossy()))
                    .unwrap_or_default();
                let path = clip(&format!("{old}{}", file.path.to_string_lossy()));
                lines.push(Line::from(format!("{mark} {} {path}", file.kind)).style(style));
            }
        }
        if total == 0 {
            lines.push(if !view.error.is_empty() {
                Line::from(safe(&view.error)).red()
            } else if view.detail.is_none() {
                Line::from("Loading…")
            } else {
                Line::from("No files changed.")
            });
        }
        frame.render_widget(Paragraph::new(lines).block(block), area);
    }
    if !patch.is_empty() {
        mouse.regions.push((patch, Target::History(Patch, None)));
        render_patch(frame, patch, view, app);
        if patch.height >= 2 && patch.width >= 28 {
            // Keep the start of the commit ID visible beside the switch.
            diff_switch(
                frame,
                Rect::new(patch.x + 14, patch.y, patch.width - 15, patch.height),
                app,
                mouse,
            );
        }
    }
}

fn render_patch(frame: &mut Frame, area: Rect, view: &History, app: &App) {
    let mut block = Block::bordered().border_style(if view.focus == Patch {
        Style::new().cyan()
    } else {
        Style::new().dark_gray()
    });
    let mut lines = Vec::new();
    let mut offset = view.scroll;
    let height = usize::from(area.height.saturating_sub(2));
    let pan = if view.focus == Patch {
        usize::from(view.pan)
    } else {
        0
    };
    if let Some(commit) = &view.detail {
        let filename = commit
            .files
            .get(view.file)
            .map(|f| safe(&f.path.to_string_lossy()))
            .unwrap_or_default();
        block = block.title(format!(" Diff • {filename} "));
        let comparison = if commit.merge {
            "vs first parent • "
        } else {
            ""
        };
        block = block.title_bottom(format!(" {comparison}{} ", safe(&commit.oid)));
        let clip = |s: &str| {
            safe(s)
                .chars()
                .skip(pan)
                .take(area.width.into())
                .collect::<String>()
        };
        let author = Line::from(clip(&format!("Author  {}", commit.author))).cyan();
        let message = commit.message.lines().enumerate().map(|(i, s)| {
            let text = Line::from(clip(s));
            if i == 0 { text.bold() } else { text }
        });
        lines.extend(
            std::iter::once(author)
                .chain(message)
                .skip(offset)
                .take(height),
        );
        offset = offset.saturating_sub(1 + commit.message.lines().count());
    } else {
        block = block.title(" Commit details ");
    }
    if !view.error.is_empty() {
        lines.push(Line::from(safe(&view.error)).red());
    } else if view.detail.as_ref().is_some_and(|c| c.files.is_empty()) {
        lines.push(Line::from("No files changed."));
    } else {
        let patch = PatchView {
            rows: view.rows.get(offset..).unwrap_or_default(),
            horizontal: pan,
            loading: view.rows.is_empty(),
            tab_width: app.tab_width,
            color: app.diff_style == DiffStyle::Color && !app.plain,
            ..Default::default()
        };
        let remaining = height.saturating_sub(lines.len());
        lines.extend(patch_lines(patch, false, area.width.saturating_sub(2).into(), remaining).0);
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::HistoryEntry,
        git::{
            history::{Commit, File},
            status::parse_status,
        },
        workflow::Review,
    };

    fn browser() -> App {
        let mut app = App::default();
        let status = parse_status(b"# branch.head topic\0# branch.oid abc\0").unwrap();
        app.status = Some(status.clone());
        app.review = Some(Review {
            title: "history".into(),
            body: "No commits yet.".into(),
            root: "/tmp/work".into(),
            status,
            steps: vec![],
            guard: vec![],
        });
        let mut view = History::default();
        view.entries = (0..20)
            .map(|i| HistoryEntry {
                oid: format!("{i:02}{}", "a".repeat(38)),
                subject: format!("Commit {i}"),
                author_date: "2026-01-01 Pat".into(),
                unpushed: i == 0,
            })
            .collect();
        view.detail = Some(Commit {
            oid: view.entries[0].oid.clone(),
            author: "Pat <test@example.invalid>".into(),
            message: "Subject\n\ndescription\u{1b}".into(),
            merge: true,
            files: (0..12)
                .map(|i| File {
                    kind: if i == 0 { 'R' } else { 'M' },
                    path: format!("file-{i}.rs").into(),
                    old: (i == 0).then(|| "old\nfile".into()),
                })
                .collect(),
        });
        view.rows = numbered("@@ -3 +7 @@\n-old line\n+new line");
        app.history = Some(view);
        app
    }

    fn draw(app: &App, w: u16, h: u16) -> (String, Mouse) {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        let mut mouse = Mouse::default();
        t.draw(|f| render_with_mouse(f, app, &mut mouse)).unwrap();
        (format!("{}", t.backend()), mouse)
    }

    #[test]
    fn history_uses_the_selected_diff_background() {
        let mut app = browser();
        app.diff_style = crate::app::DiffStyle::Color;
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(110, 24)).unwrap();
        t.draw(|f| render(f, &app)).unwrap();
        let cells = t.backend().buffer();
        assert_eq!(cells[(108, 8)].bg, Color::Reset);
        assert!(matches!(cells[(108,9)].bg, Color::Rgb(r,g,_) if r > g));
        assert!(matches!(cells[(108,10)].bg, Color::Rgb(r,g,_) if g > r));
    }

    #[test]
    fn wheel_only_moves_the_pointed_history_pane() {
        use crate::input::{mouse::Response, workflow_key};
        use crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind::*};
        let mut app = browser();
        let wheel = |app: &mut App, kind, column, row| {
            let (_, mut mouse) = draw(app, 110, 24);
            if let Response::Key(k) = mouse.event(
                app,
                MouseEvent {
                    kind,
                    modifiers: KeyModifiers::NONE,
                    column,
                    row,
                },
            ) {
                workflow_key(app, k);
            }
        };
        wheel(&mut app, ScrollDown, 80, 10);
        let view = app.history.as_ref().unwrap();
        assert_eq!((view.focus, view.scroll, app.page), (Patch, 1, 0));
        wheel(&mut app, ScrollRight, 80, 10);
        assert!(app.history.as_ref().unwrap().pan > 0);
        wheel(&mut app, ScrollDown, 4, 18);
        let view = app.history.as_ref().unwrap();
        assert_eq!(
            (view.focus, view.file, view.pan, app.page),
            (Files, 1, 0, 0)
        );
        wheel(&mut app, ScrollDown, 4, 5);
        assert_eq!(app.history.as_ref().unwrap().focus, Commits);
        assert_eq!(app.page, 1);
        wheel(&mut app, ScrollUp, 4, 1);
        assert_eq!(app.page, 1);
    }

    #[test]
    fn history_clicks_follow_scrolled_rows_and_the_commit_metadata_line() {
        use crate::input::{mouse::Response, workflow_key};
        use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
        let mut app = browser();
        app.page = 19;
        let view = app.history.as_mut().unwrap();
        view.focus = Patch;
        view.file = 11;
        app.selected = 5;
        let click = |app: &mut App, marker: &str, dy, column| {
            let (screen, mut mouse) = draw(app, 110, 24);
            let row = screen
                .lines()
                .position(|line| line.contains(marker))
                .unwrap() as u16;
            match mouse.event(
                app,
                MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    modifiers: crossterm::event::KeyModifiers::NONE,
                    column,
                    row: row + dy,
                },
            ) {
                Response::Key(k) => {
                    workflow_key(app, k);
                }
                Response::Redraw => {}
                _ => panic!("missed {marker}"),
            }
        };
        click(&mut app, "Commit 17", 1, 6);
        assert_eq!(app.page, 17);
        assert_eq!(app.history.as_ref().unwrap().focus, Files);
        click(&mut app, "file-9.rs", 0, 5);
        let view = app.history.as_ref().unwrap();
        assert_eq!((view.focus, view.file), (Patch, 9));
        assert_eq!(app.selected, 5);
        app.history.as_mut().unwrap().focus = Commits;
        click(&mut app, "+new line", 0, 80);
        assert_eq!(app.history.as_ref().unwrap().focus, Patch);
        assert!(!app.focus_patch);
    }

    #[test]
    fn wide_history_shows_commits_files_and_the_selected_patch_together() {
        let mut app = browser();
        let (screen, _) = draw(&app, 110, 24);
        assert_eq!(screen.matches("History").count(), 1);
        for s in [
            "Commits • 1/20",
            "› Commit 0",
            "2026-01-01 Pat",
            "00aaaaa",
            "unpushed",
            "Changed files",
            "R old\\nfile → file-0.rs",
            "-old line",
            "+new line",
            "Enter files",
        ] {
            assert!(screen.contains(s), "{s} in {screen}");
        }
        assert!(!screen.contains("Ctrl-Y"));
        app.page = 19;
        let view = app.history.as_mut().unwrap();
        view.file = 11;
        view.focus = Files;
        let (screen, _) = draw(&app, 90, 16);
        for s in ["Commit 19", "› M file-11.rs", "Enter diff", "+new line"] {
            assert!(screen.contains(s), "{s} in {screen}");
        }
        assert!(!screen.contains("Commit 0"));
    }

    #[test]
    fn narrow_file_list_identifies_the_commit_instead_of_showing_a_worktree_count() {
        let mut app = browser();
        app.page = 7;
        app.history.as_mut().unwrap().focus = Files;
        let (screen, _) = draw(&app, 34, 10);
        let header = screen.lines().nth(1).unwrap();
        assert!(
            header.contains("topic") && header.contains("07aaaaaa"),
            "{header}"
        );
        assert!(!header.contains("local changes"));
    }

    #[test]
    fn compact_history_shows_the_focused_pane_and_empty_history_has_no_file_actions() {
        let mut app = browser();
        for (w, h) in [(34, 10), (20, 6), (92, 18)] {
            app.accessible = w > 80;
            app.history.as_mut().unwrap().focus = Commits;
            let (commits, _) = draw(&app, w, h);
            assert!(
                commits.contains("Commit 0") && commits.contains("Enter files"),
                "{commits}"
            );
            assert!(!commits.contains("file-0.rs"));
            app.history.as_mut().unwrap().focus = Files;
            let (files, _) = draw(&app, w, h);
            assert!(
                files.contains("old\\nfile")
                    && files.contains("Enter diff")
                    && files.contains("Esc"),
                "{files}"
            );
            assert!(!files.contains("Commit 0"));
        }
        app.history = Some(History::default());
        let (screen, _) = draw(&app, 110, 24);
        assert!(screen.contains("No commits yet.") && !screen.contains("Enter files"));
        assert_eq!(screen.matches("History").count(), 1);
        assert!(draw(&app, 8, 1).0.contains("Esc"));
    }

    #[test]
    fn commit_patch_scrolls_from_message_to_numbered_changes_in_small_windows() {
        let mut app = browser();
        app.history.as_mut().unwrap().focus = Patch;
        app.loading = true;
        app.horizontal = 60;
        let (screen, _) = draw(&app, 68, 18);
        for s in [
            "file-0.rs",
            "first parent",
            "Author",
            "Pat",
            "Subject",
            "description\\u{1b}",
            "-old line",
            "7 │ +new line",
        ] {
            assert!(screen.contains(s), "{s} in {screen}");
        }
        assert!(!screen.contains("Loading"));
        app.history.as_mut().unwrap().scroll = 4;
        let (screen, _) = draw(&app, 34, 10);
        assert!(screen.contains("+new line") && !screen.contains("Subject"));
        app.history.as_mut().unwrap().pan = 8;
        assert!(draw(&app, 20, 6).0.contains("+"));
    }

    #[test]
    fn patch_explains_loading_empty_commits_and_unavailable_files() {
        let mut app = browser();
        let view = app.history.as_mut().unwrap();
        view.focus = Patch;
        view.rows.clear();
        assert!(draw(&app, 64, 16).0.contains("Loading"));
        app.history.as_mut().unwrap().error = "File unavailable".into();
        assert!(draw(&app, 64, 16).0.contains("File unavailable"));
        let view = app.history.as_mut().unwrap();
        view.error.clear();
        view.detail.as_mut().unwrap().files.clear();
        assert!(draw(&app, 64, 16).0.contains("No files changed"));
    }
}
