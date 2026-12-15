//! The setup of a medium, and "Choose what to back up…" over it. See "Configure USB media" in
//! Requirements.md and issues 83-85.

use std::path::PathBuf;
use std::sync::Arc;

use crate::error::Kind;
use crate::lock::ThisProcess;
use crate::names::NameRules;
use crate::ports::Ports;
use crate::scan::account_folder;
use crate::setup_screen::{
    self, Editor, HereAction, Opened, OverviewShown, SaveError, overview, save_error_text,
};
use crate::text::Text;
use crate::versions::Format;
use crate::work::{Job, Polled};

use super::choose::{ChooseModel, Target};
use super::{App, Asking, Screen, Showing};

/// Something the user pressed in the setup's lists, which are built anew each time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupEvent {
    Here(HereAction),
    /// Remove the computer with this ID, whose folder is named.
    RemoveComputer {
        id: String,
        folder: String,
    },
    RemoveAccount {
        id: String,
        folder: String,
        username: String,
    },
    /// "Allow names Windows can't read" was turned on or off.
    AllowAnyNames(bool),
    /// A backup profile's numbers were changed (issue 136).
    Numbers {
        id: String,
        username: String,
        older_versions: u32,
        run_check_days: u32,
    },
}

/// The setup, from opening it until the user goes back.
pub(super) struct SetupState {
    label: String,
    root: PathBuf,
    format: Format,
    hostname: String,
    stage: Stage,
    notice: Option<Notice>,
    /// The medium is being read or written on a worker thread.
    working: Option<Job<Done>>,
    /// "Choose what to back up…", while it is open.
    choosing: Option<Box<ChooseModel>>,
}

/// How far the setup has got.
enum Stage {
    Loading,
    Editing(Editor),
    /// The configuration can't be trusted, so only a new one can be started.
    Unreadable,
    NewerFormat,
    NotBabawus,
    /// The configuration couldn't be read, for this reason.
    Failed(Kind),
}

/// What reading or writing the medium came to.
enum Done {
    Read(Stage),
    Saved(Editor, Result<(), SaveError>),
}

/// What the setup says below its contents.
enum Notice {
    Saved,
    /// Already in words, because it may hold what the system said.
    Error(String),
}

/// The setup, as the GUI draws it.
#[derive(Clone, Debug, PartialEq)]
pub enum SetupView {
    /// Still reading the medium.
    Loading {
        label: String,
        notice: Option<String>,
    },
    /// A message instead of the overview, and whether "Start a new setup…" is offered.
    Message {
        label: String,
        text: String,
        start_new: bool,
        notice: Option<String>,
    },
    /// `busy` greys out everything that changes the medium while it is being written.
    Overview {
        label: String,
        shown: OverviewShown,
        /// "Allow names Windows can't read", which only an Ext4 stick has.
        allow_any_names: Option<bool>,
        notice: Option<String>,
        busy: bool,
    },
}

/// This computer and account, for the editor.
fn here<'a>(
    ports: &'a Ports,
    this: &'a ThisProcess,
    username: &'a str,
    hostname: &'a str,
) -> setup_screen::Here<'a> {
    setup_screen::Here {
        locks: &*ports.locks,
        clock: &*ports.clock,
        randomness: &*ports.randomness,
        this,
        username,
        hostname,
    }
}

impl App {
    /// Opens the setup of the medium labelled `label` at `root`, and reads it on a worker
    /// thread.
    pub(super) fn open_setup(&mut self, label: String, root: PathBuf, format: Format) {
        if matches!(self.showing, Showing::Setup(_)) {
            return;
        }
        self.start.notice = None;
        let files = Arc::clone(&self.ports.files);
        let reading = {
            let root = root.clone();
            Job::start(move |_| {
                let medium = setup_screen::Medium {
                    files: &*files,
                    root: &root,
                    format,
                };
                Done::Read(match Editor::open(&medium) {
                    Ok(Opened::Editing(editor)) => Stage::Editing(editor),
                    Ok(Opened::Unreadable) => Stage::Unreadable,
                    Ok(Opened::NewerFormat) => Stage::NewerFormat,
                    Ok(Opened::NotBabawus) => Stage::NotBabawus,
                    Err(error) => {
                        error.report("could not read the setup");
                        Stage::Failed(error.kind())
                    }
                })
            })
        };
        self.showing = Showing::Setup(SetupState {
            label,
            root,
            format,
            // Only shown in the setup, so a missing hostname stops nothing.
            hostname: self.ports.identity.hostname().unwrap_or_default(),
            stage: Stage::Loading,
            notice: None,
            working: Some(reading),
            choosing: None,
        });
    }

