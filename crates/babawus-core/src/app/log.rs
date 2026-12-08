//! The log windows: a stick's log, under Advanced, one row per line, with one run highlighted.
//! A window follows changes to the log until it is closed. See "See a stick's log" in
//! Requirements.md and issue 135.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::language::Language;
use crate::log_view::{LogLine, read_log_lines};
use crate::ports::Ports;
use crate::text::Text;
use crate::work::{Job, Polled};

use super::{App, Effect};

/// A change to the log is read after this pause, so that a backup writing many entries in a row
/// doesn't make the window read the log for each of them.
const SETTLE: Duration = Duration::from_millis(300);

/// Something that happened to a log window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogIntent {
    /// The log file changed.
    Changed,
    /// The window was closed.
    Closed,
}

/// A log window, as it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct LogView {
    pub title: String,
    /// The lines, which are shown again when `revision` goes up.
    pub lines: Arc<Vec<LogLine>>,
    pub revision: u64,
    /// Said instead of the lines if the log couldn't be read.
    pub unreadable: Option<&'static str>,
    /// The lines of the run to highlight, in order.
    pub highlighted: Vec<usize>,
    /// Goes up when the highlighted run is to be scrolled to. Otherwise the place is kept.
    pub scroll: u64,
}

/// A log window's state, from opening it until it closes.
pub(super) struct LogModel {
    ports: Arc<Ports>,
    label: String,
    /// The root folder of the stick's file system.
    root: PathBuf,
    run_id: String,
    lines: Arc<Vec<LogLine>>,
    unreadable: bool,
    revision: u64,
    reading: Option<Job<Option<Vec<LogLine>>>>,
    /// The log changed, and is read again at this time.
    read_at: Option<SystemTime>,
    /// The run is scrolled to once it is in the lines.
    scroll_pending: bool,
    scroll: u64,
}

impl LogModel {
    fn new(ports: Arc<Ports>, label: String, root: PathBuf, run_id: String) -> Self {
        let mut model = Self {
            ports,
            label,
            root,
            run_id,
            lines: Arc::default(),
            unreadable: false,
            revision: 0,
            reading: None,
            read_at: None,
            scroll_pending: true,
            scroll: 0,
        };
        model.read();
        model
    }

    /// Reads the log on a worker thread. A read going on is dropped.
    fn read(&mut self) {
        let root = self.root.clone();
        let ports = Arc::clone(&self.ports);
        self.reading = Some(Job::start(move |_| {
            read_log_lines(&*ports.files, &root).ok()
        }));
    }

    /// Highlights the run `run_id` instead, and scrolls to it.
    fn show_run(&mut self, run_id: String) {
        self.run_id = run_id;
        self.scroll_pending = true;
        self.scroll_if_shown();
    }

    fn scroll_if_shown(&mut self) {
        if self.scroll_pending && !self.highlighted().is_empty() {
            self.scroll_pending = false;
            self.scroll += 1;
        }
    }

    fn highlighted(&self) -> Vec<usize> {
        self.lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.run_id.as_deref() == Some(self.run_id.as_str()))
            .map(|(index, _)| index)
            .collect()
    }

    /// Reads the log once it has settled, and takes what was read. Says whether anything
    /// changed.
    fn poll(&mut self) -> bool {
        let now = self.ports.clock.now();
        // A clock that was put back doesn't hold the reading up.
        if let Some(read_at) = self.read_at
            && (now >= read_at || read_at.duration_since(now).is_ok_and(|left| left > SETTLE))
        {
            self.read_at = None;
            self.read();
        }
        let Some(reading) = &self.reading else {
            return false;
        };
        let lines = match reading.poll() {
            Polled::Running => return false,
            Polled::Done(lines) => lines,
            // It can only fail by panicking, which has been reported already.
            Polled::Lost => None,
        };
        self.reading = None;
        self.unreadable = lines.is_none();
        self.lines = Arc::new(lines.unwrap_or_default());
        self.revision += 1;
        self.scroll_if_shown();
        true
    }

    fn changed(&mut self) {
        if self.read_at.is_none() {
            self.read_at = Some(self.ports.clock.now() + SETTLE);
        }
    }

    fn view(&self, language: Language) -> LogView {
        LogView {
            title: Text::LogWindowTitle.fill(language, &[("label", &self.label)]),
            lines: Arc::clone(&self.lines),
            revision: self.revision,
            unreadable: self.unreadable.then(|| Text::LogUnreadable.get(language)),
            highlighted: self.highlighted(),
            scroll: self.scroll,
        }
    }
}

impl App {
    /// Opens the log window of the medium named `name`, whose file system is at `root`, or
    /// brings it to the front, with the run `run_id` highlighted.
    pub(super) fn open_log_window(
        &mut self,
        name: String,
        label: String,
        root: PathBuf,
        run_id: String,
    ) {
        match self.logs.get_mut(&name) {
            Some(log) => log.show_run(run_id),
            None => {
                let log = LogModel::new(Arc::clone(&self.ports), label, root, run_id);
                self.logs.insert(name.clone(), log);
            }
        }
        self.effects.push(Effect::OpenLog(name));
    }

    pub(super) fn log_intent(&mut self, name: String, intent: LogIntent) {
        match intent {
            LogIntent::Changed => {
                if let Some(log) = self.logs.get_mut(&name) {
                    log.changed();
                }
            }
            LogIntent::Closed => {
                self.logs.remove(&name);
            }
        }
    }

    /// The log window of the medium named `name`, as it shows, while it is open.
    pub fn log_view(&self, name: &str) -> Option<LogView> {
        Some(self.logs.get(name)?.view(self.language))
    }

    /// The file whose changes the log window of `name` follows.
    pub fn log_file(&self, name: &str) -> Option<PathBuf> {
        Some(self.logs.get(name)?.root.join(crate::medium::LOG_FILE))
    }

    pub(super) fn poll_logs(&mut self) -> bool {
        let mut changed = false;
        for log in self.logs.values_mut() {
            changed |= log.poll();
        }
        changed
    }

    /// Lets the log windows of media that have gone go, or all of them when Babawus closes.
    pub(super) fn close_logs(&mut self, names: &[String]) {
        for name in names {
            self.logs.remove(name);
        }
    }
}
