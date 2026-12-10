//! The start screen: the media list, each medium's check, the selected stick's details, and
//! ejecting and opening sticks. See "Start Babawus and see status" in Requirements.md.

use std::collections::HashSet;

use crate::media::{Medium, Status, Viewer};
use crate::ports::{EjectError, Ejected};
use crate::start_screen::{self, Action, Checked, Details, Row, Shown, Unlisted, Unprepared};
use crate::text::Text;
use crate::work::{Job, Polled};

use super::{App, Asking, Effect, Showing};

/// The start screen's state, which stays while other screens show.
#[derive(Default)]
pub(super) struct Start {
    /// The media in the list, each with what checking it found out, once that is known.
    pub(super) media: Vec<(Medium, Option<Checked>)>,
    /// The sticks in the list that can't be used yet, but may be formatted (issue 183).
    unprepared: Vec<Unprepared>,
    /// The drive IDs of the drives Babawus may format.
    pub(super) formattable: HashSet<String>,
    /// The name of the selected row: the object path of a medium's file system, or of the
    /// drive of a stick that can't be used yet.
    pub(super) selected: Option<String>,
    /// A stick that is plugged in but not listed, for the empty page.
    unlisted: Option<Unlisted>,
    pub(super) notice: Option<Notice>,
    ejecting: Option<Ejecting>,
    opening: Option<Opening>,
    checking: Option<Job<Vec<(Medium, Checked)>>>,
}

/// A message about something Babawus did, such as ejecting, kept as texts so that it can be
/// shown again in another language.
#[derive(Clone)]
pub(super) struct Notice {
    pub(super) text: Text,
    /// The label of the medium it is about.
    pub(super) label: String,
}

impl Notice {
    pub(super) fn text(&self, app: &App) -> String {
        self.text.fill(app.language, &[("label", &self.label)])
    }
}

/// A drive being ejected.
struct Ejecting {
    label: String,
    job: Job<Result<Ejected, EjectError>>,
}

/// A stick being opened (I-205).
struct Opening {
    label: String,
    /// The drive's object path, which names its row.
    drive: String,
    job: Job<crate::error::Result<()>>,
}

/// The start screen, as the GUI draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct StartView {
    /// The media, then the sticks that can't be used yet (issue 183).
    pub rows: Vec<RowView>,
    pub selected: Option<String>,
    pub details: DetailsView,
}

/// A row of the media list.
#[derive(Clone, Debug, PartialEq)]
pub struct RowView {
    /// Tells the row from the others, and goes with [`Intent::Select`](super::Intent::Select)
    /// and [`Intent::Eject`](super::Intent::Eject).
    pub name: String,
    pub row: Row,
    /// Only one stick is ejected at a time.
    pub eject_enabled: bool,
    /// "Start backup" below the row, while it is the selected Babawus medium (issue 134).
    pub start_backup: Option<StartBackupView>,
}

/// "Start backup", below the selected medium.
#[derive(Clone, Debug, PartialEq)]
pub struct StartBackupView {
    pub label: &'static str,
    pub enabled: bool,
    pub tooltip: String,
}

/// What shows next to the list.
#[derive(Clone, Debug, PartialEq)]
pub enum DetailsView {
    /// The selected stick, with a notice in the explanation, such as "Ejecting BACKUP-A…".
    Stick {
        details: Details,
        notice: Option<String>,
    },
    /// Nothing is selected: what to do, and a notice, such as "You can pull out BACKUP-A now."
    Empty {
        text: &'static str,
        advice: Option<&'static str>,
        notice: Option<String>,
    },
}

