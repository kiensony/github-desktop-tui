use super::*;
use crate::app::{Location, Picker};

pub(super) fn render_picker(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    picker: &Picker,
    mouse: &mut Mouse,
) {
    let [panel, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
    let hints =
        "Esc cancel  Enter open  ↑↓ choose  ← parent  → browse  Tab recent/folders  Ctrl-U clear";
    mouse.shortcuts(footer, hints);
    frame.render_widget(Paragraph::new(hints).bold().black().on_cyan(), footer);
    let block = Block::bordered()
        .title(" Open repository ")
        .border_style(Style::new().cyan());
    let inside = block.inner(panel);
    frame.render_widget(block, panel);
    let [folder, entry, rows, detail] = Layout::vertical([
        Constraint::Length(u16::from(inside.height >= 5)),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(inside);
    let location = safe(&picker.directory.to_string_lossy());
    let pan = |s: &str| {
        Line::from(s)
            .width()
            .saturating_sub(inside.width as usize)
            .min(u16::MAX as usize) as u16
    };
    frame.render_widget(
        Paragraph::new(location.as_str())
            .scroll((0, pan(&location)))
            .dark_gray(),
        folder,
    );
    let line = if picker.typed.is_empty() {
        Line::from(vec![
            " Path  ".bold(),
            "▏".cyan(),
            " Type or paste a folder path".dark_gray(),
        ])
    } else {
        Line::from(format!(" Path  {}▏", safe(&picker.typed))).bold()
    };
    let offset = if picker.typed.is_empty() {
        0
    } else {
        pan(&line.to_string())
    };
    frame.render_widget(Paragraph::new(line).scroll((0, offset)), entry);
    let selected = picker.selected;
    let offset = selected.saturating_sub(usize::from(rows.height.saturating_sub(1)));
    let lines: Vec<_> = picker
        .entries
        .iter()
        .enumerate()
        .skip(offset)
        .take(rows.height as usize)
        .map(|(i, e)| {
            let row = Rect::new(rows.x, rows.y + (i - offset) as u16, rows.width, 1);
            mouse.regions.push((row, Target::Picker(i)));
            let name = safe(&e.path.file_name().unwrap_or_default().to_string_lossy());
            let (tag, label) = match e.kind {
                Location::Recent => {
                    let mut label = name;
                    if let Some(r) = app.recent.get(i) {
                        if !r.alias.is_empty() {
                            label = format!("{} • {label}", safe(&r.alias));
                        }
                        if !r.group.is_empty() {
                            label.push_str(&format!("  [{}]", safe(&r.group)));
                        }
                        if r.path == app.root {
                            label.push_str("  (current)");
                        } else if !r.draft.is_empty() {
                            label.push_str("  (draft)");
                        }
                    }
                    ("Recent", label)
                }
                Location::Here => ("Open", "This folder".into()),
                Location::Parent => ("Up", "..".into()),
                Location::Repository => ("Git", name),
                Location::Folder => ("Folder", name),
            };
            let active = i == selected && picker.typed.is_empty();
            let tag = format!("{} {tag:<7}", if active { "›" } else { " " });
            if active {
                Line::from(format!("{tag}{label}")).black().on_cyan().bold()
            } else {
                Line::from(vec![
                    if e.kind == Location::Repository {
                        tag.green()
                    } else {
                        tag.dark_gray()
                    },
                    label.into(),
                ])
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), rows);
    if !picker.error.is_empty() {
        frame.render_widget(Paragraph::new(safe(&picker.error)).yellow(), detail);
    } else if let Some(e) = picker.entries.get(selected) {
        let path = safe(&e.path.to_string_lossy());
        frame.render_widget(
            Paragraph::new(path.as_str()).scroll((0, pan(&path))).cyan(),
            detail,
        );
    }
}
