use super::*;
use crate::app::{ModelForm, ModelPreferences};

#[test]
fn preferences_tabs_keep_the_switch_visible_and_clickable_without_covering_model_actions() {
    use crossterm::event::KeyCode;
    let mut app = App::default();
    app.model_preferences = Some(Default::default());
    let mut mouse = Mouse::default();
    for (width, height) in [(110, 24), (46, 12), (34, 10), (28, 7)] {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
        for colors in [false, true] {
            app.model_preferences.as_mut().unwrap().palette = colors.then(Default::default);
            t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
            let text = format!("{}", t.backend());
            let title = if width >= 32 {
                "Color palette"
            } else {
                "Colors"
            };
            assert!(text.contains(title) && text.contains("AI models"), "{text}");
            if width >= 46 {
                assert!(text.contains("Preferences"));
            }
            let (tab, _) = mouse
                .regions
                .iter()
                .find(|(_, target)| *target == Target::Key(KeyCode::Tab))
                .unwrap();
            let row = u16::from(height >= 10);
            assert_eq!(tab.y, row);
            let cells = t.backend().buffer();
            let switch = (tab.x..tab.right())
                .map(|x| cells[(x, row)].symbol())
                .collect::<String>();
            assert_eq!(
                switch.trim(),
                format!("Tab {}", if colors { "AI models" } else { title })
            );
        }
    }
    let panel = app.model_preferences.as_mut().unwrap();
    panel.palette = None;
    panel.removing = true;
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(90, 20)).unwrap();
    t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
    assert!(
        !mouse
            .regions
            .iter()
            .any(|(_, target)| *target == Target::Key(KeyCode::Tab))
    );
}

fn preferences_panel(
    area: Rect,
    panel: &ModelPreferences,
    mouse: &mut Mouse,
) -> ratatui::widgets::Block<'static> {
    use crossterm::event::KeyCode;
    let palette = if area.width >= 32 {
        "Color palette"
    } else {
        "Colors"
    };
    let (current, other) = if panel.palette.is_some() {
        (palette, "AI models")
    } else {
        ("AI models", palette)
    };
    let title = if area.width >= 46 {
        format!(" Preferences • {current} ")
    } else {
        format!(" {current} ")
    };
    let can_switch = !panel.removing
        && panel
            .palette
            .as_ref()
            .is_none_or(|editor| editor.field.is_none());
    let switch = Line::from(vec![
        " Tab ".fg(ACCENT).bold(),
        format!("{other} ").fg(TEXT),
    ])
    .style(BAR);
    let fits = title.chars().count() + switch.width() + 2 <= usize::from(area.width);
    let block = theme::panel(true).style(SURFACE).title(title);
    if can_switch && fits && area.height > 0 {
        let width = switch.width() as u16;
        let tab = Rect::new(area.right() - 1 - width, area.y, width, 1);
        mouse.regions.push((tab, Target::Key(KeyCode::Tab)));
        block.title(switch.right_aligned())
    } else {
        block
    }
}

