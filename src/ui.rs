mod accounts;
mod ai;
mod clone;
mod code;
mod editor;
mod files;
mod history;
mod palette;
mod picker;
mod preferences;
mod review;
mod theme;
mod welcome;
use crate::{
    app::{App, DiffStyle},
    git::status::Branch,
    input::mouse::{Mouse, Target},
    input::{Divider, HELP, HINTS, MOUSE_HINTS, PALETTE_HINTS},
};
use ratatui::{
    prelude::*,
    widgets::{Paragraph, Wrap},
};
use theme::*;

#[derive(Debug, Clone)]
pub struct Row {
    pub text: String,
    pub numbers: (Option<usize>, Option<usize>),
}
pub fn numbered(patch: &str) -> Vec<Row> {
    let mut positions = None;
    patch
        .lines()
        .map(|line| {
            let mut numbers = (None, None);
            if line.starts_with("diff --git ") {
                positions = None
            }
            if let Some(header) = line.strip_prefix("@@ ") {
                let mut ranges = header
                    .split_whitespace()
                    .take(2)
                    .map(|s| s.get(1..)?.split(',').next()?.parse::<usize>().ok());
                positions = ranges.next().flatten().zip(ranges.next().flatten());
            } else if let Some((old, new)) = &mut positions {
                if line.starts_with([' ', '-']) {
                    numbers.0 = Some(*old);
                    *old = old.saturating_add(1)
                }
                if line.starts_with([' ', '+']) {
                    numbers.1 = Some(*new);
                    *new = new.saturating_add(1)
                }
            }
            Row {
                text: line.to_owned(),
                numbers,
            }
        })
        .collect()
}
pub fn safe(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        if c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}') {
            out.extend(c.escape_debug())
        } else {
            out.push(c)
        }
    }
    out
}

// A single ink color keeps the code legible on all three diff backgrounds.
const CODE: Style = Style::new()
    .fg(Color::Rgb(211, 218, 226))
    .bg(Color::Rgb(38, 41, 46));
const ADDED: Style = CODE.bg(Color::Rgb(28, 56, 30));
const REMOVED: Style = CODE.bg(Color::Rgb(70, 34, 40));
const CHECKED_GUTTER: Style = Style::new()
    .fg(Color::Rgb(229, 237, 255))
    .bg(Color::Rgb(26, 64, 133));

/// Rows already start at the visible offset in either Changes or History.
#[derive(Default)]
struct PatchView<'a> {
    rows: &'a [Row],
    horizontal: usize,
    query: &'a str,
    tab_width: usize,
    loading: bool,
    color: bool,
    checks: Option<PatchChecks<'a>>,
}

struct PatchChecks<'a> {
    app: &'a App,
    mouse: &'a mut Mouse,
    area: Rect,
    split: u16,
    cursor: bool,
}

impl PatchChecks<'_> {
    /// Called in display order. Paired deletions and additions have different
    /// source offsets even when drawn on the same terminal row.
    fn checkbox(&mut self, offset: usize, old: bool, y: usize) -> (Span<'static>, bool) {
        let app = self.app;
        let index = app.scroll + offset;
        let row = &app.rows[index];
        let hunk = row.text.starts_with("@@ ");
        if !hunk && row.numbers.0.is_some() == row.numbers.1.is_some() {
            return ("    ".into(), false);
        }
        let Some(file) = app.visible.get(app.selected) else {
            return ("    ".into(), false);
        };
        let x = self.area.x + 1 + if old { 0 } else { self.split };
        let rect = Rect::new(x, self.area.y + 1 + y as u16, 3, 1);
        self.mouse
            .regions
            .push((rect, Target::CheckLine(index, hunk)));
        let mark = match app.partial.get(&file.path) {
            Some(pick) if hunk => {
                let edits = app.rows[index + 1..]
                    .iter()
                    .enumerate()
                    .take_while(|(_, r)| !r.text.starts_with("@@ "))
                    .filter(|(_, r)| r.numbers.0.is_some() != r.numbers.1.is_some())
                    .map(|(i, _)| pick.rows.contains(&(index + 1 + i)));
                if edits.clone().all(|picked| picked) {
                    "x"
                } else if edits.into_iter().any(|picked| picked) {
                    "-"
                } else {
                    " "
                }
            }
            Some(pick) if pick.rows.contains(&index) => "x",
            None if app.marked.contains(&file.path) => "x",
            _ => " ",
        };
        let cursor = !hunk && std::mem::take(&mut self.cursor);
        let checkbox = format!("[{mark}]{}", if cursor { "›" } else { " " }).bold();
        (checkbox, !hunk && mark == "x")
    }
}

fn patch_lines(
    mut patch: PatchView<'_>,
    split: bool,
    width: usize,
    height: usize,
) -> (Vec<Line<'static>>, Vec<Line<'static>>) {
    let mut left = vec![];
    let mut right = vec![];
    if patch.loading {
        left.push(Line::from("Loading…"))
    }
    let mut line = |offset: usize, old: bool, y: usize| {
        let row = &patch.rows[offset];
        let mut spans = vec![];
        let mut gutter = Style::new().fg(Color::Rgb(157, 168, 180));
        if let Some(checks) = &mut patch.checks {
            let (checkbox, checked) = checks.checkbox(offset, old, y);
            if patch.color && checked {
                gutter = CHECKED_GUTTER;
                spans.push(checkbox.patch_style(gutter));
            } else {
                spans.push(checkbox);
            }
        }
        let (a, b) = row.numbers;
        let background = match (patch.color, a, b) {
            (true, Some(_), None) => Some(REMOVED),
            (true, None, Some(_)) => Some(ADDED),
            (true, Some(_), Some(_)) => Some(CODE),
            _ => None,
        };
        let mut source = row.text.chars();
        if (a, b) != (None, None) {
            let n = |x: Option<usize>| x.map(|i| i.to_string()).unwrap_or_default();
            let prefix = if split {
                format!("{:>4} │ ", n(if old { a } else { b }))
            } else {
                format!("{:>4} {:>4} │ ", n(a), n(b))
            };
            if width >= 26 {
                spans.push(if background.is_some() {
                    Span::styled(prefix, gutter)
                } else {
                    prefix.dark_gray()
                });
            }
            let sign = source.next().unwrap_or(' ');
            spans.push(sign.to_string().bold());
        }
        if background.is_some() {
            spans.extend(code::spans(
                source.as_str(),
                patch.horizontal,
                width,
                patch.tab_width,
            ));
        } else {
            let text = source
                .skip(patch.horizontal)
                .take(width)
                .collect::<String>();
            let text = safe(&text.replace('\t', &" ".repeat(patch.tab_width.max(2))));
            for word in text.split_inclusive(char::is_whitespace) {
                let token = word.trim_end();
                if code::GIT_KEYWORDS.contains(&token) {
                    spans.push(token.to_owned().bold().yellow());
                    spans.push(word[token.len()..].to_owned().into());
                } else {
                    spans.push(word.to_owned().into())
                }
            }
        }
        let mut line = Line::from(spans);
        if let Some(style) = background {
            // Paragraph paints only the text cells. Extend the band to the border.
            line.push_span(" ".repeat(width.saturating_sub(line.width())));
            line = line.style(style);
        } else {
            line = match row.text.as_bytes().first() {
                Some(b'+') => line.green(),
                Some(b'-') => line.red(),
                Some(b'@') => line.cyan().bold(),
                _ => line,
            };
        };
        if !patch.query.is_empty()
            && row
                .text
                .to_lowercase()
                .contains(&patch.query.to_lowercase())
        {
            if background.is_some() {
                line.underlined().bold()
            } else {
                line.reversed()
            }
        } else {
            line
        }
    };
    let mut at = 0;
    while at < patch.rows.len() && left.len() < height {
        let row = &patch.rows[at];
        let y = left.len();
        if !split {
            left.push(line(at, true, y));
            at += 1;
            continue;
        }
        if row.numbers.0.is_some() == row.numbers.1.is_some() {
            left.push(line(at, true, y));
            right.push(line(at, false, y));
            at += 1;
            continue;
        }
        let start = at;
        while at < patch.rows.len() && matches!(patch.rows[at].numbers, (Some(_), None)) {
            at += 1
        }
        let middle = at;
        while at < patch.rows.len() && matches!(patch.rows[at].numbers, (None, Some(_))) {
            at += 1
        }
        let deletions = &patch.rows[start..middle];
        let additions = &patch.rows[middle..at];
        for i in 0..deletions
            .len()
            .max(additions.len())
            .min(height - left.len())
        {
            left.push(
                deletions
                    .get(i)
                    .map(|_| line(start + i, true, y + i))
                    .unwrap_or_default(),
            );
            right.push(
                additions
                    .get(i)
                    .map(|_| line(middle + i, false, y + i))
                    .unwrap_or_default(),
            );
        }
    }
    (left, right)
}

pub fn render(frame: &mut Frame, app: &App) {
    render_with_mouse(frame, app, &mut Mouse::default());
}

