use super::*;

pub(super) fn render_ai(frame: &mut Frame, area: Rect, app: &App, mouse: &mut Mouse) {
    let [panel, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
    let block = Block::bordered()
        .title(" Generate commit message ")
        .border_style(Style::new().cyan());
    let inner = block.inner(panel);
    frame.render_widget(block, panel);
    if let Some(job) = &app.generating {
        let status = if job.cancel.load(std::sync::atomic::Ordering::Relaxed) {
            "Cancelling request…"
        } else {
            "Generating AI draft…"
        };
        let text = vec![
            Line::from(status).cyan().bold(),
            Line::from(safe(&job.reviewed.title)),
            Line::default(),
            "You can edit the result before reviewing a commit.".into(),
        ];
        frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), inner);
        let hints = "Esc cancel request • keep draft";
        mouse.shortcuts(footer, hints);
        frame.render_widget(Paragraph::new(hints).black().on_cyan().bold(), footer);
        return;
    }
    let Some(chooser) = &app.chooser else { return };
    let hints = "Esc cancel  Enter review patch  ↑↓ choose provider";
    mouse.shortcuts(footer, hints);
    frame.render_widget(Paragraph::new(hints).black().on_cyan().bold(), footer);
    let scope = if app.checked {
        format!("{} checked • full working edits", app.marked.len())
    } else {
        "Staged changes".into()
    };
    let [title, list, notes] = Layout::vertical([
        Constraint::Length(u16::from(inner.height >= 4)),
        Constraint::Min(1),
        Constraint::Length(if inner.height >= 6 { 3 } else { 1 }),
    ])
    .areas(inner);
    frame.render_widget(Paragraph::new(scope).bold(), title);
    let hosted = if chooser.loading.is_some() {
        "Checking providers…"
    } else if chooser.unavailable {
        "GitHub Copilot  •  unavailable"
    } else {
        "GitHub Copilot  •  online"
    };
    let names = std::iter::once(hosted.to_owned()).chain(
        chooser
            .local
            .iter()
            .map(|s| format!("Ollama  •  {}", safe(s))),
    );
    let offset = chooser
        .selected
        .saturating_sub(usize::from(list.height.saturating_sub(1)));
    let rows: Vec<_> = names
        .enumerate()
        .skip(offset)
        .take(list.height as usize)
        .map(|(i, name)| {
            if chooser.loading.is_none() {
                let row = Rect::new(list.x, list.y + (i - offset) as u16, list.width, 1);
                mouse.regions.push((row, Target::Provider(i)));
            }
            if chooser.selected == i {
                Line::from(format!("› {name}")).black().on_cyan().bold()
            } else {
                Line::from(format!("  {name}"))
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(rows), list);
    let mut lines = vec![
        Line::from(if chooser.unavailable && chooser.selected == 0 {
            "Install a current GitHub CLI with gh copilot, or choose an Ollama model."
        } else if chooser.selected == 0 {
            "Requires gh copilot, GitHub sign-in and Copilot access."
        } else {
            "Local Ollama server  •  127.0.0.1:11434"
        })
        .cyan(),
    ];
    if chooser.loading.is_some() {
        lines.push("Looking for local models…".dark_gray().into());
    } else if !chooser.notice.is_empty() {
        lines.push(Line::from(safe(&chooser.notice)).yellow());
    }
    lines.push("You will review the exact patch before sending it.".into());
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), notes);
}
