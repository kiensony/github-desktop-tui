use crate::app::{Action, App};
use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};
pub const HINTS: &str = "q quit  ? help  Tab focus  j/k move  s staged/work  r refresh  / filter";
pub const HELP: &str = "Esc clear filter • / path or :M :A :D :R :? :conflict :staged :unstaged
I index • W worktree • M modified • A added • D deleted • R renamed
? untracked • U unresolved • . unchanged • T type change • C copied
PgUp/PgDn scroll patch • ←/→ pan • Home/End jump
w ignore whitespace • e full context • t tab width";
pub enum Intent {
    Stay,
    Quit,
    Refresh,
    Change(Action),
}
pub fn key(app: &mut App, event: KeyEvent) -> Intent {
    use Intent::*;
    let code = event.code;
    if let Some(q) = &mut app.editing {
        match code {
            Char(c) => q.push(c),
            Backspace => {
                q.pop();
            }
            Esc => app.editing = None,
            Enter => return Change(Action::Filter(app.editing.take().unwrap_or_default())),
            _ => {}
        }
        return Stay;
    }
    if app.help {
        app.help = false;
        return Stay;
    }
    app.notice.clear();
    match code {
        Char('q') => return Quit,
        Char('c') if event.modifiers.contains(KeyModifiers::CONTROL) => return Quit,
        Char('?') => app.help = true,
        Char('r') => return Refresh,
        Char('/') => app.editing = Some(String::new()),
        Esc => return Change(Action::Filter(String::new())),
        Tab => app.focus_patch = !app.focus_patch,
        Char('s') => return Change(Action::Toggle),
        Char('w') | Char('e') => {
            if code == Char('w') {
                app.opts.ignore_space ^= true
            } else {
                app.opts.full ^= true
            }
            return Change(Action::Reload);
        }
        Char('t') => {
            app.tab_width = match app.tab_width {
                2 => 4,
                4 => 8,
                _ => 2,
            }
        }
        Left => app.horizontal = app.horizontal.saturating_sub(8),
        Right => app.horizontal = app.horizontal.saturating_add(8),
        Up | Down | Char('j' | 'k') | Home | End | PageUp | PageDown => {
            let by = match code {
                Up | Char('k') => -1,
                Down | Char('j') => 1,
                Home => isize::MIN,
                End => isize::MAX,
                PageUp => -10,
                _ => 10,
            };
            if !app.focus_patch && !matches!(code, PageUp | PageDown) {
                return Change(Action::Move(by));
            }
            app.scroll = app
                .scroll
                .saturating_add_signed(by)
                .min(app.rows.len().saturating_sub(1))
        }
        _ => {}
    }
    Stay
}
#[cfg(test)]
#[test]
fn dialog_consumes_quit_and_movement() {
    let mut app = App::default();
    let send = |a: &mut App, k| key(a, KeyEvent::from(k));
    send(&mut app, Char('/'));
    assert!(matches!(send(&mut app, Char('q')), Intent::Stay));
    assert_eq!(app.editing.as_deref(), Some("q"));
    assert!(matches!(send(&mut app,Enter),Intent::Change(Action::Filter(q)) if q=="q"));
    send(&mut app, Tab);
    assert!(app.focus_patch);
    assert!(matches!(send(&mut app, Char('q')), Intent::Quit));
}