/// Record interactive regions in the same coordinate space as the widgets.
pub fn render_with_mouse(frame: &mut Frame, app: &App, mouse: &mut Mouse) {
    use crate::input::menu::{MENUS, MenuAction};
    use crossterm::event::KeyCode::*;
    mouse.regions.clear();
    let area = frame.area();
    let modal = app.model_preferences.is_some()
        || app.clone_dialog.is_some()
        || app.chooser.is_some()
        || app.generating.is_some()
        || app.accounts.is_some()
        || app.picker.is_some()
        || app.review.is_some()
        || app.composing
        || app.command.is_some()
        || app.editing.is_some()
        || app.help;
    if mouse.viewport != area {
        mouse.pressed = None;
        mouse.hover = None;
    }
    if mouse.viewport != area || modal || app.menu.is_some() {
        mouse.drag = None;
    }
    mouse.viewport = area;
    let bar_height = u16::from(area.height >= 7 && (!modal || area.height >= 10));
    let [bar, content] =
        Layout::vertical([Constraint::Length(bar_height), Constraint::Min(0)]).areas(area);
    render_content(frame, content, app, mouse);
    if app.menu.is_some() || app.command.is_some() || app.editing.is_some() {
        mouse.regions.clear();
    }
    if let Some(value) = app.command.as_deref().or(app.editing.as_deref()) {
        let prefix = if app.command.is_some() {
            ": "
        } else if app.searching {
            "Find › "
        } else {
            "Filter › "
        };
        prompt(frame, content, mouse, prefix, value);
    }
    let width = usize::from(bar.width);
    let total: usize = MENUS.iter().map(|(s, _)| s.len() + 2).sum();
    let active = app.menu.as_ref().map(|menu| menu.column);
    let base = if modal { BAR.fg(MUTED) } else { BAR };
    let mut start = 0;
    let mut tabs = Vec::new();
    let mut bind_tab = |offset: u16, width: u16, target| {
        if !modal && bar.height > 0 && offset < bar.width {
            let tab = Rect::new(bar.x + offset, bar.y, width.min(bar.width - offset), 1);
            mouse.regions.push((tab, target));
        }
    };
    if width >= total {
        let mut x = 0;
        for (i, (name, _)) in MENUS.iter().enumerate() {
            let span = name.len() as u16 + 2;
            bind_tab(x, span, Target::Menu(i));
            if active == Some(i) {
                start = x;
            }
            x += span;
            tabs.push(Span::styled(
                format!(" {name} "),
                if active == Some(i) { SELECTED } else { base },
            ));
        }
        if !modal && width >= total + 13 {
            bind_tab(bar.width - 13, 13, Target::Key(Char('m')));
            tabs.push(Span::styled(
                format!("{:>pad$}", "m / F10 Menu ", pad = width - total),
                base.fg(ACCENT),
            ));
        }
    } else if let Some(column) = active
        && let Some((label, _)) = MENUS.get(column)
    {
        bind_tab(0, 3, Target::Key(Left));
        bind_tab(3, label.len() as u16, Target::Menu(column));
        bind_tab(3 + label.len() as u16, 3, Target::Key(Right));
        tabs.push(Span::styled(format!(" ‹ {label} › "), SELECTED));
    } else if modal {
        tabs.push(Span::styled(" GitHub Desktop TUI", base));
    } else {
        let menu = match width {
            34.. => " m / F10 Menu ",
            12.. => " m/F10 Menu ",
            7.. => " m/F10 ",
            _ => "m",
        };
        let mut x = 0;
        for (key, label) in [('m', menu), ('o', " o Open "), ('A', " A Accounts ")] {
            let span = label.len() as u16;
            if x + span > bar.width {
                break;
            }
            bind_tab(x, span, Target::Key(Char(key)));
            tabs.push(Span::styled(label, base));
            x += span;
        }
    }
    frame.render_widget(Paragraph::new(Line::from(tabs)).style(base), bar);
    let mut hover = mouse.hover;
    if let Some(menu) = &app.menu
        && let Some((title, items)) = MENUS.get(menu.column)
    {
        let [available, footer] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(content);
        let hints = if app.notice.is_empty() {
            "Esc close  ←→ menu  ↑↓ choose  Enter select"
        } else {
            "Esc close  Open a repository first"
        };
        frame.render_widget(ratatui::widgets::Clear, footer);
        navigation_footer(frame, footer, mouse, hints);
        let width = available.width.min(35);
        let height = available.height.min(items.len() as u16 + 2);
        let popup = Rect::new(
            available.x + start.min(available.width.saturating_sub(width)),
            available.y,
            width,
            height,
        );
        frame.render_widget(ratatui::widgets::Clear, popup);
        let mut inside = popup;
        if height >= 3 {
            let block = theme::panel(true).style(base).title(format!(" {title} "));
            inside = block.inner(popup);
            frame.render_widget(block, popup);
        }
        let offset = menu
            .row
            .saturating_sub(usize::from(inside.height.saturating_sub(1)));
        let lines: Vec<_> = items
            .iter()
            .enumerate()
            .skip(offset)
            .take(inside.height as usize)
            .map(|(i, (label, hint, action))| {
                let row = Rect::new(inside.x, inside.y + (i - offset) as u16, inside.width, 1);
                mouse.regions.push((row, Target::MenuItem(i)));
                let selected = menu.row == i;
                let enabled = app.status.is_some() || matches!(action, MenuAction::Global(_));
                let label = format!("{} {label}", if selected { "›" } else { " " });
                let rest =
                    usize::from(inside.width).saturating_sub(Line::from(label.as_str()).width());
                let key = if rest > hint.len() { *hint } else { "" };
                let style = if selected {
                    SELECTED
                } else if enabled {
                    base
                } else {
                    base.fg(MUTED)
                };
                if !enabled && hover == Some(row) {
                    hover = None;
                }
                Line::from(format!("{label}{key:>rest$}")).style(style)
            })
            .collect();
        frame.render_widget(Paragraph::new(lines).style(base), inside);
    }

    let editor = app
        .model_preferences
        .as_ref()
        .and_then(|p| p.palette.as_ref());
    // Paint once, after the dropdown and its shortcuts have covered the content.
    if let Some(rect) = hover {
        let style = if mouse.regions.contains(&(rect, Target::Control('y'))) {
            // Keep the warning background and reserve reverse video for a press.
            if app.plain {
                Style::new().italic()
            } else {
                Style::new().fg(Color::Rgb(88, 46, 0))
            }
        } else if app.plain {
            Style::new().reversed()
        } else if editor.is_some() {
            // Keep the actual swatch colors when highlighting the entire row.
            Style {
                fg: None,
                ..HOVERED
            }
        } else {
            HOVERED
        };
        frame.buffer_mut().set_style(rect, style.not_underlined());
    }
    let palette = editor.map_or(app.palette, |editor| {
        editor.preview().unwrap_or(editor.draft)
    });
    theme::apply(frame.buffer_mut(), palette, app.plain);
}

#[cfg(test)]
#[test]
fn small_clone_and_folder_footers_never_bind_a_partial_shortcut() {
    let mut app = App::default();
    app.clone_dialog = Some(crate::app::CloneDialog {
        page: crate::app::ClonePage::Url,
        ..Default::default()
    });
    let draw = |app: &App, width| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, 10)).unwrap();
        let mut mouse = Mouse::default();
        t.draw(|f| render_with_mouse(f, app, &mut mouse)).unwrap();
        (format!("{}", t.backend()), mouse)
    };
    let (url, mouse) = draw(&app, 30);
    assert!(url.contains("Enter") && !url.contains("Ctrl"));
    assert!(
        !mouse
            .regions
            .iter()
            .any(|(_, t)| *t == Target::Control('u'))
    );
    let (wide, mouse) = draw(&app, 72);
    assert!(wide.contains("Ctrl-U clear"));
    assert!(
        mouse
            .regions
            .iter()
            .any(|(_, t)| *t == Target::Control('u'))
    );
    let dir = tempfile::tempdir().unwrap();
    app.picker = Some(crate::app::Picker::browse(dir.path(), &[]).unwrap());
    let (picker, _) = draw(&app, 34);
    assert!(picker.contains("Enter use"));
    assert!(!picker.contains("↑↓") || picker.contains("↑↓ move"));
}

#[cfg(test)]
#[test]
fn navigation_bar_emphasizes_only_keys_that_have_visible_actions() {
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(42, 1)).unwrap();
    let mut mouse = Mouse::default();
    t.draw(|frame| {
        navigation_footer(
            frame,
            frame.area(),
            &mut mouse,
            "Esc back  ↑↓ select  ↑ unpushed  Enter files",
        );
    })
    .unwrap();
    let bar = t.backend().buffer();
    let key = &bar[(0, 0)];
    let label = &bar[(4, 0)];
    assert_ne!(key.fg, label.fg);
    assert!(key.modifier.contains(Modifier::BOLD));
    assert!(!label.modifier.contains(Modifier::BOLD));
    for x in [1, 2, 10, 11] {
        assert_eq!(bar[(x, 0)].style(), key.style());
    }
    assert_eq!(bar[(21, 0)].style(), label.style());
    assert_eq!(bar[(41, 0)].bg, label.bg);
    assert!(!format!("{}", t.backend()).contains("Enter"));
    assert_eq!(mouse.regions.len(), 3);
}

/// Keep the visible actions and their mouse regions in sync on narrow screens.
fn navigation_footer(frame: &mut Frame, footer: Rect, mouse: &mut Mouse, mut hints: &'static str) {
    while Line::from(hints).width() > usize::from(footer.width) {
        let Some((shorter, _)) = hints.rsplit_once("  ") else {
            hints = hints.split_whitespace().next().unwrap_or_default();
            break;
        };
        hints = shorter;
    }
    let first = mouse.regions.len();
    mouse.shortcuts(footer, hints);
    frame.render_widget(Paragraph::new(hints).style(BAR), footer);
    // Use the actual bindings so legends such as “↑ unpushed” stay ordinary text.
    let buffer = frame.buffer_mut();
    for (rect, _) in &mouse.regions[first..] {
        for x in rect.x..rect.right() {
            let cell = &mut buffer[(x, rect.y)];
            if cell.symbol() == " " {
                break;
            }
            cell.set_style(Style::new().fg(ACCENT).bold());
        }
    }
}

/// Keep the approval button clear of the previous screen's review action.
fn confirmation(frame: &mut Frame, footer: Rect, mouse: &mut Mouse, action: &str, armed: bool) {
    if footer.width < 40 || footer.height == 0 {
        return;
    }
    let action = if armed { "again to confirm" } else { action };
    let mut label = format!(" Ctrl-Y {action} ");
    if label.len() + 24 > usize::from(footer.width) {
        label = format!(
            " Ctrl-Y {} ",
            action.split_whitespace().next().unwrap_or("confirm")
        );
    }
    let width = label.len() as u16;
    let button = Rect::new(footer.right() - width, footer.y, width, 1);
    mouse.regions.push((button, Target::Control('y')));
    let mut style = Style::new().black().on_yellow().bold();
    if mouse.pressed == Some(button) {
        style = style.reversed();
    }
    frame.render_widget(Paragraph::new(label).style(style), button);
}

enum Header<'a> {
    Changes,
    History(Option<&'a str>),
    Inactive,
}

fn render_header(
    frame: &mut Frame,
    top: Rect,
    root: &std::path::Path,
    status: &crate::git::status::Status,
    mouse: &mut Mouse,
    mode: Header<'_>,
    sidebar: Option<u16>,
) -> String {
    let active = matches!(mode, Header::Changes);
    let history = matches!(mode, Header::History(_));
    let branch = match &status.branch {
        Branch::Detached(id) => {
            format!("detached HEAD {}", id.chars().take(10).collect::<String>())
        }
        Branch::Unborn(name) => format!("{name} (no commits)"),
        Branch::Named(name) => name.clone(),
    };
    let full_name = safe(&root.file_name().unwrap_or_default().to_string_lossy());
    let cap = usize::from((top.width / 4).clamp(4, 32));
    let name = if Line::from(full_name.as_str()).width() > cap {
        let mut short: String = full_name.chars().take(cap - 1).collect();
        while Line::from(short.as_str()).width() >= cap {
            short.pop();
        }
        format!("{short}…")
    } else {
        full_name
    };
    let dropdown = if active && top.width >= 54 {
        " ▾"
    } else {
        ""
    };
    frame.buffer_mut().set_style(top, SURFACE);
    let repository = Span::styled(format!(" {name}{dropdown} "), control(false).bold());
    let reference = format!("  {}{dropdown}", safe(&branch)).bold();
    let count = match mode {
        Header::History(Some(oid)) => format!("  •  {:.8}", safe(oid)),
        Header::History(None) => String::new(),
        _ => format!("  •  {} changed", status.files.len()),
    }
    .fg(MUTED);
    let path = Line::from(format!(" {}", safe(&root.to_string_lossy()))).fg(MUTED);
    let mut path_area = Rect::new(
        top.x,
        top.y.saturating_add(1),
        top.width,
        top.height.saturating_sub(1),
    );
    if !path_area.is_empty() && top.width >= 9 && (active || history) {
        // Keep the tabs over the sidebar as its divider moves. A single
        // pane leaves room for the path only when both labels fit easily.
        let width = sidebar.unwrap_or(if top.width >= 44 { 28 } else { top.width });
        let split = width / 2;
        let tabs = if history {
            [
                ("h Changes", true, split),
                ("[History]", false, width - split),
            ]
        } else {
            [
                ("[Changes]", false, split),
                ("h History", true, width - split),
            ]
        };
        for (label, switch, columns) in tabs {
            if width < 18 && !switch {
                continue;
            }
            let region = Rect {
                width: if width < 18 { width } else { columns },
                ..path_area
            };
            if switch {
                mouse
                    .regions
                    .push((region, Target::Key(crossterm::event::KeyCode::Char('h'))));
            }
            frame.render_widget(
                Paragraph::new(label).centered().style(control(!switch)),
                region,
            );
            path_area.x = region.right();
            path_area.width -= region.width;
        }
    }
    if active && !top.is_empty() {
        use crossterm::event::KeyCode::Char;
        let mut x = top.x;
        for (label, key) in [(&repository, 'o'), (&reference, 'b'), (&count, 'r')] {
            let width = label.width().min((top.right() - x).into()) as u16;
            mouse
                .regions
                .push((Rect::new(x, top.y, width, 1), Target::Key(Char(key))));
            x += width;
        }
        if !path_area.is_empty() {
            let width = path.width().min(path_area.width.into()) as u16;
            mouse
                .regions
                .push((Rect { width, ..path_area }, Target::Key(Char('o'))));
        }
    }
    frame.render_widget(
        Line::from(vec![
            repository,
            reference,
            count,
            format!("  {}", safe(&status.tracking)).fg(ACCENT),
        ]),
        top,
    );
    if !path_area.is_empty() {
        frame.render_widget(path, path_area);
    }
    branch
}

