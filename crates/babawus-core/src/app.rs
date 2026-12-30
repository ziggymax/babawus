//! The G-interface: the main window as plain data. See "The G-interface: a presentation model"
//! in `design_and_architecture/design_architecture.md`.
//!
//! [`App`] holds the window's whole state, including which screen shows. A GUI sends the user's
//! [`Intent`]s, calls [`App::poll`] on a short timer so that the work the app runs and the sticks
//! can report, draws [`App::view`] again when either says something changed, and does the
//! [`Effect`]s that only a GUI can do, such as opening another window. A question for the user
//! is part of the view, and its answer is an intent. The app runs its long work on the core's
//! worker threads (R-7), and knows no event loop (R-8).

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use crate::autostart;
use crate::debug::{self, Debug, Topic};
use crate::error;
use crate::identity::this_computer_id;
use crate::language::{Language, Languages};
use crate::lock::ThisProcess;
use crate::ports::{Changed, Ports, Sticks};
use crate::settings::Settings;
use crate::start_screen::Action;
use crate::text::Text;
use crate::time::{ClockTime, local_clock};

mod backup;
mod choose;
mod format;
mod info;
mod log;
mod restore;
mod setup;
mod start;

pub use backup::BackupView;
pub use choose::{ChooseEvent, ChooseView};
pub use format::FormatView;
pub use info::InfoView;
pub use log::{LogIntent, LogView};
pub use restore::{RestoreIntent, RestoreRow, RestoreView, VersionView};
pub use setup::{SetupEvent, SetupView};
pub use start::{DetailsView, RowView, StartBackupView, StartView};

use backup::BackupState;
use format::FormatState;
use info::InfoState;
use log::LogModel;
use restore::RestoreModel;
use setup::SetupState;
use start::Start;

/// Something the user did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    /// A row of the media list was selected, by its name, or none was.
    Select(Option<String>),
    /// One of the selected stick's buttons.
    Act(Action),
    /// The Eject button of the row with this name.
    Eject(String),
    /// "Start backup", below the selected medium.
    StartBackup,
    ChooseLanguage(Language),
    /// Advanced in the menu, which turns it on after asking, or off.
    SwitchAdvanced,
    /// The menu opened, so "Remind me at login" shows the autostart folder as it is now.
    MenuOpened,
    /// "Remind me at login" in the menu.
    SwitchReminder,
    /// The user asked to close the window.
    Close,
    /// The open question was answered with the button numbered so, or closed without one.
    Answer(Option<usize>),
    /// Cancel, on the backup screen.
    StopBackup,
    /// "Back up the rest", after the names that can't be stored.
    BackUpTheRest,
    /// Eject, on the verdict screen.
    EjectBackedUp,
    /// Back, on the verdict screen, or on the history or "What's backed up".
    Back,
    /// "Show in the log", for the run with this ID in the history.
    ShowInLog(String),
    /// The format view's label, as typed.
    FormatLabel(String),
    /// "I understand that everything on it will be erased."
    FormatUnderstood(bool),
    /// "Erase and format".
    Erase,
    /// "Try again", after formatting failed.
    FormatAgain,
    /// "Add this computer", after formatting.
    SetUpFormatted,
    /// Something pressed in the setup's lists.
    Setup(SetupEvent),
    SaveSetup,
    /// "Start a new setup…", for a setup that can't be trusted.
    StartNewSetup,
    /// "Choose what to back up…", in the setup.
    OpenChoose,
    /// Something done in "Choose what to back up…".
    Choose(ChooseEvent),
    /// Done (true) or Cancel (false) in "Choose what to back up…".
    CloseChoose(bool),
    /// Something that happened to the log window of the medium with this name.
    Log {
        name: String,
        intent: LogIntent,
    },
    /// Something done in the Restore window of the medium with this name.
    Restore {
        name: String,
        intent: RestoreIntent,
    },
}