pub(super) fn render_preferences(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    panel: &ModelPreferences,
    mouse: &mut Mouse,
) {
    if let Some(editor) = &panel.palette {
        let [body, footer] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
        let block = preferences_panel(body, panel, mouse);
        let inner = block.inner(body);
        frame.render_widget(block, body);
        let hints = match (editor.field, area.width) {
            (Some(_), 60..) => "Esc cancel  Tab next  Enter apply  Ctrl-S save  Ctrl-U clear",
            (Some(_), 28..) => "Esc  Tab  Enter  Ctrl-S save",
            (Some(_), _) => "Esc  Ctrl-S  Tab",
            (None, 47..) => "Esc back  ↑↓ preview  e Edit colors  Enter Save",
            (None, _) => "Esc  e Edit  Enter Save",
        };
        navigation_footer(frame, footer, mouse, hints);
        let [fields, message] = Layout::vertical([
            Constraint::Min(1),
            Constraint::Length(u16::from(inner.height > 1)),
        ])
        .areas(inner);
        palette::render_fields(frame, fields, editor, app.plain, mouse);
        let tip = if panel.notice.is_empty() {
            "Enter #RRGGBB to edit Custom"
        } else {
            &panel.notice
        };
        frame.render_widget(Line::from(tip).fg(ACCENT), message);
        return;
    }
    if let Some(form) = &panel.form {
        return render_form(frame, area, panel, form, mouse);
    }
    let current = panel
        .selected
        .checked_sub(1)
        .and_then(|i| panel.models.saved.get(i));
    let split = !panel.removing && current.is_some() && area.width < 47 && area.height >= 7;
    let [body, primary, footer] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(u16::from(split)),
        Constraint::Length(1),
    ])
    .areas(area);
    let block = preferences_panel(body, panel, mouse);
    let inner = block
        .inner(body)
        .inner(Margin::new(u16::from(area.width >= 40), 0));
    frame.render_widget(block, body);
    let large = area.width >= 40 && area.height >= 8;
    if split {
        let action = "Enter Set default";
        let button = Rect {
            width: primary.width.min(action.len() as u16),
            ..primary
        };
        mouse.shortcuts(button, action);
        frame.render_widget(Paragraph::new(action).black().on_green().bold(), button);
    }
    let hints = match (panel.removing, large, current.is_some(), area.width) {
        (true, false, ..) => "Esc cancel  enlarge terminal",
        (true, true, ..) => "Esc cancel",
        (false, _, true, 58..) => "Esc back  a Add model  Enter Set default  e Edit  d Remove",
        (false, _, true, 47..) => "Esc  a Add  e Edit  d Remove  Enter Set default",
        (false, _, true, 28..) if split => "Esc  a Add  e Edit  d Remove",
        (false, _, true, _) if split => "Esc  a Add  e  d",
        (false, _, true, _) => "Esc  a  e  d  Enter",
        (false, _, false, 38..) => "Esc back  a Add model  Enter Automatic",
        (false, _, false, 27..) => "Esc  a Add  Enter Automatic",
        (false, _, false, _) => "Esc  a Add  Enter",
    };
    navigation_footer(frame, footer, mouse, hints);
    if panel.removing {
        if let Some(model) = current {
            let destination = if model.endpoint.is_empty() {
                "Local Ollama".to_owned()
            } else {
                safe(&model.endpoint)
            };
            let lines = vec![
                Line::from(format!("Remove {}?", safe(&model.id)))
                    .yellow()
                    .bold(),
                destination.into(),
                "Remove this entry for all repositories. The model stays installed.".into(),
                Line::from(safe(&panel.notice)).yellow(),
            ];
            frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
            if large {
                confirmation(frame, footer, mouse, "remove", app.armed);
            }
        }
        return;
    }
    let [header, rows, details] = Layout::vertical([
        Constraint::Length(if inner.height >= 7 { 2 } else { 0 }),
        Constraint::Min(1),
        Constraint::Length(match inner.height {
            10.. => 5,
            6.. => 2,
            3.. => 1,
            _ => 0,
        }),
    ])
    .areas(inner);
    if !header.is_empty() {
        let action = " a Add model ";
        let button = Rect {
            width: header.width.min(action.len() as u16),
            height: 1,
            ..header
        };
        frame.render_widget(Paragraph::new(action).black().on_green().bold(), button);
        mouse
            .regions
            .push((button, Target::Key(crossterm::event::KeyCode::Char('a'))));
        let caption = Rect::new(button.right(), header.y, header.width - button.width, 1);
        frame.render_widget(
            Paragraph::new(if caption.width >= 52 {
                "  Default for commit messages across all repositories"
            } else if caption.width >= 24 {
                "  For all repositories"
            } else {
                ""
            })
            .bold(),
            caption,
        );
    }
    let first = panel
        .selected
        .saturating_sub(rows.height.saturating_sub(1) as usize);
    let default = panel.models.preferred.map_or(0, |i| i + 1);
    for (index, y) in (first..=panel.models.saved.len()).zip(rows.y..rows.bottom()) {
        let row = Rect {
            y,
            height: 1,
            ..rows
        };
        let active = panel.selected == index;
        let cursor = if active { "›" } else { " " };
        let mark = if default == index {
            "Default"
        } else {
            "       "
        };
        let label = if index == 0 {
            if panel.models.saved.iter().any(|m| !m.endpoint.is_empty()) {
                "Automatic  •  Copilot → Ollama → first saved API".into()
            } else {
                "Automatic  •  Copilot → Ollama".into()
            }
        } else {
            let model = &panel.models.saved[index - 1];
            let target = if model.endpoint.is_empty() {
                "Ollama".into()
            } else {
                safe(&model.endpoint)
            };
            format!("{index}  {}  •  {target}", safe(&model.id))
        };
        let line = Line::from(format!("{cursor} {mark}  {label}"));
        let line = if active {
            line.black().on_cyan().bold()
        } else if default == index {
            line.green().bold()
        } else {
            line
        };
        frame.render_widget(line, row);
        mouse.regions.push((row, Target::ModelRow(index)));
    }
    let mut notes = vec![];
    if !panel.notice.is_empty() {
        notes.push(Line::from(safe(&panel.notice)).yellow().bold());
    }
    if let Some(model) = current {
        if model.endpoint.is_empty() {
            notes.push("Local Ollama  •  127.0.0.1:11434".cyan().into());
        } else {
            notes.push(Line::from(safe(&model.endpoint)).cyan());
            notes.push(if model.key_env.is_empty() {
                "No API key".into()
            } else {
                Line::from(format!("Key variable  •  {}", safe(&model.key_env)))
            });
        }
    } else {
        notes.push(
            "Add an installed Ollama model or a Chat Completions API."
                .cyan()
                .into(),
        );
    }
    notes.push("You will review each patch before sending it.".into());
    frame.render_widget(Paragraph::new(notes).wrap(Wrap { trim: true }), details);
}

