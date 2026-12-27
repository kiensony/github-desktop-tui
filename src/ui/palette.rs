use super::*;
use crate::app::palette::{COLOR_LABELS, PALETTES, PaletteEditor};

#[test]
fn wide_palette_preview_distinguishes_edits_from_the_last_save_and_shows_each_interaction() {
    use crate::app::{ModelPreferences, palette::Palette};
    let mut app = App::default();
    app.palette.selected = Palette::Custom;
    app.palette.custom = Some(app.palette.swatches());
    app.model_preferences = Some(ModelPreferences {
        palette: Some(PaletteEditor {
            draft: app.palette,
            field: Some(6),
            hex: "513464".into(),
        }),
        ..Default::default()
    });
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(110, 24)).unwrap();
    t.draw(|f| render(f, &app)).unwrap();
    let screen = format!("{}", t.backend());
    assert!(screen.contains("Draft") && !screen.contains("Saved"));
    let [_, toolbar, _, _, _, selection, _, _] = app.palette.swatches().map(Color::from);
    let cells = t.backend().buffer();
    for (name, color) in [
        ("Toolbar", toolbar),
        ("Selected row", selection),
        ("Hover highlight", Color::Rgb(81, 52, 100)),
    ] {
        let sample = (0..24)
            .find(|&y| {
                let row = (0..54).map(|x| cells[(x, y)].symbol()).collect::<String>();
                row.contains(name)
            })
            .unwrap();
        assert_eq!(cells[(20, sample)].bg, color);
    }
    assert_ne!(app.palette.swatches()[6], [81, 52, 100]);
}

#[test]
fn hovering_a_palette_or_field_keeps_true_color_samples_visible() {
    use crate::app::ModelPreferences;
    use crossterm::event::KeyCode;
    let mut app = App::default();
    app.model_preferences = Some(ModelPreferences {
        palette: Some(Default::default()),
        ..Default::default()
    });
    let hover = Color::from(app.palette.swatches()[6]);
    let mut mouse = Mouse::default();
    let mut terminal = Terminal::new(ratatui::backend::TestBackend::new(110, 24)).unwrap();
    for target in [Target::Key(KeyCode::Char('2')), Target::PaletteField(4)] {
        mouse.hover = None;
        terminal
            .draw(|f| render_with_mouse(f, &app, &mut mouse))
            .unwrap();
        let row = mouse.regions.iter().find(|(_, t)| *t == target).unwrap().0;
        let cells = terminal.backend().buffer();
        let samples: Vec<_> = (row.x..row.right())
            .filter(|&x| cells[(x, row.y)].symbol() == "█")
            .map(|x| (x, cells[(x, row.y)].fg))
            .collect();
        assert!(!samples.is_empty());
        mouse.hover = Some(row);
        terminal
            .draw(|f| render_with_mouse(f, &app, &mut mouse))
            .unwrap();
        let cells = terminal.backend().buffer();
        assert_eq!(cells[(row.x, row.y)].bg, hover);
        for (x, fg) in samples {
            assert_eq!(cells[(x, row.y)].fg, fg);
            assert!(!cells[(x, row.y)].modifier.contains(Modifier::UNDERLINED));
        }
    }
}

#[test]
fn palette_choices_distinguish_saved_and_preview_and_fit_a_compact_window() {
    use crate::app::{ModelPreferences, palette::Palette};
    use crossterm::event::KeyCode;
    let mut app = App::default();
    let mut editor = PaletteEditor::default();
    editor.draft.selected = Palette::Paper;
    app.model_preferences = Some(ModelPreferences {
        palette: Some(editor),
        ..Default::default()
    });
    let mut mouse = Mouse::default();
    for (width, height) in [
        (110, 24),
        (76, 16),
        (46, 11),
        (34, 10),
        (28, 8),
        (12, 5),
        (2, 2),
    ] {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let screen = format!("{}", t.backend());
        if width >= 28 {
            for (i, (_, name)) in PALETTES.iter().enumerate() {
                assert!(screen.contains(name), "Missing {name} at {width}x{height}");
                let target = Target::Key(KeyCode::Char((b'1' + i as u8) as char));
                let (area, _) = mouse.regions.iter().find(|(_, t)| *t == target).unwrap();
                let row = (area.x..area.right())
                    .map(|x| t.backend().buffer()[(x, area.y)].symbol())
                    .collect::<String>();
                assert!(row.contains(name));
                assert_eq!(row.contains("Saved"), *name == "Slate");
                assert_eq!(row.contains('›'), *name == "Paper");
            }
            assert!(screen.contains("Enter Save") && screen.contains("e Edit"));
            assert!(
                mouse
                    .regions
                    .iter()
                    .any(|(_, t)| *t == Target::Key(KeyCode::Enter))
            );
        }
        if width >= 76 {
            for label in ["#F8FAFC", "Preview", "Accent", "Hover", "Border"] {
                assert!(screen.contains(label), "Missing {label}");
            }
            assert!(
                mouse
                    .regions
                    .iter()
                    .any(|(_, t)| *t == Target::PaletteField(4))
            );
        }
    }
    app.plain = true;
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(34, 10)).unwrap();
    t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
    let text = format!("{}", t.backend());
    assert!(text.contains("Plain mode") && !text.contains('█'));
}

