use super::Saved;
use std::path::{Path, PathBuf};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Location {
    Recent,
    Here,
    Parent,
    Repository,
    Folder,
}

pub struct Entry {
    pub kind: Location,
    pub path: PathBuf,
}

pub struct Picker {
    pub directory: PathBuf,
    pub entries: Vec<Entry>,
    pub selected: usize,
    pub typed: String,
    pub error: String,
}

impl Picker {
    pub fn browse(directory: &Path, recent: &[Saved]) -> Result<Self, String> {
        let directory = directory
            .canonicalize()
            .map_err(|_| "Folder not found. Type a path or choose a different folder.")?;
        let children = std::fs::read_dir(&directory)
            .map_err(|_| "Cannot list this folder. Check its permissions.")?;
        let mut entries: Vec<_> = recent
            .iter()
            .map(|r| Entry {
                kind: Location::Recent,
                path: r.path.clone(),
            })
            .collect();
        entries.push(Entry {
            kind: Location::Here,
            path: directory.clone(),
        });
        if let Some(parent) = directory.parent() {
            entries.push(Entry {
                kind: Location::Parent,
                path: parent.into(),
            });
        }
        let start = entries.len();
        let mut error = String::new();
        for item in children.flatten() {
            if item.file_name() == ".git"
                || !item
                    .file_type()
                    .is_ok_and(|t| t.is_dir() || t.is_symlink() && item.path().is_dir())
            {
                continue;
            }
            if entries.len() - start >= 4096 {
                error = "Showing the first 4096 folders. Type a path to open another.".into();
                break;
            }
            let path = item.path();
            let kind = if path.join(".git").exists() {
                Location::Repository
            } else {
                Location::Folder
            };
            entries.push(Entry { kind, path });
        }
        entries[start..].sort_by_cached_key(|e| {
            let name = e
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            (name.starts_with('.'), name)
        });
        Ok(Self {
            directory,
            entries,
            selected: 0,
            typed: String::new(),
            error,
        })
    }
}
