use super::App;
use crate::ai::models::{Model, Models};

#[derive(Default)]
pub struct ModelPreferences {
    pub palette: Option<super::palette::PaletteEditor>,
    pub models: Models,
    /// Row zero is Automatic, followed by the saved models in file order.
    pub selected: usize,
    pub form: Option<ModelForm>,
    pub removing: bool,
    pub notice: String,
}

#[derive(Default)]
pub struct ModelForm {
    pub editing: Option<usize>,
    pub values: [String; 3],
    pub field: usize,
    pub caret: usize,
}

pub enum ModelChange {
    Add(Model),
    Edit(usize, Model),
    Prefer(Option<usize>),
    Remove(usize),
}

#[test]
fn model_changes_update_the_picker_and_keep_defaults_stable_on_edit_or_removal() {
    use ModelChange::*;
    let dir = tempfile::tempdir().unwrap();
    let mut app = App {
        models_file: dir.path().join("models.json"),
        model_preferences: Some(Default::default()),
        chooser: Some(Default::default()),
        composing: true,
        draft: "untouched".into(),
        ..Default::default()
    };
    let model = |id: &str| Model {
        id: id.into(),
        ..Default::default()
    };
    let active = |a: &App| {
        let book = Models::load(&a.models_file).unwrap();
        assert_eq!(&book, &a.chooser.as_ref().unwrap().models);
        assert_eq!(&book, &a.model_preferences.as_ref().unwrap().models);
        book.preferred.map(|i| book.saved[i].id.clone())
    };
    app.change_model(Add(model("one"))).unwrap();
    assert_eq!(active(&app).as_deref(), Some("one"));
    app.change_model(Add(model("two"))).unwrap();
    assert_eq!(active(&app).as_deref(), Some("one"));
    app.change_model(Prefer(Some(1))).unwrap();
    assert_eq!(app.chooser.as_ref().unwrap().selected, 2);
    app.change_model(Edit(1, model("renamed"))).unwrap();
    assert_eq!(active(&app).as_deref(), Some("renamed"));
    assert!(app.change_model(Edit(1, model("one"))).is_err());
    assert!(app.change_model(Remove(9)).is_err());
    app.change_model(Remove(0)).unwrap();
    assert_eq!(active(&app).as_deref(), Some("renamed"));
    assert_eq!(app.chooser.as_ref().unwrap().selected, 1);
    app.change_model(Remove(0)).unwrap();
    assert_eq!(active(&app), None);
    assert!(app.composing && app.draft == "untouched");
    assert!(!app.checked && app.generating.is_none() && app.review.is_none());
}

impl App {
    /// Keep the picker or settings view intact so Esc can return to it.
    pub fn open_model_preferences(&mut self) {
        let mut panel = ModelPreferences::default();
        match Models::load(&self.models_file) {
            Ok(models) => {
                panel.selected = self
                    .chooser
                    .as_ref()
                    .filter(|picker| {
                        picker.models == models
                            && (1..=models.saved.len()).contains(&picker.selected)
                    })
                    .map_or_else(
                        || models.preferred.map_or(0, |i| i + 1),
                        |picker| picker.selected,
                    );
                panel.models = models;
            }
            Err(error) => panel.notice = error,
        }
        self.armed = false;
        self.model_preferences = Some(panel);
    }

    /// A detected local ID is safe to reuse. A different server and key
    /// must always be chosen explicitly for a new entry.
    pub fn add_model_from_picker(&mut self) {
        self.open_model_preferences();
        let Some(panel) = &mut self.model_preferences else {
            return;
        };
        let mut form = ModelForm::default();
        if let Some(picker) = &self.chooser
            && let Some(crate::ai::Choice::Local(id)) = picker.choices().get(picker.selected)
        {
            form.values[0] = (*id).to_owned();
            form.caret = id.len();
        }
        panel.form = Some(form);
    }

