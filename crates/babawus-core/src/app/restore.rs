//! The Restore windows: the user's backup on a stick as a tree with tick boxes, the selected
//! file's versions, where the files go, and "Restore". There is at most one per stick, and it
//! closes when its stick goes. See "Restore files" in Requirements.md and issue 161.
//!
//! Folders are read when they are opened, on the main thread: one folder is quick to list. The
//! count of what is ticked (issue 167), the plan and the copying run on worker threads.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::TryRecvError;

use crate::choose_screen::Totals;
use crate::fs::FileKind;
use crate::language::Language;
use crate::ports::Ports;
use crate::restore::{
    Backup, Choice, Copy, Item, Message, Outcome, Plan, Progress, Resolution, Restoring,
    RunningRestore, Version,
};
use crate::restore_screen::{
    progress_text, question, result_text, row_note, totals_text, version_text,
};
use crate::text::Text;
use crate::time::local_clock;
use crate::work::{Job, Polled};

use super::{App, Effect, Question};

/// Something the user did in a Restore window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestoreIntent {
    /// The tick box of this row was clicked.
    Toggle(Item),
    /// A row was selected, or none is.
    Select(Option<Item>),
    /// A version of the selected file was picked in the side pane.
    Pick(Copy),
    BackInPlace,
    IntoFolder,
    /// A folder was chosen with "Choose…".
    FolderChosen(PathBuf),
    Restore,
    /// Cancel, while files are restored.
    Stop,
    /// "Open folder", after files were restored.
    OpenFolder,
    /// The window is being closed.
    Close,
    Answer(Option<usize>),
}

/// A Restore window, as it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct RestoreView {
    pub title: String,
    pub heading: String,
    pub intro: &'static str,
    /// The root of the tree.
    pub home: Item,
    /// Goes up when the tree must be read again, as after a restore.
    pub tree_revision: u64,
    /// Goes up whenever the choice changes, so that the rows in view are shown again.
    pub revision: u64,
    pub versions_heading: String,
    /// Shown while no file is selected.
    pub versions_hint: Option<&'static str>,
    pub versions: Vec<VersionView>,
    /// The versions can be picked: the file isn't left out with a folder above it.
    pub versions_enabled: bool,
    pub version_tooltip: &'static str,
    pub counting: bool,
    pub totals: String,
    pub where_heading: &'static str,
    pub back_in_place: &'static str,
    pub back_in_place_tooltip: &'static str,
    pub into_folder: &'static str,
    pub into_folder_tooltip: &'static str,
    /// "Into a folder" is the choice, not "Back in place".
    pub into_folder_chosen: bool,
    pub folder: String,
    /// Whether the folder is Babawus's suggestion or one the user chose (issue 168).
    pub folder_note: &'static str,
    pub choose: &'static str,
    pub choose_tooltip: &'static str,
    /// The title of the folder dialog, and the folder it starts in.
    pub choose_title: &'static str,
    pub home_folder: PathBuf,
    /// A restore is being planned or done, so nothing else can be changed.
    pub busy: bool,
    /// The progress text and the part done, while restoring.
    pub progress: Option<(String, f64)>,
    pub cancel: &'static str,
    pub cancel_tooltip: &'static str,
    /// How the last restore went, or why it couldn't start.
    pub result: Option<String>,
    /// The details of the last restore, if any.
    pub details: Option<String>,
    /// "Open folder", after files were restored.
    pub open_folder: Option<(&'static str, &'static str)>,
    pub restore: &'static str,
    pub restore_enabled: bool,
    pub restore_tooltip: &'static str,
    pub close: &'static str,
    pub close_tooltip: &'static str,
    pub question: Option<Question>,
}

/// A version of the selected file in the side pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionView {
    pub text: String,
    pub copy: Copy,
    /// It is the copy a tick restores.
    pub active: bool,
}

