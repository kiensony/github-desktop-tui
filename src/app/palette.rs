use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Palette {
    #[default]
    Slate,
    Forest,
    Dusk,
    Paper,
    Custom,
}

pub const COLOR_LABELS: [&str; 8] = [
    "Panel",
    "Toolbar",
    "Text",
    "Muted text",
    "Accent",
    "Selection",
    "Hover",
    "Border",
];
pub type Swatches = [[u8; 3]; COLOR_LABELS.len()];

/// Keep the custom swatches even when a built-in palette is active.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PaletteSettings {
    pub selected: Palette,
    pub custom: Option<Swatches>,
}
