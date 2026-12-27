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

pub const PALETTES: [(Palette, &str); 5] = [
    (Palette::Slate, "Slate"),
    (Palette::Forest, "Forest"),
    (Palette::Dusk, "Dusk"),
    (Palette::Paper, "Paper"),
    (Palette::Custom, "Custom"),
];

impl PaletteSettings {
    /// Colors follow COLOR_LABELS in the editor and the saved custom palette.
    pub fn swatches(self) -> Swatches {
        let colors: [u32; 8] = match self.selected {
            Palette::Custom if let Some(custom) = self.custom => return custom,
            Palette::Slate | Palette::Custom => [
                0x111822, 0x18212e, 0xf0f6fc, 0x99acc3, 0x82c3ff, 0x18599c, 0x2e4561, 0x46586e,
            ],
            Palette::Forest => [
                0x0e1c1c, 0x162b2b, 0xe5f7ef, 0x98b9ae, 0x73deb9, 0x106755, 0x254641, 0x3d635d,
            ],
            Palette::Dusk => [
                0x1d182a, 0x2a223a, 0xf8f1ff, 0xb7abc9, 0xd1aaff, 0x7043a1, 0x493658, 0x604d76,
            ],
            Palette::Paper => [
                0xf8fafc, 0xe8edf4, 0x192535, 0x506276, 0x155dae, 0xa4cdfd, 0xd3e4f8, 0x96a8bc,
            ],
        };
        colors.map(|value| {
            let [_, r, g, b] = value.to_be_bytes();
            [r, g, b]
        })
    }
}