/// How a row of the tree looks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestoreRow {
    pub ticked: bool,
    pub partly: bool,
    pub can_toggle: bool,
    pub crossed: bool,
    pub note: Option<String>,
}

/// How far a restore has got.
enum Stage {
    Idle,
    Planning {
        job: Job<Option<Plan>>,
        cancel: Arc<AtomicBool>,
    },
    /// Waiting for the answer about files already there.
    Asking {
        plan: Plan,
        cancel: Arc<AtomicBool>,
    },
    Restoring {
        running: RunningRestore,
        cancel: Arc<AtomicBool>,
        total: usize,
        bytes: u64,
        target: PathBuf,
        progress: Progress,
    },
}

/// What shows below the tree.
enum Shown {
    Nothing,
    Message(Text),
    Outcome {
        outcome: Outcome,
        total: usize,
        target: PathBuf,
    },
}

/// What a Restore window asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asking {
    /// Some files are already there.
    AlreadyThere(usize),
    /// The window is closed during a restore.
    StopOnClose,
}

/// A Restore window's state, from opening it until it closes.
pub(super) struct RestoreModel {
    ports: Arc<Ports>,
    label: String,
    /// The profile's folder on the stick.
    root: PathBuf,
    home: PathBuf,
    choice: Choice,
    /// The file whose versions are shown, and its versions.
    selected: Option<(Item, Vec<Version>)>,
    counting: Option<Job<Option<Totals>>>,
    totals: Option<Totals>,
    /// The choice last counted, so that selecting a file doesn't count again.
    counted: Option<Choice>,
    into_folder: bool,
    folder: PathBuf,
    /// The suggested folder, until the user chooses another.
    suggested: PathBuf,
    stage: Stage,
    shown: Shown,
    revision: u64,
    tree_revision: u64,
    question: Option<(u64, Asking)>,
    serial: u64,
}

impl RestoreModel {
    fn new(ports: Arc<Ports>, label: String, root: PathBuf) -> Self {
        let mut model = Self {
            home: ports.locations.home_folder(),
            ports,
            label,
            root,
            choice: Choice::default(),
            selected: None,
            counting: None,
            totals: None,
            counted: None,
            into_folder: false,
            folder: PathBuf::new(),
            suggested: PathBuf::new(),
            stage: Stage::Idle,
            shown: Shown::Nothing,
            revision: 0,
            tree_revision: 0,
            question: None,
            serial: 0,
        };
        model.recount();
        model
    }