impl App {
    /// The sticks changed, or Babawus has just started: the list is read again, and each
    /// medium is checked on a worker thread.
    pub(super) fn media_changed(&mut self) {
        let Some(sticks) = &self.sticks else {
            return;
        };
        let snapshot = sticks.snapshot();
        self.sticks_line();
        let start = &mut self.start;
        start.unlisted = start_screen::unlisted(&snapshot);
        start.formattable = snapshot
            .formattable()
            .into_iter()
            .map(|target| target.drive.id)
            .collect();
        // What an earlier check found stays until the new one is done, so that the rows don't
        // flicker.
        let old = std::mem::take(&mut start.media);
        let media: Vec<_> = snapshot
            .media()
            .into_iter()
            .map(|medium| {
                let checked = old
                    .iter()
                    .find(|(each, _)| each == &medium)
                    .and_then(|(_, checked)| checked.clone());
                (medium, checked)
            })
            .collect();
        let name = |(medium, _): &(Medium, Option<Checked>)| medium.volume.object_path.clone();
        let before: HashSet<String> = old.iter().map(name).collect();
        let now: HashSet<String> = media.iter().map(name).collect();
        // A notice such as "You can pull out BACKUP-A now." has done its job once a stick is
        // plugged in.
        if media.iter().any(|entry| !before.contains(&name(entry))) && start.ejecting.is_none() {
            start.notice = None;
        }
        // The log and Restore windows of a stick that has gone close (issues 135, 161).
        let gone: Vec<String> = before.difference(&now).cloned().collect();
        if !gone.is_empty() {
            self.effects.push(Effect::Gone(gone.clone()));
        }
        let to_check: Vec<Medium> = media.iter().map(|(medium, _)| medium.clone()).collect();
        start.media = media;
        start.unprepared = start_screen::unprepared(&snapshot);
        self.close_restores(&gone);
        self.close_logs(&gone);
        self.reselect();
        self.update_format_target();

        let this = self.this.clone();
        let username = self.username.clone();
        let ports = std::sync::Arc::clone(&self.ports);
        // An older check is dropped with its job.
        self.start.checking = Some(Job::start(move |_| {
            let viewer = Viewer {
                system: &*ports.files,
                locks: &*ports.locks,
                this: &this,
                username: &username,
            };
            to_check
                .into_iter()
                .map(|medium| {
                    let checked = viewer.check(&*ports.files, &medium);
                    (medium, checked)
                })
                .collect()
        }));
    }

    /// Takes a check or an eject that has finished.
    pub(super) fn poll_start(&mut self) -> bool {
        let mut changed = false;
        if let Some(checking) = &self.start.checking {
            match checking.poll() {
                Polled::Running => {}
                // The check can only fail by panicking, which has been reported already.
                Polled::Lost => self.start.checking = None,
                Polled::Done(results) => {
                    self.start.checking = None;
                    for (medium, checked) in results {
                        if let Some(entry) = self
                            .start
                            .media
                            .iter_mut()
                            .find(|(each, _)| *each == medium)
                        {
                            entry.1 = Some(checked);
                        }
                    }
                    self.reselect();
                    self.update_format_target();
                    changed = true;
                }
            }
        }
        if let Some(ejecting) = &self.start.ejecting {
            let result = match ejecting.job.poll() {
                Polled::Running => None,
                Polled::Done(result) => Some(result),
                Polled::Lost => Some(Err(EjectError::Failed(crate::error::Error::failed(
                    "the eject thread panicked",
                )))),
            };
            if let Some(result) = result {
                self.ejected(result);
                changed = true;
            }
        }
        if let Some(opening) = &self.start.opening {
            let result = match opening.job.poll() {
                Polled::Running => None,
                Polled::Done(result) => Some(result),
                Polled::Lost => Some(Err(crate::error::Error::failed(
                    "the thread that opened the stick panicked",
                ))),
            };
            if let Some(result) = result {
                self.opened(result);
                changed = true;
            }
        }
        changed
    }

    /// Selects the row that should be, now that the list has changed.
    fn reselect(&mut self) {
        let start = &mut self.start;
        start.selected =
            start_screen::selected_row(&start.media, &start.unprepared, start.selected.as_deref());
    }

    pub(super) fn select(&mut self, name: Option<String>) {
        if self.start.selected != name {
            self.start.notice = None;
        }
        self.start.selected = name;
    }

    /// The selected medium, if a medium is selected.
    pub(super) fn selected_medium(&self) -> Option<&(Medium, Option<Checked>)> {
        let selected = self.start.selected.as_ref()?;
        self.start
            .media
            .iter()
            .find(|(medium, _)| &medium.volume.object_path == selected)
    }

    /// The drive ID of the selected stick, medium or not.
    pub(super) fn selected_drive(&self) -> Option<String> {
        if let Some((medium, _)) = self.selected_medium() {
            return Some(medium.drive.id.clone());
        }
        let selected = self.start.selected.as_ref()?;
        self.start
            .unprepared
            .iter()
            .find(|stick| &stick.drive.object_path == selected)
            .map(|stick| stick.drive.id.clone())
    }