/// What only the GUI can do, which the app asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Opens the log window of the medium with this name, or brings it to the front. Its view
    /// is [`App::log_view`].
    OpenLog(String),
    /// Opens the Restore window of the medium with this name, or brings it to the front. Its
    /// view is [`App::restore_view`].
    OpenRestore(String),
    /// Closes the Restore window of the medium with this name.
    CloseRestore(String),
    /// Opens this folder in the file manager.
    OpenFolder(PathBuf),
    /// The media with these names have gone, so the windows about them close.
    Gone(Vec<String>),
    /// Closes the window, which ends Babawus.
    Close,
}

/// The window, as the GUI draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub language: Language,
    pub title: &'static str,
    /// "Advanced" next to the title, with its tooltip, while Advanced is on.
    pub advanced_marker: Option<(&'static str, &'static str)>,
    pub menu: MenuView,
    pub screen: Screen,
    /// A question or message for the user, which stays until it is answered.
    pub question: Option<Question>,
}

/// The window's menu.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuView {
    pub tooltip: &'static str,
    pub language: &'static str,
    /// Every language, by its code and name.
    pub languages: Vec<(&'static str, &'static str)>,
    pub chosen: &'static str,
    pub advanced: &'static str,
    pub advanced_on: bool,
    /// Greyed out while a stick is formatted, which can't be stopped.
    pub advanced_enabled: bool,
    /// "Remind me at login" and whether it is on, under Advanced.
    pub reminder: Option<(&'static str, bool)>,
    pub help: &'static str,
    pub about: &'static str,
}

/// The screen that shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Start(StartView),
    Backup(BackupView),
    Info(InfoView),
    Format(FormatView),
    Setup(SetupView),
    /// "Choose what to back up…", over the setup.
    Choose(Box<ChooseView>),
}

/// A question, or a message with only OK.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// Tells this question from an earlier one with the same texts.
    pub serial: u64,
    pub message: String,
    pub detail: Option<String>,
    pub buttons: Vec<String>,
    /// The button that Esc and closing give.
    pub cancel: usize,
    /// The button that has the focus.
    pub default: usize,
}

/// What a question is about, so that its texts can be made in any language.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Asking {
    AdvancedOn,
    /// Stop the backup? `closing` closes the window once it has stopped.
    StopBackup {
        closing: bool,
    },
    /// Stop the restore, and close the window?
    StopRestore,
    /// Leave the setup without saving, and then do `after`.
    LeaveSetup {
        after: AfterLeaving,
    },
    StartNewSetup,
    LinkComputer {
        folder: String,
    },
    LinkAccount {
        old: String,
    },
    RemoveComputer {
        id: String,
        folder: String,
    },
    RemoveAccount {
        id: String,
        folder: String,
        username: String,
    },
    /// How ejecting went. `gone` says that the stick has left.
    Ejected {
        text: Text,
        label: String,
        gone: bool,
    },
    ReminderFailed {
        kind: error::Kind,
    },
}

/// What leaving the setup without saving does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterLeaving {
    Nothing,
    CloseWindow,
    AdvancedOff,
}

/// The screen that shows, with its state.
enum Showing {
    Start,
    Backup(Box<BackupState>),
    Info(InfoState),
    Format(FormatState),
    Setup(SetupState),
}

/// The main window's state.
pub struct App {
    ports: Arc<Ports>,
    sticks: Option<Arc<dyn Sticks>>,
    changes: Option<Receiver<Changed>>,
    debug: Debug,
    languages: &'static Languages,
    language: Language,
    advanced: bool,
    /// "Remind me at login", as the autostart folder had it when last read.
    reminder: bool,
    this: ThisProcess,
    username: String,
    settings_path: PathBuf,
    start: Start,
    showing: Showing,
    questions: VecDeque<(u64, Asking)>,
    serial: u64,
    effects: Vec<Effect>,
    /// The user agreed to stop restoring, so the window closes once the restores have ended.
    close_when_restored: bool,
    /// The open Restore windows, by the name of their medium: at most one per stick (issue
    /// 161).
    restores: HashMap<String, RestoreModel>,
    /// The open log windows, by the name of their medium.
    logs: HashMap<String, LogModel>,
}

