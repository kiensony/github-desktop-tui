use super::*;
use crate::app::{History, HistoryPane::*};

pub(super) fn render_patch(frame: &mut Frame, area: Rect, view: &History, tab_width: usize) {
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
            tab_width,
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
