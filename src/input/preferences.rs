use super::Workflow;
use crate::app::ModelPreferences;
use crate::app::{App, ModelChange, ModelForm};
use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};

pub(super) fn key(app: &mut App, event: KeyEvent) -> Workflow {
    use Workflow::{SaveModel, Stay};
    let Some(panel) = &mut app.model_preferences else {
        return Stay;
    };
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
    let code = event.code;
    let armed = std::mem::take(&mut app.armed);
    let selected = panel.selected.checked_sub(1);
    panel.notice.clear();
    if panel.removing {
        match code {
            Esc | Char('q') => panel.removing = false,
            Char('y') if ctrl => {
                if app.twice && !armed {
                    app.armed = true;
                } else if let Some(i) = selected {
                    return SaveModel(ModelChange::Remove(i));
                }
            }
            _ => {}
        }
        return Stay;
    }
    if let Some(form) = &mut panel.form {
        if (code == Char('s') && ctrl) || (code == Enter && form.field == 2) {
            let [id, endpoint, key_env] = form.values.clone();
            let model = crate::ai::models::Model {
                id,
                endpoint,
                key_env,
            };
            return SaveModel(match form.editing {
                Some(i) => ModelChange::Edit(i, model),
                None => ModelChange::Add(model),
            });
        }
        let Some(text) = form.values.get_mut(form.field) else {
            return Stay;
        };
        let at = form.caret.min(text.len());
        match code {
            Esc => panel.form = None,
            Enter | Tab | Down | Up | BackTab => {
                let step = if matches!(code, Up | BackTab) { 2 } else { 1 };
                form.field = (form.field + step) % 3;
                form.caret = form.values[form.field].len();
            }
            Home => form.caret = 0,
            End => form.caret = text.len(),
            Left => form.caret = at.saturating_sub(1),
            Right => form.caret = (at + 1).min(text.len()),
            Backspace if at > 0 => {
                text.remove(at - 1);
                form.caret = at - 1;
            }
            Delete if at < text.len() => {
                text.remove(at);
            }
            Char('u') if ctrl => {
                text.clear();
                form.caret = 0;
            }
            Char(c) if !ctrl => panel.insert(&c.to_string()),
            _ => {}
        }
        return Stay;
    }
    let count = panel.models.saved.len();
    match code {
        Esc | Char('q') => app.model_preferences = None,
        Char('a') => panel.form = Some(ModelForm::default()),
        Char('e') => {
            if let Some(i) = selected
                && let Some(model) = panel.models.saved.get(i)
            {
                panel.form = Some(ModelForm {
                    editing: Some(i),
                    values: [
                        model.id.clone(),
                        model.endpoint.clone(),
                        model.key_env.clone(),
                    ],
                    field: 0,
                    caret: model.id.len(),
                });
            }
        }
        Char('d') if selected.is_some() => panel.removing = true,
        Up | Char('k') => panel.selected = panel.selected.saturating_sub(1),
        Down | Char('j') => panel.selected = (panel.selected + 1).min(count),
        Home => panel.selected = 0,
        End => panel.selected = count,
        Enter => return SaveModel(ModelChange::Prefer(selected)),
        _ => {}
    }
    Stay
}

impl ModelPreferences {
    /// Reject a bad paste as a unit. A complete pasted color replaces the input.
    pub(super) fn insert(&mut self, value: &str) {
        if let Some(editor) = &mut self.palette {
            if editor.field.is_none() || value.is_empty() {
                return;
            }
            let digits = value.strip_prefix('#').unwrap_or(value);
            if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                editor.hex = digits.to_ascii_uppercase();
            } else if value.len() == 1
                && value.as_bytes()[0].is_ascii_hexdigit()
                && editor.hex.len() < 6
            {
                editor
                    .hex
                    .push(value.as_bytes()[0].to_ascii_uppercase() as char);
            } else if value != "#" || !editor.hex.is_empty() {
                self.notice = "Use #RRGGBB or six hex digits.".into();
                return;
            }
            self.notice.clear();
            return;
        }
        let Some(form) = &mut self.form else { return };
        let Some(text) = form.values.get_mut(form.field) else {
            return;
        };
        let max = [250, 1024, 128][form.field];
        if text.len().saturating_add(value.len()) > max {
            self.notice = format!("This field accepts up to {max} characters.");
            return;
        }
        if !value.bytes().all(|b| b.is_ascii_graphic()) || value.contains(['@', '?', '#', '\\']) {
            self.notice = "Use a single value without spaces, URL credentials or queries.".into();
            return;
        }
        let at = form.caret.min(text.len());
        let mut proposed = text.clone();
        proposed.insert_str(at, value);
        if (form.field == 2
            && !proposed
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'))
            || ["sk-", "ghp_", "github_pat_"]
                .iter()
                .any(|prefix| proposed.starts_with(prefix))
        {
            self.notice = "Use a variable name like MODEL_API_KEY. Never paste the API key.".into();
            return;
        }
        *text = proposed;
        form.caret = at + value.len();
        self.notice.clear();
    }
}