    /// Publish a preference to the open picker only after its file is saved.
    pub fn change_model(&mut self, change: ModelChange) -> Result<(), String> {
        const MISSING: &str = "Select an existing saved model.";
        let panel = self
            .model_preferences
            .as_mut()
            .ok_or("Open Preferences first.")?;
        let mut next = panel.models.clone();
        let (selected, message) = match change {
            ModelChange::Add(model) => {
                let first = next.saved.is_empty();
                next.saved.push(model);
                if first {
                    next.preferred = Some(0);
                }
                (
                    next.saved.len(),
                    if first {
                        "Model saved as default."
                    } else {
                        "Model saved. Press Enter to make it the default."
                    },
                )
            }
            ModelChange::Edit(index, model) => {
                *next.saved.get_mut(index).ok_or(MISSING)? = model;
                (index + 1, "Model updated.")
            }
            ModelChange::Prefer(index) => {
                if index.is_some_and(|i| i >= next.saved.len()) {
                    return Err(MISSING.into());
                }
                next.preferred = index;
                (index.map_or(0, |i| i + 1), "Default model updated.")
            }
            ModelChange::Remove(index) => {
                if index >= next.saved.len() {
                    return Err(MISSING.into());
                }
                next.saved.remove(index);
                next.preferred = next
                    .preferred
                    .filter(|&i| i != index)
                    .map(|i| if i > index { i - 1 } else { i });
                (
                    next.preferred.map_or(0, |i| i + 1),
                    "Model removed from preferences.",
                )
            }
        };
        let models = next.save(&self.models_file, &panel.models)?;
        if let Some(chooser) = &mut self.chooser {
            chooser.models = models.clone();
            chooser.selected = chooser.default_index();
        }
        *panel = ModelPreferences {
            models,
            selected,
            notice: message.into(),
            ..Default::default()
        };
        self.armed = false;
        Ok(())
    }
}

#[test]
fn opening_preferences_restores_the_default_and_follows_a_selected_saved_row() {
    use crate::ai::Chooser;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("models.json");
    let mut app = App {
        models_file: file.clone(),
        ..Default::default()
    };
    app.open_model_preferences();
    assert!(
        app.model_preferences
            .as_ref()
            .unwrap()
            .models
            .saved
            .is_empty()
    );
    assert!(!file.exists());
    let models = Models {
        saved: vec![
            Model {
                id: "one".into(),
                ..Default::default()
            },
            Model {
                id: "two".into(),
                ..Default::default()
            },
        ],
        preferred: Some(1),
    }
    .save(&file, &Models::default())
    .unwrap();
    app.open_model_preferences();
    assert_eq!(app.model_preferences.as_ref().unwrap().selected, 2);
    app.chooser = Some(Chooser {
        models,
        selected: 1,
        ..Default::default()
    });
    app.open_model_preferences();
    assert_eq!(app.model_preferences.as_ref().unwrap().selected, 1);
    assert!(app.chooser.is_some());
    std::fs::write(&file, b"invalid").unwrap();
    app.open_model_preferences();
    let panel = app.model_preferences.as_ref().unwrap();
    assert!(panel.notice.contains("models.json"));
    assert!(panel.models.saved.is_empty());
    assert_eq!(std::fs::read(&file).unwrap(), b"invalid");
}

#[test]
fn picker_prefills_only_an_unsaved_installed_model_and_waits_for_save() {
    use crate::ai::Chooser;
    let dir = tempfile::tempdir().unwrap();
    let mut app = App {
        models_file: dir.path().join("models.json"),
        chooser: Some(Chooser {
            local: vec!["demo:4b".into()],
            selected: 1,
            ..Default::default()
        }),
        composing: true,
        draft: "keep this".into(),
        ..Default::default()
    };
    app.add_model_from_picker();
    let form = app
        .model_preferences
        .as_ref()
        .unwrap()
        .form
        .as_ref()
        .unwrap();
    assert_eq!(form.values, ["demo:4b", "", ""]);
    assert_eq!(form.caret, "demo:4b".len());
    assert!(form.editing.is_none() && !app.models_file.exists());
    app.chooser.as_mut().unwrap().selected = 0;
    app.add_model_from_picker();
    assert_eq!(
        app.model_preferences
            .as_ref()
            .unwrap()
            .form
            .as_ref()
            .unwrap()
            .values,
        ["", "", ""]
    );
    app.change_model(ModelChange::Add(Model {
        id: "chat".into(),
        endpoint: "https://models.invalid".into(),
        key_env: "EXAMPLE_KEY".into(),
    }))
    .unwrap();
    app.add_model_from_picker();
    let form = app
        .model_preferences
        .as_ref()
        .unwrap()
        .form
        .as_ref()
        .unwrap();
    assert_eq!(form.values, ["", "", ""]);
    assert!(app.composing && app.draft == "keep this" && app.chooser.is_some());
}
