//! "Choose what to back up…": the choice as it is being made, the name patterns, and the
//! totals and the names that can't be stored, found on a worker thread. See issues 82 and 86-89. The tree's rows are asked
//! for as the window shows them, with [`App::choose_children`] and [`App::choose_row`].

use std::path::PathBuf;
use std::sync::Arc;

use crate::choose_screen::{
    Choice, Entry, PatternProblem, Row, Totals, children, home_entry, pattern_problem_text,
    totals_text,
};
use crate::language::Language;
use crate::names_screen::{NamesShown, chosen_names};
use crate::ports::Ports;
use crate::scan::{Destination, Skipped, scan};
use crate::text::Text;
use crate::work::{Job, Polled};

use super::App;

/// Something the user did in "Choose what to back up…".
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChooseEvent {
    /// The tick box of this row was clicked.
    Toggle(Entry),
    ShowHidden(bool),
    /// The text in the pattern field.
    Pattern(String),
    /// Add the pattern in the field.
    AddPattern,
    RemovePattern(String),
}

/// "Choose what to back up…", as it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct ChooseView {
    pub heading: String,
    pub intro: &'static str,
    pub show_hidden_label: &'static str,
    pub show_hidden: bool,
    /// The root of the tree.
    pub home: Entry,
    /// Goes up whenever the choice changes, so that the rows in view are shown again.
    pub revision: u64,
    pub patterns_heading: &'static str,
    pub patterns_detail: &'static str,
    pub patterns: Vec<String>,
    pub remove: &'static str,
    pub pattern: String,
    pub add: &'static str,
    pub pattern_problem: Option<&'static str>,
    /// The totals are being counted, or the names looked through.
    pub counting: bool,
    pub totals: String,
    /// The choice is more than the free space on the medium.
    pub too_big: Option<String>,
    /// The chosen files and folders whose names the medium can't store, if there are any.
    pub names: Option<NamesShown>,
    pub show_skipped: &'static str,
    pub show_skipped_tooltip: &'static str,
    pub done: &'static str,
    pub done_tooltip: &'static str,
    pub cancel: &'static str,
    pub cancel_tooltip: &'static str,
}

/// The medium that is being set up.
pub(super) struct Target {
    pub root: PathBuf,
    /// The folder for this account, relative to the root.
    pub account: PathBuf,
}

/// The choice being made, from opening the screen until Done or Cancel.
pub(super) struct ChooseModel {
    ports: Arc<Ports>,
    home: PathBuf,
    /// The choice when it opened, to tell whether it changed.
    original: Choice,
    choice: Choice,
    target: Arc<Target>,
    free: Option<u64>,
    show_hidden: bool,
    pattern: String,
    pattern_problem: Option<PatternProblem>,
    counting: Option<Job<Option<Totals>>>,
    totals: Option<Totals>,
    /// Looking for names that can't be stored, which starts once the totals are counted.
    checking: Option<Job<Option<Vec<Skipped>>>>,
    /// The names found last. They stay while a new choice is looked through, so that the list
    /// doesn't come and go at each click.
    names: Vec<Skipped>,
    revision: u64,
}

impl ChooseModel {
    pub(super) fn new(ports: Arc<Ports>, choice: Choice, target: Target) -> Self {
        let mut model = Self {
            home: ports.locations.home_folder(),
            original: choice.clone(),
            choice,
            free: ports.files.free_space(&target.root).ok(),
            target: Arc::new(target),
            show_hidden: false,
            pattern: String::new(),
            pattern_problem: None,
            counting: None,
            totals: None,
            checking: None,
            names: Vec::new(),
            revision: 0,
            ports,
        };
        model.recount();
        model
    }

    /// The choice as it stands.
    pub(super) fn choice(&self) -> &Choice {
        &self.choice
    }

    /// The names found last that can't be stored.
    pub(super) fn names(&self) -> &[Skipped] {
        &self.names
    }

    /// Whether the choice differs from what it was when the screen opened.
    pub(super) fn changed(&self) -> bool {
        self.choice != self.original
    }

    pub(super) fn event(&mut self, event: ChooseEvent) {
        match event {
            ChooseEvent::Toggle(entry) => {
                self.choice.toggle(&*self.ports.files, &self.home, &entry);
                self.choice_changed();
            }
            ChooseEvent::ShowHidden(show) => self.show_hidden = show,
            // A message about the last pattern tried goes once the field changes.
            ChooseEvent::Pattern(text) => {
                if text != self.pattern {
                    self.pattern = text;
                    self.pattern_problem = None;
                }
            }
            ChooseEvent::AddPattern => match self.choice.add_pattern(&self.pattern) {
                Ok(()) => {
                    self.pattern.clear();
                    self.pattern_problem = None;
                    self.choice_changed();
                }
                Err(problem) => self.pattern_problem = Some(problem),
            },
            ChooseEvent::RemovePattern(pattern) => {
                self.choice.remove_pattern(&pattern);
                self.choice_changed();
            }
        }
    }