pub(super) fn render_palette(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    editor: &PaletteEditor,
    notice: &str,
    mouse: &mut Mouse,
) {
    use crate::app::palette::{Palette, PaletteSettings};
    use crossterm::event::KeyCode;
    if area.is_empty() {
        return;
    }
    let preview = editor.preview().unwrap_or(editor.draft);
    let editing = editor.field.is_some();
    let split = area.width >= 58 && area.height >= 9;
    let inset = (area.width.saturating_sub(86) / 2).max(u16::from(area.width >= 30));
    let inner = area.inner(Margin::new(inset, u16::from(area.height >= 20)));
    let heading = match inner.height {
        11.. => 2,
        10 => 1,
        _ => 0,
    };
    let note_rows = if !notice.is_empty() && notice.len() > usize::from(inner.width) {
        2.min(inner.height.saturating_sub(1))
    } else {
        u16::from(inner.height >= 6 || (inner.height >= 2 && (editing || !notice.is_empty())))
    };
    let [content, note] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(note_rows)]).areas(inner);
    let (list, fields) = if split {
        let [left, _, right] = Layout::horizontal([
            Constraint::Length((inner.width - 4) / 2),
            Constraint::Length(4),
            Constraint::Min(0),
        ])
        .areas(content);
        (left, right)
    } else if editing {
        (Rect::default(), content)
    } else {
        (content, Rect::default())
    };
    if !fields.is_empty() {
        let [title, rows] =
            Layout::vertical([Constraint::Length(heading), Constraint::Min(1)]).areas(fields);
        let caption = if editing {
            "Edit Custom   •   #RRGGBB"
        } else if fields.width < 29 {
            "Colors   •   e Edit"
        } else {
            "Colors   •   e Edit as Custom"
        };
        frame.render_widget(Line::from(caption).fg(ACCENT).bold(), title);
        if !editing && !title.is_empty() {
            let action = Rect::new(
                title.x + 13,
                title.y,
                caption.chars().count() as u16 - 13,
                1,
            );
            mouse
                .regions
                .push((action, Target::Key(KeyCode::Char('e'))));
        }
        render_fields(frame, rows, editor, app.plain, mouse);
    }
    if !list.is_empty() {
        let [title, rows] =
            Layout::vertical([Constraint::Length(heading), Constraint::Min(1)]).areas(list);
        frame.render_widget(Line::from("Palettes").fg(ACCENT).bold(), title);
        let index = PALETTES
            .iter()
            .position(|&(p, _)| p == preview.selected)
            .unwrap_or_default();
        let first = index.saturating_sub(usize::from(rows.height.saturating_sub(1)));
        let step = if rows.height >= 12 { 2 } else { 1 };
        let visible = (rows.y..rows.bottom()).step_by(step);
        for ((i, &(selected, name)), y) in PALETTES.iter().enumerate().skip(first).zip(visible) {
            let active = i == index;
            let marker = if active { "›" } else { " " };
            let label = format!("{marker} {}  {name:<6}", i + 1);
            let row = Rect {
                y,
                height: 1,
                ..rows
            };
            let style = if active {
                SELECTED
            } else if editing {
                SURFACE.fg(MUTED)
            } else {
                SURFACE
            };
            frame.render_widget(Paragraph::new(label).style(style), row);
            if row.width >= 26 && !app.plain {
                let colors = PaletteSettings {
                    selected,
                    ..preview
                }
                .swatches();
                let x = row.x + 12;
                for (n, role) in [4, 5, 6, 7].into_iter().enumerate() {
                    let chip = Rect::new(x + n as u16 * 2, row.y, 2, 1);
                    frame.render_widget("██".fg(Color::from(colors[role])), chip);
                }
            }
            let draft = selected == Palette::Custom && preview.custom != app.palette.custom;
            if (draft || app.palette.selected == selected) && row.width >= 17 {
                let badge = Rect::new(row.right() - 5, y, 5, 1);
                frame.render_widget(if draft { "Draft" } else { "Saved" }.bold(), badge);
            }
            if !editing {
                let key = KeyCode::Char((b'1' + i as u8) as char);
                mouse.regions.push((row, Target::Key(key)));
            }
        }
        if rows.height >= 15 && rows.width >= 22 {
            let sample = Rect::new(rows.x, rows.y + 10, rows.width, 5);
            render_sample(frame, sample, app.plain);
        }
    }
    let message = if !notice.is_empty() {
        notice
    } else if app.plain {
        "Plain mode • colors hidden"
    } else if editing {
        "Type or paste #RRGGBB"
    } else if preview != app.palette {
        "Preview • Enter to save"
    } else {
        "Applies to all repositories"
    };
    frame.render_widget(
        Paragraph::new(message).fg(ACCENT).wrap(Wrap { trim: true }),
        note,
    );
}

