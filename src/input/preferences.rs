use crate::app::ModelPreferences;

impl ModelPreferences {
    /// Model IDs, API URLs and key names are single-line ASCII fields.
    /// Reject a bad paste as a unit rather than silently changing its value.
    pub(super) fn insert(&mut self, value: &str) {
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
