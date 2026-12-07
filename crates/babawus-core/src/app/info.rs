//! The history and "What's backed up" screens. See "View the history of a medium" and "See
//! which files and folders a medium covers" in Requirements.md.

use std::path::PathBuf;
use std::sync::Arc;

use crate::coverage_screen::{CoverageShown, Gathered, coverage_screen};
use crate::history_screen::{HistoryRow, history};
use crate::log::{Run, read_runs};
use crate::media::Status;
use crate::media::Viewer;
use crate::text::Text;
use crate::work::{Job, Polled};

use super::{App, Effect, Showing};

/// The history or "What's backed up", from opening it until the user goes back.
pub(super) struct InfoState {
    /// The name of the medium's row.
    name: String,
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
    /// The runs, newest first, or nothing if the log couldn't be read. `advanced` offers "Show
    /// in the log".
    History {
        label: String,
        rows: Option<Vec<HistoryRow>>,
        advanced: bool,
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
            name: medium.volume.object_path.clone(),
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

    /// Asks the GUI to show the run `run_id` in the medium's log window.
    pub(super) fn show_in_log(&mut self, run_id: String) {
        if let Showing::Info(info) = &self.showing {
            self.effects.push(Effect::OpenLog {
                name: info.name.clone(),
                label: info.label.clone(),
                root: info.root.clone(),
                run_id,
            });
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
                advanced: self.advanced,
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