fn prompt(frame: &mut Frame, content: Rect, mouse: &mut Mouse, prefix: &str, value: &str) {
    if content.is_empty() {
        return;
    }
    let footer = Rect::new(content.x, content.bottom() - 1, content.width, 1);
    let hints = match footer.width {
        48.. => "Esc cancel  Enter apply",
        22.. => "Esc  Enter",
        _ => "",
    };
    let [field, actions] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(hints.len() as u16)])
            .areas(footer);
    let label = Line::from(format!("{prefix}{}▏", safe(value)));
    let offset = label
        .width()
        .saturating_sub(field.width.saturating_sub(1) as usize)
        .min(u16::MAX.into());
    frame.render_widget(
        Paragraph::new(label)
            .scroll((0, offset as u16))
            .style(control(true)),
        field,
    );
    navigation_footer(frame, actions, mouse, hints);
}

/// Place the mode switch on the free end of the patch's bottom border.
fn diff_switch(frame: &mut Frame, area: Rect, app: &App, mouse: &mut Mouse) {
    use crossterm::event::KeyCode::Char;
    if app.plain || area.is_empty() {
        return;
    }
    let git = app.diff_style == DiffStyle::Git;
    let labels: &[(&str, bool)] = match (area.width, git) {
        (20.., _) => &[(" z ", false), (" Git diff ", git), (" Color ", !git)],
        (10.., true) => &[(" z  Color ", false)],
        (13.., false) => &[(" z  Git diff ", false)],
        (10.., false) => &[("z Git diff", false)],
        (7.., true) => &[("z Color", false)],
        (7.., false) => &[("z Git", false)],
        _ => return,
    };
    let width = labels
        .iter()
        .map(|(label, _)| label.len() as u16)
        .sum::<u16>();
    let mut x = area.right() - width;
    for &(label, selected) in labels {
        let cell = Rect::new(x, area.bottom() - 1, label.len() as u16, 1);
        if !selected {
            mouse.regions.push((cell, Target::Key(Char('z'))));
        }
        frame.render_widget(Span::styled(label, control(selected)), cell);
        x = cell.right();
    }
}

