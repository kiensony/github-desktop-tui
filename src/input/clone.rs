use super::*;
use crate::app::{CloneDialog, CloneSelection};

#[cfg(test)]
#[test]
fn suggested_destination_can_be_browsed_replaced_or_extended_without_starting_a_clone() {
    let temp = tempfile::tempdir().unwrap();
    let mut app = App::default();
    app.clone_dialog = Some(CloneDialog {
        page: ClonePage::Repositories("github.com".into()),
        base: temp.path().into(),
        items: vec!["owner/project".into()],
        ..CloneDialog::default()
    });
    let send = |app: &mut App, key| workflow_key(app, KeyEvent::from(key));
    send(&mut app, Enter);
    for key in [
        KeyEvent::from(Tab),
        KeyEvent::new(Char('o'), KeyModifiers::CONTROL),
    ] {
        assert!(matches!(workflow_key(&mut app, key), Workflow::Browse(p) if p == temp.path()));
    }
    assert_eq!(app.clone_dialog.as_ref().unwrap().destination, "project");
    for c in "new copy".chars() {
        send(&mut app, Char(c));
    }
    assert_eq!(app.clone_dialog.as_ref().unwrap().destination, "new copy");
    send(&mut app, Esc);
    send(&mut app, Enter);
    send(&mut app, Right);
    send(&mut app, Char('2'));
    send(&mut app, Enter);
    assert!(matches!(send(&mut app, Tab), Workflow::Stay));
    let panel = app.clone_dialog.as_ref().unwrap();
    assert_eq!(panel.destination, "project2");
    assert_eq!(
        panel.target.as_ref().unwrap(),
        &temp.path().canonicalize().unwrap().join("project2")
    );
    assert!(!panel.target.as_ref().unwrap().exists());
    assert!(panel.job.is_none());
}

fn destination_key(panel: &mut CloneDialog, event: KeyEvent) -> Workflow {
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
    match event.code {
        Esc => panel.source = None,
        Tab | BackTab => return Workflow::Browse(panel.base.clone()),
        Char('o') if ctrl => return Workflow::Browse(panel.base.clone()),
        Char('u') if ctrl => {
            panel.destination.clear();
            panel.replace_destination = false;
        }
        End | Right => panel.replace_destination = false,
        Char(c) if !ctrl && !c.is_control() => {
            if std::mem::take(&mut panel.replace_destination) {
                panel.destination.clear();
            }
            panel.destination.push(c);
        }
        Backspace | Delete if panel.replace_destination => {
            panel.destination.clear();
            panel.replace_destination = false;
        }
        Backspace => {
            panel.destination.pop();
        }
        Enter => match panel.resolve() {
            Ok(target) => panel.target = Some(target),
            Err(e) => panel.notice = e,
        },
        _ => {}
    }
    Workflow::Stay
}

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
        return destination_key(panel, event);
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
                panel.replace_destination = true;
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
