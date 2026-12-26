use super::{App, Row, numbered};
use crate::git::history::{Commit, commit, patch};
use std::thread::{self, JoinHandle};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryPane {
    #[default]
    Commits,
    Files,
    Patch,
}

pub struct Entry {
    pub oid: String,
    pub author_date: String,
    pub subject: String,
    pub unpushed: bool,
}

#[derive(Default)]
pub struct History {
    pub entries: Vec<Entry>,
    pub focus: HistoryPane,
    pub file: usize,
    pub detail: Option<Commit>,
    pub rows: Vec<Row>,
    pub scroll: usize,
    pub pan: u16,
    pub error: String,
    pub(crate) jump_to_edit: bool,
    showing: (usize, usize),
    pending: Option<Job>,
}

struct Job {
    obsolete: bool,
    worker: JoinHandle<Result<Preview, String>>,
}

enum Preview {
    Detail(Commit),
    Patch(Vec<Row>),
}

impl App {
    /// Keep one read in flight. While it finishes, coalesce navigation to the
    /// latest selection. Closing History drops the handle with the log snapshot.
    pub fn poll_history(&mut self) -> bool {
        let Some(log) = self
            .review
            .as_ref()
            .filter(|r| r.title.split(' ').next() == Some("history"))
        else {
            return self.history.take().is_some();
        };
        let mut dirty = self.history.is_none();
        let view = self.history.get_or_insert_with(|| {
            let entries = log
                .body
                .lines()
                .filter_map(|line| {
                    let (oid, label) = line.split_once(' ')?;
                    let (author_date, subject) = label.split_once(" • ")?;
                    let suffix = " • unpushed";
                    Some(Entry {
                        oid: oid.into(),
                        author_date: author_date.into(),
                        subject: subject.strip_suffix(suffix).unwrap_or(subject).into(),
                        unpushed: subject.ends_with(suffix),
                    })
                })
                .collect();
            History {
                entries,
                ..History::default()
            }
        });
        let Some(entry) = view.entries.get(self.page) else {
            return dirty;
        };
        if view.showing.0 != self.page {
            view.detail = None;
            view.file = 0;
        }
        let selection = (self.page, view.file);
        if view.showing != selection {
            if let Some(job) = &mut view.pending {
                job.obsolete = true;
            }
            view.showing = selection;
            view.rows.clear();
            view.error.clear();
            view.scroll = 0;
            view.pan = 0;
            dirty = true;
        }
        if let Some(job) = &view.pending
            && !job.worker.is_finished()
        {
            return dirty;
        }
        if let Some(job) = view.pending.take()
            && !job.obsolete
        {
            match job
                .worker
                .join()
                .unwrap_or_else(|_| Err("History preview stopped.".into()))
            {
                Ok(Preview::Detail(detail)) => view.detail = Some(detail),
                Ok(Preview::Patch(rows)) => view.rows = rows,
                Err(e) => view.error = e,
            }
            dirty = true;
        }
        // Enter can arrive before either background read has finished.
        if view.jump_to_edit
            && let Some(commit) = &view.detail
            && (!view.rows.is_empty() || !view.error.is_empty() || commit.files.is_empty())
        {
            view.jump_to_edit = false;
            let first = view
                .rows
                .iter()
                .position(|r| r.numbers.0.is_some() != r.numbers.1.is_some())
                .unwrap_or(0);
            view.scroll = 1 + commit.message.lines().count() + first.saturating_sub(1);
            dirty = true;
        }
        if !view.error.is_empty() || !view.rows.is_empty() {
            return dirty;
        }
        let file = match &view.detail {
            Some(detail) => match detail.files.get(view.file) {
                Some(file) => Some(file.clone()),
                None => return dirty,
            },
            None => None,
        };
        let root = log.root.clone();
        let oid = entry.oid.clone();
        view.pending = Some(Job {
            obsolete: false,
            worker: thread::spawn(move || match file {
                None => commit(&root, &oid).map(Preview::Detail),
                Some(file) => patch(&root, &oid, &file).map(|text| Preview::Patch(numbered(&text))),
            }),
        });
        true
    }
}