    fn backup(&self) -> Backup<'_> {
        Backup {
            medium: &*self.ports.files,
            root: self.root.clone(),
            system: &*self.ports.files,
            home: self.home.clone(),
        }
    }

    /// Files are being restored, or the restore is being planned.
    pub(super) fn busy(&self) -> bool {
        !matches!(self.stage, Stage::Idle)
    }

    /// Suggests a new folder in the home folder, named after the stick and the time.
    fn suggest_folder(&mut self, language: Language) {
        let name = Text::RestoreSuggested.fill(language, &[("label", &self.label)]);
        let now = local_clock(&*self.ports.clock, self.ports.clock.now());
        let folder = self.backup().suggested_folder(&name, now);
        if self.folder == self.suggested {
            self.folder = folder.clone();
        }
        self.suggested = folder;
    }

    /// The suggested folder is named in the new language too, unless the user chose a folder
    /// with "Choose…", or a restore into it is going on (T-103).
    pub(super) fn language_changed(&mut self, language: Language) {
        if !self.busy() {
            self.suggest_folder(language);
        }
    }

    fn ask(&mut self, asking: Asking) {
        self.serial += 1;
        self.question = Some((self.serial, asking));
    }

    /// Does what the user did. Says whether the window closes.
    fn intent(&mut self, intent: RestoreIntent, backup_running: bool) -> bool {
        let busy = self.busy();
        match intent {
            RestoreIntent::Toggle(item) if !busy => {
                self.choice
                    .toggle(&item.relative, item.kind == FileKind::Dir);
                self.choice_changed();
            }
            RestoreIntent::Select(item) => {
                let item = item.filter(|item| item.kind == FileKind::File);
                self.selected = item.map(|item| {
                    let versions = self.backup().versions(&item.relative).unwrap_or_default();
                    (item, versions)
                });
            }
            RestoreIntent::Pick(copy) if !busy => {
                if let Some((item, _)) = &self.selected {
                    self.choice.pick(&item.relative, copy);
                    self.choice_changed();
                }
            }
            RestoreIntent::BackInPlace if !busy => self.into_folder = false,
            RestoreIntent::IntoFolder if !busy => self.into_folder = true,
            RestoreIntent::FolderChosen(path) if !busy => {
                if self.backup().may_restore_to(&path) {
                    self.folder = path;
                    self.into_folder = true;
                } else {
                    self.shown = Shown::Message(Text::RestoreOnStick);
                }
            }
            RestoreIntent::Restore if !busy && !backup_running => self.start(),
            RestoreIntent::Stop => self.cancel_flag().store(true, Ordering::Relaxed),
            RestoreIntent::Close => {
                if !busy {
                    self.stop();
                    return true;
                }
                self.ask(Asking::StopOnClose);
            }
            RestoreIntent::Answer(answer) => return self.answer(answer),
            _ => {}
        }
        false
    }

    fn choice_changed(&mut self) {
        self.revision += 1;
        self.recount();
    }

    /// The flag that stops the restore going on. A new one does nothing when nothing runs.
    fn cancel_flag(&self) -> Arc<AtomicBool> {
        match &self.stage {
            Stage::Idle => Arc::default(),
            Stage::Planning { cancel, .. }
            | Stage::Asking { cancel, .. }
            | Stage::Restoring { cancel, .. } => Arc::clone(cancel),
        }
    }

    fn answer(&mut self, answer: Option<usize>) -> bool {
        let Some((_, asking)) = self.question.take() else {
            return false;
        };
        match asking {
            Asking::AlreadyThere(_) => {
                let Stage::Asking { plan, cancel } =
                    std::mem::replace(&mut self.stage, Stage::Idle)
                else {
                    return false;
                };
                let resolution = match answer {
                    Some(0) => Resolution::Replace,
                    Some(1) => Resolution::KeepBoth,
                    Some(2) => Resolution::Skip,
                    _ => return false,
                };
                self.run(plan, resolution, cancel);
                false
            }
            Asking::StopOnClose => {
                if answer != Some(1) {
                    return false;
                }
                self.stop();
                true
            }
        }
    }

    /// Works out what to restore on a worker thread.
    fn start(&mut self) {
        let target = if self.into_folder {
            self.folder.clone()
        } else {
            self.home.clone()
        };
        if !self.backup().may_restore_to(&target) {
            self.shown = Shown::Message(Text::RestoreOnStick);
            return;
        }
        self.shown = Shown::Nothing;
        let cancel = Arc::new(AtomicBool::new(false));
        let choice = self.choice.clone();
        let ports = Arc::clone(&self.ports);
        let (root, home) = (self.root.clone(), self.home.clone());
        let job = Job::with_cancel(Arc::clone(&cancel), move |cancel| {
            Backup {
                medium: &*ports.files,
                root,
                system: &*ports.files,
                home,
            }
            .plan(&choice, &target, cancel)
        });
        self.stage = Stage::Planning { job, cancel };
    }

    /// Restores `plan` on a worker thread.
    fn run(&mut self, plan: Plan, resolution: Resolution, cancel: Arc<AtomicBool>) {
        let total = plan.files.len();
        let bytes = plan.bytes().max(1);
        let target = plan.target.clone();
        let running = Restoring {
            medium: Arc::clone(&self.ports.files),
            root: self.root.clone(),
            system: Arc::clone(&self.ports.files),
            home: self.home.clone(),
            clock: Arc::clone(&self.ports.clock),
        }
        .start(plan, resolution, Arc::clone(&cancel));
        self.stage = Stage::Restoring {
            running,
            cancel,
            total,
            bytes,
            target,
            progress: Progress::default(),
        };
    }

    /// Stops counting and restoring, when the window closes or its stick has gone.
    pub(super) fn stop(&mut self) {
        if let Some(counting) = self.counting.take() {
            counting.cancel();
        }
        self.cancel_flag().store(true, Ordering::Relaxed);
        self.stage = Stage::Idle;
        self.question = None;
    }

    /// Stops a restore that is going on, and waits until it has ended. One that waits for an
    /// answer has nothing to end.
    fn stop_soon(&mut self) {
        if matches!(self.stage, Stage::Asking { .. }) {
            self.stop();
        } else {
            self.cancel_flag().store(true, Ordering::Relaxed);
        }
    }

    /// Counts what is ticked again, stopping a count that is going on. A choice that is
    /// counted already isn't counted again.
    fn recount(&mut self) {
        if self.counted.as_ref() == Some(&self.choice) {
            return;
        }
        self.counted = Some(self.choice.clone());
        if let Some(counting) = self.counting.take() {
            counting.cancel();
        }
        if self.choice.is_empty() {
            self.totals = Some(Totals::default());
            return;
        }
        self.totals = None;
        let choice = self.choice.clone();
        let ports = Arc::clone(&self.ports);
        let (root, home) = (self.root.clone(), self.home.clone());
        self.counting = Some(Job::start(move |cancel| {
            Backup {
                medium: &*ports.files,
                root,
                system: &*ports.files,
                home,
            }
            .count(&choice, cancel)
        }));
    }

    /// Takes what the worker threads came to. Says whether anything changed.
    fn poll(&mut self, language: Language) -> bool {
        let mut changed = false;
        if let Some(counting) = &self.counting {
            match counting.poll() {
                Polled::Running => {}
                Polled::Done(totals) => {
                    self.counting = None;
                    self.totals = totals;
                    changed = true;
                }
                // It can only fail by panicking, which has been reported already.
                Polled::Lost => self.counting = None,
            }
        }
        changed | self.poll_stage(language)
    }

    fn poll_stage(&mut self, language: Language) -> bool {
        match &mut self.stage {
            Stage::Idle | Stage::Asking { .. } => false,
            Stage::Planning { job, cancel } => {
                let plan = match job.poll() {
                    Polled::Running => return false,
                    Polled::Done(plan) => plan,
                    Polled::Lost => None,
                };
                let cancel = Arc::clone(cancel);
                match plan {
                    Some(plan) if !cancel.load(Ordering::Relaxed) => {
                        let already = plan.already_there();
                        if already == 0 {
                            self.run(plan, Resolution::Skip, cancel);
                        } else {
                            self.stage = Stage::Asking { plan, cancel };
                            self.ask(Asking::AlreadyThere(already));
                        }
                    }
                    _ => self.finished(None, language),
                }
                true
            }
            Stage::Restoring {
                running, progress, ..
            } => {
                let mut changed = false;
                let ended = loop {
                    match running.messages.try_recv() {
                        Ok(Message::Progress(now)) => {
                            *progress = now;
                            changed = true;
                        }
                        Ok(Message::Ended(outcome)) => break Some(Some(outcome)),
                        Err(TryRecvError::Empty) => break None,
                        // The worker panicked, which has been reported already.
                        Err(TryRecvError::Disconnected) => break Some(None),
                    }
                };
                if let Some(outcome) = ended {
                    self.finished(outcome, language);
                    return true;
                }
                changed
            }
        }
    }

    /// Shows how the restore went, clears the ticks, and reads the tree again, since what is on
    /// the computer has changed.
    fn finished(&mut self, outcome: Option<Outcome>, language: Language) {
        let stage = std::mem::replace(&mut self.stage, Stage::Idle);
        let (Some(outcome), Stage::Restoring { total, target, .. }) = (outcome, stage) else {
            self.shown = Shown::Message(Text::RestoreStopped);
            return;
        };
        self.shown = Shown::Outcome {
            outcome,
            total,
            target,
        };
        self.choice = Choice::default();
        // A suggested folder that is used now isn't new any more.
        if self.into_folder && self.folder == self.suggested {
            self.suggest_folder(language);
        }
        self.selected = None;
        self.revision += 1;
        self.tree_revision += 1;
        self.recount();
    }

    fn children(&self, item: &Item) -> Vec<Item> {
        self.backup().children(&item.relative).unwrap_or_default()
    }

    fn row(&self, item: &Item, language: Language) -> RestoreRow {
        let is_dir = item.kind == FileKind::Dir;
        let row = self.choice.row(&item.relative, is_dir);
        let picked = if is_dir {
            None
        } else {
            self.picked_time(&item.relative)
                .map(|time| local_clock(&*self.ports.clock, time))
        };
        RestoreRow {
            ticked: row.ticked,
            partly: row.partly,
            can_toggle: row.can_toggle && !self.busy(),
            crossed: row.crossed,
            note: row_note(item, &row, picked, language),
        }
    }

    /// The time of the older version picked for the file `relative`, if any.
    fn picked_time(&self, relative: &Path) -> Option<std::time::SystemTime> {
        let Copy::Older(entry) = self.choice.copy_of(relative) else {
            return None;
        };
        let versions = self.backup().versions(relative).ok()?;
        versions
            .into_iter()
            .find(|version| version.copy == Copy::Older(entry.clone()))
            .map(|version| version.time)
    }

    fn view(&self, user: &str, language: Language, backup_running: bool) -> RestoreView {
        let busy = self.busy();
        let clock = |time| local_clock(&*self.ports.clock, time);
        let (versions_heading, versions_hint, versions, versions_enabled) = match &self.selected {
            None => (
                Text::RestoreVersionsHeading.get(language).to_owned(),
                Some(Text::RestoreVersionsHint.get(language)),
                Vec::new(),
                false,
            ),
            Some((item, versions)) => {
                let row = self.choice.row(&item.relative, false);
                let wanted = self.choice.copy_of(&item.relative);
                // Without a newest copy, the newest older version is what a tick restores.
                let current = versions
                    .iter()
                    .find(|version| version.copy == wanted)
                    .or(versions.first())
                    .map(|version| version.copy.clone());
                let shown = versions
                    .iter()
                    .map(|version| VersionView {
                        text: version_text(version, &clock, language),
                        copy: version.copy.clone(),
                        active: row.ticked && current.as_ref() == Some(&version.copy),
                    })
                    .collect();
                (
                    Text::RestoreVersionsOf.fill(language, &[("name", &item.name)]),
                    None,
                    shown,
                    !row.left_out_above && !busy,
                )
            }
        };
        let progress = match &self.stage {
            Stage::Idle => None,
            Stage::Planning { .. } | Stage::Asking { .. } => {
                Some((Text::RestoreFinding.get(language).to_owned(), 0.0))
            }
            Stage::Restoring {
                total,
                bytes,
                progress,
                ..
            } => Some((
                progress_text(progress.files, *total, language),
                (progress.bytes as f64 / *bytes as f64).min(1.0),
            )),
        };
        let (result, details, open_folder) = match &self.shown {
            Shown::Nothing => (None, None, None),
            Shown::Message(text) => (Some(text.get(language).to_owned()), None, None),
            Shown::Outcome { outcome, total, .. } => {
                let shown = result_text(outcome, *total, language);
                let mut lines = Vec::new();
                lines.extend(shown.full);
                lines.extend(shown.skipped);
                lines.extend(shown.failed_heading);
                lines.extend(shown.failed.into_iter().map(|line| format!("  {line}")));
                let open_folder = (outcome.restored > 0).then(|| {
                    (
                        Text::RestoreOpenFolder.get(language),
                        Text::RestoreOpenFolderTooltip.get(language),
                    )
                });
                (
                    Some(shown.summary),
                    (!lines.is_empty()).then(|| lines.join("\n")),
                    open_folder,
                )
            }
        };
        let empty = self.choice.is_empty();
        let restore_tooltip = if backup_running {
            Text::RestoreBackupRunning
        } else if empty {
            Text::RestoreNothingTicked
        } else {
            Text::RestoreButtonTooltip
        };
        RestoreView {
            title: Text::RestoreTitle.fill(language, &[("label", &self.label)]),
            heading: Text::RestoreHeading.fill(language, &[("user", user)]),
            intro: Text::RestoreIntro.get(language),
            home: Item {
                name: Text::CoverageHome.get(language).to_owned(),
                relative: PathBuf::new(),
                kind: FileKind::Dir,
                on_computer: true,
                only_older: false,
            },
            tree_revision: self.tree_revision,
            revision: self.revision,
            versions_heading,
            versions_hint,
            versions,
            versions_enabled,
            version_tooltip: Text::RestoreVersionTooltip.get(language),
            counting: self.totals.is_none(),
            totals: totals_text(self.totals, language),
            where_heading: Text::RestoreWhereHeading.get(language),
            back_in_place: Text::RestoreBackInPlace.get(language),
            back_in_place_tooltip: Text::RestoreBackInPlaceTooltip.get(language),
            into_folder: Text::RestoreIntoFolder.get(language),
            into_folder_tooltip: Text::RestoreIntoFolderTooltip.get(language),
            into_folder_chosen: self.into_folder,
            folder: self.folder.to_string_lossy().into_owned(),
            folder_note: if self.folder == self.suggested {
                Text::RestoreFolderSuggested
            } else {
                Text::RestoreFolderChosen
            }
            .get(language),
            choose: Text::RestoreChoose.get(language),
            choose_tooltip: Text::RestoreChooseTooltip.get(language),
            choose_title: Text::RestoreChooseTitle.get(language),
            home_folder: self.home.clone(),
            busy,
            progress,
            cancel: Text::Cancel.get(language),
            cancel_tooltip: Text::RestoreCancelTooltip.get(language),
            result,
            details,
            open_folder,
            restore: Text::RestoreButton.get(language),
            restore_enabled: !busy && !backup_running && !empty,
            restore_tooltip: restore_tooltip.get(language),
            close: Text::RestoreClose.get(language),
            close_tooltip: Text::RestoreCloseTooltip.get(language),
            question: self
                .question
                .map(|(serial, asking)| self.question(serial, asking, language)),
        }
    }

    fn question(&self, serial: u64, asking: Asking, language: Language) -> Question {
        match asking {
            Asking::AlreadyThere(already) => {
                let (message, detail) = question(already, language);
                Question {
                    serial,
                    message,
                    detail: Some(detail),
                    buttons: vec![
                        Text::RestoreReplace.get(language).to_owned(),
                        Text::RestoreKeepBoth.get(language).to_owned(),
                        Text::RestoreSkip.get(language).to_owned(),
                        Text::Cancel.get(language).to_owned(),
                    ],
                    cancel: 3,
                    default: 1,
                }
            }
            Asking::StopOnClose => Question {
                serial,
                message: Text::RestoreStopQuestion.get(language).to_owned(),
                detail: Some(Text::RestoreStopDetail.get(language).to_owned()),
                buttons: vec![
                    Text::RestoreKeepGoing.get(language).to_owned(),
                    Text::RestoreStop.get(language).to_owned(),
                ],
                cancel: 0,
                default: 0,
            },
        }
    }

    /// The folder the last restore went to, for "Open folder".
    fn restored_to(&self) -> Option<&Path> {
        match &self.shown {
            Shown::Outcome { target, .. } => Some(target),
            _ => None,
        }
    }
}

