use super::*;
use crate::app::{ClonePage, CloneSelection};

pub(super) fn clone_key(app: &mut App, event: KeyEvent) -> Workflow {
    use Workflow::*;
    let Some(panel) = &mut app.clone_dialog else {
        return Stay;
    };
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
    if let Some(job) = &panel.job {
        if event.code == Esc || ctrl && event.code == Char('c') {
            job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        return Stay;
    }
    if panel.target.is_some() {
        let armed = std::mem::take(&mut app.armed);
        match event.code {
            Esc => panel.target = None,
            Char('y') if ctrl => {
                if app.twice && !armed {
                    app.armed = true;
                } else {
                    return StartClone;
                }
            }
            _ => {}
        }
        return Stay;
    }
    panel.notice.clear();
    if panel.source.is_some() {
        match event.code {
            Esc => panel.source = None,
            Char('u') if ctrl => panel.destination.clear(),
            Char(c) if !ctrl && !c.is_control() => panel.destination.push(c),
            Backspace => {
                panel.destination.pop();
            }
            Enter => match panel.resolve() {
                Ok(target) => panel.target = Some(target),
                Err(e) => panel.notice = e,
            },
            _ => {}
        }
        return Stay;
    }
    let last = panel.choices().len().saturating_sub(1);
    match event.code {
        Esc => app.clone_dialog = None,
        Home => panel.selected = 0,
        End => panel.selected = last,
        Up => panel.selected = panel.selected.saturating_sub(1),
        Down => panel.selected = (panel.selected + 1).min(last),
        PageUp => panel.selected = panel.selected.saturating_sub(10),
        PageDown => panel.selected = (panel.selected + 10).min(last),
        Backspace => {
            panel.filter.pop();
            panel.selected = 0;
        }
        Char('u') if ctrl => {
            panel.filter.clear();
            panel.selected = 0;
        }
        Char(c) if !ctrl && (c.is_ascii_alphanumeric() || "._-/".contains(c)) => {
            panel.filter.push(c);
            panel.selected = 0;
        }
        Enter => {
            if let ClonePage::Repositories(host) = &panel.page
                && let Some(name) = panel.choices().get(panel.selected).map(|s| s.to_string())
            {
                panel.destination = name.rsplit('/').next().unwrap_or_default().into();
                panel.source = Some(CloneSelection::Repository {
                    host: host.clone(),
                    name,
                });
            } else {
                panel.notice = "Choose a repository or enter OWNER/REPO.".into();
            }
        }
        _ => {}
    }
    Stay
}
