use serde::{Deserialize, Serialize};
use std::path::Path;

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

#[derive(Default)]
pub struct PaletteEditor {
    pub draft: PaletteSettings,
    pub field: Option<usize>,
    pub hex: String,
}

impl PaletteEditor {
    /// Preview a complete replacement immediately. Esc can still drop the input.
    pub fn preview(&self) -> Result<PaletteSettings, &'static str> {
        const INVALID: &str = "Enter six hex digits, e.g. #38BDF8.";
        let Some(index) = self.field.filter(|_| !self.hex.is_empty()) else {
            return Ok(self.draft);
        };
        if self.hex.len() != 6 || !self.hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(INVALID);
        }
        let [_, r, g, b] = u32::from_str_radix(&self.hex, 16)
            .map_err(|_| INVALID)?
            .to_be_bytes();
        let mut colors = self.draft.swatches();
        *colors.get_mut(index).ok_or("Choose a color to edit.")? = [r, g, b];
        Ok(PaletteSettings {
            selected: Palette::Custom,
            custom: Some(colors),
        })
    }
}

impl super::ModelPreferences {
    /// Commit the current value to the preview before changing focus.
    pub fn focus_color(&mut self, field: Option<usize>) -> bool {
        let Some(editor) = &mut self.palette else {
            return false;
        };
        if field.is_some_and(|i| i >= COLOR_LABELS.len()) {
            return false;
        }
        if field == editor.field {
            return true;
        }
        match editor.preview() {
            Ok(colors) => {
                editor.draft = colors;
                editor.hex.clear();
                editor.field = field;
                self.notice.clear();
                true
            }
            Err(message) => {
                self.notice = message.into();
                false
            }
        }
    }
}

#[test]
fn previewing_a_hex_color_copies_the_preset_without_changing_the_draft() {
    let mut editor = PaletteEditor {
        draft: PaletteSettings {
            selected: Palette::Dusk,
            custom: Some([[8; 3]; 8]),
        },
        ..Default::default()
    };
    let before = editor.draft;
    for i in 0..COLOR_LABELS.len() {
        editor.field = Some(i);
        editor.hex.clear();
        assert_eq!(editor.preview().unwrap(), before);
        editor.hex = "0aFc09".into();
        let preview = editor.preview().unwrap();
        let mut copy = before.swatches();
        copy[i] = [10, 252, 9];
        assert_eq!(preview.selected, Palette::Custom);
        assert_eq!(preview.custom, Some(copy));
        assert_eq!(editor.draft, before);
    }
    for bad in ["FA", "GGGGGG", "00112233", "f€ff", "12 345", "+FFFFF"] {
        editor.hex = bad.into();
        assert!(editor.preview().is_err());
        assert_eq!(editor.draft, before);
    }
    editor.hex = "FFFFFF".into();
    editor.field = Some(99);
    assert!(editor.preview().is_err());
}

impl PaletteSettings {
    /// Missing preferences select Slate. Never follow a link or copy file contents into an error.
    pub fn load(path: &Path) -> Result<Self, String> {
        use rustix::fs::OFlags;
        use std::{
            fs::OpenOptions,
            io::{ErrorKind, Read},
            os::unix::fs::OpenOptionsExt,
        };
        const READ: &str = "Cannot read palette.json. Check its type and permissions.";
        const INVALID: &str = "Invalid palette.json. Fix the file before saving colors.";
        if !path.is_absolute() {
            return Err("Set XDG_CONFIG_HOME or HOME to an absolute directory for colors.".into());
        }
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
            .open(path)
        {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(_) => return Err(READ.into()),
        };
        if !file.metadata().map_err(|_| READ)?.is_file() {
            return Err(READ.into());
        }
        let mut bytes = Vec::new();
        file.take(4097).read_to_end(&mut bytes).map_err(|_| READ)?;
        if bytes.len() > 4096 {
            return Err(INVALID.into());
        }
        serde_json::from_slice(&bytes).map_err(|_| INVALID.into())
    }

    pub fn save(self, path: &Path, previous: &Self) -> Result<(), String> {
        const WRITE: &str = "Cannot save palette.json. Check configuration directory permissions.";
        let mut data = serde_json::to_vec_pretty(&self).map_err(|_| WRITE)?;
        data.push(b'\n');
        crate::preferences::replace(path, &data, WRITE, || {
            if &Self::load(path)? != previous {
                return Err(
                    "Colors changed in another window. Reopen Preferences and retry.".into(),
                );
            }
            Ok(())
        })
    }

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

#[test]
fn saving_palettes_retains_custom_colors_and_protects_other_preferences() {
    use std::fs;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config/palette.json");
    let initial = PaletteSettings::default();
    let custom = PaletteSettings {
        selected: Palette::Custom,
        custom: Some([[1, 0, 255]; 8]),
    };
    custom.save(&path, &initial).unwrap();
    assert_eq!(PaletteSettings::load(&path).unwrap(), custom);
    let models = path.with_file_name("models.json");
    fs::write(&models, b"{}").unwrap();
    let paper = PaletteSettings {
        selected: Palette::Paper,
        ..custom
    };
    paper.save(&path, &custom).unwrap();
    assert!(
        initial
            .save(&path, &custom)
            .unwrap_err()
            .contains("changed")
    );
    assert_eq!(PaletteSettings::load(&path).unwrap(), paper);
    fs::write(&path, b"broken").unwrap();
    assert!(initial.save(&path, &paper).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"broken");
    assert_eq!(fs::read(&models).unwrap(), b"{}");
}

#[test]
fn palette_loading_is_bounded_and_does_not_follow_redirected_files() {
    use std::{fs, os::unix::fs::symlink};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("palette.json");
    assert_eq!(
        PaletteSettings::load(&path).unwrap(),
        PaletteSettings::default()
    );
    assert!(!path.exists());
    assert!(PaletteSettings::load(Path::new("palette.json")).is_err());
    assert!(PaletteSettings::load(dir.path()).is_err());
    fs::write(&path, r#"{"selected":"paper"}"#).unwrap();
    assert_eq!(
        PaletteSettings::load(&path).unwrap().selected,
        Palette::Paper
    );
    let link = dir.path().join("link");
    symlink(&path, &link).unwrap();
    assert!(PaletteSettings::load(&link).is_err());
    for bad in [
        r#"{"selected":"sensitive"}"#,
        r#"{"selected":"custom","custom":[[255,1,2]]}"#,
        &format!("{{}}{}", " ".repeat(4096)),
    ] {
        fs::write(&path, bad).unwrap();
        assert!(
            !PaletteSettings::load(&path)
                .unwrap_err()
                .contains("sensitive")
        );
    }
}
