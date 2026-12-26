use crate::app::{History, HistoryPane::*};
use crossterm::event::KeyCode::{self, *};

/// Consume all input while a read-only commit is open. Return true to exit.
pub(super) fn close_requested(view: &mut History, selected: &mut usize, code: KeyCode) -> bool {
    let previous = view.focus;
    view.jump_to_edit = previous == Files && code == Enter;
    match code {
        Char('h') => return true,
        Esc | Char('q') => match view.focus {
            Commits => return true,
            Files => view.focus = Commits,
            Patch => view.focus = Files,
        },
        Tab | Enter | BackTab if !view.entries.is_empty() => {
            view.focus = match (view.focus, code) {
                (Commits, BackTab) | (Files, Enter | Tab) | (Patch, Enter) => Patch,
                (Commits, _) | (Patch, BackTab) => Files,
                _ => Commits,
            };
        }
        Left => view.pan = view.pan.saturating_sub(8),
        Right => view.pan = view.pan.saturating_add(8),
        Up | Down | Char('j' | 'k') | PageUp | PageDown | Home | End => {
            let by = match code {
                Up | Char('k') => -1,
                Down | Char('j') => 1,
                PageUp => -10,
                PageDown => 10,
                Home => {
                    view.pan = 0;
                    isize::MIN
                }
                _ => isize::MAX,
            };
            let (cursor, count) = match view.focus {
                Commits => (selected, view.entries.len()),
                Files => (
                    &mut view.file,
                    view.detail.as_ref().map_or(0, |c| c.files.len()),
                ),
                Patch => {
                    let header = view
                        .detail
                        .as_ref()
                        .map_or(0, |c| 1 + c.message.lines().count());
                    (&mut view.scroll, header + view.rows.len().max(1))
                }
            };
            *cursor = cursor
                .saturating_add_signed(by)
                .min(count.saturating_sub(1));
        }
        _ => {}
    }
    if view.focus != previous {
        view.pan = 0;
    }
    false
}
