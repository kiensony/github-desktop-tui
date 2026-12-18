use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8},
    },
    thread::JoinHandle,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ClonePage {
    #[default]
    Sources,
    Repositories(String),
    Url,
    Enterprise,
}

/// Freeze the source shown at review, independently of any pending list refresh.
#[derive(Clone)]
pub enum CloneSelection {
    Repository { host: String, name: String },
    Url(crate::setup::CloneUrl),
}

#[derive(Default)]
pub struct CloneDialog {
    pub page: ClonePage,
    pub base: PathBuf,
    pub items: Vec<String>,
    pub listing: Option<JoinHandle<Result<Vec<String>, String>>>,
    pub filter: String,
    pub selected: usize,
    pub source: Option<CloneSelection>,
    pub destination: String,
    /// A suggested name starts selected, ready to replace by typing or pasting.
    pub replace_destination: bool,
    pub target: Option<PathBuf>,
    /// The renderer clamps this view offset to the wrapped height after resize.
    pub review_scroll: std::cell::Cell<u16>,
    pub job: Option<CloneJob>,
    pub notice: String,
}

pub struct CloneJob {
    pub handle: JoinHandle<Result<(), String>>,
    pub cancel: Arc<AtomicBool>,
    pub progress: Arc<AtomicU8>,
    pub shown: u8,
}

#[cfg(test)]
#[test]
fn clone_pages_discover_only_active_enterprise_hosts_on_demand() {
    use std::os::unix::fs::PermissionsExt;
    if std::env::var_os("GDT_TEST_CLONE_PAGES").is_some() {
        for page in [ClonePage::Sources, ClonePage::Url] {
            let panel = CloneDialog::new(page, "parent".into());
            assert!(panel.listing.is_none());
            assert_eq!(panel.base, Path::new("parent"));
        }
        for (page, expected) in [
            (ClonePage::Enterprise, "company.invalid"),
            (
                ClonePage::Repositories("company.invalid".into()),
                "team/kit",
            ),
        ] {
            let mut panel = CloneDialog::new(page, "parent".into());
            assert!(panel.listing.is_some());
            while panel.listing.is_some() {
                panel.poll();
                std::thread::yield_now();
            }
            assert_eq!(panel.choices(), [expected], "{}", panel.notice);
        }
        return;
    }
    let bin = tempfile::tempdir().unwrap();
    let gh = bin.path().join("gh");
    std::fs::write(
        &gh,
        r#"#!/bin/sh
test -z "$GH_TOKEN" || exit 1
case "$*" in
  "auth status --help") echo --no-refresh ;;
  "auth status --no-refresh")
    echo 'Logged in to github.com as user'
    echo 'Logged in to another.invalid account user'
    echo 'Active account: false'
    echo 'Logged in to company.invalid as user'
    echo 'Logged in to COMPANY.invalid as user'
    echo 'Logged in to bad..host as user' ;;
  "repo list "*) test "$GH_HOST" = company.invalid && echo team/kit ;;
  *) exit 1 ;;
esac
"#,
    )
    .unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .env("PATH", bin.path())
        .env("GH_TOKEN", "override")
        .env("GDT_TEST_CLONE_PAGES", "1")
        .arg("clone_pages_discover")
        .output()
        .unwrap();
    assert!(result.status.success());
}

