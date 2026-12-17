use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8},
    },
    thread::JoinHandle,
};

#[derive(Default)]
pub struct CloneDialog {
    pub host: String,
    pub base: PathBuf,
    pub repos: Vec<String>,
    pub listing: Option<JoinHandle<Result<Vec<String>, String>>>,
    pub filter: String,
    pub selected: usize,
    pub source: Option<String>,
    pub destination: String,
    pub target: Option<PathBuf>,
    pub job: Option<CloneJob>,
    pub notice: String,
}

pub struct CloneJob {
    pub handle: JoinHandle<Result<(), String>>,
    pub cancel: Arc<AtomicBool>,
    pub progress: Arc<AtomicU8>,
    pub shown: u8,
}

impl CloneDialog {
    pub fn resolve(&self) -> Result<PathBuf, String> {
        if self.destination.is_empty() {
            return Err("Choose a new directory.".into());
        }
        let name = Path::new(&self.destination);
        let path = if let Ok(rest) = name.strip_prefix("~") {
            PathBuf::from(std::env::var_os("HOME").ok_or("Enter an absolute path.")?).join(rest)
        } else {
            self.base.join(name)
        };
        let parent = path
            .parent()
            .and_then(|p| p.canonicalize().ok())
            .filter(|p| p.is_dir())
            .ok_or("Choose a new folder under an existing directory.")?;
        let target = parent.join(path.file_name().ok_or("Choose a new folder name.")?);
        match target.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(target),
            _ => Err("Destination is occupied or inaccessible. Choose a new folder.".into()),
        }
    }
}
