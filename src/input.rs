use crate::app::{Action, App};
use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};
pub const HINTS: &str =
    "q quit  ? help  : commands  Tab focus  j/k move  s staged/work  r refresh  / filter";
pub const HELP: &str = "Esc clear filter • / path or :M :A :D :R :? :conflict :staged :unstaged
I index • W worktree • M modified • A added • D deleted • R renamed
? untracked • U unresolved • . unchanged • T type change • C copied
PgUp/PgDn scroll patch • ←/→ pan • Home/End jump
w ignore whitespace • e full context • t tab width
Space mark • a stage • u unstage • d discard unstaged • Esc clear
:stage / :unstage / :discard + optional all, hunk or line (top row)
:ignore [pattern] • c commit • C amend • :undo • Ctrl-S review draft
Review with j/k • Ctrl-Y confirm • Esc cancel";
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
#[cfg(test)]
#[test]
fn only_explicit_confirmation_accepts_writes() {
    use crate::{
        git::status::parse_status,
        workflow::{Review, Step},
    };
    let mut app = App::default();
    let panel = Review {
        root: "/tmp".into(),
        status: parse_status(b"# branch.head main\0# branch.oid abc\0").unwrap(),
        title: "discard".into(),
        body: "x".into(),
        steps: vec![Step::Ignore("x".into())],
        guard: vec![],
    };
    let send = |a: &mut App, k| workflow_key(a, KeyEvent::from(k));
    app.review = Some(panel.clone());
    assert!(matches!(send(&mut app, Enter), Workflow::Stay));
    assert!(matches!(send(&mut app, Esc), Workflow::Stay));
    assert!(app.review.is_none());
    app.review = Some(panel);
    assert!(matches!(
        workflow_key(&mut app, KeyEvent::new(Char('y'), KeyModifiers::CONTROL)),
        Workflow::Confirm
    ));
    app.review = None;
    send(&mut app, Char('c'));
    send(&mut app, Char('q'));
    send(&mut app, Enter);
    send(&mut app, Char('b'));
    assert!(
        matches!(workflow_key(&mut app,KeyEvent::new(Char('s'),KeyModifiers::CONTROL)),Workflow::Command(s) if s=="commit")
    );
    assert_eq!(app.draft, "q\nb");
}
pub enum Workflow {
    Pass,
    Stay,
    Command(String),
    Confirm,
}
pub fn workflow_key(app: &mut App, event: KeyEvent) -> Workflow {
    use Workflow::*;
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
    let code = event.code;
    if let Some(plan) = &app.review {
        match code {
            Esc | Char('q') => {
                app.review = None;
                app.page = 0;
            }
            Char('y') if ctrl && !plan.steps.is_empty() => return Confirm,
            Down | Char('j') | PageDown | End => {
                app.page = app
                    .page
                    .saturating_add(match code {
                        PageDown => 10,
                        End => usize::MAX,
                        _ => 1,
                    })
                    .min(plan.body.lines().count().saturating_sub(1))
            }
            Up | Char('k') | PageUp | Home => {
                app.page = app.page.saturating_sub(match code {
                    PageUp => 10,
                    Home => usize::MAX,
                    _ => 1,
                })
            }
            _ => {}
        }
        return Stay;
    }
    if app.composing {
        match code {
            Esc => app.composing = false,
            Char('s') if ctrl => {
                app.composing = false;
                return Command(if app.amend { "amend" } else { "commit" }.into());
            }
            Char('u') if ctrl => app.draft.clear(),
            Char('a') if ctrl => app.draft.push_str("\n\nCo-authored-by: "),
            Char(c) if !ctrl => app.draft.push(c),
            Backspace => {
                app.draft.pop();
            }
            Enter => app.draft.push('\n'),
            _ => {}
        }
        return Stay;
    }
    if let Some(line) = &mut app.command {
        match code {
            Char(c) if !ctrl => line.push(c),
            Backspace => {
                line.pop();
            }
            Esc => app.command = None,
            Enter => return Command(app.command.take().unwrap_or_default().trim().to_owned()),
            _ => {}
        }
        return Stay;
    }
    if app.editing.is_some() || app.help {
        return Pass;
    }
    match code {
        Char(':') => app.command = Some(String::new()),
        Char(' ') => {
            if let Some(f) = app.visible.get(app.selected)
                && !app.marked.remove(&f.path)
            {
                app.marked.insert(f.path.clone());
            }
        }
        Char('c' | 'C') if !ctrl => {
            app.amend = code == Char('C');
            app.composing = true;
        }
        Char('a') => return Command("stage".into()),
        Char('u') => return Command("unstage".into()),
        Char('d') => return Command("discard".into()),
        Esc => {
            app.marked.clear();
            return Pass;
        }
        _ => return Pass,
    }
    Stay
}