    fn setup(&mut self) -> Option<&mut SetupState> {
        match &mut self.showing {
            Showing::Setup(setup) => Some(setup),
            _ => None,
        }
    }

    /// Takes what reading or writing the medium came to, once it has finished.
    pub(super) fn poll_setup(&mut self) -> bool {
        let language = self.language;
        let Some(setup) = self.setup() else {
            return false;
        };
        let counted = setup
            .choosing
            .as_mut()
            .is_some_and(|choosing| choosing.poll());
        let Some(job) = &setup.working else {
            return counted;
        };
        let done = match job.poll() {
            Polled::Running => return counted,
            Polled::Done(done) => Some(done),
            // It can only fail by panicking, which has been reported already.
            Polled::Lost => None,
        };
        setup.working = None;
        match done {
            Some(Done::Read(stage)) => {
                setup.stage = stage;
                setup.notice = None;
            }
            Some(Done::Saved(editor, result)) => {
                setup.stage = Stage::Editing(editor);
                setup.notice = Some(match result {
                    Ok(()) => Notice::Saved,
                    Err(error) => {
                        if let SaveError::Io(error) = &error {
                            error.report("could not save the setup");
                        }
                        Notice::Error(save_error_text(&error, language))
                    }
                });
            }
            None => {
                setup.stage = Stage::Failed(Kind::Failed);
                setup.notice = Some(Notice::Error(String::new()));
            }
        }
        true
    }

    /// Whether leaving now would lose changes.
    pub(super) fn setup_unsaved(&self) -> bool {
        let Showing::Setup(setup) = &self.showing else {
            return false;
        };
        setup
            .choosing
            .as_ref()
            .is_some_and(|choosing| choosing.changed())
            || matches!(&setup.stage, Stage::Editing(editor) if editor.unsaved())
    }

    /// Replaces a setup that can't be trusted with a new one, once saved.
    pub(super) fn start_new_setup(&mut self) {
        let files = Arc::clone(&self.ports.files);
        let Some(setup) = self.setup() else { return };
        if setup.working.is_some() {
            return;
        }
        let (root, format) = (setup.root.clone(), setup.format);
        setup.working = Some(Job::start(move |_| {
            let medium = setup_screen::Medium {
                files: &*files,
                root: &root,
                format,
            };
            Done::Read(match Editor::start_new(&medium) {
                Ok(editor) => Stage::Editing(editor),
                Err(error) => {
                    error.report("could not start a new setup");
                    Stage::Failed(error.kind())
                }
            })
        }));
    }

    pub(super) fn setup_event(&mut self, event: SetupEvent) {
        match event {
            SetupEvent::AllowAnyNames(allow) => {
                if let Some(setup) = self.setup()
                    && let Stage::Editing(editor) = &mut setup.stage
                {
                    editor.set_allow_any_names(allow);
                    setup.notice = None;
                }
            }
            SetupEvent::Numbers {
                id,
                username,
                older_versions,
                run_check_days,
            } => {
                if let Some(setup) = self.setup()
                    && let Stage::Editing(editor) = &mut setup.stage
                {
                    editor.set_older_versions(&id, &username, older_versions);
                    editor.set_run_check_days(&id, &username, run_check_days);
                    setup.notice = None;
                }
            }
            SetupEvent::Here(HereAction::Add) => {
                self.change_setup(|editor, here| editor.add_here(here).is_ok());
            }
            SetupEvent::Here(HereAction::LinkComputer(folder)) => {
                self.ask(Asking::LinkComputer { folder });
            }
            SetupEvent::Here(HereAction::LinkAccount(old)) => {
                self.ask(Asking::LinkAccount { old });
            }
            SetupEvent::RemoveComputer { id, folder } => {
                self.ask(Asking::RemoveComputer { id, folder });
            }
            SetupEvent::RemoveAccount {
                id,
                folder,
                username,
            } => self.ask(Asking::RemoveAccount {
                id,
                folder,
                username,
            }),
        }
    }

    /// Makes a change that waits for Save. `change` says whether it could be made.
    pub(super) fn change_setup(
        &mut self,
        change: impl FnOnce(&mut Editor, &setup_screen::Here) -> bool,
    ) {
        let invalid = Text::SetupInvalid.get(self.language).to_owned();
        let Showing::Setup(setup) = &mut self.showing else {
            return;
        };
        let Stage::Editing(editor) = &mut setup.stage else {
            return;
        };
        let here = here(&self.ports, &self.this, &self.username, &setup.hostname);
        let changed = change(editor, &here);
        setup.notice = (!changed).then_some(Notice::Error(invalid));
    }