fn render_content(frame: &mut Frame, area: Rect, app: &App, mouse: &mut Mouse) {
    use crossterm::event::KeyCode;
    if let Some(panel) = &app.model_preferences {
        return preferences::render_preferences(frame, area, app, panel, mouse);
    }
    if let Some(picker) = &app.picker {
        return picker::render_picker(frame, area, app, picker, mouse);
    }
    if let Some(panel) = &app.clone_dialog {
        return clone::render_clone(frame, area, app, panel, mouse);
    }
    if app.chooser.is_some() || app.generating.is_some() {
        return ai::render_ai(frame, area, app, mouse);
    }
    if let Some(panel) = &app.accounts {
        return accounts::render_accounts(frame, area, app, panel, mouse);
    }
    let height = area.height;
    let [top, body, bottom] = Layout::vertical([
        Constraint::Length(if height >= 7 { 2 } else { 0 }),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    let sidebar = app.sidebar_width(body.width);
    if let (Some(view), Some(log)) = (&app.history, &app.review) {
        let oid = view.entries.get(app.page).map(|entry| entry.oid.as_str());
        render_header(
            frame,
            top,
            &log.root,
            &log.status,
            mouse,
            Header::History(oid),
            sidebar,
        );
        return history::render_history(frame, body, bottom, app, view, mouse);
    }
    let mut notice = None;
    let hints = if let Some(drag) = mouse.drag {
        let columns = drag.bounds.width;
        let rows = drag.bounds.height;
        let (left, right, size, total) = match drag.kind {
            Divider::Files => ("Files", "Patch", app.sidebar_width(columns), columns),
            Divider::Revisions => ("Old", "New", app.revision_width(columns), columns),
            Divider::Commit => ("Commit", "Files", app.commit_height(columns, rows), rows),
        };
        let size = size.unwrap_or_default();
        notice = Some(format!(
            "{left} {size} • {right} {}    Release to finish    \\ reset",
            total - size
        ));
        ""
    } else if app.composing && app.review.is_none() {
        if app.notice.is_empty() {
            use crate::app::DraftField;
            match (bottom.width, app.draft_field) {
                (0..34, _) => "Esc  Ctrl-S  Tab field",
                (34..54, _) => "Esc keep  Ctrl-S review  Tab field  Ctrl-G AI",
                (_, DraftField::Summary) => {
                    "Esc keep  Ctrl-S review  Tab field/complete  Ctrl-G AI  Enter description  Ctrl-A co-author  Ctrl-U clear"
                }
                (_, DraftField::Description) => {
                    "Esc keep  Ctrl-S review  Tab field/complete  Ctrl-G AI  Enter new line  Ctrl-A co-author  Ctrl-U clear"
                }
            }
        } else {
            notice = Some(safe(&app.notice));
            "Esc keep  Ctrl-S review"
        }
    } else if let Some(plan) = &app.review {
        if plan.steps.is_empty() {
            if plan.title == "settings" {
                "Esc back  p Preferences  j/k scroll"
            } else if plan.title.split_whitespace().next() == Some("repos") {
                "Esc back  j/k select top  Enter open repository"
            } else {
                "Esc back  j/k scroll"
            }
        } else if height < 8 || area.width < 40 {
            "Esc cancel  enlarge terminal"
        } else {
            "Esc cancel  j/k scroll  ←→ pan  Home reset"
        }
    } else if app.command.is_some() || app.editing.is_some() {
        // The prompt owns the footer and blocks the controls drawn below it.
        ""
    } else if app.help {
        "Esc close help"
    } else if app.status.is_none() && (app.notice.is_empty() || height >= 7) {
        // Shorter windows have no row for a notice below the welcome actions.
        [
            "q quit  ? help  o Open repository  l Clone  A Accounts  p Preferences",
            "q quit  ? help  o Open  l Clone",
            "q quit  ? help  o Open",
            "q quit  ? help",
        ]
        .into_iter()
        .find(|keys| keys.len() <= usize::from(bottom.width))
        .unwrap_or("q quit")
    } else if !app.notice.is_empty() {
        notice = Some(safe(&app.notice));
        "q quit"
    } else if top.is_empty() && bottom.width >= 17 {
        "q quit  h History  ? help  Tab focus  Space check  c commit  g AI  / filter"
    } else if app.focus_patch && app.line_patch.is_some() && sidebar.is_none() {
        "x Line  X Hunk  c commit  Tab back"
    } else {
        HINTS
    };
    navigation_footer(frame, bottom, mouse, hints);
    if let Some(text) = notice {
        // Only static hints above may create targets, even if the notice looks like a key.
        let offset = if hints.is_empty() {
            0
        } else {
            Line::from(hints).width() as u16 + 2
        };
        if offset < bottom.width {
            let message = Rect::new(
                bottom.x + offset,
                bottom.y,
                bottom.width - offset,
                bottom.height,
            );
            frame.render_widget(Paragraph::new(text).style(BAR), message);
        }
    }
    let (root, status) = if let Some(plan) = &app.review {
        (&plan.root, &plan.status)
    } else if let Some(status) = &app.status {
        (&app.root, status)
    } else {
        return welcome::render_welcome(frame, top.union(body), app, mouse);
    };
    let scope = if !app.partial.is_empty() {
        let lines: usize = app.partial.values().map(|pick| pick.rows.len()).sum();
        let files = app.marked.len().saturating_sub(app.partial.len());
        let mut scope = match files {
            0 => String::new(),
            1 => "1 file + ".into(),
            n => format!("{n} files + "),
        };
        scope.push_str(&format!(
            "{lines} line{}",
            if lines == 1 { "" } else { "s" }
        ));
        scope
    } else if app.checked {
        format!("{} checked", app.marked.len())
    } else {
        format!(
            "{} staged",
            status
                .files
                .iter()
                .filter(|f| f.xy[0] != b'.' && !f.conflict)
                .count()
        )
    };
    let active = app.review.is_none()
        && !app.composing
        && !app.help
        && app.menu.is_none()
        && app.editing.is_none()
        && app.command.is_none();
    let mode = if active {
        Header::Changes
    } else {
        Header::Inactive
    };
    let branch = render_header(frame, top, root, status, mouse, mode, sidebar);
    if let Some(review) = &app.review {
        if !review.steps.is_empty() && height >= 8 {
            let label = if matches!(
                review.steps.as_slice(),
                [crate::workflow::Step::Generate { .. }]
            ) {
                "send patch"
            } else {
                "confirm"
            };
            confirmation(frame, bottom, mouse, label, app.armed);
        }
        review::render_review(frame, body, app, review, mouse);
        return;
    }
    if app.composing {
        return editor::render_editor(frame, body, app, &scope, mouse);
    }
    if app.help {
        frame.render_widget(
            Paragraph::new(format!(
                "{HINTS}\n{MOUSE_HINTS}\n{PALETTE_HINTS}\n{HELP}\nGitHub Desktop TUI v{}",
                env!("CARGO_PKG_VERSION")
            ))
            .wrap(Wrap { trim: true })
            .block(
                theme::panel(true)
                    .style(SURFACE)
                    .title(" Keyboard and mouse "),
            ),
            body,
        );
        return;
    }
    let wide = sidebar.is_some();
    let [left, right] = if let Some(width) = sidebar {
        Layout::horizontal([Constraint::Length(width), Constraint::Min(0)]).areas(body)
    } else {
        [body, body]
    };
    if wide || !app.focus_patch {
        let commit_rows = app.commit_height(left.width, left.height);
        let files = if let Some(rows) = commit_rows {
            let [files, commit] =
                Layout::vertical([Constraint::Min(0), Constraint::Length(rows)]).areas(left);
            commit_panel(frame, commit, app, &branch, mouse);
            files
        } else {
            left
        };
        files::render_files(frame, files, app, mouse, &scope, status.files.is_empty());
        if active && let Some(rows) = commit_rows {
            divider(frame, mouse, left, rows, Divider::Commit);
        }
    }
    if wide || app.focus_patch {
        mouse.regions.push((right, Target::Patch));
        let split = app.revision_width(right.width);
        let (lines, new) = patch_lines(
            PatchView {
                rows: app.rows.get(app.scroll..).unwrap_or_default(),
                horizontal: app.horizontal,
                query: &app.query,
                tab_width: app.tab_width,
                loading: app.loading,
                color: app.diff_style == DiffStyle::Color && !app.plain,
                checks: (app.line_patch.is_some() && right.width >= 12).then_some(PatchChecks {
                    app,
                    mouse,
                    area: right,
                    split: split.unwrap_or_default(),
                    cursor: app.focus_patch,
                }),
            },
            split.is_some(),
            right.width.into(),
            right.height.saturating_sub(2).into(),
        );
        let right = if let Some(width) = split {
            let [old, after] =
                Layout::horizontal([Constraint::Length(width), Constraint::Min(0)]).areas(right);
            frame.render_widget(
                Paragraph::new(new).block(theme::panel(app.focus_patch).title(" New ")),
                after,
            );
            if after.height >= 2 {
                diff_switch(frame, after.inner(Margin::new(1, 0)), app, mouse);
            }
            old
        } else {
            right
        };
        let label = app
            .visible
            .get(app.selected)
            .map(|f| safe(&f.path.to_string_lossy()))
            .unwrap_or_default();
        let mode = if app.opts.ignore_space { " -w" } else { "" };
        let mode = format!(" {:?}{mode} ", app.kind);
        let mut patch = theme::panel(app.focus_patch).title(format!("{mode}• {label} "));
        let mut available = Rect::ZERO;
        if right.height > 0 && right.width > 2 {
            let width = (mode.len() as u16).min(right.width - 2);
            mouse.regions.push((
                Rect::new(right.x + 1, right.y, width, 1),
                Target::Key(KeyCode::Char('s')),
            ));
            if right.height >= 2 {
                let mut footer = Rect::new(right.x + 1, right.bottom() - 1, right.width - 2, 1);
                let back = if wide { "" } else { " ← Files " };
                if !wide {
                    let width = (Line::from(back).width() as u16).min(footer.width);
                    mouse
                        .regions
                        .push((Rect { width, ..footer }, Target::Key(KeyCode::Tab)));
                    footer.x += width;
                    footer.width -= width;
                }
                let labels: &[&str] = if split.is_some() {
                    &[" v Unified "]
                } else if app.split {
                    &[" v Split needs 74 cols ", " v Split 74+ ", " v 74+ "]
                } else {
                    &[" v Split "]
                };
                if let Some(toggle) = labels.iter().find(|s| s.len() <= usize::from(footer.width)) {
                    let width = toggle.len() as u16;
                    mouse
                        .regions
                        .push((Rect { width, ..footer }, Target::Key(KeyCode::Char('v'))));
                    footer.x += width;
                    footer.width -= width;
                    patch = patch.title_bottom(format!("{back}{toggle}"));
                } else if !wide {
                    patch = patch.title_bottom(back);
                }
                available = footer;
            }
        }
        frame.render_widget(Paragraph::new(lines).block(patch), right);
        if wide {
            let actions = if app.line_patch.is_some() {
                "x Line  X Hunk"
            } else if app.kind == crate::git::diff::Kind::Unstaged
                && app
                    .visible
                    .get(app.selected)
                    .is_some_and(|file| file.xy[0] != b'.' && !file.conflict)
            {
                "s Show staged"
            } else {
                ""
            };
            let reserve = if app.plain || split.is_some() { 0 } else { 13 };
            let width = actions.len() as u16;
            if width > 0 && available.width > width + reserve {
                let buttons = Rect { width, ..available };
                mouse.shortcuts(buttons, actions);
                frame.render_widget(Span::styled(actions, control(false).bold()), buttons);
                available.x += width + 1;
                available.width -= width + 1;
            }
        }
        if split.is_none() {
            diff_switch(frame, available, app, mouse);
        }
    }
    if active && body.height >= 3 {
        if let Some(width) = sidebar {
            divider(frame, mouse, body, width, Divider::Files);
        }
        if (wide || app.focus_patch)
            && let Some(width) = app.revision_width(right.width)
        {
            divider(frame, mouse, right, width, Divider::Revisions);
        }
    }
}

fn divider(frame: &mut Frame, mouse: &mut Mouse, bounds: Rect, size: u16, kind: Divider) {
    let target = Target::Divider(kind, bounds);
    let (seam, grip, arrows) = if kind == Divider::Commit {
        let seam = Rect::new(bounds.x, bounds.bottom() - size - 1, bounds.width, 2);
        // File shortcuts and the commit heading still own their labeled cells.
        mouse.regions.insert(0, (seam, target));
        (seam, Rect::new(seam.right() - 3, seam.y, 1, 2), "▲\n▼")
    } else {
        let seam = Rect::new(bounds.x + size - 1, bounds.y, 2, bounds.height);
        mouse.regions.push((seam, target));
        (
            seam,
            Rect::new(seam.x, seam.y + seam.height / 2, 2, 1),
            "◀▶",
        )
    };
    let dragging = mouse.drag.is_some_and(|d| d.kind == kind);
    if dragging {
        frame.buffer_mut().set_style(seam, control(true));
    }
    frame.render_widget(Paragraph::new(arrows).style(control(dragging).bold()), grip);
}

#[cfg(test)]
#[test]
fn terminal_controls_are_printable() {
    assert_eq!(safe("é\n\t\x1b]0;"), "é\\n\\t\\u{1b}]0;");
}
#[cfg(test)]
#[test]
fn numbers_restart_at_each_hunk() {
    let rows = numbered("--- a\n+++ b\n@@ -4,2 +9,2 @@\n-old\n+new\n same\n@@ -51 +1 @@\n+x");
    assert_eq!(rows[0].numbers, (None, None));
    assert_eq!(rows[3].numbers, (Some(4), None));
    assert_eq!(rows[4].numbers, (None, Some(9)));
    assert_eq!(rows[5].numbers, (Some(5), Some(10)));
    assert_eq!(rows[7].numbers, (None, Some(1)));
}
#[cfg(test)]
#[test]
fn quick_help_explains_drag_handles_and_the_keyboard_fallback() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    app.help = true;
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(80, 14)).unwrap();
    t.draw(|f| render(f, &app)).unwrap();
    let screen: String = t
        .backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect();
    for hint in [
        "Keyboard and mouse",
        "Tab for Color palette",
        "drag ◀▶",
        "▲▼",
        "[ ] resize files",
        "{ } resize split diff",
        "- + resize commit",
        "\\ reset all",
        "Esc close help",
    ] {
        assert!(screen.contains(hint), "{hint}");
    }
}
#[cfg(test)]
#[test]
fn visible_diff_switch_is_clickable_in_both_layouts_and_respects_prompts() {
    use crossterm::event::KeyCode::Char;
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    app.focus_patch = true;
    let draw = |app: &App, width| {
        let mut m = Mouse::default();
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, 18)).unwrap();
        t.draw(|f| render_with_mouse(f, app, &mut m)).unwrap();
        let row: String = (0..width)
            .map(|x| t.backend().buffer()[(x, 16)].symbol())
            .collect();
        (row, m.regions)
    };
    for (width, split) in [(112, false), (120, true), (34, false), (30, false)] {
        app.split = split;
        for (mode, action) in [(DiffStyle::Git, "Color"), (DiffStyle::Color, "Git diff")] {
            app.diff_style = mode;
            let (row, targets) = draw(&app, width);
            let start = row
                .split_once(action)
                .unwrap_or_else(|| panic!("{row}"))
                .0
                .chars()
                .count() as u16;
            for col in start..start + action.len() as u16 {
                assert_eq!(
                    targets
                        .iter()
                        .rev()
                        .find(|(r, _)| r.contains((col, 16).into()))
                        .unwrap()
                        .1,
                    Target::Key(Char('z'))
                );
            }
        }
    }
    app.command = Some(String::new());
    assert!(
        !draw(&app, 110)
            .1
            .iter()
            .any(|(_, t)| *t == Target::Key(Char('z')))
    );
}
#[cfg(test)]
#[test]
fn patch_footer_explains_when_a_selected_split_will_appear() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    app.focus_patch = true;
    app.sidebar = Some(34);
    for (width, split, hint) in [
        (107, false, "v Split"),
        (107, true, "v Split needs 74 cols"),
        (108, true, "v Unified"),
        (34, true, "v Split needs 74 cols"),
        (33, true, "v Split 74+"),
        (20, false, "v Split"),
        (20, true, "v 74+"),
        (77, true, "v Unified"),
    ] {
        app.split = split;
        let mut mouse = Mouse::default();
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, 18)).unwrap();
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let row: String = (0..width)
            .map(|x| t.backend().buffer()[(x, 16)].symbol())
            .collect();
        assert!(row.contains(hint), "{row}");
        assert_eq!(row.contains("← Files"), width < 78);
        let end = row.split_once(hint).unwrap().0.chars().count() + hint.len() - 1;
        assert!(
            mouse
                .regions
                .iter()
                .any(|(rect, target)| rect.contains((end as u16, 16).into())
                    && *target == Target::Key(crossterm::event::KeyCode::Char('v')))
        );
    }
}
#[cfg(test)]
#[test]
fn split_diff_width_is_relative_to_the_patch_pane_and_clamped_at_both_ends() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    app.sidebar = Some(38);
    app.split = true;
    let new_column = |a: &App, width| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, 18)).unwrap();
        t.draw(|f| render(f, a)).unwrap();
        let b = t.backend().buffer();
        (0..width).find(|&x| b[(x, 3)].symbol() == "N")
    };
    assert_eq!(new_column(&app, 128), Some(85));
    app.old_width = Some(58);
    assert_eq!(new_column(&app, 128), Some(98));
    assert_eq!(new_column(&app, 112), Some(86));
    assert_eq!(new_column(&app, 111), None);
    app.old_width = Some(2);
    assert_eq!(new_column(&app, 128), Some(68));
    assert_eq!(app.sidebar, Some(38));
}
#[cfg(test)]
#[test]
fn divider_grip_marks_the_actual_seam_only_on_an_active_two_pane_view() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    let grip = |app: &App, width| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, 22)).unwrap();
        t.draw(|f| render(f, app)).unwrap();
        let b = t.backend().buffer();
        (0..width).find(|&x| b[(x, 12)].symbol() == "◀" && b[(x + 1, 12)].symbol() == "▶")
    };
    assert_eq!(grip(&app, 100), Some(34));
    app.sidebar = Some(59);
    assert_eq!(grip(&app, 100), Some(58));
    assert_eq!(grip(&app, 76), None);
    app.command = Some("stage".into());
    assert_eq!(grip(&app, 100), None);
    app.command = None;
    app.menu = Some(Default::default());
    assert_eq!(grip(&app, 100), None);
}
#[cfg(test)]
#[test]
fn panel_focus_follows_the_keyboard_without_recoloring_the_patch() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head topic\0# branch.oid abc\0").unwrap());
    app.sidebar = Some(36);
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(100, 20)).unwrap();
    t.draw(|f| render(f, &app)).unwrap();
    let initial = t.backend().buffer();
    let focused = initial[(0, 3)].fg;
    let inactive = initial[(36, 3)].fg;
    assert_ne!(focused, inactive);
    assert_ne!(initial[(10, 5)].bg, initial[(40, 5)].bg);
    assert_eq!(initial[(10, 5)].bg, initial[(10, 14)].bg);
    assert!(initial[(2, 3)].modifier.contains(Modifier::BOLD));
    let patch = initial[(40, 5)].style();
    app.focus_patch = true;
    t.draw(|f| render(f, &app)).unwrap();
    let after = t.backend().buffer();
    assert_eq!(after[(0, 3)].fg, inactive);
    assert_eq!(after[(36, 3)].fg, focused);
    assert_eq!(after[(40, 5)].style(), patch);
    assert!(after[(38, 3)].modifier.contains(Modifier::BOLD));
}
#[cfg(test)]
#[test]
fn changes_respects_requested_width_without_hiding_either_pane() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head topic\0# branch.oid abc\0").unwrap());
    let draw = |app: &App, width| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, 20)).unwrap();
        t.draw(|f| render(f, app)).unwrap();
        let row = (0..width)
            .map(|x| t.backend().buffer()[(x, 3)].symbol())
            .collect::<String>();
        row.chars().position(|c| c == '╮')
    };
    assert_eq!(draw(&app, 100), Some(34));
    app.sidebar = Some(52);
    assert_eq!(draw(&app, 100), Some(51));
    assert_eq!(draw(&app, 78), Some(45));
    assert_eq!(draw(&app, 120), Some(51));
    app.sidebar = Some(0);
    assert_eq!(draw(&app, 100), Some(26));
    assert_eq!(draw(&app, 77), Some(76));
    app.accessible = true;
    assert_eq!(draw(&app, 100), Some(99));
}
#[cfg(test)]
#[test]
fn changes_footer_only_highlights_and_binds_complete_shortcuts() {
    use crossterm::event::KeyCode::Char;
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    for width in [34, 36, 37] {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, 10)).unwrap();
        let mut mouse = Mouse::default();
        t.draw(|frame| render_with_mouse(frame, &app, &mut mouse))
            .unwrap();
        let bar = t.backend().buffer();
        let text: String = (0..width).map(|x| bar[(x, 9)].symbol()).collect();
        let commit = mouse
            .regions
            .iter()
            .any(|(r, target)| r.y == 9 && *target == Target::Key(Char('c')));
        assert_eq!(commit, width == 37, "{text}");
        assert!(
            text.trim_end()
                .ends_with(if commit { "c commit" } else { "Space check" })
        );
        assert_ne!(bar[(0, 9)].fg, bar[(2, 9)].fg);
    }
}
#[cfg(test)]
#[test]
fn short_changes_view_keeps_a_visible_history_shortcut_without_the_header() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(20, 6)).unwrap();
    let mut mouse = Mouse::default();
    t.draw(|frame| render_with_mouse(frame, &app, &mut mouse))
        .unwrap();
    let bottom: String = (0..20)
        .map(|x| t.backend().buffer()[(x, 5)].symbol())
        .collect();
    assert!(
        bottom.contains("q quit") && bottom.contains("h History"),
        "{bottom}"
    );
    assert!(
        mouse
            .regions
            .iter()
            .any(|(area, target)| area.contains((10, 5).into())
                && *target == Target::Key(crossterm::event::KeyCode::Char('h')))
    );
}
#[cfg(test)]
#[test]
fn active_tabs_and_toggle_buttons_use_the_same_palette_and_soft_hover() {
    use crate::{app::palette::Palette, git::status::parse_status};
    use crossterm::event::KeyCode;
    let mut app = App::default();
    app.root = "/tmp/garden".into();
    app.status = Some(parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    app.palette.selected = Palette::Forest;
    let [panel, bar, _, muted, accent, selection, hover, _] =
        app.palette.swatches().map(Color::from);
    let mut mouse = Mouse::default();
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(110, 24)).unwrap();
    t.draw(|frame| render_with_mouse(frame, &app, &mut mouse))
        .unwrap();
    let cells = t.backend().buffer();
    assert_eq!(cells[(2, 1)].fg, accent);
    assert_eq!(cells[(109, 1)].bg, panel);
    assert_eq!(cells[(42, 2)].fg, muted);
    assert_eq!(cells[(2, 2)].bg, selection);
    let targets = ['h', 'z'].map(|key| {
        mouse
            .regions
            .iter()
            .find(|(_, t)| *t == Target::Key(KeyCode::Char(key)))
            .unwrap()
            .0
    });
    for rect in targets {
        let cell = &cells[(rect.x, rect.y)];
        assert_eq!((cell.fg, cell.bg), (accent, bar));
    }
    mouse.hover = Some(targets[0]);
    t.draw(|frame| render_with_mouse(frame, &app, &mut mouse))
        .unwrap();
    let cells = t.backend().buffer();
    assert_eq!(cells[(targets[0].x, 2)].bg, hover);
    assert_eq!(cells[(2, 2)].bg, selection);
}
#[cfg(test)]
#[test]
fn changes_and_history_tabs_share_the_left_pane_and_follow_its_width() {
    use crate::{app::History, git::status::parse_status, workflow::Review};
    use crossterm::event::KeyCode::Char;
    let mut app = App::default();
    app.root = format!("/tmp/{}", "folder/".repeat(20)).into();
    let status = parse_status(b"# branch.head topic\0# branch.oid abc\0").unwrap();
    app.status = Some(status.clone());
    let draw = |app: &App, width| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, 12)).unwrap();
        let mut mouse = Mouse::default();
        t.draw(|frame| render_with_mouse(frame, app, &mut mouse))
            .unwrap();
        let header: String = (0..width)
            .map(|x| t.backend().buffer()[(x, 2)].symbol())
            .collect();
        (header, mouse)
    };
    for (width, preferred, tab_end) in [
        (18, None, 18),
        (34, None, 34),
        (100, None, 35),
        (100, Some(52), 52),
        (78, Some(0), 27),
    ] {
        app.sidebar = preferred;
        let (header, mouse) = draw(&app, width);
        let split = tab_end / 2;
        assert_eq!(header[..split].trim(), "[Changes]", "{header}");
        assert_eq!(header[split..tab_end].trim(), "h History", "{header}");
        for col in 0..width {
            let targets: Vec<_> = mouse
                .regions
                .iter()
                .filter(|(r, _)| r.contains((col, 2).into()))
                .map(|(_, t)| *t)
                .collect();
            if usize::from(col) < split {
                assert!(targets.is_empty());
            } else if usize::from(col) < tab_end {
                assert_eq!(targets, [Target::Key(Char('h'))]);
            } else {
                assert_eq!(targets, [Target::Key(Char('o'))]);
            }
        }
    }
    app.sidebar = None;
    let (header, _) = draw(&app, 100);
    assert!(header[35..].starts_with(" /tmp/"));
    app.composing = true;
    let (header, _) = draw(&app, 100);
    assert!(!header.contains("h History"));
    app.composing = false;
    app.review = Some(Review {
        title: "history".into(),
        root: app.root.clone(),
        status,
        body: "No commits yet.".into(),
        steps: vec![],
        guard: vec![],
    });
    app.history = Some(History::default());
    for (width, end) in [(34, 34), (100, 35)] {
        let (header, mouse) = draw(&app, width);
        assert_eq!(header[..end / 2].trim(), "h Changes");
        assert_eq!(header[end / 2..end].trim(), "[History]");
        assert!(
            mouse
                .regions
                .contains(&(Rect::new(0, 2, (end / 2) as u16, 1), Target::Key(Char('h'))))
        );
    }
}
#[cfg(test)]
#[test]
fn narrow_view_keeps_focus_and_exit() {
    use crate::{app::Action, git::status::parse_status};
    use ratatui::{Terminal, backend::TestBackend};
    let mut app = App::default();
    app.root = "/tmp/example".into();
    let req = app
        .update(Action::Refresh(
            parse_status(
                b"# branch.head main\0# branch.oid (initial)\0? a very long path here here here\0",
            )
            .unwrap(),
        ))
        .unwrap();
    let draw = |a: &App, w, h| {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| render(f, a)).unwrap();
        format!("{}", t.backend())
    };
    assert!(draw(&app, 25, 8).contains("a very long"));
    app.focus_patch = true;
    let screen = draw(&app, 25, 8);
    assert!(screen.contains("Loading") && screen.contains("q quit"));
    app.update(Action::Loaded(req, Err("Unavailable".into())));
    let screen = draw(&app, 95, 15);
    assert!(
        screen.contains("Unavailable")
            && screen.contains("no commits")
            && screen.contains("/tmp/example")
    );
    assert!(draw(&app, 8, 1).contains("q quit"));
}
#[cfg(test)]
#[test]
fn review_shows_target_and_confirmation() {
    use crate::{
        git::status::parse_status,
        workflow::{Review, Step},
    };
    let mut app = App::default();
    app.root = "/tmp/work".into();
    let status = parse_status(b"# branch.head topic\0# branch.oid abc\0").unwrap();
    app.status = Some(status.clone());
    app.review = Some(Review {
        root: app.root.clone(),
        status,
        title: "discard".into(),
        body: "remove file.txt".into(),
        steps: vec![Step::Ignore("a".into())],
        guard: vec![],
    });
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    t.draw(|f| render(f, &app)).unwrap();
    let screen = format!("{}", t.backend());
    for target in ["topic", "/tmp/work", "file.txt", "Esc", "Ctrl-Y"] {
        assert!(screen.contains(target), "{target}");
    }
}
#[cfg(test)]
#[test]
fn color_diff_preserves_code_colors_across_context_and_changes() {
    let rows = numbered("@@ -1,2 +1,2 @@\n let value = 1;\n-let value = 1;\n+let value = 1;");
    for split in [false, true] {
        let patch = PatchView {
            rows: &rows[1..],
            color: true,
            ..Default::default()
        };
        let (old, new) = patch_lines(patch, split, 24, 3);
        let mut cells = Buffer::empty(Rect::new(0, 0, 24, 3));
        for (y, line) in [&old[0], &old[1], if split { &new[1] } else { &old[2] }]
            .into_iter()
            .enumerate()
        {
            cells.set_line(0, y as u16, line, 24);
        }
        for x in 0..15 {
            assert_eq!(cells[(x, 0)].fg, cells[(x, 1)].fg, "removed at {x}");
            assert_eq!(cells[(x, 0)].fg, cells[(x, 2)].fg, "added at {x}");
        }
        assert_ne!(cells[(1, 0)].fg, cells[(5, 0)].fg);
        assert_eq!(cells[(23, 0)].bg, Color::Rgb(38, 41, 46));
        assert_eq!(cells[(23, 1)].bg, Color::Rgb(70, 34, 40));
        assert_eq!(cells[(23, 2)].bg, Color::Rgb(28, 56, 30));
    }
}
#[cfg(test)]
#[test]
fn color_diff_fills_only_changes_including_empty_lines_and_split_replacements() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    app.rows =
        numbered("--- a/example\n+++ b/example\n@@ -1,2 +1,3 @@\n-fn old\n+fn new\n+\n same");
    app.sidebar = Some(32);
    let draw = |app: &App| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(112, 18)).unwrap();
        t.draw(|f| render(f, app)).unwrap();
        t.backend().buffer().clone()
    };
    let classic = draw(&app);
    assert_eq!(classic[(45, 7)].fg, Color::Red);
    assert_eq!(classic[(45, 8)].fg, Color::Green);
    assert_eq!(classic[(45, 8)].bg, Color::Reset);
    app.diff_style = DiffStyle::Color;
    app.query = "old".into();
    let colored = draw(&app);
    let red = colored[(33, 7)].bg;
    let green = colored[(33, 8)].bg;
    assert!(matches!(red, Color::Rgb(r,g,b) if r > g && r > b));
    assert!(matches!(green, Color::Rgb(r,g,b) if g > r && g > b));
    for x in 33..111 {
        assert_eq!(colored[(x, 7)].bg, red);
        assert!(!colored[(x, 7)].modifier.contains(Modifier::REVERSED));
        assert_eq!(colored[(x, 8)].bg, green);
        assert_eq!(colored[(x, 9)].bg, green);
        assert_eq!(colored[(x, 10)].bg, Color::Rgb(38, 41, 46));
        for y in [4, 5, 6] {
            assert_eq!(colored[(x, y)].bg, Color::Reset);
        }
    }
    assert!(colored[(45, 7)].modifier.contains(Modifier::UNDERLINED));
    app.split = true;
    let split = draw(&app);
    assert_eq!(split[(70, 7)].bg, red);
    assert_eq!(split[(110, 7)].bg, green);
    assert_eq!(split[(70, 8)].bg, Color::Reset);
    assert_eq!(split[(110, 8)].bg, green);
    app.plain = true;
    assert_eq!(draw(&app)[(110, 7)].bg, Color::Reset);
}
#[cfg(test)]
#[test]
fn compact_patch_keeps_added_text_and_sign_visible_when_panned() {
    let rows = numbered("@@ -1 +1 @@\n-old\n+12345678new");
    let patch = PatchView {
        rows: &rows[2..],
        horizontal: 8,
        ..Default::default()
    };
    let (lines, _) = patch_lines(patch, false, 12, 1);
    assert!(lines[0].to_string().starts_with("+new"));
}
#[cfg(test)]
#[test]
fn split_pairs_replacements_and_keeps_color_independent_signs() {
    let rows = numbered("@@ -1 +1 @@\n-fn old()\n+fn new()\n+extra");
    let patch = PatchView {
        rows: &rows[1..],
        ..Default::default()
    };
    let (old, new) = patch_lines(patch, true, 50, 10);
    assert!(old[0].to_string().contains("-fn old"));
    assert!(new[0].to_string().contains("+fn new"));
    assert!(new[1].to_string().contains("+extra"));
    assert!(old[1].to_string().trim().is_empty());
    assert!(
        new[0]
            .spans
            .iter()
            .any(|s| s.content == "fn" && s.style.add_modifier.contains(Modifier::BOLD))
    );
}
#[cfg(test)]
#[test]
fn review_header_uses_actual_target_even_after_external_switch() {
    use crate::{
        git::status::parse_status,
        workflow::{Review, Step},
    };
    let mut app = App::default();
    app.root = "/tmp/work".into();
    app.status = Some(parse_status(b"# branch.head stale\0# branch.oid abc\0").unwrap());
    let status = parse_status(b"# branch.head destination\0# branch.oid def\0").unwrap();
    app.review = Some(Review {
        root: app.root.clone(),
        status,
        title: "reset HEAD~".into(),
        body: "files".into(),
        steps: vec![Step::Ignore("a".into())],
        guard: vec![],
    });
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
    t.draw(|f| render(f, &app)).unwrap();
    let screen = format!("{}", t.backend());
    assert!(screen.contains("destination") && !screen.contains("stale"));
}
#[cfg(test)]
#[test]
fn long_repository_names_leave_room_for_branch_and_change_count() {
    use crate::git::status::parse_status;
    let mut app = App::default();
    app.root = "/tmp/this-is-a-very-long-repository-name-longer-than-the-terminal".into();
    app.status = Some(
        parse_status(
            b"# branch.head main\0# branch.oid abc\0# branch.upstream origin/long-long-long-name\0",
        )
        .unwrap(),
    );
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(40, 10)).unwrap();
    t.draw(|f| render(f, &app)).unwrap();
    let screen = format!("{}", t.backend());
    assert!(screen.contains("main") && screen.contains("0 changed"));
    app.command = Some("show ".to_owned() + &"a".repeat(45) + "last");
    t.draw(|f| render(f, &app)).unwrap();
    assert!(format!("{}", t.backend()).contains("last▏"));
}
#[cfg(test)]
#[test]
fn color_highlights_only_the_checked_gutter_and_keeps_the_code_background() {
    use crate::{app::Action, input::workflow_key};
    let mut app = App::default();
    let request = app
        .update(Action::Refresh(
            crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0? note\0")
                .unwrap(),
        ))
        .unwrap();
    app.update(Action::Loaded(
        request,
        Ok("@@ -1,2 +1,2 @@\n-const a = 1\n+const a = 2\n same".into()),
    ));
    app.diff_style = DiffStyle::Color;
    app.accessible = true;
    workflow_key(&mut app, crossterm::event::KeyCode::Char('x').into());
    app.scroll = 0;
    let draw = |app: &App| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(104, 16)).unwrap();
        t.draw(|f| render(f, app)).unwrap();
        t.backend().buffer().clone()
    };
    let blue = Color::Rgb(26, 64, 133);
    let unified = draw(&app);
    assert_eq!(unified[(2, 5)].symbol(), "x");
    assert_eq!(unified[(8, 5)].symbol(), "1");
    assert_eq!(unified[(8, 5)].bg, blue);
    assert_ne!(unified[(13, 6)].bg, blue);
    assert_ne!(unified[(8, 7)].bg, blue);
    assert_eq!(unified[(17, 5)].bg, REMOVED.bg.unwrap());
    assert_eq!(unified[(17, 6)].bg, ADDED.bg.unwrap());
    assert_eq!(unified[(18, 5)].fg, unified[(18, 6)].fg);
    app.split = true;
    let split = draw(&app);
    assert_eq!(split[(8, 5)].bg, blue);
    assert_ne!(split[(60, 5)].bg, blue);
    app.partial.clear(); // the whole file is now checked
    let all = draw(&app);
    assert_eq!(all[(60, 5)].bg, blue);
    assert_eq!(all[(65, 5)].bg, ADDED.bg.unwrap());
    app.diff_style = DiffStyle::Git;
    assert_eq!(draw(&app)[(60, 5)].bg, Color::Reset);
}
#[cfg(test)]
#[test]
fn line_and_hunk_buttons_follow_the_patch_and_stay_out_of_prompts() {
    use crate::app::Action;
    use crossterm::event::KeyCode::Char;
    let mut app = App::default();
    let req = app
        .update(Action::Refresh(
            crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0? note\0")
                .unwrap(),
        ))
        .unwrap();
    app.update(Action::Loaded(req, Ok("@@ -0,0 +1 @@\n+one".into())));
    app.focus_patch = true;
    for (width, split) in [(110, false), (120, true), (34, false)] {
        app.split = split;
        let mut mouse = Mouse::default();
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, 12)).unwrap();
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let text = format!("{}", t.backend());
        for (key, label) in [('x', "x Line"), ('X', "X Hunk")] {
            assert!(text.contains(label), "{text}");
            let (rect, _) = mouse
                .regions
                .iter()
                .find(|(_, target)| *target == Target::Key(Char(key)))
                .unwrap();
            assert_eq!(
                t.backend().buffer()[(rect.x, rect.y)].symbol(),
                key.to_string()
            );
        }
        assert!(text.contains("Color"));
        let checkbox = mouse
            .regions
            .iter()
            .find(|(_, target)| matches!(target, Target::CheckLine(_, false)))
            .unwrap()
            .0;
        mouse.hover = Some(checkbox);
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let cells = t.backend().buffer();
        assert_eq!(cells[(checkbox.right(), checkbox.y)].symbol(), "›");
        for x in checkbox.x..=checkbox.right() {
            assert!(
                !cells[(x, checkbox.y)]
                    .modifier
                    .contains(Modifier::UNDERLINED)
            );
        }
        mouse.hover = None;
        app.command = Some("x".into());
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        assert!(
            !mouse
                .regions
                .iter()
                .any(|(_, t)| matches!(t, Target::Key(Char('x' | 'X'))))
        );
        app.command = None;
    }
}
#[cfg(test)]
#[test]
fn partial_file_and_draft_show_line_scope_instead_of_full_files() {
    use crate::{app::Action, input::workflow_key};
    let mut app = App::default();
    let req = app
        .update(Action::Refresh(
            crate::git::status::parse_status(
                b"# branch.head main\0# branch.oid abc\0? note\0? full\0",
            )
            .unwrap(),
        ))
        .unwrap();
    app.update(Action::Loaded(
        req,
        Ok("@@ -0,0 +1,2 @@\n+one\n+two".into()),
    ));
    workflow_key(&mut app, crossterm::event::KeyCode::Char('x').into());
    let draw = |a: &App| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(110, 24)).unwrap();
        t.draw(|f| render(f, a)).unwrap();
        format!("{}", t.backend())
    };
    let screen = draw(&app);
    assert!(
        screen.contains("[-] . ?  note") && screen.contains("Files • 1 line"),
        "{screen}"
    );
    assert!(!screen.contains("Full files"));
    app.marked.insert("full".into());
    app.composing = true;
    assert!(draw(&app).contains("Commit • 1 file + 1 line"));
}
#[cfg(test)]
#[test]
fn file_list_and_editor_show_checked_scope() {
    let mut app = App::default();
    app.update(crate::app::Action::Refresh(
        crate::git::status::parse_status(
            b"# branch.head main\0# branch.oid abc\0? first\0? second\0",
        )
        .unwrap(),
    ));
    let draw = |app: &App| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(105, 18)).unwrap();
        t.draw(|f| render(f, app)).unwrap();
        format!("{}", t.backend())
    };
    assert!(draw(&app).contains("[ ]"));
    app.marked.insert("first".into());
    app.checked = true;
    let screen = draw(&app);
    assert_eq!(screen.matches("Changes").count(), 1);
    assert!(
        screen.contains("[x]")
            && screen.contains("[ ]")
            && screen.contains("Files • 1 checked")
            && screen.contains("Space")
    );
    app.composing = true;
    assert!(draw(&app).contains("1 checked"));
    app.checked = false;
    assert!(draw(&app).contains("staged"));
}
#[cfg(test)]
#[test]
fn picker_shows_recent_worktrees_folders_and_path_errors_at_small_sizes() {
    use crate::app::{Picker, Saved};
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("projects")).unwrap();
    let mut app = App::default();
    app.recent.push(Saved {
        path: "/other/sandbox".into(),
        alias: "work".into(),
        ..Saved::default()
    });
    app.picker = Some(Picker::browse(dir.path(), &app.recent).unwrap());
    let draw = |app: &App, w, h| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        t.draw(|f| render(f, app)).unwrap();
        format!("{}", t.backend())
    };
    let wide = draw(&app, 100, 18);
    for s in [
        "Open repository",
        "Recent",
        "work",
        "sandbox",
        "projects",
        "Enter",
        "Esc",
    ] {
        assert!(wide.contains(s), "{s}");
    }
    let picker = app.picker.as_mut().unwrap();
    picker.error = "Missing folder".into();
    picker.typed = "long/path/entry".into();
    let small = draw(&app, 32, 9);
    for s in ["Missing folder", "entry", "Esc"] {
        assert!(small.contains(s), "{s}");
    }
    assert!(draw(&app, 10, 1).contains("Esc"));
}