    pub(super) fn act(&mut self, action: Action) {
        match action {
            Action::Open => self.open_stick(),
            Action::ShowHistory => self.open_history(),
            Action::WhatsBackedUp => self.open_coverage(),
            Action::Restore => self.open_restore(),
            Action::Prepare => self.open_format(),
            Action::ChangeSetup => {
                if let Some((medium, _)) = self.selected_medium()
                    && let Some(format) = medium.volume.format()
                {
                    let (label, root) = (medium.volume.label.clone(), medium.root.clone());
                    self.open_setup(label, root, format);
                }
            }
        }
    }

    /// Asks the GUI to open the Restore window for the selected medium (issue 161). Finding
    /// the backup only reads the setup, which is small.
    fn open_restore(&mut self) {
        let Some((medium, _)) = self.selected_medium() else {
            return;
        };
        let Some(format) = medium.volume.format() else {
            return;
        };
        let viewer = Viewer {
            system: &*self.ports.files,
            locks: &*self.ports.locks,
            this: &self.this,
            username: &self.username,
        };
        let name = medium.volume.object_path.clone();
        let label = medium.volume.label.clone();
        match viewer.backup_folder(&*self.ports.files, &medium.root) {
            Some(folder) => self.open_restore_window(name, label, folder, format),
            None => {
                self.start.notice = Some(Notice {
                    text: Text::RestoreCantRead,
                    label,
                });
            }
        }
    }

    /// The Eject button of the row named `name`: a medium, or the drive of a stick that can't
    /// be used yet.
    pub(super) fn eject_row(&mut self, name: &str) {
        let medium = self
            .start
            .media
            .iter()
            .find(|(medium, _)| medium.volume.object_path == name)
            .map(|(medium, _)| (medium.drive.id.clone(), medium.volume.label.clone()));
        let stick = || {
            self.start
                .unprepared
                .iter()
                .find(|stick| stick.drive.object_path == name)
                .map(|stick| (stick.drive.id.clone(), stick.label(self.language)))
        };
        if let Some((drive_id, label)) = medium.or_else(stick) {
            self.eject(drive_id, label);
        }
    }

    /// Ejects the drive with the ID `drive_id`, whose medium is labelled `label`, and says how
    /// it went, on whichever screen is showing.
    pub(super) fn eject(&mut self, drive_id: String, label: String) {
        if self.start.ejecting.is_some() || self.start.opening.is_some() {
            return;
        }
        let Some(sticks) = self.sticks.clone() else {
            return;
        };
        self.start.notice = Some(Notice {
            text: Text::Ejecting,
            label: label.clone(),
        });
        self.start.ejecting = Some(Ejecting {
            label,
            job: Job::start(move |_| sticks.eject(&drive_id)),
        });
    }

    fn ejected(&mut self, result: Result<Ejected, EjectError>) {
        let Some(Ejecting { label, .. }) = self.start.ejecting.take() else {
            return;
        };
        // The stick has left, so there is nothing more to do with it here.
        let gone = matches!(result, Ok(_) | Err(EjectError::Gone));
        let text = match result {
            Ok(Ejected::PoweredOff) => Text::Ejected,
            Ok(Ejected::UnmountedOnly { reason }) => {
                if let Some(reason) = reason {
                    reason.report(&format!("could not power off {label}"));
                }
                Text::EjectedUnmountedOnly
            }
            Err(EjectError::Busy) => Text::EjectBusy,
            Err(EjectError::Gone) => Text::EjectGone,
            Err(EjectError::Failed(error)) => {
                error.report(&format!("could not eject {label}"));
                Text::EjectFailed
            }
        };
        self.start.notice = None;
        // How it went is a message, on whichever screen is showing (issue 128).
        self.ask(Asking::Ejected { text, label, gone });
    }

    /// Opens the selected stick that can't be used yet, as the file manager does, on a worker
    /// thread (I-205). Once it is opened, its medium comes into the list, selected in its place.
    fn open_stick(&mut self) {
        if self.start.opening.is_some() || self.start.ejecting.is_some() {
            return;
        }
        let Some(sticks) = self.sticks.clone() else {
            return;
        };
        let selected = self.start.selected.as_deref();
        let Some(stick) = self
            .start
            .unprepared
            .iter()
            .find(|stick| Some(stick.drive.object_path.as_str()) == selected)
        else {
            return;
        };
        let (drive_id, drive, label) = (
            stick.drive.id.clone(),
            stick.drive.object_path.clone(),
            stick.label(self.language),
        );
        self.start.notice = Some(Notice {
            text: Text::Opening,
            label: label.clone(),
        });
        self.start.opening = Some(Opening {
            label,
            drive,
            job: Job::start(move |_| sticks.open(&drive_id)),
        });
    }

