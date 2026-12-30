//! The history and "What's backed up" screens. See "View the history of a medium" and "See
//! which files and folders a medium covers" in Requirements.md.

use std::path::PathBuf;
use std::sync::Arc;

use crate::coverage_screen::{CoverageShown, Gathered, coverage_screen};
use crate::error;
use crate::history_screen::{HistoryRow, history};
use crate::log::{Run, copy_log, read_runs};
use crate::media::Status;
use crate::media::Viewer;
use crate::text::Text;
use crate::work::{Job, Polled};

use super::{App, Effect, Showing};

/// The history or "What's backed up", from opening it until the user goes back.
pub(super) struct InfoState {
    label: String,
    root: PathBuf,
    view: Info,
}

/// What the screen is about, and what has been read for it so far.
enum Info {
    /// The user whose backup to the medium is running, if any, and the runs once they have been
    /// read. `Some(None)` means the log could not be read.
    History {
        in_progress: Option<String>,
        runs: Option<Option<Vec<Run>>>,
        reading: Option<Job<Option<Vec<Run>>>>,
        /// Copying the log, to open the copy.
        copying: Option<Job<error::Result<PathBuf>>>,
        /// The log couldn't be opened the last time.
        log_failed: bool,
    },
    /// What reading the medium found, once it is done.
    Coverage {
        gathered: Option<Gathered>,
        reading: Option<Job<Gathered>>,
    },
}

/// The history or "What's backed up", as the GUI draws it.
#[derive(Clone, Debug, PartialEq)]
pub enum InfoView {
    /// Still reading, under `heading`.
    Loading {
        label: String,
        heading: Text,
    },
    /// The runs, oldest first, or nothing if the log couldn't be read. `open_log` offers "Open
    /// the log", and `log_problem` says why that didn't work.
    History {
        label: String,
        rows: Option<Vec<HistoryRow>>,
        open_log: bool,
        log_problem: Option<Text>,
    },
    Coverage {
        label: String,
        shown: CoverageShown,
    },
}

impl App {
    /// Opens the history of the selected medium, and reads its log on a worker thread.
    pub(super) fn open_history(&mut self) {
        let Some((medium, checked)) = self.selected_medium() else {
            return;
        };
        let in_progress = match checked.as_ref().map(|checked| &checked.status) {
            Some(Status::InProgress { user }) => Some(user.clone()),
            _ => None,
        };
        let root = medium.root.clone();
        let files = Arc::clone(&self.ports.files);
        let reading = Job::start(move |_| read_runs(&*files, &root).ok());
        let view = Info::History {
            in_progress,
            runs: None,
            reading: Some(reading),
            copying: None,
            log_failed: false,
        };
        self.open_info(view);
    }

    /// Opens "What's backed up" for the selected medium, and reads it on a worker thread.
    pub(super) fn open_coverage(&mut self) {
        let Some((medium, _)) = self.selected_medium() else {
            return;
        };
        let this = self.this.clone();
        let username = self.username.clone();
        let root = medium.root.clone();
        let home = self.ports.locations.home_folder();
        let ports = Arc::clone(&self.ports);
        let reading = Job::start(move |_| {
            let viewer = Viewer {
                system: &*ports.files,
                locks: &*ports.locks,
                this: &this,
                username: &username,
            };
            viewer.coverage(&*ports.files, &root, &home)
        });
        self.open_info(Info::Coverage {
            gathered: None,
            reading: Some(reading),
        });
    }

    fn open_info(&mut self, view: Info) {
        let Some((medium, _)) = self.selected_medium() else {
            return;
        };
        let state = InfoState {
            label: medium.volume.label.clone(),
            root: medium.root.clone(),
            view,
        };
        self.start.notice = None;
        self.showing = Showing::Info(state);
    }

    /// Takes what has been read for the screen, if it has finished.
    pub(super) fn poll_info(&mut self) -> bool {
        let Showing::Info(info) = &mut self.showing else {
            return false;
        };
        match &mut info.view {
            Info::History {
                copying: copying @ Some(_),
                log_failed,
                ..
            } => {
                let copied = match copying.as_ref().map(Job::poll) {
                    Some(Polled::Done(copied)) => Some(copied),
                    // It can only fail by panicking, which has been reported already.
                    Some(Polled::Lost) => None,
                    Some(Polled::Running) | None => return false,
                };
                *copying = None;
                match copied {
                    Some(Ok(copy)) => self.effects.push(Effect::OpenLog(copy)),
                    Some(Err(error)) => {
                        error.report("could not copy the log to open it");
                        *log_failed = true;
                    }
                    None => *log_failed = true,
                }
            }
            Info::History { runs, reading, .. } => {
                let Some(job) = reading else { return false };
                let read = match job.poll() {
                    Polled::Running => return false,
                    Polled::Done(read) => read,
                    Polled::Lost => None,
                };
                *runs = Some(read);
                *reading = None;
            }
            Info::Coverage { gathered, reading } => {
                let Some(job) = reading else { return false };
                let read = match job.poll() {
                    Polled::Running => return false,
                    Polled::Done(read) => read,
                    // Reading can only fail by panicking, which has been reported already.
                    Polled::Lost => Gathered::Unreadable,
                };
                *gathered = Some(read);
                *reading = None;
            }
        }
        true
    }

    /// Copies the log of the medium whose history shows to this computer, on a worker thread, and
    /// then has the GUI open the copy.
    pub(super) fn open_log(&mut self) {
        let Showing::Info(InfoState {
            label,
            root,
            view:
                Info::History {
                    copying: copying @ None,
                    log_failed,
                    ..
                },
        }) = &mut self.showing
        else {
            return;
        };
        *log_failed = false;
        let (label, root) = (label.clone(), root.clone());
        let ports = Arc::clone(&self.ports);
        *copying = Some(Job::start(move |_| {
            copy_log(
                &*ports.files,
                &root,
                &label,
                &ports.locations.temporary_folder(),
            )
        }));
    }

    /// Says that the log couldn't be opened, as the GUI found out.
    pub(super) fn log_not_opened(&mut self) {
        if let Showing::Info(InfoState {
            view: Info::History { log_failed, .. },
            ..
        }) = &mut self.showing
        {
            *log_failed = true;
        }
    }

    pub(super) fn info_view(&self, info: &InfoState) -> InfoView {
        let language = self.language;
        let label = info.label.clone();
        match &info.view {
            Info::History { runs: None, .. } => InfoView::Loading {
                label,
                heading: Text::HistoryHeading,
            },
            Info::History {
                in_progress,
                runs: Some(runs),
                log_failed,
                ..
            } => InfoView::History {
                label,
                rows: runs.as_ref().map(|runs| {
                    history(
                        runs,
                        in_progress.as_deref(),
                        self.ports.clock.now(),
                        &|time| self.local(time),
                        language,
                    )
                }),
                open_log: self.advanced && runs.as_ref().is_some_and(|runs| !runs.is_empty()),
                log_problem: (self.advanced && *log_failed).then_some(Text::LogNotOpened),
            },
            Info::Coverage { gathered: None, .. } => InfoView::Loading {
                label,
                heading: Text::CoverageHeading,
            },
            Info::Coverage {
                gathered: Some(gathered),
                ..
            } => InfoView::Coverage {
                label,
                shown: coverage_screen(gathered, &self.username, language),
            },
        }
    }
}
