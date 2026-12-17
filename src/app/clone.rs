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
#[cfg(test)]
#[test]
fn clone_choices_filter_owned_repos_and_allow_direct_names() {
    let mut panel = CloneDialog {
        repos: vec!["org/AppPlus".into(), "org/App".into(), "org/doc".into()],
        filter: "APP".into(),
        ..Default::default()
    };
    assert_eq!(panel.choices(), ["org/AppPlus", "org/App"]);
    panel.filter = "org/app".into();
    assert_eq!(panel.choices(), ["org/App", "org/AppPlus"]);
    panel.filter = "other/tools".into();
    assert_eq!(panel.choices(), ["other/tools"]);
    panel.filter = "git@somewhere:private".into();
    assert!(panel.choices().is_empty());
}

impl CloneDialog {
    pub fn choices(&self) -> Vec<&str> {
        let query = self.filter.to_ascii_lowercase();
        let mut names: Vec<_> = self
            .repos
            .iter()
            .map(String::as_str)
            .filter(|name| name.to_ascii_lowercase().contains(&query))
            .collect();
        if crate::github::repository_name(&self.filter) {
            if let Some(i) = names
                .iter()
                .position(|name| name.eq_ignore_ascii_case(&query))
            {
                let exact = names.remove(i);
                names.insert(0, exact);
            } else {
                names.insert(0, &self.filter);
            }
        }
        names
    }
}
#[cfg(test)]
#[test]
fn clone_requires_a_review_and_revalidates_before_start() {
    let d = tempfile::tempdir().unwrap();
    let mut panel = CloneDialog {
        host: "github.com".into(),
        base: d.path().into(),
        source: Some("org/project".into()),
        destination: "clone".into(),
        ..Default::default()
    };
    assert!(panel.start().is_err());
    panel.target = Some(panel.resolve().unwrap());
    std::fs::create_dir(panel.target.as_ref().unwrap()).unwrap();
    assert!(panel.start().is_err());
    assert!(panel.job.is_none());
}

impl CloneDialog {
    pub fn start(&mut self) -> Result<(), String> {
        use crate::setup::{CloneSource, clone_with_progress};
        use std::sync::atomic::Ordering;
        let name = self.source.clone().ok_or("Choose a GitHub repository.")?;
        let host = self.host.clone();
        let dest = self.resolve()?;
        if self.job.is_some() || self.target.as_ref() != Some(&dest) {
            return Err("Review the current destination before cloning.".into());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU8::new(0));
        let (stop, report) = (cancel.clone(), progress.clone());
        let handle = std::thread::Builder::new()
            .name("clone".into())
            .spawn(move || {
                clone_with_progress(
                    CloneSource::Account {
                        host: &host,
                        name: &name,
                    },
                    &dest,
                    || stop.load(Ordering::Relaxed),
                    move |n| report.store(n, Ordering::Relaxed),
                )
            })
            .map_err(|_| "Cannot start the clone worker.")?;
        self.job = Some(CloneJob {
            handle,
            cancel,
            progress,
            shown: 0,
        });
        Ok(())
    }
}
