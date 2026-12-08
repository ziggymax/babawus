//! The format view, "Prepare a stick". See "Format USB media" in Requirements.md, and issues
//! 78-81 and 183.

use std::collections::HashSet;
use std::path::PathBuf;

use crate::format_screen::{
    DriveChoice, Failure, ResultShown, can_format, drive_choice, ext4_allowed, ext4_note,
    label_problem, result_screen, suggested_label, warning,
};
use crate::ports::{FormatError, Step};
use crate::versions::Format;
use crate::work::{Job, Polled};

use super::start::is_babawus;
use super::{App, Showing};

/// The format view, from opening it until the user goes back.
pub(super) struct FormatState {
    stage: Stage,
    /// The drive ID of the stick to format, which was selected on the start screen.
    drive: String,
    /// The stick as it is now. Nothing if it has gone, or may no longer be formatted.
    choice: Option<DriveChoice>,
    label: String,
    file_system: Format,
    understood: bool,
}

/// How far the format view has got.
enum Stage {
    Choosing,
    /// Formatting the medium that will be labelled `label`.
    Working {
        label: String,
        job: Job<Result<PathBuf, FormatError>>,
    },
    Done {
        label: String,
        root: PathBuf,
        format: Format,
    },
    Failed {
        label: String,
        failure: Failure,
    },
}

/// The format view, as the GUI draws it.
#[derive(Clone, Debug, PartialEq)]
pub enum FormatView {
    Choosing {
        /// The stick, or nothing if it is no longer there to format.
        target: Option<DriveChoice>,
        label: String,
        file_system: Format,
        understood: bool,
        label_problem: Option<String>,
        /// What will be erased. "I understand" shows with it.
        warning: Option<String>,
        /// Whether "Erase and format" can be pressed.
        can_format: bool,
        ext4_allowed: bool,
        /// The line under the Ext4 choice, if any.
        ext4_note: Option<&'static str>,
    },
    Working {
        label: String,
    },
    Result(ResultShown),
}

impl App {
    /// Opens the format view for the stick selected on the start screen, if it may be formatted
    /// (issue 183).
    pub(super) fn open_format(&mut self) {
        let Some(sticks) = &self.sticks else { return };
        if !matches!(self.showing, Showing::Start) {
            return;
        }
        let Some(drive) = self
            .selected_drive()
            .filter(|id| self.start.formattable.contains(id))
        else {
            return;
        };
        self.start.notice = None;
        let label = suggested_label(&sticks.snapshot(), &drive);
        self.showing = Showing::Format(FormatState {
            stage: Stage::Choosing,
            drive,
            choice: None,
            label,
            file_system: Format::ExFat,
            understood: false,
        });
        self.update_format_target();
    }

    /// Reads the stick to format again: what is on it may have changed, or it may have gone.
    pub(super) fn update_format_target(&mut self) {
        let language = self.language;
        let Some(sticks) = &self.sticks else { return };
        let babawus: HashSet<String> = self
            .start
            .media
            .iter()
            .filter(|(_, checked)| is_babawus(checked))
            .map(|(medium, _)| medium.volume.object_path.clone())
            .collect();
        let Showing::Format(format) = &mut self.showing else {
            return;
        };
        if !matches!(format.stage, Stage::Choosing) {
            return;
        }
        let choice = drive_choice(&sticks.snapshot(), &format.drive, &babawus, language);
        // A stick that went and came back needs confirming again.
        if choice.is_none() && format.choice.is_some() {
            format.understood = false;
        }
        format.choice = choice;
    }

    /// The texts of the stick to format are told in the new language too.
    pub(super) fn language_changed(&mut self) {
        self.update_format_target();
    }

    fn choosing(&mut self) -> Option<&mut FormatState> {
        match &mut self.showing {
            Showing::Format(format) if matches!(format.stage, Stage::Choosing) => Some(format),
            _ => None,
        }
    }

    pub(super) fn set_format_label(&mut self, label: String) {
        if let Some(format) = self.choosing() {
            format.label = label;
        }
    }

    pub(super) fn set_format_file_system(&mut self, file_system: Format) {
        let allowed = ext4_allowed(self.ports.identity.is_administrator());
        if let Some(format) = self.choosing()
            && (file_system == Format::ExFat || allowed)
        {
            format.file_system = file_system;
        }
    }