    fn opened(&mut self, result: crate::error::Result<()>) {
        let Some(Opening { label, drive, .. }) = self.start.opening.take() else {
            return;
        };
        if let Err(error) = &result {
            error.report(&format!("could not open {label}"));
        }
        // The notice shows in the selected stick's details, so only while that is this stick.
        let still_selected = self.start.selected.as_deref() == Some(drive.as_str());
        self.start.notice = match result {
            Err(_) if still_selected => Some(Notice {
                text: Text::OpenFailed,
                label,
            }),
            _ if still_selected => None,
            _ => self.start.notice.take(),
        };
    }

    pub(super) fn ejecting(&self) -> bool {
        self.start.ejecting.is_some()
    }

    /// The notice, in the current language.
    pub(super) fn notice(&self) -> Option<String> {
        self.start.notice.as_ref().map(|notice| notice.text(self))
    }

    /// Goes back to the start screen, and reads the list again, since what the other screen did
    /// may have changed it.
    pub(super) fn back_to_start(&mut self) {
        self.showing = Showing::Start;
        self.media_changed();
    }

    pub(super) fn start_view(&self) -> StartView {
        let language = self.language;
        let start = &self.start;
        let ejecting = start.ejecting.is_some();
        let selected = start.selected.as_deref();
        let medium = self.selected_medium();
        let details = match medium {
            Some((medium, checked)) => {
                let shown = Shown {
                    medium,
                    checked: checked.as_ref(),
                    formattable: start.formattable.contains(&medium.drive.id),
                };
                Some(start_screen::details(
                    &shown,
                    self.ports.clock.now(),
                    &|time| self.local(time),
                    language,
                    self.advanced,
                ))
            }
            None => start
                .unprepared
                .iter()
                .find(|stick| Some(stick.drive.object_path.as_str()) == selected)
                .map(|stick| start_screen::unprepared_details(stick, language, self.advanced)),
        };
        let start_backup = details.as_ref().and_then(|details| {
            let (medium, _) = medium?;
            let start = details.start_backup.as_ref()?;
            // Not while files are being restored from the stick (issue 161).
            let restoring = self.restoring_from(&medium.volume.object_path);
            Some(StartBackupView {
                label: Text::StartBackup.get(language),
                enabled: start.enabled && !restoring,
                tooltip: if restoring {
                    Text::RestoreRunning.get(language).to_owned()
                } else {
                    start.tooltip.clone()
                },
            })
        });
        let rows = start
            .media
            .iter()
            .map(|(medium, checked)| {
                (
                    medium.volume.object_path.clone(),
                    start_screen::row(medium, checked.as_ref(), language),
                )
            })
            .chain(start.unprepared.iter().map(|stick| {
                (
                    stick.drive.object_path.clone(),
                    start_screen::unprepared_row(stick, language),
                )
            }))
            .map(|(name, row)| RowView {
                start_backup: (medium.is_some() && Some(name.as_str()) == selected)
                    .then(|| start_backup.clone())
                    .flatten(),
                name,
                row,
                eject_enabled: !ejecting,
            })
            .collect();
        let notice = self.notice();
        let details = match details {
            Some(details) => DetailsView::Stick { details, notice },
            None => {
                let (text, advice) = start_screen::empty_text(
                    self.sticks.is_some(),
                    !start.media.is_empty() || !start.unprepared.is_empty(),
                    start.unlisted,
                );
                DetailsView::Empty {
                    text: text.get(language),
                    advice: advice.map(|advice| advice.get(language)),
                    notice,
                }
            }
        };
        StartView {
            rows,
            selected: start.selected.clone(),
            details,
        }
    }
}

/// Whether `status` is that of a Babawus medium.
pub(super) fn is_babawus(checked: &Option<Checked>) -> bool {
    checked
        .as_ref()
        .is_some_and(|checked| checked.status.is_babawus())
}

/// The last backup of a medium that is Ready, which the backup starts from.
pub(super) fn ready(checked: &Option<Checked>) -> Option<Option<crate::log::LastBackup>> {
    match checked.as_ref().map(|checked| &checked.status) {
        Some(Status::Ready { last_backup }) => Some(*last_backup),
        _ => None,
    }
}