fn render_form(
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
    navigation_footer(frame, footer, mouse, hints);
    let title = if form.editing.is_some() {
        " Edit model "
    } else {
        " Add model "
    };
    let block = theme::panel(true).style(SURFACE).title(title);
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
        ("Model ID", "Model", "Enter model ID", "Required"),
        (
            "API URL",
            "URL",
            if step == 1 {
                "Blank for Ollama"
            } else {
                "Chat Completions base URL or full endpoint"
            },
            "Blank for local Ollama",
        ),
        (
            "API key variable",
            "Key env",
            "Optional",
            "Never paste your API key",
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
                Line::from(vec![long.bold(), format!("   {help}").fg(MUTED)]),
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
            "Use a name like MODEL_API_KEY. Leave blank if your server needs no key.".cyan()
        } else if form.field == 1 {
            "Use HTTPS or a local URL such as http://localhost:1234/v1.".cyan()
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
fn empty_fields_explain_ollama_and_optional_key_even_without_styling() {
    let mut app = App::default();
    app.model_preferences = Some(ModelPreferences {
        form: Some(ModelForm {
            field: 2,
            ..Default::default()
        }),
        ..Default::default()
    });
    for (w, h) in [(100, 22), (40, 10), (28, 7)] {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        t.draw(|f| render_with_mouse(f, &app, &mut Mouse::default()))
            .unwrap();
        let view = format!("{}", t.backend());
        for label in ["Ollama", "Optional"] {
            assert!(view.contains(label), "{label} missing at {w}x{h}");
        }
        assert!(!view.contains("https://example.com/v1"));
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

#[test]
fn preferences_show_saved_rows_and_keep_removal_separate_from_editing() {
    use crate::ai::models::{Model, Models};
    let mut app = App::default();
    app.model_preferences = Some(ModelPreferences {
        models: Models {
            saved: (1..=20)
                .map(|n| Model {
                    id: format!("custom-{n}"),
                    endpoint: "https://example.invalid/v1/chat/completions".into(),
                    key_env: "MODEL_KEY".into(),
                })
                .collect(),
            preferred: Some(19),
        },
        ..Default::default()
    });
    let mut mouse = Mouse::default();
    let mut auto = Terminal::new(ratatui::backend::TestBackend::new(85, 18)).unwrap();
    auto.draw(|f| render_with_mouse(f, &app, &mut mouse))
        .unwrap();
    assert!(format!("{}", auto.backend()).contains("Copilot → Ollama → first saved API"));
    app.model_preferences.as_mut().unwrap().selected = 20;
    for (w, h) in [(100, 22), (40, 8), (34, 9), (28, 7), (12, 3), (1, 1)] {
        for removing in [false, true] {
            app.model_preferences.as_mut().unwrap().removing = removing;
            let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
            t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
            let text = format!("{}", t.backend());
            let target = |action| mouse.regions.iter().any(|(_, t)| *t == action);
            assert_eq!(target(Target::Control('y')), removing && w >= 40 && h >= 8);
            assert!(!target(Target::Menu(0)));
            if w >= 28 && !removing {
                for hint in ["Add", "Edit", "Remove", "Enter Set default"] {
                    assert!(text.contains(hint), "{hint} missing at {w}x{h}");
                }
                assert!(target(Target::Key(crossterm::event::KeyCode::Enter)));
            }
            if w >= 34 {
                assert!(text.contains("custom-20"), "{text}");
                assert_eq!(target(Target::ModelRow(20)), !removing);
                if !removing {
                    assert!(text.contains("Default") && text.contains("Add"));
                    assert!(target(Target::Key(crossterm::event::KeyCode::Char('a'))));
                }
            }
            if w > 60 {
                assert!(text.contains("example.invalid"));
                if removing {
                    assert!(text.contains("Remove") && text.contains("Ctrl-Y"));
                } else {
                    assert!(text.contains("MODEL_KEY") && text.contains("Set default"));
                }
            }
        }
    }
}
