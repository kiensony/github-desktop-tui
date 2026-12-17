use super::*;
use crate::app::{ModelForm, ModelPreferences};

pub(super) fn render_form(
    frame: &mut Frame,
    area: Rect,
    panel: &ModelPreferences,
    form: &ModelForm,
    mouse: &mut Mouse,
) {
    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
    let hints = if area.width >= 48 {
        "Esc cancel  Ctrl-S save  Tab next  Ctrl-U clear"
    } else {
        "Esc  Ctrl-S save  Tab next"
    };
    mouse.shortcuts(footer, hints);
    frame.render_widget(Paragraph::new(hints).black().on_cyan().bold(), footer);
    let title = if form.editing.is_some() {
        " Edit model "
    } else {
        " Add model "
    };
    let block = Block::bordered()
        .title(title)
        .border_style(Style::new().cyan());
    let inner = block
        .inner(body)
        .inner(Margin::new(u16::from(area.width >= 40), 0));
    frame.render_widget(block, body);
    if inner.is_empty() {
        return;
    }
    let step = match inner.height {
        11.. => 3,
        7.. => 2,
        _ => 1,
    };
    let mut y = inner.y;
    if inner.height >= 14 {
        frame.render_widget(
            Paragraph::new("AI models  /  Commit messages across all repositories").bold(),
            Rect { height: 1, ..inner },
        );
        y += 2;
    }
    let fields = [
        (
            "Model ID",
            "Model",
            "Model name from your provider",
            "Required",
        ),
        (
            "API URL",
            "URL",
            "https://example.com/v1",
            "Blank for local Ollama",
        ),
        (
            "API key variable",
            "Key env",
            "MODEL_API_KEY",
            "Optional • never paste a secret",
        ),
    ];
    for (i, (long, short, example, help)) in fields.into_iter().enumerate() {
        let active = i == form.field;
        if inner.height < 3 && !active {
            continue;
        }
        if y >= inner.bottom() {
            break;
        }
        let value = &form.values[i];
        let row = Rect {
            y,
            height: 1,
            ..inner
        };
        let label = if step > 1 {
            frame.render_widget(
                Line::from(vec![long.bold(), format!("   {help}").dark_gray()]),
                row,
            );
            mouse
                .regions
                .push((row, Target::ModelField(i, value.len())));
            0
        } else {
            let width = 8.min(inner.width / 2);
            let label = Rect { width, ..row };
            frame.render_widget(Paragraph::new(short).bold(), label);
            mouse
                .regions
                .push((label, Target::ModelField(i, value.len())));
            width
        };
        let field = Rect::new(row.x + label, y + u16::from(step > 1), row.width - label, 1);
        let caret = form.caret.min(value.len());
        let offset = if active {
            caret.saturating_sub(usize::from(field.width.saturating_sub(1)))
        } else {
            0
        };
        let style = if active {
            Style::new().black().on_cyan()
        } else {
            Style::new().white().on_dark_gray()
        };
        let text = if value.is_empty() {
            Line::from(example).italic().dim()
        } else {
            Line::from(safe(value))
        };
        frame.render_widget(
            Paragraph::new(text).style(style).scroll((0, offset as u16)),
            field,
        );
        mouse.regions.push((field, Target::ModelField(i, offset)));
        if active {
            frame.set_cursor_position((field.x + (caret - offset) as u16, field.y));
        }
        y += step;
    }
    if y < inner.bottom() {
        let tip = if !panel.notice.is_empty() {
            Span::raw(safe(&panel.notice)).yellow().bold()
        } else if form.field == 2 {
            "Enter the variable name only. Leave blank if no API key is required.".cyan()
        } else if form.field == 1 {
            "Chat Completions base URL or full endpoint. HTTP is limited to loopback.".cyan()
        } else {
            "Use an installed Ollama model ID with a blank URL, or enter a custom model ID and API URL.".cyan()
        };
        frame.render_widget(
            Paragraph::new(tip).wrap(Wrap { trim: true }),
            Rect {
                y,
                height: inner.bottom() - y,
                ..inner
            },
        );
    }
}

#[test]
fn model_form_keeps_the_focused_url_visible_and_blocks_underlying_controls() {
    let mut app = App::default();
    let url = format!("https://example.invalid/{}/v1", "path".repeat(35));
    app.chooser = Some(Default::default());
    app.model_preferences = Some(ModelPreferences {
        form: Some(ModelForm {
            field: 1,
            caret: url.len(),
            values: ["reviewer".into(), url, "SAMPLE_KEY".into()],
            ..Default::default()
        }),
        ..Default::default()
    });
    let mut mouse = Mouse::default();
    for (w, h) in [(108, 24), (36, 10), (28, 7), (14, 4), (2, 2)] {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let screen = format!("{}", t.backend());
        assert!(!screen.contains("GitHub Copilot"));
        assert!(
            !mouse
                .regions
                .iter()
                .any(|(_, target)| matches!(target, Target::Menu(_) | Target::Provider(_)))
        );
        if w >= 28 {
            for hint in ["Add model", "reviewer", "/v1", "Ctrl-S", "Esc"] {
                assert!(screen.contains(hint), "{hint} at {w}x{h}");
            }
            assert!(
                mouse
                    .regions
                    .iter()
                    .any(|(_, target)| matches!(target,Target::ModelField(1, n) if *n>0))
            );
            assert!(
                mouse
                    .regions
                    .iter()
                    .any(|(_, target)| matches!(target, Target::Control('s')))
            );
        }
        if w > 60 {
            for hint in ["Ollama", "API URL", "variable", "SAMPLE_KEY", "Ctrl-U"] {
                assert!(screen.contains(hint), "{hint}");
            }
        }
    }
}