/// Use the same styles as the rest of the app so edits are visible before saving.
fn render_sample(frame: &mut Frame, area: Rect, plain: bool) {
    let block = theme::panel(false).style(SURFACE).title(" Preview ");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let hover = if plain { HOVERED.reversed() } else { HOVERED };
    let examples = [
        ("  Toolbar", BAR.fg(ACCENT).bold()),
        ("› Selected row", SELECTED),
        ("  Hover highlight", hover),
    ];
    for ((text, style), y) in examples.into_iter().zip(inner.y..inner.bottom()) {
        frame.render_widget(
            Paragraph::new(text).style(style),
            Rect {
                y,
                height: 1,
                ..inner
            },
        );
    }
}

fn render_fields(
    frame: &mut Frame,
    area: Rect,
    editor: &PaletteEditor,
    plain: bool,
    mouse: &mut Mouse,
) {
    if area.is_empty() {
        return;
    }
    let colors = editor.preview().unwrap_or(editor.draft).swatches();
    let step = if area.height >= 15 { 2 } else { 1 };
    let first = editor
        .field
        .unwrap_or(0)
        .saturating_sub(usize::from(area.height - 1));
    for (index, y) in (first..colors.len()).zip((area.y..area.bottom()).step_by(step)) {
        let active = editor.field == Some(index);
        let [r, g, b] = colors[index];
        let hex = if active && !editor.hex.is_empty() {
            format!("#{:·<6}", editor.hex)
        } else {
            format!("#{r:02X}{g:02X}{b:02X}")
        };
        let row = Rect::new(area.x, y, area.width.min(44), 1);
        let value_width = 10.min(row.width);
        let value = Rect::new(row.right() - value_width, y, value_width, 1);
        let marker = if active { "›" } else { " " };
        let label = format!("{marker} {}", COLOR_LABELS[index]);
        let style = if active { SELECTED } else { SURFACE };
        frame.render_widget(Paragraph::new(label).style(style), row);
        if !plain && row.width >= 26 {
            let sample = Rect::new(value.x - 4, y, 3, 1);
            frame.render_widget("███".fg(Color::Rgb(r, g, b)), sample);
        }
        let field = if active { SELECTED } else { BAR };
        frame.render_widget(Paragraph::new(format!(" {hex} ")).style(field), value);
        mouse.regions.push((row, Target::PaletteField(index)));
        if active {
            let caret = value.x + (2 + editor.hex.len() as u16).min(value.width - 1);
            frame.set_cursor_position((caret, y));
        }
    }
}

#[test]
fn editing_colors_scrolls_to_the_active_row_shows_hex_and_intercepts_clicks() {
    use crate::{app::ModelPreferences, input::mouse::Response};
    use crossterm::event::{KeyCode, MouseButton, MouseEvent, MouseEventKind};
    let mut app = App::default();
    app.model_preferences = Some(ModelPreferences {
        palette: Some(PaletteEditor {
            field: Some(7),
            hex: "AB12F0".into(),
            ..Default::default()
        }),
        ..Default::default()
    });
    let mut mouse = Mouse::default();
    for (w, h) in [(110, 24), (54, 13), (34, 10), (28, 7), (14, 5), (1, 1)] {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let screen = format!("{}", t.backend());
        assert!(!mouse.regions.iter().any(|(_, t)| matches!(
            t,
            Target::Menu(_) | Target::ModelRow(_) | Target::Key(KeyCode::Char('a'))
        )));
        if w >= 28 {
            for label in ["Border", "#AB12F0", "Ctrl-S", "Tab", "Esc"] {
                assert!(screen.contains(label), "{label} missing at {w}x{h}");
            }
            assert!(
                mouse
                    .regions
                    .iter()
                    .any(|(_, t)| *t == Target::Control('s'))
            );
            assert!(
                mouse
                    .regions
                    .iter()
                    .any(|(_, t)| *t == Target::PaletteField(7))
            );
            if h >= 13 {
                assert!(COLOR_LABELS.iter().all(|label| screen.contains(label)));
            }
        }
    }
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(110, 24)).unwrap();
    t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
    let row = mouse
        .regions
        .iter()
        .find(|(_, t)| *t == Target::PaletteField(4))
        .unwrap()
        .0;
    let click = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: row.x + 1,
        row: row.y,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    assert!(matches!(mouse.event(&mut app, click), Response::Redraw));
    let editor = app
        .model_preferences
        .as_ref()
        .unwrap()
        .palette
        .as_ref()
        .unwrap();
    assert_eq!(editor.field, Some(4));
    assert_eq!(editor.draft.swatches()[7], [171, 18, 240]);
    assert_eq!(app.palette, Default::default());
}