impl App {
    /// Opens the Restore window of the medium named `name` in the folder `root`, or brings it to
    /// the front.
    pub(super) fn open_restore_window(&mut self, name: String, label: String, root: PathBuf) {
        if !self.restores.contains_key(&name) {
            let mut model = RestoreModel::new(Arc::clone(&self.ports), label, root);
            model.suggest_folder(self.language);
            self.restores.insert(name.clone(), model);
        }
        self.effects.push(Effect::OpenRestore(name));
    }

    pub(super) fn restore_intent(&mut self, name: String, intent: RestoreIntent) {
        // "Open folder" opens it in the file manager, which only the GUI can do.
        if intent == RestoreIntent::OpenFolder {
            if let Some(folder) = self.restores.get(&name).and_then(RestoreModel::restored_to) {
                self.effects.push(Effect::OpenFolder(folder.to_path_buf()));
            }
            return;
        }
        let backup_running = self.backing_up_to(&name);
        let Some(model) = self.restores.get_mut(&name) else {
            return;
        };
        if model.intent(intent, backup_running) {
            self.restores.remove(&name);
            self.effects.push(Effect::CloseRestore(name));
        }
    }

    /// Closes the Restore windows of media that have gone, stopping a restore that is going on
    /// (issue 161).
    pub(super) fn close_restores(&mut self, names: &[String]) {
        for name in names {
            if let Some(mut model) = self.restores.remove(name) {
                model.stop();
            }
        }
    }

