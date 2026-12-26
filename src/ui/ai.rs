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
    let hints = match area.width {
        78.. => "Esc cancel  p Preferences  a Add model  Enter review patch  ↑↓ choose provider",
        45.. => "Esc  p Preferences  a Add model  Enter review",
        _ => "Esc  p Prefs  a Add  Enter review",
    };
    mouse.shortcuts(footer, hints);
    frame.render_widget(Paragraph::new(hints).black().on_cyan().bold(), footer);
    let scope = if !app.partial.is_empty() {
        format!("{} checked • includes selected lines", app.marked.len())
    } else if app.checked {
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
    use crate::ai::Choice;
    let choices = chooser.choices();
    let offset = chooser
        .selected
        .saturating_sub(usize::from(list.height.saturating_sub(1)));
    let rows: Vec<_> = choices
        .iter()
        .enumerate()
        .skip(offset)
        .take(list.height as usize)
        .map(|(i, choice)| {
            let name = match choice {
                Choice::Copilot => hosted.into(),
                Choice::Local(id) => format!("Ollama  •  {}", safe(id)),
                Choice::Saved(index, model) => {
                    let tag = if chooser.models.preferred == Some(*index) {
                        "Default"
                    } else {
                        "Saved"
                    };
                    let service = if model.endpoint.is_empty() {
                        "Ollama".to_owned()
                    } else {
                        safe(&model.endpoint)
                    };
                    format!("{tag}  •  {}  •  {service}", safe(&model.id))
                }
            };
            if chooser.loading.is_none() || matches!(choice, Choice::Saved(..)) {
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
    let mut lines = match choices.get(chooser.selected) {
        Some(Choice::Saved(_, model)) if !model.endpoint.is_empty() => {
            let auth = if model.key_env.is_empty() {
                "No API key".to_owned()
            } else {
                format!("Key variable • {}", safe(&model.key_env))
            };
            vec![Line::from(safe(&model.endpoint)).cyan(), Line::from(auth)]
        }
        Some(Choice::Copilot) if chooser.unavailable => vec![
            "Install a current GitHub CLI with gh copilot, or choose another model."
                .yellow()
                .into(),
        ],
        Some(Choice::Copilot) => vec![
            "Requires gh copilot, GitHub sign-in and Copilot access."
                .cyan()
                .into(),
        ],
        Some(Choice::Saved(_, model))
            if chooser.loading.is_none() && !chooser.local.contains(&model.id) =>
        {
            vec![
                "Ollama model not detected. Install it locally and start Ollama."
                    .yellow()
                    .into(),
            ]
        }
        _ => vec!["Local Ollama server  •  127.0.0.1:11434".cyan().into()],
    };
    if lines.len() == 1 {
        if chooser.loading.is_some() {
            lines.push("Looking for local models…".dark_gray().into());
        } else if !chooser.notice.is_empty() {
            lines.push(Line::from(safe(&chooser.notice)).yellow());
        }
    }
    lines.push("You will review the exact patch before sending it.".into());
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), notes);
}

#[test]
fn saved_models_identify_the_default_and_server_and_share_the_visible_click_target() {
    use crate::ai::{
        Chooser,
        models::{Model, Models},
    };
    let mut app = App::default();
    app.chooser = Some(Chooser {
        models: Models {
            saved: vec![
                Model {
                    id: "demo:1b".into(),
                    ..Default::default()
                },
                Model {
                    id: "org/name".into(),
                    endpoint: "https://example.invalid/v1/chat/completions".into(),
                    key_env: "SAMPLE_KEY".into(),
                },
            ],
            preferred: Some(1),
        },
        selected: 2,
        local: vec!["demo:1b".into(), "slow:1b".into()],
        ..Default::default()
    });
    let mut mouse = Mouse::default();
    for (width, height) in [(95, 16), (36, 9)] {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let buffer = t.backend().buffer();
        let row = mouse
            .regions
            .iter()
            .find_map(|(rect, target)| (*target == Target::Provider(2)).then_some(rect.y))
            .unwrap();
        let text = (0..width)
            .map(|x| buffer[(x, row)].symbol())
            .collect::<String>();
        assert!(
            text.contains("org/name") && text.contains("Default"),
            "{text}"
        );
        if width > 60 {
            let view = format!("{}", t.backend());
            assert!(view.contains("https://example.invalid/v1/chat/completions"));
            assert_eq!(view.matches("demo:1b").count(), 1);
            assert!(view.contains("SAMPLE_KEY"));
        }
    }
}