impl App {
    /// The app for `username` on the platform `ports`, in `language`, with the debug output
    /// `debug`. This connects to the sticks, and starts checking the media.
    pub fn new(
        ports: Arc<Ports>,
        languages: &'static Languages,
        language: Language,
        username: &str,
        debug: Debug,
    ) -> Self {
        let sticks = (ports.connect_sticks)()
            .inspect_err(|error| eprintln!("Babawus could not list the sticks: {error:?}"))
            .ok();
        let changes = sticks.as_ref().map(|sticks| sticks.changes());
        let computer_id = this_computer_id(&*ports.identity)
            .ok()
            .flatten()
            .unwrap_or_default();
        // Without these, no lock on a medium can be checked, and every medium counts as unlocked.
        let this = ThisProcess::read(&*ports.locks, &computer_id).unwrap_or_else(|error| {
            eprintln!("Babawus could not read details of this process: {error:?}");
            ThisProcess {
                computer_id: computer_id.clone(),
                boot_id: String::new(),
                process_id: std::process::id(),
                program: String::new(),
            }
        });
        let settings_path = ports.locations.settings_file();
        let mut app = Self {
            ports,
            sticks,
            changes,
            debug,
            languages,
            language,
            advanced: false,
            reminder: false,
            this,
            username: username.to_owned(),
            settings_path,
            start: Start::default(),
            showing: Showing::Start,
            questions: VecDeque::new(),
            serial: 0,
            effects: Vec::new(),
            close_when_restored: false,
            restores: HashMap::new(),
            logs: HashMap::new(),
        };
        app.reminder = app.read_reminder();
        app.media_changed();
        app
    }