#[cfg(test)]
#[test]
fn first_launch_offers_local_and_github_actions_without_git_status() {
    let draw = |w, h| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        t.draw(|f| render(f, &App::default())).unwrap();
        format!("{}", t.backend())
    };
    for (w, h) in [(110, 24), (76, 14), (34, 10)] {
        let text = draw(w, h);
        for s in [
            "Welcome to GitHub Desktop TUI",
            "Open repository",
            "Ctrl-O",
            "Clone repository",
            "GitHub accounts",
            "Preferences",
            "q quit",
            "? help",
        ] {
            assert!(text.contains(s), "{w}×{h} missing {s}\n{text}");
        }
        assert!(!text.contains("Recent repositories"));
    }
    let wide = draw(110, 24);
    assert!(wide.contains("paste a path") && wide.contains("without signing in"));
    let small = draw(16, 6);
    for label in [
        "Welcome",
        "Open",
        "Clone",
        "Accounts",
        "Preferences",
        "q quit",
    ] {
        assert!(small.contains(label), "{small}");
    }
    assert!(draw(10, 1).contains("q quit"));
}

#[test]
fn welcome_keeps_recovery_and_help_visible_before_long_recent_paths() {
    let mut app = App::default();
    app.recent.push(crate::app::Saved {
        path: format!("/old{}\x1b", "x".repeat(90)).into(),
        ..Default::default()
    });
    app.notice =
        "Could not reopen the last repository. Choose an existing repository directory.".into();
    let draw = |app: &App, w, h| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        t.draw(|f| render(f, app)).unwrap();
        format!("{}", t.backend())
    };
    let wide = draw(&app, 100, 18);
    assert_eq!(wide.matches("Could not reopen").count(), 1, "{wide}");
    for hint in [
        "Welcome",
        "Could not reopen",
        "Recent repositories",
        "/old",
        "\\u{1b}",
    ] {
        assert!(wide.contains(hint), "{hint}\n{wide}");
    }
    let small = draw(&app, 34, 10);
    for hint in [
        "Ctrl-O",
        "Could not reopen",
        "directory.",
        "q quit",
        "? help",
    ] {
        assert!(small.contains(hint), "{hint}\n{small}");
    }
    let short = draw(&app, 100, 5);
    assert!(short.contains("Could not reopen") && short.contains("q quit"));
    app.help = true;
    let help = draw(&app, 34, 10);
    for hint in ["Ctrl-O", "Enter opens", "Esc close help"] {
        assert!(help.contains(hint), "{hint}\n{help}");
    }
    assert!(!help.contains("/old"));
}