    pub(super) fn set_format_understood(&mut self, understood: bool) {
        if let Some(format) = self.choosing() {
            format.understood = understood;
        }
    }

    pub(super) fn formatting(&self) -> bool {
        matches!(
            &self.showing,
            Showing::Format(FormatState {
                stage: Stage::Working { .. },
                ..
            })
        )
    }

    /// Formats the chosen drive, once the user has confirmed.
    pub(super) fn start_format(&mut self) {
        let Some(sticks) = self.sticks.clone() else {
            return;
        };
        let Some(format) = self.choosing() else {
            return;
        };
        if !can_format(format.choice.is_some(), &format.label, format.understood) {
            return;
        }
        let (id, label, file_system) = (
            format.drive.clone(),
            format.label.clone(),
            format.file_system,
        );
        let name = label.clone();
        format.stage = Stage::Working {
            label,
            job: Job::start(move |_| sticks.format(&id, file_system, &name)),
        };
    }

    /// Takes how formatting went, once it has finished.
    pub(super) fn poll_format(&mut self) -> bool {
        let Showing::Format(format) = &mut self.showing else {
            return false;
        };
        let Stage::Working { label, job } = &format.stage else {
            return false;
        };
        let result = match job.poll() {
            Polled::Running => return false,
            Polled::Done(result) => result,
            Polled::Lost => Err(FormatError::Failed {
                step: Step::Unmount,
                error: crate::error::Error::failed("the formatting thread panicked"),
            }),
        };
        let label = label.clone();
        format.stage = match result {
            Ok(root) => Stage::Done {
                label,
                root,
                format: format.file_system,
            },
            Err(error) => {
                eprintln!("Babawus could not format {}: {error:?}", format.drive);
                Stage::Failed {
                    label,
                    failure: Failure::of(&error),
                }
            }
        };
        true
    }

    /// "Try again", after formatting failed.
    pub(super) fn format_again(&mut self) {
        if let Showing::Format(format) = &mut self.showing
            && matches!(format.stage, Stage::Failed { .. })
        {
            format.stage = Stage::Choosing;
            format.understood = false;
            self.update_format_target();
        }
    }

    /// Leaves the format view, unless formatting is going on. A newly formatted medium is
    /// selected on the start screen.
    pub(super) fn close_format(&mut self) {
        if self.formatting() {
            return;
        }
        let Showing::Format(format) = &self.showing else {
            return;
        };
        if let Stage::Done { root, .. } = &format.stage
            && let Some((medium, _)) = self
                .start
                .media
                .iter()
                .find(|(medium, _)| &medium.root == root)
        {
            self.start.selected = Some(medium.volume.object_path.clone());
        }
        self.back_to_start();
    }

    /// "Add this computer", after formatting: the setup of the new medium.
    pub(super) fn set_up_formatted(&mut self) {
        let Showing::Format(FormatState {
            stage:
                Stage::Done {
                    label,
                    root,
                    format,
                },
            ..
        }) = &self.showing
        else {
            return;
        };
        let (label, root, format) = (label.clone(), root.clone(), *format);
        self.close_format();
        self.open_setup(label, root, format);
    }

    pub(super) fn format_view(&self, format: &FormatState) -> FormatView {
        let language = self.language;
        match &format.stage {
            Stage::Choosing => {
                let administrator = self.ports.identity.is_administrator();
                let choice = format.choice.as_ref();
                FormatView::Choosing {
                    target: format.choice.clone(),
                    label: format.label.clone(),
                    file_system: format.file_system,
                    understood: format.understood,
                    label_problem: label_problem(&format.label, language),
                    warning: choice.map(|choice| warning(choice, language)),
                    can_format: can_format(choice.is_some(), &format.label, format.understood),
                    ext4_allowed: ext4_allowed(administrator),
                    ext4_note: ext4_note(
                        administrator,
                        format.file_system == Format::Ext4,
                        language,
                    ),
                }
            }
            Stage::Working { label, .. } => FormatView::Working {
                label: label.clone(),
            },
            Stage::Done { label, .. } => FormatView::Result(result_screen(label, None, language)),
            Stage::Failed { label, failure } => {
                FormatView::Result(result_screen(label, Some(failure), language))
            }
        }
    }
}