    fn choice_changed(&mut self) {
        self.revision += 1;
        self.recount();
    }

    /// Counts the totals and looks for names again, stopping what is going on.
    fn recount(&mut self) {
        self.stop();
        self.totals = None;
        let choice = self.choice.clone();
        let home = self.home.clone();
        let ports = Arc::clone(&self.ports);
        self.counting = Some(Job::start(move |cancel| {
            choice.count(&*ports.files, &home, cancel)
        }));
    }

    /// Looks for names that can't be stored, by the same search as a backup's.
    fn check_names(&mut self) {
        let selection = self.choice.selection(&self.home);
        let target = Arc::clone(&self.target);
        let ports = Arc::clone(&self.ports);
        self.checking = Some(Job::start(move |cancel| {
            let destination = Destination {
                medium: None,
                root: target.root.clone(),
                account: target.account.clone(),
            };
            let found = scan(&*ports.files, &selection, &destination, cancel)?;
            Some(found.names())
        }));
    }

    /// Stops counting and looking for names, when the choice changes or the screen is left.
    pub(super) fn stop(&mut self) {
        if let Some(checking) = self.checking.take() {
            checking.cancel();
        }
        if let Some(counting) = self.counting.take() {
            counting.cancel();
        }
    }

    /// Takes the totals once they are counted, and then the names once they are found. Says
    /// whether anything came.
    pub(super) fn poll(&mut self) -> bool {
        if let Some(checking) = &self.checking {
            let names = match checking.poll() {
                Polled::Running => return false,
                Polled::Done(names) => names,
                Polled::Lost => None,
            };
            self.checking = None;
            self.names = names.unwrap_or_default();
            return true;
        }
        let Some(counting) = &self.counting else {
            return false;
        };
        let totals = match counting.poll() {
            Polled::Running => return false,
            Polled::Done(totals) => totals,
            // It can only fail by panicking, which has been reported already.
            Polled::Lost => None,
        };
        self.counting = None;
        self.totals = totals;
        self.check_names();
        true
    }

    /// What is in the folder `entry`. A folder that can't be read shows as empty.
    pub(super) fn children(&self, entry: &Entry) -> Vec<Entry> {
        children(
            &*self.ports.files,
            &self.home,
            &entry.relative,
            self.show_hidden,
            &self.choice,
        )
        .unwrap_or_default()
    }

    pub(super) fn row(&self, entry: &Entry, language: Language) -> Row {
        self.choice
            .row(&*self.ports.files, &self.home, entry, language)
    }

    pub(super) fn view(&self, user: &str, language: Language) -> ChooseView {
        let (totals, too_big) = totals_text(self.totals, self.free, language);
        ChooseView {
            heading: Text::ChooseHeading.fill(language, &[("user", user)]),
            intro: Text::ChooseIntro.get(language),
            show_hidden_label: Text::ChooseShowHidden.get(language),
            show_hidden: self.show_hidden,
            home: home_entry(language),
            revision: self.revision,
            patterns_heading: Text::ChoosePatternsSection.get(language),
            patterns_detail: Text::ChoosePatternsDetail.get(language),
            patterns: self.choice.exclude_patterns.clone(),
            remove: Text::ChoosePatternRemove.get(language),
            pattern: self.pattern.clone(),
            add: Text::ChoosePatternAdd.get(language),
            pattern_problem: self
                .pattern_problem
                .map(|problem| pattern_problem_text(problem, language)),
            counting: self.totals.is_none() || self.checking.is_some(),
            totals,
            too_big,
            show_skipped: Text::ShowSkipped.get(language),
            show_skipped_tooltip: Text::ShowSkippedTooltip.get(language),
            names: chosen_names(&self.names, language),
            done: Text::ChooseDone.get(language),
            done_tooltip: Text::ChooseDoneTooltip.get(language),
            cancel: Text::Cancel.get(language),
            cancel_tooltip: Text::ChooseCancelTooltip.get(language),
        }
    }
}

impl App {
    /// What is in the folder `entry` of the tree in "Choose what to back up…", as it is
    /// opened.
    pub fn choose_children(&self, entry: &Entry) -> Vec<Entry> {
        self.choose_model()
            .map(|choosing| choosing.children(entry))
            .unwrap_or_default()
    }

    /// How the row for `entry` looks in "Choose what to back up…".
    pub fn choose_row(&self, entry: &Entry) -> Option<Row> {
        self.choose_model()
            .map(|choosing| choosing.row(entry, self.language))
    }
}
