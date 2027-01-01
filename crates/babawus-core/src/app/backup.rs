//! The backup screen: a run's progress, stopping it, and its verdict. See "Provide feedback
//! during a backup operation" and "Get a clear verdict" in Requirements.md.

use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::SystemTime;

use crate::backup_screen::{Shown, Tracker};
use crate::log::LastBackup;
use crate::media::Drive;
use crate::names_screen::{NamesShown, names_screen};
use crate::run::{Backup, Ended, Message, RunningBackup};
use crate::scan::Skipped;
use crate::verdict::Reason;
use crate::verdict_screen::{Context, VerdictShown, verdict_screen};

use super::start::ready;
use super::{App, Asking, Showing};

/// A backup, from starting it until the user goes back to the start screen.
pub(super) struct BackupState {
    /// The name of the medium's row.
    pub(super) name: String,
    pub(super) label: String,
    /// The medium's drive, to eject it.
    drive: Drive,
    /// The account's last backup to the medium before this run.
    previous: Option<LastBackup>,
    /// When the run ended, once it has.
    ended_at: Option<SystemTime>,
    /// Nothing once the run has ended.
    pub(super) running: Option<RunningBackup>,
    tracker: Tracker,
    /// The names that can't be stored, while the run waits for the user to have seen them.
    names: Option<Vec<Skipped>>,
    /// How the run ended, once it has. `Some(None)` means the worker stopped without saying,
    /// which can only be a crash.
    ended: Option<Option<Ended>>,
    /// The user closed the window and agreed to stop, so it closes once the run has ended.
    close_when_done: bool,
    /// The user stopped at the names that can't be stored, which needs no verdict.
    back_when_done: bool,
}

impl BackupState {
    /// The files that the run skipped, and when it ended, or the names that it waits with at the
    /// time `now`.
    pub(super) fn skipped(&self, now: SystemTime) -> (SystemTime, &[Skipped]) {
        match &self.ended {
            Some(Some(Ended::Finished(outcome))) => {
                (self.ended_at.unwrap_or(now), &outcome.skipped)
            }
            _ => (now, self.names.as_deref().unwrap_or_default()),
        }
    }
}

/// The backup screen, as the GUI draws it.
#[derive(Clone, Debug, PartialEq)]
pub enum BackupView {
    Progress {
        label: String,
        shown: Shown,
    },
    /// Names that can't be stored, before anything is copied.
    Names {
        label: String,
        shown: NamesShown,
    },
    Verdict {
        label: String,
        shown: VerdictShown,
        /// For example "Ejecting BACKUP-A…".
        notice: Option<String>,
        /// Eject is greyed out while a stick is ejected.
        ejecting: bool,
    },
}

impl App {
    /// Starts a backup to the selected medium, if it is Ready and nothing is restored from it.
    pub(super) fn start_backup(&mut self) {
        if !matches!(self.showing, Showing::Start) {
            return;
        }
        let Some((medium, checked)) = self.selected_medium() else {
            return;
        };
        let Some(previous) = ready(checked) else {
            return;
        };
        if !medium.volume.is_exfat() {
            return;
        }
        if self.restoring_from(&medium.volume.object_path) {
            return;
        }
        let medium = medium.clone();
        // Only shown in the log and the configuration, so a missing hostname stops nothing.
        let hostname = self.ports.identity.hostname().unwrap_or_default();
        let backup = Backup {
            medium: Arc::clone(&self.ports.files),
            root: medium.root.clone(),
            system: Arc::clone(&self.ports.files),
            this: self.this.clone(),
            username: self.username.clone(),
            hostname,
            home: self.ports.locations.home_folder(),
            locks: Arc::clone(&self.ports.locks),
            clock: Arc::clone(&self.ports.clock),
            randomness: Arc::clone(&self.ports.randomness),
            state_file: Some(self.ports.locations.last_backup_file()),
        };
        self.start.notice = None;
        self.showing = Showing::Backup(Box::new(BackupState {
            name: medium.volume.object_path.clone(),
            label: medium.volume.label.clone(),
            drive: medium.drive.clone(),
            previous,
            ended_at: None,
            running: Some(backup.start()),
            tracker: Tracker::default(),
            names: None,
            ended: None,
            close_when_done: false,
            back_when_done: false,
        }));
    }

