use super::*;
pub type FetchJob = std::thread::JoinHandle<(PathBuf, Result<(), String>)>;
impl App {
    pub fn next_fetch(&mut self) -> Option<FetchJob> {
        use crate::git::run_git;
        let now = std::time::Instant::now();
        let task = self.watches.iter_mut().find(|w| w.due <= now)?;
        task.due = now + std::time::Duration::from_secs(300);
        let task = task.clone();
        Some(std::thread::spawn(move || {
            let result = run_git(
                &task.root,
                &["remote", "get-url", &task.remote],
                None,
                65536,
            )
            .and_then(|url| {
                if url != task.url {
                    return Err("Remote destination changed.".into());
                }
                run_git(
                    &task.root,
                    &["fetch", "--no-recurse-submodules", &task.remote],
                    None,
                    1 << 20,
                )
                .map(|_| ())
            });
            (task.root, result)
        }))
    }
}
#[derive(Clone)]
pub struct Watch {
    pub root: PathBuf,
    pub remote: String,
    pub url: Vec<u8>,
    pub due: std::time::Instant,
}
impl App {
    pub fn watch(&mut self, plan: &crate::workflow::Review) -> Result<Option<String>, String> {
        let [crate::workflow::Step::Watch(remote)] = plan.steps.as_slice() else {
            return Err("Expected a background fetch plan.".into());
        };
        if plan != &crate::workflow::review(self, &plan.title)? {
            return Err("Remote or repository changed. Review again.".into());
        }
        self.watches.retain(|w| w.root != self.root);
        if remote != "off" {
            let url = crate::git::run_git(&self.root, &["remote", "get-url", remote], None, 65536)?;
            self.watches.push(Watch {
                root: self.root.clone(),
                remote: remote.clone(),
                url,
                due: std::time::Instant::now(),
            })
        }
        Ok(None)
    }
}