impl CloneDialog {
    /// Each page owns its lookup. Going back drops the handle, so a late
    /// result cannot replace the next page's choices.
    pub fn new(page: ClonePage, base: PathBuf) -> Self {
        use crate::github::{
            accounts::{AuthChange, identities},
            owned_repositories,
        };
        let mut panel = Self {
            page,
            base,
            ..Self::default()
        };
        let worker = std::thread::Builder::new().name("clone-list".into());
        let lookup = match &panel.page {
            ClonePage::Sources | ClonePage::Url => return panel,
            ClonePage::Repositories(host) => {
                let host = host.clone();
                worker.spawn(move || owned_repositories(&host))
            }
            ClonePage::Enterprise => worker.spawn(|| {
                let mut hosts: Vec<_> = identities()?
                    .into_iter()
                    .filter(|a| a.active && !a.host.eq_ignore_ascii_case("github.com"))
                    .map(|a| a.host.to_ascii_lowercase())
                    .filter(|h| AuthChange::Login(h.clone()).args().is_ok())
                    .collect();
                hosts.sort();
                hosts.dedup();
                Ok(hosts)
            }),
        };
        match lookup {
            Ok(handle) => panel.listing = Some(handle),
            Err(_) => panel.notice = "List unavailable. Enter a value manually.".into(),
        }
        panel
    }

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
        page: ClonePage::Repositories("github.com".into()),
        items: vec!["org/AppPlus".into(), "org/App".into(), "org/doc".into()],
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

#[test]
fn enterprise_choices_accept_only_hostnames_and_keep_saved_matches() {
    let mut panel = CloneDialog {
        page: ClonePage::Enterprise,
        items: vec!["work.example".into(), "code.work.example".into()],
        ..Default::default()
    };
    assert_eq!(panel.choices(), ["work.example", "code.work.example"]);
    panel.filter = "WORK.EXAMPLE".into();
    assert_eq!(panel.choices(), ["work.example", "code.work.example"]);
    panel.filter = "git.other.invalid".into();
    assert_eq!(panel.choices(), ["git.other.invalid"]);
    for invalid in [
        "GitHub.com",
        "org/project",
        "example:23",
        "https://test",
        "-host",
        "a..b",
    ] {
        panel.filter = invalid.into();
        assert!(panel.choices().is_empty());
    }
    panel.filter.clear();
    for page in [ClonePage::Sources, ClonePage::Url] {
        panel.page = page;
        assert!(panel.choices().is_empty());
    }
}

impl CloneDialog {
    pub fn choices(&self) -> Vec<&str> {
        let query = self.filter.to_ascii_lowercase();
        let direct = match self.page {
            ClonePage::Repositories(_) => crate::github::repository_name(&self.filter),
            ClonePage::Enterprise => {
                query != "github.com"
                    && crate::github::accounts::AuthChange::Login(query.clone())
                        .args()
                        .is_ok()
            }
            ClonePage::Sources | ClonePage::Url => return Vec::new(),
        };
        let mut names: Vec<_> = self
            .items
            .iter()
            .map(String::as_str)
            .filter(|name| name.to_ascii_lowercase().contains(&query))
            .collect();
        if direct {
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
        page: ClonePage::Repositories("github.com".into()),
        base: d.path().into(),
        source: Some(CloneSelection::Repository {
            host: "github.com".into(),
            name: "org/project".into(),
        }),
        destination: "clone".into(),
        ..Default::default()
    };
    assert!(panel.start().is_err());
    panel.target = Some(panel.resolve().unwrap());
    std::fs::create_dir(panel.target.as_ref().unwrap()).unwrap();
    assert!(panel.start().is_err());
    assert!(panel.job.is_none());
}

#[test]
fn reviewed_file_url_clones_and_opens_the_selected_destination() {
    let base = tempfile::tempdir().unwrap();
    let repo = base.path().join("local source");
    crate::setup::create(&repo, &[]).unwrap();
    let url = url::Url::from_file_path(&repo).unwrap();
    let mut panel = CloneDialog {
        page: ClonePage::Url,
        base: base.path().into(),
        source: Some(CloneSelection::Url(
            crate::setup::CloneUrl::parse(url.as_str()).unwrap(),
        )),
        destination: "copy with spaces".into(),
        ..Default::default()
    };
    assert!(panel.start().is_err());
    let dest = panel.resolve().unwrap();
    panel.target = Some(dest.clone());
    panel.start().unwrap();
    assert!(panel.start().is_err());
    let mut opened = None;
    while panel.job.is_some() {
        if let CloneUpdate::Open(path) = panel.poll() {
            opened = Some(path);
        }
        std::thread::yield_now();
    }
    assert_eq!(opened.as_ref(), Some(&dest), "{}", panel.notice);
    assert!(crate::git::inspect(&dest).is_ok());
}

impl CloneDialog {
    pub fn start(&mut self) -> Result<(), String> {
        use crate::setup::{CloneSource, clone_with_progress};
        use std::sync::atomic::Ordering;
        let selection = self.source.clone().ok_or("Choose a repository.")?;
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
                let source = match &selection {
                    CloneSelection::Repository { host, name } => {
                        CloneSource::Account { host, name }
                    }
                    CloneSelection::Url(url) => CloneSource::Url(url),
                };
                clone_with_progress(
                    source,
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
#[cfg(test)]
#[test]
fn successful_clone_opens_once_and_cancelled_clone_stays_in_the_dialog() {
    let mut panel = CloneDialog {
        page: ClonePage::Repositories("github.com".into()),
        listing: Some(std::thread::spawn(|| Ok(vec!["org/project".into()]))),
        ..Default::default()
    };
    while matches!(panel.poll(), CloneUpdate::Idle) {
        std::thread::yield_now();
    }
    assert_eq!(panel.choices(), ["org/project"]);
    let path = PathBuf::from("/tmp/example");
    for stopped in [false, true] {
        panel.target = Some(path.clone());
        panel.job = Some(CloneJob {
            handle: std::thread::spawn(|| Ok(())),
            cancel: Arc::new(AtomicBool::new(stopped)),
            progress: Arc::new(AtomicU8::new(72)),
            shown: 0,
        });
        let mut opened = None;
        while panel.job.is_some() {
            if let CloneUpdate::Open(dest) = panel.poll() {
                opened = Some(dest);
            }
            std::thread::yield_now();
        }
        assert_eq!(opened, (!stopped).then_some(path.clone()));
        assert!(matches!(panel.poll(), CloneUpdate::Idle));
    }
}

pub enum CloneUpdate {
    Idle,
    Redraw,
    Open(PathBuf),
}

impl CloneDialog {
    pub fn poll(&mut self) -> CloneUpdate {
        use std::sync::atomic::Ordering;
        let mut result = CloneUpdate::Idle;
        if self.listing.as_ref().is_some_and(|j| j.is_finished())
            && let Some(listing) = self.listing.take()
        {
            match listing
                .join()
                .unwrap_or_else(|_| Err("Repository list unavailable.".into()))
            {
                Ok(list) => self.items = list,
                Err(e) if self.source.is_none() => self.notice = e,
                _ => {}
            }
            result = CloneUpdate::Redraw;
        }
        if let Some(job) = &mut self.job {
            let percent = job.progress.load(Ordering::Relaxed);
            if job.shown != percent {
                job.shown = percent;
                result = CloneUpdate::Redraw;
            }
        }
        if self.job.as_ref().is_some_and(|j| j.handle.is_finished())
            && let Some(job) = self.job.take()
        {
            let target = self.target.take();
            let status = job
                .handle
                .join()
                .unwrap_or_else(|_| Err("Clone worker stopped. Inspect the destination.".into()));
            match status {
                Ok(()) if !job.cancel.load(Ordering::Relaxed) => {
                    if let Some(path) = target {
                        return CloneUpdate::Open(path);
                    }
                    self.notice = "Clone finished. Reopen the destination with Ctrl-O.".into();
                }
                Ok(()) => {
                    self.notice =
                        "Clone finished before cancellation. Open the folder with Ctrl-O.".into()
                }
                Err(e) => self.notice = e,
            }
            result = CloneUpdate::Redraw;
        }
        result
    }
}