    /// Takes what has happened since last time: changes to the sticks, and work that has
    /// finished or got further. Says whether the view may have changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        let notices = self
            .changes
            .as_ref()
            .is_some_and(|changes| changes.try_iter().count() > 0);
        if notices {
            self.media_changed();
            changed = true;
        }
        changed |= self.poll_start();
        changed |= self.poll_backup();
        changed |= self.poll_info();
        changed |= self.poll_format();
        changed |= self.poll_setup();
        changed |= self.poll_restores();
        changed |= self.poll_logs();
        changed
    }

    /// Does what the user did. The view may have changed afterwards.
    pub fn intent(&mut self, intent: Intent) {
        match intent {
            Intent::Select(name) => self.select(name),
            Intent::Act(action) => self.act(action),
            Intent::Eject(name) => self.eject_row(&name),
            Intent::StartBackup => self.start_backup(),
            Intent::ChooseLanguage(language) => self.choose_language(language),
            Intent::SwitchAdvanced => self.switch_advanced(),
            Intent::MenuOpened => self.reminder = self.read_reminder(),
            Intent::SwitchReminder => self.switch_reminder(),
            Intent::Close => self.close(),
            Intent::Answer(answer) => self.answer(answer),
            Intent::StopBackup => self.ask_to_stop(false),
            Intent::BackUpTheRest => self.back_up_the_rest(),
            Intent::EjectBackedUp => self.eject_backed_up(),
            Intent::Back => self.back(),
            Intent::ShowInLog(run_id) => self.show_in_log(run_id),
            Intent::FormatLabel(label) => self.set_format_label(label),
            Intent::FormatUnderstood(understood) => self.set_format_understood(understood),
            Intent::Erase => self.start_format(),
            Intent::FormatAgain => self.format_again(),
            Intent::SetUpFormatted => self.set_up_formatted(),
            Intent::Setup(event) => self.setup_event(event),
            Intent::SaveSetup => self.save_setup(None),
            Intent::StartNewSetup => self.ask(Asking::StartNewSetup),
            Intent::OpenChoose => self.open_choose(),
            Intent::Choose(event) => self.choose_event(event),
            Intent::CloseChoose(done) => self.close_choose(done),
            Intent::Restore { name, intent } => self.restore_intent(name, intent),
            Intent::Log { name, intent } => self.log_intent(name, intent),
        }
    }

    /// What the GUI is asked to do, since last time.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// The window as it is now.
    pub fn view(&self) -> View {
        let language = self.language;
        let screen = match &self.showing {
            Showing::Start => Screen::Start(self.start_view()),
            Showing::Backup(backup) => Screen::Backup(self.backup_view(backup)),
            Showing::Info(info) => Screen::Info(self.info_view(info)),
            Showing::Format(format) => Screen::Format(self.format_view(format)),
            Showing::Setup(setup) => self.setup_screen(setup),
        };
        View {
            language,
            title: Text::WindowTitle.get(language),
            advanced_marker: self.advanced.then(|| {
                (
                    Text::AdvancedMarker.get(language),
                    Text::AdvancedMarkerTooltip.get(language),
                )
            }),
            menu: self.menu_view(),
            screen,
            question: self.questions.front().map(|(serial, asking)| {
                let mut question = self.question(asking);
                question.serial = *serial;
                question
            }),
        }
    }

    /// The language the window is in.
    pub fn language(&self) -> Language {
        self.language
    }

    /// Whether a backup to the medium named `name` is running.
    pub fn backing_up_to(&self, name: &str) -> bool {
        match &self.showing {
            Showing::Backup(backup) => backup.running.is_some() && backup.name == name,
            _ => false,
        }
    }

    fn menu_view(&self) -> MenuView {
        let language = self.language;
        MenuView {
            tooltip: Text::Menu.get(language),
            language: Text::MenuLanguage.get(language),
            languages: self
                .languages
                .all()
                .iter()
                .map(|each| (each.code(), each.name()))
                .collect(),
            chosen: language.code(),
            advanced: Text::MenuAdvanced.get(language),
            advanced_on: self.advanced,
            advanced_enabled: !self.formatting(),
            reminder: self
                .advanced
                .then(|| (Text::MenuReminder.get(language), self.reminder)),
            help: Text::MenuHelp.get(language),
            about: Text::MenuAbout.get(language),
        }
    }

    /// `time` in local time.
    fn local(&self, time: std::time::SystemTime) -> ClockTime {
        local_clock(&*self.ports.clock, time)
    }

    fn debugging(&self, topic: Topic) -> bool {
        self.debug.on(topic)
    }

    fn sticks_line(&self) {
        if self.debugging(Topic::Sticks)
            && let Some(sticks) = &self.sticks
        {
            eprintln!("{}", debug::sticks_line(&sticks.snapshot()));
        }
    }

    fn choose_language(&mut self, language: Language) {
        self.language = language;
        let settings = Settings {
            language: Some(language.code().to_owned()),
        };
        // The choice is only remembered for next time, so this doesn't get in the user's way.
        if let Err(error) = settings.save(&*self.ports.files, &self.settings_path) {
            eprintln!(
                "Babawus could not save {}: {error:?}",
                self.settings_path.display()
            );
        }
        self.language_changed();
        for restore in self.restores.values_mut() {
            restore.language_changed(language);
        }
    }

    /// Advanced is turned on after a warning, and off at once (issue 152).
    fn switch_advanced(&mut self) {
        if self.advanced {
            self.turn_advanced_off();
        } else {
            self.ask(Asking::AdvancedOn);
        }
    }

    /// Turns Advanced off, leaving an advanced page for the start page first: "Prepare a stick",
    /// or the setup with "Choose what to back up". Unsaved changes to the setup ask first, and
    /// "Keep editing" keeps Advanced on (issue 165). Not while a stick is formatted.
    fn turn_advanced_off(&mut self) {
        if self.formatting() {
            return;
        }
        if matches!(self.showing, Showing::Setup(_)) {
            if self.setup_unsaved() {
                self.ask(Asking::LeaveSetup {
                    after: AfterLeaving::AdvancedOff,
                });
                return;
            }
            self.close_setup();
        }
        if matches!(self.showing, Showing::Format(_)) {
            self.close_format();
        }
        self.advanced = false;
    }

    fn read_reminder(&self) -> bool {
        let folder = self.ports.locations.autostart_folder();
        autostart::is_on(&*self.ports.files, &folder).unwrap_or_else(|error| {
            eprintln!("Babawus could not read the autostart folder: {error:?}");
            false
        })
    }

    /// Turns the reminder at login on or off, the opposite of what the autostart folder has
    /// now, and says so if that fails (#63).
    fn switch_reminder(&mut self) {
        let folder = self.ports.locations.autostart_folder();
        let result = if self.read_reminder() {
            autostart::turn_off(&*self.ports.files, &folder)
        } else {
            autostart::turn_on(&*self.ports.files, &folder)
        };
        if let Err(error) = result {
            error.report("could not change the reminder at login");
            self.ask(Asking::ReminderFailed { kind: error.kind() });
        }
        self.reminder = self.read_reminder();
    }

    /// Closing the window asks first while it would lose something, and is refused while a
    /// stick is formatted, which would leave it half done.
    fn close(&mut self) {
        if self.formatting() {
            return;
        }
        // Leaving with unsaved changes asks first. See issue 84.
        if self.setup_unsaved() {
            self.ask(Asking::LeaveSetup {
                after: AfterLeaving::CloseWindow,
            });
            return;
        }
        // Closing during a run asks first, like Cancel. Closing straight away would end the run
        // without its end entry in the log.
        if self.backup_running() {
            self.ask_to_stop(true);
            return;
        }
        if self.restoring() && !self.close_when_restored {
            self.ask_to_stop_restoring();
            return;
        }
        self.close_now();
    }

    /// Closes the window, which ends Babawus. The Restore windows close with it, stopping a
    /// restore that is going on.
    fn close_now(&mut self) {
        let names: Vec<String> = self.restores.keys().cloned().collect();
        self.close_restores(&names);
        let names: Vec<String> = self.logs.keys().cloned().collect();
        self.close_logs(&names);
        self.effects.push(Effect::Close);
    }

    /// Back, on whichever screen has it.
    fn back(&mut self) {
        match &self.showing {
            Showing::Backup(_) => self.back_from_backup(),
            Showing::Info(_) => self.showing = Showing::Start,
            Showing::Format(_) => self.close_format(),
            Showing::Setup(_) => {
                if self.setup_unsaved() {
                    self.ask(Asking::LeaveSetup {
                        after: AfterLeaving::Nothing,
                    });
                } else {
                    self.close_setup();
                }
            }
            Showing::Start => {}
        }
    }

    fn ask(&mut self, asking: Asking) {
        self.serial += 1;
        self.questions.push_back((self.serial, asking));
    }

    /// Drops the open questions that `unwanted` says are no longer wanted. Says whether there
    /// were any.
    fn drop_questions(&mut self, unwanted: impl Fn(&Asking) -> bool) -> bool {
        let before = self.questions.len();
        self.questions.retain(|(_, asking)| !unwanted(asking));
        self.questions.len() < before
    }

    fn answer(&mut self, answer: Option<usize>) {
        let Some((_, asking)) = self.questions.pop_front() else {
            return;
        };
        let yes = answer == Some(1);
        match asking {
            Asking::AdvancedOn => self.advanced |= yes,
            Asking::StopBackup { closing } => {
                if yes {
                    self.stop_backup(closing);
                }
            }
            Asking::StopRestore => {
                if yes {
                    self.stop_restoring_and_close();
                }
            }
            Asking::LeaveSetup { after } => {
                if !yes {
                    return;
                }
                self.close_setup();
                match after {
                    AfterLeaving::Nothing => {}
                    AfterLeaving::CloseWindow => self.close(),
                    AfterLeaving::AdvancedOff => self.turn_advanced_off(),
                }
            }
            Asking::StartNewSetup => {
                if yes {
                    self.start_new_setup();
                }
            }
            Asking::LinkComputer { folder } => {
                if yes {
                    self.change_setup(|editor, here| editor.link_computer(&folder, here).is_ok());
                }
            }
            Asking::LinkAccount { old } => {
                if yes {
                    self.save_setup(Some(old));
                }
            }
            Asking::RemoveComputer { id, .. } => {
                if yes {
                    self.change_setup(|editor, _| editor.remove_computer(&id).is_ok());
                }
            }
            Asking::RemoveAccount { id, username, .. } => {
                if yes {
                    self.change_setup(|editor, _| editor.remove_account(&id, &username).is_ok());
                }
            }
            // After a successful eject from the verdict screen, the backup is done with too.
            Asking::Ejected { gone, .. } => {
                if gone && matches!(self.showing, Showing::Backup(_)) {
                    self.back_from_backup();
                }
            }
            Asking::ReminderFailed { .. } => {}
        }
    }

    /// The texts of the question about `asking`.
    fn question(&self, asking: &Asking) -> Question {
        let language = self.language;
        let get = |text: Text| text.get(language).to_owned();
        let cancel = get(Text::Cancel);
        let (message, detail, buttons) = match asking {
            Asking::AdvancedOn => (
                get(Text::AdvancedQuestion),
                Some(get(Text::AdvancedDetail)),
                vec![cancel, get(Text::AdvancedContinue)],
            ),
            Asking::StopBackup { .. } => (
                get(Text::StopQuestion),
                Some(get(Text::StopDetail)),
                vec![get(Text::KeepGoing), get(Text::StopBackup)],
            ),
            Asking::StopRestore => (
                get(Text::RestoreStopQuestion),
                Some(get(Text::RestoreStopDetail)),
                vec![get(Text::RestoreKeepGoing), get(Text::RestoreStop)],
            ),
            Asking::LeaveSetup { .. } => (
                get(Text::SetupDiscardQuestion),
                Some(get(Text::SetupDiscardDetail)),
                vec![get(Text::SetupKeepEditing), get(Text::SetupDiscard)],
            ),
            Asking::StartNewSetup => (
                get(Text::SetupStartNewQuestion),
                Some(get(Text::SetupStartNewDetail)),
                vec![
                    cancel,
                    get(Text::SetupStartNew).trim_end_matches('…').to_owned(),
                ],
            ),
            Asking::LinkComputer { folder } => (
                Text::SetupLinkComputerQuestion.fill(language, &[("folder", folder)]),
                Some(Text::SetupLinkComputerDetail.fill(language, &[("folder", folder)])),
                vec![cancel, get(Text::SetupLinkConfirm)],
            ),
            Asking::LinkAccount { old } => (
                Text::SetupLinkAccountQuestion.fill(language, &[("old", old)]),
                Some(
                    Text::SetupLinkAccountDetail
                        .fill(language, &[("old", old), ("user", &self.username)]),
                ),
                vec![cancel, get(Text::SetupLinkConfirm)],
            ),
            Asking::RemoveComputer { folder, .. } => (
                Text::SetupRemoveComputerQuestion.fill(language, &[("folder", folder)]),
                Some(get(Text::SetupRemoveDetail)),
                vec![cancel, get(Text::SetupRemoveConfirm)],
            ),
            Asking::RemoveAccount {
                folder, username, ..
            } => (
                Text::SetupRemoveAccountQuestion
                    .fill(language, &[("user", username), ("folder", folder)]),
                Some(get(Text::SetupRemoveDetail)),
                vec![cancel, get(Text::SetupRemoveConfirm)],
            ),
            Asking::Ejected { text, label, .. } => (
                text.fill(language, &[("label", label)]),
                None,
                vec![get(Text::Ok)],
            ),
            Asking::ReminderFailed { kind } => (
                Text::ReminderSwitchFailed.fill(language, &[("error", kind.describe(language))]),
                None,
                vec![get(Text::Ok)],
            ),
        };
        Question {
            serial: 0,
            message,
            detail,
            buttons,
            cancel: 0,
            default: 0,
        }
    }
}

#[cfg(test)]
mod tests;