#[test]
fn palette_field_changes_keep_partial_input_and_only_update_the_preview() {
    use crate::app::palette::Palette;
    let mut panel = ModelPreferences {
        palette: Some(Default::default()),
        ..Default::default()
    };
    assert!(panel.focus_color(Some(0)));
    assert_eq!(panel.palette.as_ref().unwrap().field, Some(0));
    panel.insert("6");
    assert!(!panel.focus_color(Some(4)));
    assert!(panel.notice.contains("six"));
    let editor = panel.palette.as_ref().unwrap();
    assert_eq!(editor.field, Some(0));
    assert_eq!(editor.hex, "6");
    panel.insert("#6155bb");
    assert!(panel.focus_color(Some(0)));
    assert!(!panel.focus_color(Some(98)));
    assert_eq!(panel.palette.as_ref().unwrap().hex, "6155BB");
    assert!(panel.focus_color(Some(4)));
    let editor = panel.palette.as_ref().unwrap();
    assert_eq!(editor.field, Some(4));
    assert!(editor.hex.is_empty() && panel.notice.is_empty());
    assert_eq!(editor.draft.selected, Palette::Custom);
    assert_eq!(editor.draft.swatches()[0], [97, 85, 187]);
    assert!(panel.focus_color(None));
    assert_eq!(panel.palette.as_ref().unwrap().field, None);
}

#[test]
fn palette_input_replaces_with_a_pasted_color_and_rejects_invalid_pastes_as_a_unit() {
    use crate::{app::palette::PaletteEditor, input::paste};
    let mut app = App::default();
    app.model_preferences = Some(ModelPreferences {
        palette: Some(PaletteEditor::default()),
        ..Default::default()
    });
    paste(&mut app, "001122");
    let panel = app.model_preferences.as_mut().unwrap();
    let editor = panel.palette.as_mut().unwrap();
    assert_eq!(editor.hex, "");
    editor.field = Some(4);
    for ch in ["#", "0", "f"] {
        panel.insert(ch);
    }
    assert_eq!(panel.palette.as_ref().unwrap().hex, "0F");
    for bad in [
        "#12345Z", "ffffff\n", "a\r", "##abcd00", "0000000", "z", " ", "€",
    ] {
        paste(&mut app, bad);
        let panel = app.model_preferences.as_ref().unwrap();
        assert!(!panel.notice.is_empty());
        assert_eq!(panel.palette.as_ref().unwrap().hex, "0F");
    }
    for valid in ["#abc012", "aBc012"] {
        paste(&mut app, valid);
        let panel = app.model_preferences.as_mut().unwrap();
        assert_eq!(panel.palette.as_ref().unwrap().hex, "ABC012");
        assert!(panel.notice.is_empty());
        panel.insert("9");
        assert!(!panel.notice.is_empty());
        assert_eq!(panel.palette.as_ref().unwrap().hex, "ABC012");
    }
    assert!(app.palette.custom.is_none());
}

#[test]
fn preferences_keyboard_edits_fields_and_requires_intentional_removal() {
    use crate::{
        app::{App, ModelChange},
        input::{Workflow, menu_event, workflow_key},
    };
    use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};
    let mut app = App::default();
    let dir = tempfile::tempdir().unwrap();
    app.models_file = dir.path().join("models.json");
    app.model_preferences = Some(ModelPreferences::default());
    app.twice = true;
    let send = |app: &mut App, code| workflow_key(app, KeyEvent::from(code));
    let ctrl = |app: &mut App, c| workflow_key(app, KeyEvent::new(Char(c), KeyModifiers::CONTROL));
    let apply = |app: &mut App, intent| {
        let Workflow::SaveModel(change) = intent else {
            panic!("Expected a model change")
        };
        app.change_model(change).unwrap();
    };
    send(&mut app, Char('a'));
    for c in "mq2".chars() {
        assert!(menu_event(&mut app, Char(c).into()).is_some());
        send(&mut app, Char(c));
    }
    send(&mut app, Left);
    send(&mut app, Backspace);
    send(&mut app, Char('1'));
    send(&mut app, Tab);
    send(&mut app, Char('x'));
    ctrl(&mut app, 'u');
    send(&mut app, BackTab);
    let draft = ctrl(&mut app, 's');
    apply(&mut app, draft);
    let panel = app.model_preferences.as_ref().unwrap();
    assert_eq!(panel.models.saved[0].id, "m12");
    assert_eq!(panel.selected, 1);
    send(&mut app, Char('e'));
    send(&mut app, Home);
    send(&mut app, Delete);
    send(&mut app, Esc);
    assert_eq!(
        app.model_preferences.as_ref().unwrap().models.saved[0].id,
        "m12"
    );
    send(&mut app, Home);
    let auto = send(&mut app, Enter);
    apply(&mut app, auto);
    assert_eq!(
        app.model_preferences.as_ref().unwrap().models.preferred,
        None
    );
    send(&mut app, End);
    send(&mut app, Char('d'));
    assert!(app.model_preferences.as_ref().unwrap().removing);
    assert!(matches!(send(&mut app, Enter), Workflow::Stay));
    assert!(matches!(ctrl(&mut app, 'y'), Workflow::Stay));
    send(&mut app, Esc);
    assert!(!app.armed);
    send(&mut app, Char('d'));
    assert!(matches!(ctrl(&mut app, 'y'), Workflow::Stay));
    let remove = ctrl(&mut app, 'y');
    assert!(matches!(
        remove,
        Workflow::SaveModel(ModelChange::Remove(0))
    ));
    apply(&mut app, remove);
    assert!(
        app.model_preferences
            .as_ref()
            .unwrap()
            .models
            .saved
            .is_empty()
    );
    send(&mut app, Esc);
    assert!(app.model_preferences.is_none());
}
