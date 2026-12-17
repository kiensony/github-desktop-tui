use ratatui::layout::Rect;

/// Rebuilt from the last rendered frame. Later regions cover earlier ones.
#[derive(Default)]
pub struct Mouse {
    pub(crate) regions: Vec<(Rect, Target)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Divider,
}
