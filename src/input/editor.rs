use super::*;
use crate::app::DraftField::{Description, Summary};
use crossterm::event::KeyCode;

pub(super) fn key(app: &mut App, code: KeyCode, ctrl: bool) -> Workflow {
    let (summary, description) = app.draft_fields();
    let summary_end = summary.len();
    let description_start = app.draft.len() - description.len();
    let (first, last) = match app.draft_field {
        Summary => (0, summary_end),
        Description => (description_start, app.draft.len()),
    };
    let at = app.draft.floor_char_boundary(app.caret.clamp(first, last));
    let before = &app.draft[first..at];
    let after = &app.draft[at..last];
    let prev = at - before.chars().next_back().map_or(0, char::len_utf8);
    let next = at + after.chars().next().map_or(0, char::len_utf8);
    let start = before.rfind('\n').map_or(first, |i| first + i + 1);
    let end = at + after.find('\n').unwrap_or(after.len());
    let column_byte = |line: &str| {
        let column = app.draft[start..at].chars().count();
        line.char_indices()
            .nth(column)
            .map_or(line.len(), |(i, _)| i)
    };
    match code {
        Esc => app.composing = false,
        Char('g') if ctrl => return Workflow::Command("ai".into()),
        Char('s') if ctrl => {
            app.composing = false;
            return Workflow::Command(if app.amend { "amend" } else { "commit" }.into());
        }
        Char('z') if ctrl => {
            if let Some(draft) = app.before_ai.take() {
                app.draft = draft;
                app.focus_draft_end();
                app.notice = "Previous draft restored.".into();
            }
        }
        Char('a') if ctrl => {
            app.draft.push_str("\n\nCo-authored-by: ");
            app.focus_draft_end();
        }
        Char(c) if !ctrl => app.insert_draft_text(c.encode_utf8(&mut [0; 4])),
        Tab if at == app.draft.len()
            && before
                .rsplit(char::is_whitespace)
                .next()
                .is_some_and(|s| s.starts_with(['#', '@', ':'])) =>
        {
            return Workflow::Complete;
        }
        Tab | BackTab if app.draft_field == Description => {
            app.draft_field = Summary;
            app.caret = summary_end;
        }
        Enter if app.draft_field == Description => app.insert_draft_text("\n"),
        Tab | BackTab | Enter => {
            app.draft_field = Description;
            app.caret = app.draft.len();
        }
        Backspace | Delete | Char('u') => {
            let mut range = match code {
                Backspace => prev..at,
                Delete => at..next,
                _ => first..last, // Ctrl-U clears only the focused field.
            };
            if app.draft_field == Description && range == (first..last) {
                range.start = summary_end;
            }
            app.caret = range.start;
            app.draft.replace_range(range, "");
        }
        Left => app.caret = prev,
        Right => app.caret = next,
        Home => app.caret = start,
        End => app.caret = end,
        Up if start > first => {
            let line = app.draft[first..start - 1]
                .rsplit('\n')
                .next()
                .unwrap_or_default();
            app.caret = start - 1 - line.len() + column_byte(line);
        }
        Up if app.draft_field == Description => {
            app.caret = column_byte(summary);
            app.draft_field = Summary;
        }
        Down if end < last => {
            let line = app.draft[end + 1..last]
                .split('\n')
                .next()
                .unwrap_or_default();
            app.caret = end + 1 + column_byte(line);
        }
        Down if app.draft_field == Summary => {
            app.caret =
                description_start + column_byte(description.lines().next().unwrap_or_default());
            app.draft_field = Description;
        }
        _ => {}
    }
    Workflow::Stay
}

#[cfg(test)]
#[test]
fn commit_fields_protect_the_separator_and_move_without_editing() {
    let mut app = App::default();
    app.composing = true;
    let send = |a: &mut App, key| workflow_key(a, KeyEvent::from(key));
    for key in [Char('雪'), Char('x'), Left, Enter, Backspace] {
        send(&mut app, key);
    }
    assert_eq!(app.draft_field, Description);
    assert_eq!(app.draft, "雪x");
    for key in [
        Char('a'),
        Enter,
        Char('b'),
        BackTab,
        Delete,
        Right,
        Char('!'),
    ] {
        send(&mut app, key);
    }
    assert_eq!(app.draft_field, Summary);
    assert_eq!(app.draft, "雪x!\n\na\nb");
    for key in [Home, Down, Backspace, Left, Char('α'), Down, Char('z')] {
        send(&mut app, key);
    }
    assert_eq!(app.draft, "雪x!\n\nαa\nbz");
    for key in [Up, Up, Tab, Char('!')] {
        send(&mut app, key);
    }
    assert_eq!(app.draft, "雪x!\n\nαa\nbz!");
    let clear = KeyEvent::new(Char('u'), KeyModifiers::CONTROL);
    workflow_key(&mut app, clear);
    assert_eq!(app.draft, "雪x!");
    send(&mut app, Char('y'));
    send(&mut app, Backspace);
    send(&mut app, Esc);
    assert_eq!(app.draft, "雪x!");
    assert!(!app.composing);
}

#[cfg(test)]
#[test]
fn commit_tab_preserves_completion_and_shift_tab_always_changes_fields() {
    let mut app = App::default();
    app.composing = true;
    let send = |a: &mut App, key| workflow_key(a, KeyEvent::from(key));
    send(&mut app, Tab);
    assert_eq!(app.draft_field, Description);
    assert!(app.draft.is_empty());
    for prefix in ["#2", "@lo", ":fi"] {
        paste(&mut app, prefix);
        assert!(matches!(send(&mut app, Tab), Workflow::Complete));
        send(&mut app, BackTab);
        assert_eq!(app.draft_field, Summary);
        send(&mut app, Tab);
        send(&mut app, Char(' '));
    }
    workflow_key(&mut app, KeyEvent::new(Char('a'), KeyModifiers::CONTROL));
    assert!(app.draft.ends_with("\n\nCo-authored-by: "));
    assert_eq!(app.draft_field, Description);
    app.before_ai = Some("Restore summary".into());
    workflow_key(&mut app, KeyEvent::new(Char('z'), KeyModifiers::CONTROL));
    assert_eq!(app.draft_field, Summary);
    assert_eq!(app.caret, app.draft.len());
    send(&mut app, Enter);
    send(&mut app, Char('u'));
    send(&mut app, BackTab);
    workflow_key(&mut app, KeyEvent::new(Char('u'), KeyModifiers::CONTROL));
    assert_eq!(app.draft_fields(), ("", "u"));
}