    pub(super) fn poll_restores(&mut self) -> bool {
        let language = self.language;
        let mut changed = false;
        for model in self.restores.values_mut() {
            changed |= model.poll(language);
        }
        if !self.restoring() {
            // A question whether to stop has no restore to wait for any more.
            changed |= self.drop_questions(|asking| matches!(asking, super::Asking::StopRestore));
            if std::mem::take(&mut self.close_when_restored) {
                // A backup may have been started meanwhile, which still asks.
                self.close();
                changed = true;
            }
        }
        changed
    }

    /// Stops the restores, and closes the window once they have ended, so that no half restored
    /// file is left in the home folder. Closing it again meanwhile doesn't wait.
    pub(super) fn stop_restoring_and_close(&mut self) {
        for model in self.restores.values_mut() {
            model.stop_soon();
        }
        self.close_when_restored = true;
    }

    /// Files are being restored from any medium.
    pub(super) fn restoring(&self) -> bool {
        self.restores.values().any(RestoreModel::busy)
    }

    /// Asks whether to stop restoring and close Babawus.
    pub(super) fn ask_to_stop_restoring(&mut self) {
        let asked = |(_, asking): &(u64, super::Asking)| *asking == super::Asking::StopRestore;
        if !self.questions.iter().any(asked) {
            self.ask(super::Asking::StopRestore);
        }
    }

    /// Files are being restored from the medium named `name`.
    pub(super) fn restoring_from(&self, name: &str) -> bool {
        self.restores.get(name).is_some_and(RestoreModel::busy)
    }

    /// The Restore window of the medium named `name`, as it shows, while it is open.
    pub fn restore_view(&self, name: &str) -> Option<RestoreView> {
        let model = self.restores.get(name)?;
        Some(model.view(&self.username, self.language, self.backing_up_to(name)))
    }

    /// What is in the folder `item` of the backup in the Restore window of `name`.
    pub fn restore_children(&self, name: &str, item: &Item) -> Vec<Item> {
        self.restores
            .get(name)
            .map(|model| model.children(item))
            .unwrap_or_default()
    }

    /// How the row for `item` looks in the Restore window of `name`.
    pub fn restore_row(&self, name: &str, item: &Item) -> Option<RestoreRow> {
        Some(self.restores.get(name)?.row(item, self.language))
    }
}
