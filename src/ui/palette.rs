use super::*;
use crate::app::palette::{COLOR_LABELS, PaletteEditor};

pub(super) fn render_fields(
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
