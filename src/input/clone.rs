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
            Ok(target) => {
                panel.review_scroll.set(0);
                panel.target = Some(target);
            }
            Err(e) => panel.notice = e,
        },
        _ => {}
    }
    Workflow::Stay
}

#[cfg(test)]
#[test]
fn source_shortcuts_arrows_and_back_keep_the_selected_host_and_page_separate() {
    let mut app = App::default();
    let send = |app: &mut App, key| workflow_key(app, KeyEvent::from(key));
    assert!(matches!(
        send(&mut app, Char('l')),
        Workflow::Clone(ClonePage::Sources)
    ));
    app.clone_dialog = Some(CloneDialog::default());
    let public = ClonePage::Repositories("github.com".into());
    for (key, page) in [
        ('1', public.clone()),
        ('2', ClonePage::Url),
        ('3', ClonePage::Enterprise),
    ] {
        assert!(matches!(send(&mut app, Char(key)), Workflow::Clone(value) if value == page));
    }
    send(&mut app, Home);
    assert!(matches!(send(&mut app, Enter), Workflow::Clone(value) if value == public));
    send(&mut app, Down);
    assert!(matches!(
        send(&mut app, Enter),
        Workflow::Clone(ClonePage::Url)
    ));
    send(&mut app, Tab);
    assert!(matches!(
        send(&mut app, Enter),
        Workflow::Clone(ClonePage::Enterprise)
    ));
    app.clone_dialog = Some(CloneDialog {
        page: ClonePage::Enterprise,
        items: vec!["team.invalid".into()],
        ..Default::default()
    });
    assert!(
        matches!(send(&mut app, Enter), Workflow::Clone(ClonePage::Repositories(host)) if host == "team.invalid")
    );
    paste(&mut app, "Custom.invalid");
    assert!(
        matches!(send(&mut app, Enter), Workflow::Clone(ClonePage::Repositories(host)) if host == "custom.invalid")
    );
    workflow_key(&mut app, KeyEvent::new(Char('u'), KeyModifiers::CONTROL));
    paste(&mut app, "github.com");
    assert!(matches!(send(&mut app, Enter), Workflow::Stay));
    assert!(!app.clone_dialog.as_ref().unwrap().notice.is_empty());
    app.clone_dialog.as_mut().unwrap().page = ClonePage::Repositories("team.invalid".into());
    assert!(matches!(
        send(&mut app, Esc),
        Workflow::Clone(ClonePage::Enterprise)
    ));
}

#[cfg(test)]
#[test]
fn url_keys_require_a_valid_address_and_preserve_it_on_back() {
    let mut app = App::default();
    let send = |app: &mut App, key| workflow_key(app, KeyEvent::from(key));
    app.clone_dialog = Some(CloneDialog::new(ClonePage::Url, "parent".into()));
    send(&mut app, Char('x'));
    send(&mut app, Enter);
    assert!(app.clone_dialog.as_ref().unwrap().source.is_none());
    send(&mut app, Backspace);
    let url = "git@github.com:org/code.git";
    for c in url.chars() {
        send(&mut app, Char(c));
    }
    send(&mut app, Enter);
    let panel = app.clone_dialog.as_ref().unwrap();
    assert!(matches!(&panel.source, Some(CloneSelection::Url(value)) if value.address == url));
    assert_eq!(panel.destination, "code");
    assert!(panel.replace_destination);
    send(&mut app, Esc);
    assert_eq!(app.clone_dialog.as_ref().unwrap().filter, url);
    send(&mut app, Esc);
    let panel = app.clone_dialog.as_ref().unwrap();
    assert_eq!(panel.page, ClonePage::Sources);
    assert!(panel.filter.is_empty() && panel.source.is_none());
    assert_eq!(panel.selected, 1);
    send(&mut app, Esc);
    assert!(app.clone_dialog.is_none());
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
        let scroll = panel.review_scroll.get_mut();
        match event.code {
            Esc => panel.target = None,
            Up | Char('k') => *scroll = scroll.saturating_sub(1),
            Down | Char('j') => *scroll = scroll.saturating_add(1),
            PageUp => *scroll = scroll.saturating_sub(5),
            PageDown => *scroll = scroll.saturating_add(5),
            Home => *scroll = 0,
            End => *scroll = u16::MAX,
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
    if panel.page == ClonePage::Sources {
        match event.code {
            Esc | Char('q') => app.clone_dialog = None,
            Home => panel.selected = 0,
            End => panel.selected = 2,
            Up | Char('k') => panel.selected = panel.selected.saturating_sub(1),
            Down | Char('j') => panel.selected = (panel.selected + 1).min(2),
            Tab => panel.selected = (panel.selected + 1) % 3,
            BackTab => panel.selected = (panel.selected + 2) % 3,
            Enter | Char('1'..='3') if !ctrl => {
                let choice = match event.code {
                    Char(c) => (c as u8 - b'1') as usize,
                    _ => panel.selected,
                };
                return Clone(match choice {
                    0 => ClonePage::Repositories("github.com".into()),
                    1 => ClonePage::Url,
                    _ => ClonePage::Enterprise,
                });
            }
            _ => {}
        }
        return Stay;
    }
    let last = panel.choices().len().saturating_sub(1);
    match event.code {
        Esc => {
            let selected = match &panel.page {
                ClonePage::Repositories(host) if !host.eq_ignore_ascii_case("github.com") => {
                    return Clone(ClonePage::Enterprise);
                }
                ClonePage::Url => 1,
                ClonePage::Enterprise => 2,
                _ => 0,
            };
            *panel = CloneDialog {
                base: std::mem::take(&mut panel.base),
                selected,
                ..Default::default()
            };
        }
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
        Char(c)
            if !ctrl
                && !c.is_control()
                && (!matches!(panel.page, ClonePage::Repositories(_))
                    || c.is_ascii_alphanumeric()
                    || "._-/".contains(c)) =>
        {
            panel.filter.push(c);
            panel.selected = 0;
        }
        Enter if panel.page == ClonePage::Url => match crate::setup::CloneUrl::parse(&panel.filter)
        {
            Ok(url) => {
                panel.destination = url.folder.clone();
                panel.replace_destination = true;
                panel.source = Some(CloneSelection::Url(url));
            }
            Err(e) => panel.notice = e,
        },
        Enter if panel.page == ClonePage::Enterprise => {
            if let Some(host) = panel.choices().get(panel.selected) {
                return Clone(ClonePage::Repositories(host.to_ascii_lowercase()));
            }
            panel.notice = "Enter an Enterprise hostname, such as github.example.com.".into();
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