#[cfg(test)]
#[test]
fn account_screen_shows_active_override_and_targeted_confirmation() {
    use crate::github::accounts::{Account, Accounts, AuthChange};
    let mut app = App::default();
    let record = Account {
        host: "github.com".into(),
        login: "example".into(),
        active: true,
    };
    app.accounts = Some(Accounts {
        list: vec![record.clone()],
        selected: 2,
        pinned: Some("example.invalid/local".into()),
        ..Default::default()
    });
    let draw = |app: &App, w, h| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        t.draw(|f| render(f, app)).unwrap();
        format!("{}", t.backend())
    };
    for text in [
        "Accounts",
        "github.com",
        "example",
        "Active",
        "Sign in",
        "example.invalid/local",
        "Enterprise",
    ] {
        assert!(draw(&app, 110, 24).contains(text), "{text}");
    }
    app.accounts.as_mut().unwrap().pending = Some(AuthChange::Logout(record));
    for s in ["Sign out", "github.com", "example", "Ctrl-Y", "Esc"] {
        assert!(draw(&app, 86, 17).contains(s), "{s}");
    }
    assert!(draw(&app, 32, 8).contains("enlarge"));
}
#[cfg(test)]
#[test]
fn preferences_color_all_panels_and_footers_without_affecting_diffs_or_plain_mode() {
    use crate::app::palette::Palette;
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head topic\0# branch.oid abc\0").unwrap());
    app.sidebar = Some(36);
    app.rows = numbered("@@ -1 +1 @@\n-old\n+new");
    app.diff_style = DiffStyle::Color;
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(100, 20)).unwrap();
    for selected in [
        Palette::Slate,
        Palette::Forest,
        Palette::Paper,
        Palette::Dusk,
    ] {
        app.palette.selected = selected;
        let [panel, bar, text, _, accent, _, _, border] = app.palette.swatches().map(Color::from);
        t.draw(|f| render(f, &app)).unwrap();
        let cells = t.backend().buffer();
        assert_eq!(cells[(10, 5)].bg, panel);
        assert_eq!(cells[(10, 5)].fg, text);
        assert_eq!(cells[(0, 3)].fg, accent);
        assert_eq!(cells[(36, 3)].fg, border);
        assert_eq!(cells[(20, 19)].bg, bar);
        assert_eq!(cells[(0, 19)].fg, accent);
        assert!(cells.content.iter().any(|c| Some(c.bg) == REMOVED.bg));
        assert!(cells.content.iter().any(|c| Some(c.bg) == ADDED.bg));
        assert!(
            cells
                .content
                .iter()
                .all(|c| !matches!(c.bg, Color::Indexed(_)) && !matches!(c.fg, Color::Indexed(_)))
        );
    }
    app.plain = true;
    t.draw(|f| render(f, &app)).unwrap();
    assert!(
        t.backend()
            .buffer()
            .content
            .iter()
            .all(|c| (c.fg, c.bg) == (Color::Reset, Color::Reset))
    );
}
#[cfg(test)]
#[test]
fn menu_and_hover_follow_presets_and_use_custom_colors_only_when_selected() {
    use crate::app::palette::Palette;
    let mut app = App::default();
    let mut custom = [[0; 3]; 8];
    custom[1] = [12, 43, 65];
    custom[5] = [22, 56, 78];
    custom[6] = [32, 65, 83];
    app.palette.custom = Some(custom);
    app.menu = Some(Default::default());
    let mut mouse = Mouse {
        viewport: Rect::new(0, 0, 100, 18),
        hover: Some(Rect::new(6, 0, 6, 1)),
        ..Default::default()
    };
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(100, 18)).unwrap();
    let mut backgrounds = vec![];
    for selected in [
        Palette::Slate,
        Palette::Forest,
        Palette::Dusk,
        Palette::Paper,
        Palette::Custom,
    ] {
        app.palette.selected = selected;
        t.draw(|frame| render_with_mouse(frame, &app, &mut mouse))
            .unwrap();
        let cells = t.backend().buffer();
        let bar = cells[(14, 0)].bg;
        let focus = cells[(2, 0)].bg;
        let hover = cells[(8, 0)].bg;
        assert!(!backgrounds.contains(&bar));
        backgrounds.push(bar);
        assert_ne!(focus, hover);
        assert_ne!(bar, hover);
        assert_ne!(cells[(8, 0)].fg, hover);
        assert_eq!(cells[(2, 2)].bg, focus);
        if selected == Palette::Custom {
            assert_eq!(bar, Color::Rgb(12, 43, 65));
            assert_eq!(focus, Color::Rgb(22, 56, 78));
            assert_eq!(hover, Color::Rgb(32, 65, 83));
        }
    }
}
#[cfg(test)]
#[test]
fn menu_bar_and_dropdown_stay_visible_after_resize() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    let draw = |app: &App, w, h| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        t.draw(|f| render(f, app)).unwrap();
        format!("{}", t.backend())
    };
    let wide = draw(&app, 112, 18);
    for label in [
        "File",
        "View",
        "Repository",
        "Branch",
        "Commit",
        "Account",
        "Help",
        "F10",
        "Changes",
    ] {
        assert!(wide.contains(label), "{label}");
    }
    app.menu = Some(Default::default());
    let menu = draw(&app, 92, 18);
    assert!(menu.contains("Open repository") && menu.contains("Ctrl-O") && menu.contains("Esc"));
    app.menu = Some(crate::input::menu::Menu { column: 4, row: 8 });
    let narrow = draw(&app, 31, 7);
    assert!(narrow.contains("Undo last commit") && narrow.contains("Esc"));
    assert!(draw(&app, 12, 2).contains("Esc"));
}
#[cfg(test)]
#[test]
fn ai_picker_names_destinations_and_send_is_a_separate_step() {
    let mut app = App::default();
    app.chooser = Some(crate::ai::Chooser {
        selected: 1,
        local: vec!["demo-model".into()],
        ..Default::default()
    });
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(95, 16)).unwrap();
    t.draw(|f| render(f, &app)).unwrap();
    let text = format!("{}", t.backend());
    for s in [
        "Generate commit message",
        "GitHub Copilot",
        "demo-model",
        "127.0.0.1",
        "Enter review",
        "Esc",
    ] {
        assert!(text.contains(s), "{s}");
    }
    assert!(!text.contains("Ctrl-Y"));
}
#[cfg(test)]
#[test]
fn commit_shortcuts_explain_field_navigation_and_the_current_enter_action() {
    use crate::app::DraftField;
    use crossterm::event::KeyCode;
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    app.composing = true;
    for (width, field, action) in [
        (34, DraftField::Summary, "Tab field"),
        (110, DraftField::Summary, "Enter description"),
        (110, DraftField::Description, "Enter new line"),
    ] {
        app.draft_field = field;
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(width, 16)).unwrap();
        let mut mouse = Mouse::default();
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let footer: String = (0..width)
            .map(|x| t.backend().buffer()[(x, 15)].symbol())
            .collect();
        assert!(footer.contains(action), "{footer}");
        for (name, code) in [("Tab", KeyCode::Tab), ("Enter", KeyCode::Enter)] {
            let binding = mouse
                .regions
                .iter()
                .find(|(_, key)| *key == Target::Key(code));
            assert_eq!(
                binding.map(|(rect, _)| usize::from(rect.x)),
                footer.find(name)
            );
        }
    }
}

