use super::*;
use crossterm::event::KeyCode;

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
            line.black().on_cyan().bold()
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
    let border = if app.focus_patch {
        Style::new().dark_gray()
    } else {
        Style::new().cyan()
    };
    let block = Block::bordered()
        .border_style(border)
        .title(format!(" {all}Files • {scope} {} ", safe(&app.filter)))
        .title_bottom(format!(" {actions}{suffix} "));
    frame.render_widget(Paragraph::new(list).block(block), left);
}