    /// Saves the setup on a worker thread. With `link_to`, this account is first linked to its
    /// earlier name, which saves too.
    pub(super) fn save_setup(&mut self, link_to: Option<String>) {
        let ports = Arc::clone(&self.ports);
        let this = self.this.clone();
        let username = self.username.clone();
        let Some(setup) = self.setup() else { return };
        let Stage::Editing(editor) = &setup.stage else {
            return;
        };
        if setup.working.is_some() {
            return;
        }
        let mut editor = editor.clone();
        let (root, format, hostname) = (setup.root.clone(), setup.format, setup.hostname.clone());
        setup.notice = None;
        setup.working = Some(Job::start(move |_| {
            let medium = setup_screen::Medium {
                files: &*ports.files,
                root: &root,
                format,
            };
            let here = here(&ports, &this, &username, &hostname);
            let result = match &link_to {
                Some(old) => editor.link_account(&medium, &here, old),
                None => editor.save(&medium, &here),
            };
            Done::Saved(editor, result)
        }));
    }

    /// Opens "Choose what to back up…" for this account, over the setup.
    pub(super) fn open_choose(&mut self) {
        let Showing::Setup(setup) = &mut self.showing else {
            return;
        };
        let Stage::Editing(editor) = &setup.stage else {
            return;
        };
        let here = here(&self.ports, &self.this, &self.username, &setup.hostname);
        let computer = editor.config.computer(&self.this.computer_id);
        if let (Some(choice), Some(computer)) = (editor.choice(&here), computer) {
            let target = Target {
                root: setup.root.clone(),
                account: account_folder(&computer.folder, &self.username),
                format: setup.format,
                names: NameRules::of(setup.format, editor.config.allow_any_names),
            };
            let ports = Arc::clone(&self.ports);
            setup.choosing = Some(Box::new(ChooseModel::new(ports, choice, target)));
        }
    }

    /// "Choose what to back up…", while it is open.
    pub(super) fn choose_model(&self) -> Option<&ChooseModel> {
        match &self.showing {
            Showing::Setup(setup) => setup.choosing.as_deref(),
            _ => None,
        }
    }

    pub(super) fn choose_event(&mut self, event: super::ChooseEvent) {
        if let Some(setup) = self.setup()
            && let Some(choosing) = &mut setup.choosing
        {
            choosing.event(event);
        }
    }

    /// Leaves "Choose what to back up…". After Done, the choice goes into the setup, and waits
    /// for Save there.
    pub(super) fn close_choose(&mut self, done: bool) {
        let Showing::Setup(setup) = &mut self.showing else {
            return;
        };
        let Some(mut choosing) = setup.choosing.take() else {
            return;
        };
        choosing.stop();
        if done && let Stage::Editing(editor) = &mut setup.stage {
            let here = here(&self.ports, &self.this, &self.username, &setup.hostname);
            editor.set_choice(&here, choosing.choice());
            setup.notice = None;
        }
    }

    /// Leaves the setup, dropping any unsaved changes. The list is checked again, because the
    /// setup may have changed.
    pub(super) fn close_setup(&mut self) {
        if matches!(self.showing, Showing::Setup(_)) {
            self.back_to_start();
        }
    }

    pub(super) fn setup_screen(&self, setup: &SetupState) -> Screen {
        let language = self.language;
        if let Some(choosing) = &setup.choosing {
            return Screen::Choose(Box::new(choosing.view(&self.username, language)));
        }
        let here = here(&self.ports, &self.this, &self.username, &setup.hostname);
        let label = setup.label.clone();
        let notice = setup.notice.as_ref().map(|notice| match notice {
            Notice::Saved => Text::SetupSaved.get(language).to_owned(),
            Notice::Error(text) => text.clone(),
        });
        let busy = setup.working.is_some();
        let message = |text: Text, start_new| SetupView::Message {
            label: label.clone(),
            text: text.get(language).to_owned(),
            start_new,
            notice: notice.clone(),
        };
        Screen::Setup(match &setup.stage {
            Stage::Loading => SetupView::Loading {
                label: label.clone(),
                notice: notice.clone(),
            },
            Stage::Unreadable => message(Text::SetupUnreadable, !busy),
            Stage::NewerFormat => message(Text::SetupNewerFormat, false),
            Stage::NotBabawus => message(Text::SetupNotBabawus, false),
            Stage::Failed(kind) => SetupView::Message {
                label: label.clone(),
                text: Text::SetupSaveFailed.fill(language, &[("error", kind.describe(language))]),
                start_new: false,
                notice: None,
            },
            Stage::Editing(editor) => SetupView::Overview {
                label: label.clone(),
                shown: overview(editor, &here, language),
                allow_any_names: (setup.format == Format::Ext4)
                    .then_some(editor.config.allow_any_names),
                notice,
                busy,
            },
        })
    }
}