#[cfg(test)]
#[test]
fn draft_ai_review_prioritizes_send_consent_over_composer_shortcuts() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    app.composing = true;
    let draw = |a: &App| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(96, 16)).unwrap();
        t.draw(|f| render(f, a)).unwrap();
        format!("{}", t.backend())
    };
    assert!(draw(&app).contains("Ctrl-G"));
    app.review = Some(crate::workflow::Review {
        root: "/tmp/demo".into(),
        status: app.status.clone().unwrap(),
        title: "ai copilot".into(),
        body: "Review this patch".into(),
        guard: vec![],
        steps: vec![crate::workflow::Step::Generate {
            provider: crate::ai::Provider::Copilot,
            patch: "text".into(),
        }],
    });
    let view = draw(&app);
    assert!(view.contains("Ctrl-Y send") && !view.contains("Ctrl-S"));
}
#[cfg(test)]
#[test]
fn dropdown_hides_inactive_footer_shortcuts() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    app.menu = Some(Default::default());
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(110, 18)).unwrap();
    t.draw(|f| render(f, &app)).unwrap();
    let screen = format!("{}", t.backend());
    assert!(screen.contains("Esc close"));
    assert!(!screen.contains("Tab focus"));
}
#[cfg(test)]
#[test]
fn commit_actions_color_their_full_click_targets_and_leave_a_gap() {
    use crate::app::palette::Palette;
    use crossterm::event::KeyCode;
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    app.palette.selected = Palette::Dusk;
    let [panel, bar, _, _, _, selection, _, _] = app.palette.swatches().map(Color::from);
    for (width, draft) in [(27, ""), (30, "draft"), (33, ""), (45, "draft")] {
        app.sidebar = Some(width);
        app.draft = draft.into();
        let mut mouse = Mouse::default();
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(100, 20)).unwrap();
        t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
        let cells = t.backend().buffer();
        let [write, ai] = ['c', 'g'].map(|key| {
            mouse
                .regions
                .iter()
                .find(|(r, t)| r.y == 17 && *t == Target::Key(KeyCode::Char(key)))
                .unwrap()
                .0
        });
        for (target, bg) in [(write, selection), (ai, bar)] {
            for x in target.x..target.right() {
                assert_eq!(cells[(x, 17)].bg, bg);
            }
        }
        assert_eq!(write.right() + 1, ai.x);
        assert_eq!(cells[(write.right(), 17)].bg, panel);
    }
}
#[cfg(test)]
#[test]
fn shrinking_the_sidebar_keeps_complete_shortcut_labels_and_the_last_ai_cell_live() {
    use crossterm::event::KeyCode;
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    let mut mouse = Mouse::default();
    app.checked = true;
    for width in [27, 28, 29, 30, 31, 32, 33, 36] {
        for draft in ["", "work in progress"] {
            app.sidebar = Some(width);
            app.draft = draft.into();
            let mut t = Terminal::new(ratatui::backend::TestBackend::new(100, 20)).unwrap();
            t.draw(|f| render_with_mouse(f, &app, &mut mouse)).unwrap();
            let row = |y| {
                (0..width)
                    .map(|x| t.backend().buffer()[(x, y)].symbol())
                    .collect::<String>()
            };
            assert!(row(14).contains("i Staged"), "{}", row(14));
            assert!(row(15).contains("Summary"), "{}", row(15));
            assert!(row(16).contains("Description"), "{}", row(16));
            assert!(row(17).contains("AI draft"), "{}", row(17));
            let end = row(17).split_once("AI draft").unwrap().0.chars().count() as u16 + 7;
            assert!(
                mouse
                    .regions
                    .iter()
                    .any(|(area, hit)| *hit == Target::Key(KeyCode::Char('g'))
                        && area.contains(Position::new(end, 17)))
            );
        }
    }
}
#[cfg(test)]
#[test]
fn changes_sidebar_keeps_commit_actions_and_existing_draft_visible() {
    let mut app = App::default();
    app.update(crate::app::Action::Refresh(
        crate::git::status::parse_status(
            b"# branch.head topic\0# branch.oid abc\x001 MM N... a b c d e tracked\0? new\0",
        )
        .unwrap(),
    ));
    let draw = |a: &App| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(108, 22)).unwrap();
        t.draw(|f| render(f, a)).unwrap();
        format!("{}", t.backend())
    };
    for s in [
        "Commit to topic",
        "[S]",
        "Staged only",
        "Summary",
        "Description",
        "AI draft",
        "Write message",
    ] {
        assert!(draw(&app).contains(s), "{s}");
    }
    app.checked = true;
    app.marked.insert("new".into());
    app.draft = "Summarize receipts\n\nMore detail\nLast line".into();
    let text = draw(&app);
    assert!(
        text.contains("Full files") && text.contains("Summarize receipts") && text.contains("[x]")
    );
    assert!(text.contains("More detail") && !text.contains("Last line"));
}

