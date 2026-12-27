use super::*;
use crossterm::event::KeyCode;

#[test]
fn the_selected_file_uses_the_whole_row_and_stays_distinct_from_hover() {
    use crate::{
        app::{Action, palette::Palette},
        git::status::parse_status,
    };
    let mut app = App::default();
    app.update(Action::Refresh(
        parse_status(b"# branch.head main\0# branch.oid abc\0? a\0? b\0").unwrap(),
    ));
    app.palette.selected = Palette::Paper;
    app.sidebar = Some(36);
    let mut mouse = Mouse {
        viewport: Rect::new(0, 0, 100, 20),
        hover: Some(Rect::new(1, 5, 34, 1)),
        ..Default::default()
    };
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(100, 20)).unwrap();
    t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
    let cells = t.backend().buffer();
    let [panel, _, text, _, _, selected, hover, _] = app.palette.swatches().map(Color::from);
    for x in 1..35 {
        assert_eq!((cells[(x, 4)].fg, cells[(x, 4)].bg), (text, selected));
        assert_eq!(cells[(x, 5)].bg, hover);
        assert_eq!(cells[(x, 6)].bg, panel);
    }
    assert_eq!(cells[(35, 4)].bg, panel);
}

pub(super) fn render_files(
    frame: &mut Frame,
    left: Rect,
    app: &App,
    mouse: &mut Mouse,
    scope: &str,
    clean: bool,
) {
    let mut list = Vec::new();
    let rows = left.inner(Margin::new(1, 1));
    let count = usize::from(rows.height);
    let offset = app
        .file_top
        .min(app.visible.len().saturating_sub(count))
        .min(app.selected)
        .max(app.selected.saturating_sub(count.saturating_sub(1)));
    mouse.regions.push((rows, Target::Files(offset)));
    let all = if app.visible.is_empty() {
        ""
    } else {
        if left.width >= 6 && left.height > 0 {
            mouse
                .regions
                .push((Rect::new(left.x + 2, left.y, 3, 1), Target::Control('a')));
        }
        if app
            .visible
            .iter()
            .any(|f| app.partial.contains_key(&f.path))
        {
            "[-] "
        } else if app.visible.iter().all(|f| app.marked.contains(&f.path)) {
            "[x] "
        } else {
            "[ ] "
        }
    };
    for (i, file) in app.visible.iter().enumerate().skip(offset).take(count) {
        let rename = file
            .old
            .as_ref()
            .map(|p| format!("{} → ", safe(&p.to_string_lossy())))
            .unwrap_or_default();
        let selected = i == app.selected;
        let label = format!(
            "{}{} {} {}  {rename}{}",
            if selected { "›" } else { " " },
            if app.partial.contains_key(&file.path) {
                "[-]"
            } else if app.marked.contains(&file.path) {
                "[x]"
            } else if !app.checked && file.xy[0] != b'.' && !file.conflict {
                "[S]"
            } else {
                "[ ]"
            },
            file.xy[0] as char,
            file.xy[1] as char,
            safe(&file.path.to_string_lossy())
        );
        let line = Line::from(label);
        list.push(if selected {
            selected_row(line, rows.width)
        } else if file.conflict {
            line.red()
        } else {
            line
        });
    }
    if list.is_empty() {
        list.push(Line::from(if clean {
            "Working tree clean"
        } else {
            if !rows.is_empty() {
                mouse
                    .regions
                    .push((Rect { height: 1, ..rows }, Target::Key(KeyCode::Esc)));
            }
            "No matches • Esc clear"
        }))
    }
    let (actions, suffix) = if !app.filter.is_empty() {
        ("Esc clear  Space check", "")
    } else if left.width >= 30 {
        ("Space check", " • I W status")
    } else {
        ("Space check", "")
    };
    if left.height >= 2 && left.width >= 4 {
        let footer = Rect::new(left.x + 2, left.bottom() - 1, left.width - 3, 1);
        mouse.shortcuts(footer, actions);
    }
    let block = theme::panel(!app.focus_patch)
        .style(SURFACE)
        .title(format!(" {all}Files • {scope} {} ", safe(&app.filter)))
        .title_bottom(format!(" {actions}{suffix} "));
    frame.render_widget(Paragraph::new(list).block(block), left);
}