    /// Takes the run's messages that have come since last time.
    pub(super) fn poll_backup(&mut self) -> bool {
        let now = self.ports.clock.now();
        let Showing::Backup(backup) = &mut self.showing else {
            return false;
        };
        let mut changed = false;
        let mut named = false;
        while let Some(running) = &backup.running {
            let message = running.messages.try_recv();
            changed |= message != Err(TryRecvError::Empty);
            match message {
                Ok(Message::Progress(progress)) => backup.tracker.update(progress),
                Ok(Message::Names(names)) => {
                    // A run that has been cancelled already has its answer.
                    named = !backup.tracker.cancelling();
                    backup.names = named.then_some(names);
                }
                Ok(Message::Ended(result)) => {
                    backup.ended = Some(Some(result));
                    backup.running = None;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    backup.ended = Some(None);
                    backup.running = None;
                }
            }
        }
        if backup.running.is_none() && backup.ended_at.is_none() {
            backup.ended_at = Some(now);
            backup.names = None;
            let close = backup.close_when_done;
            // Anything else that happened, such as the stick being pulled out, is still told.
            let back = backup.back_when_done
                && matches!(&backup.ended, Some(Some(Ended::Finished(outcome)))
                    if outcome.reason == Reason::Cancelled && outcome.finished.is_some());
            // A question whether to stop has no answer to wait for any more.
            self.drop_questions(|asking| matches!(asking, Asking::StopBackup { .. }));
            if close {
                // A restore from another stick still asks.
                self.close();
            } else if back {
                self.back_from_backup();
            }
        } else if named {
            // The names ask whether to go on, so a question whether to stop gives way to them.
            self.drop_questions(|asking| matches!(asking, Asking::StopBackup { .. }));
        }
        changed
    }

    pub(super) fn backup_running(&self) -> bool {
        matches!(&self.showing, Showing::Backup(backup) if backup.running.is_some())
    }

    /// "Back up the rest", after the names that can't be stored.
    pub(super) fn back_up_the_rest(&mut self) {
        if let Showing::Backup(backup) = &mut self.showing
            && let Some(running) = &backup.running
            && backup.names.take().is_some()
        {
            running.go_on();
        }
    }

    /// Asks whether to stop the run. `closing` closes the window once it has ended. Nothing has
    /// been copied while the names that can't be stored are shown, so it then stops at once.
    pub(super) fn ask_to_stop(&mut self, closing: bool) {
        let Showing::Backup(backup) = &mut self.showing else {
            return;
        };
        if backup.running.is_none() {
            return;
        }
        if backup.tracker.cancelling() {
            backup.close_when_done |= closing;
            return;
        }
        if backup.names.take().is_some() {
            backup.back_when_done = true;
            self.stop_backup(closing);
            return;
        }
        if !self
            .questions
            .iter()
            .any(|(_, asking)| matches!(asking, Asking::StopBackup { .. }))
        {
            self.ask(Asking::StopBackup { closing });
        }
    }

    pub(super) fn stop_backup(&mut self, closing: bool) {
        if let Showing::Backup(backup) = &mut self.showing
            && let Some(running) = &backup.running
        {
            running.cancel();
            backup.tracker.cancel();
            backup.close_when_done |= closing;
        }
    }

    /// Eject, on the verdict screen.
    pub(super) fn eject_backed_up(&mut self) {
        if let Showing::Backup(backup) = &self.showing
            && backup.running.is_none()
        {
            let (drive, label) = (backup.drive.clone(), backup.label.clone());
            self.eject(drive, label);
        }
    }

    /// Leaves the backup screen once the run has ended. The list is checked again, because the
    /// run changed the last backup.
    pub(super) fn back_from_backup(&mut self) {
        if !self.backup_running() {
            self.back_to_start();
        }
    }

    pub(super) fn backup_view(&self, backup: &BackupState) -> BackupView {
        let language = self.language;
        let label = backup.label.clone();
        match &backup.ended {
            Some(ended) => {
                let context = Context {
                    label: &backup.label,
                    previous: backup.previous,
                    now: backup.ended_at.unwrap_or_else(|| self.ports.clock.now()),
                    clock: &|time| self.local(time),
                };
                BackupView::Verdict {
                    label,
                    shown: verdict_screen(ended.as_ref(), &context, language),
                    notice: self.notice(),
                    ejecting: self.ejecting(),
                }
            }
            None => match &backup.names {
                Some(names) => BackupView::Names {
                    label,
                    shown: names_screen(names, language),
                },
                None => BackupView::Progress {
                    label,
                    shown: backup.tracker.shown(language),
                },
            },
        }
    }
}