#[cfg(test)]
#[test]
fn commit_height_preserves_space_for_files_and_recovers_after_a_short_window() {
    let mut app = App::default();
    app.status =
        Some(crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap());
    let draw = |a: &App, w, h| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        t.draw(|f| render(f, a)).unwrap();
        (0..h).find(|&y| {
            let row: String = (0..w)
                .map(|x| t.backend().buffer()[(x, y)].symbol())
                .collect();
            row.contains("Commit to main")
        })
    };
    assert_eq!(draw(&app, 110, 24), Some(17));
    app.commit_rows = Some(11);
    assert_eq!(draw(&app, 110, 24), Some(12));
    assert_eq!(draw(&app, 34, 16), Some(8));
    assert_eq!(draw(&app, 34, 15), None);
    assert_eq!(draw(&app, 26, 24), None);
    assert_eq!(draw(&app, 34, 24), Some(12));
    app.commit_rows = Some(0);
    assert_eq!(draw(&app, 110, 24), Some(18));
}

#[cfg(test)]
#[test]
fn commit_heading_leaves_the_end_of_the_border_free_for_resizing() {
    use crossterm::event::KeyCode::Char;
    let app = App::default();
    for branch in ["main", "a branch label wider than the sidebar"] {
        let mut mouse = Mouse::default();
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(27, 6)).unwrap();
        t.draw(|f| commit_panel(f, f.area(), &app, branch, &mut mouse))
            .unwrap();
        let opens_editor = |x| {
            mouse.regions.iter().any(|(rect, hit)| {
                *hit == Target::Key(Char('c')) && rect.contains(Position::new(x, 0))
            })
        };
        assert!(opens_editor(6));
        assert!(!opens_editor(24));
        assert_eq!(t.backend().buffer()[(24, 0)].symbol(), "─");
        if branch == "main" {
            assert!(!opens_editor(18));
        }
    }
}

#[cfg(test)]
#[test]
fn commit_panel_uses_extra_rows_for_the_draft_and_keeps_actions_at_the_bottom() {
    use crate::app::DraftField::{Description, Summary};
    use crossterm::event::KeyCode::Char;
    let mut app = App::default();
    app.draft = "Check the full summary here\n\nFirst line\nSecond line\nFinal line".into();
    for height in [5, 6, 9] {
        let mut mouse = Mouse::default();
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(37, height)).unwrap();
        t.draw(|f| commit_panel(f, f.area(), &app, "main", &mut mouse))
            .unwrap();
        let screen = format!("{}", t.backend());
        for label in [
            "Staged only",
            "Summary",
            "Check the full",
            "Description",
            "First line",
            "AI draft",
        ] {
            assert!(screen.contains(label), "{screen}");
        }
        let target = |x, y| {
            mouse
                .regions
                .iter()
                .rev()
                .find(|(r, _)| r.contains(Position::new(x, y)))
                .map(|(_, target)| *target)
        };
        let actions = if height == 5 { 4 } else { height - 2 };
        assert_eq!(target(1, actions), Some(Target::Key(Char('c'))));
        assert_eq!(target(21, actions), Some(Target::Key(Char('g'))));
        if height == 9 {
            assert!(
                screen.contains("summary here") && screen.contains("Final line"),
                "{screen}"
            );
            assert_eq!(target(18, 3), Some(Target::Caret(Summary, 27)));
            assert_eq!(
                target(18, 6),
                Some(Target::Caret(Description, app.draft.len()))
            );
        } else {
            assert!(!screen.contains("Final line"));
        }
    }
}

fn commit_panel(frame: &mut Frame, area: Rect, app: &App, branch: &str, mouse: &mut Mouse) {
    use crate::app::DraftField::{Description, Summary};
    use crossterm::event::KeyCode::Char;
    let detached = app
        .status
        .as_ref()
        .is_some_and(|s| matches!(s.branch, Branch::Detached(_)));
    let title = if detached {
        Line::from(" Switch to a branch ")
    } else {
        Line::from(format!(" Commit to {} ", safe(branch)))
    }
    .fg(TEXT)
    .bold();
    let mode = if !app.partial.is_empty() {
        Line::from(vec![
            " [-] Selection".fg(ACCENT).bold(),
            "  i Staged".fg(MUTED),
        ])
    } else if app.checked {
        Line::from(vec![
            " [x] Full files".fg(ACCENT).bold(),
            "  i Staged".fg(MUTED),
        ])
    } else {
        Line::from(vec![
            " [S] Staged only".fg(ACCENT).bold(),
            "   Space".fg(MUTED),
        ])
    };
    let (summary, description) = app.draft_fields();
    let write = match (app.draft.is_empty(), area.width) {
        (false, 30..) => " c Edit draft ",
        (false, _) => " c Edit ",
        (true, 33..) => " c Write message ",
        (true, _) => " c Write ",
    };
    let actions = Line::from(vec![
        Span::styled(write, control(true)),
        " ".into(),
        Span::styled(" g AI draft ", control(false).bold()),
    ]);
    let block = theme::panel(false).style(SURFACE);
    let inside = block.inner(area);
    let title_width = title.width().min(usize::from(inside.width - 3)) as u16;
    let mut bind = |y: u16, start: usize, end: usize, key| {
        let end = end.min(usize::from(inside.width));
        if start < end {
            let rect = Rect::new(inside.x + start as u16, area.y + y, (end - start) as u16, 1);
            mouse.regions.push((rect, Target::Key(Char(key))));
        }
    };
    bind(0, 0, title_width.into(), if detached { 'b' } else { 'c' });
    bind(
        1,
        mode.spans[0].width(),
        mode.width(),
        if app.checked { 'i' } else { ' ' },
    );
    let actions_row = (area.height - 2).max(4);
    bind(actions_row, 0, write.len(), 'c');
    bind(actions_row, write.len() + 1, actions.width(), 'g');
    // In the most compact layout the actions share the bottom border.
    frame.render_widget(block, area);
    frame.render_widget(title, Rect::new(inside.x, area.y, title_width, 1));
    frame.render_widget(
        mode,
        Rect {
            height: 1,
            ..inside
        },
    );
    frame.render_widget(
        actions,
        Rect::new(inside.x, area.y + actions_row, inside.width, 1),
    );

    let rows = actions_row - 2;
    let preview = |value: &str, placeholder: &'static str| {
        let lines: Vec<_> = value
            .lines()
            .skip_while(|line| line.trim().is_empty())
            .take(usize::from(rows))
            .map(|line| Line::from(safe(line)))
            .collect();
        let text = if lines.is_empty() {
            Text::from(placeholder).fg(MUTED)
        } else {
            Text::from(lines)
        };
        Paragraph::new(text).wrap(Wrap { trim: false })
    };
    let value_width = inside.width - 15;
    let title = preview(summary, "Required");
    let body = preview(description, "Optional");
    let title_rows = title
        .line_count(value_width)
        .clamp(1, usize::from(rows - 1)) as u16;
    let mut y = area.y + 2;
    for (field, label, end, height, value) in [
        (Summary, "Summary", summary.len(), title_rows, title),
        (
            Description,
            "Description",
            app.draft.len(),
            rows - title_rows,
            body,
        ),
    ] {
        let rect = Rect::new(inside.x, y, inside.width, height);
        mouse.regions.push((rect, Target::Caret(field, end)));
        frame.render_widget(Line::from(format!(" {label}")).bold(), rect);
        for row in y..rect.bottom() {
            frame.render_widget("│".fg(OUTLINE), Rect::new(inside.x + 13, row, 1, 1));
        }
        frame.render_widget(value, Rect::new(inside.x + 15, y, value_width, height));
        y = rect.bottom();
    }
}
#[cfg(test)]
#[test]
fn clone_dialog_shows_host_repository_destination_and_explicit_approval() {
    use crate::app::CloneDialog;
    let mut app = App::default();
    app.clone_dialog = Some(CloneDialog {
        page: crate::app::ClonePage::Repositories("github.com".into()),
        items: vec!["org/test".into()],
        ..Default::default()
    });
    let draw = |a: &App| {
        let mut t = Terminal::new(ratatui::backend::TestBackend::new(94, 19)).unwrap();
        t.draw(|f| render(f, a)).unwrap();
        format!("{}", t.backend())
    };
    let page = draw(&app);
    assert!(
        page.contains("Clone repository")
            && page.contains("org/test")
            && page.contains("github.com")
    );
    let panel = app.clone_dialog.as_mut().unwrap();
    panel.source = Some(crate::app::CloneSelection::Repository {
        host: "github.com".into(),
        name: "org/test".into(),
    });
    panel.target = Some("/tmp/new repo".into());
    let page = draw(&app);
    for s in [
        "org/test",
        "/tmp/new repo",
        "Ctrl-Y",
        "Esc",
        "default branch",
    ] {
        assert!(page.contains(s), "{s}");
    }
}
#[cfg(test)]
#[test]
fn review_can_pan_across_a_single_wrapped_line_before_sending() {
    use crossterm::event::{KeyCode, KeyEvent};
    let mut app = App::default();
    app.review = Some(crate::workflow::Review {
        root: "/tmp/test".into(),
        status: crate::git::status::parse_status(b"# branch.head main\0# branch.oid abc\0")
            .unwrap(),
        title: "ai copilot".into(),
        body: format!("+{}LAST_DATA", "a".repeat(500)),
        steps: vec![crate::workflow::Step::Generate {
            provider: crate::ai::Provider::Copilot,
            patch: "text".into(),
        }],
        guard: vec![],
    });
    let mut t = Terminal::new(ratatui::backend::TestBackend::new(60, 10)).unwrap();
    for _ in 0..30 {
        crate::input::workflow_key(&mut app, KeyEvent::from(KeyCode::Right));
    }
    t.draw(|f| render(f, &app)).unwrap();
    assert!(format!("{}", t.backend()).contains("LAST_DATA"));
    crate::input::workflow_key(&mut app, KeyEvent::from(KeyCode::Home));
    t.draw(|f| render(f, &app)).unwrap();
    assert!(format!("{}", t.backend()).contains("+aaaaa"));
}
