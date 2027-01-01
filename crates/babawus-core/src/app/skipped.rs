//! "Show skipped files", wherever files were or will be skipped: the whole list, opened in the
//! text editor. See "Show the skipped files" in Requirements.md.

use std::sync::Arc;
use std::time::SystemTime;

use crate::scan::Skipped;
use crate::skipped_list::skipped_list;
use crate::text_copy::write_to_read;
use crate::work::{Job, Polled};

use super::{App, Asking, Effect, Showing};

impl App {
    /// The skipped files that the screen tells of, with the medium's label and the time they are
    /// from.
    fn skipped(&self) -> Option<(&str, SystemTime, &[Skipped])> {
        let now = self.ports.clock.now();
        let (label, then, skipped) = match &self.showing {
            Showing::Backup(backup) => {
                let (then, skipped) = backup.skipped(now);
                (&backup.label, then, skipped)
            }
            Showing::Setup(setup) => (&setup.label, now, setup.choosing.as_ref()?.names()),
            _ => return None,
        };
        (!skipped.is_empty()).then_some((label.as_str(), then, skipped))
    }

    /// Writes the list of skipped files on a worker thread, and then has the GUI open it.
    pub(super) fn show_skipped(&mut self) {
        if self.listing_skipped.is_some() {
            return;
        }
        let Some((label, then, skipped)) = self.skipped() else {
            return;
        };
        let (label, skipped) = (label.to_owned(), skipped.to_vec());
        let then = self.local(then);
        let language = self.language;
        let ports = Arc::clone(&self.ports);
        self.listing_skipped = Some(Job::start(move |_| {
            let home = ports.locations.home_folder();
            let list = skipped_list(&skipped, &label, then, &home, language);
            write_to_read(
                &*ports.files,
                &ports.locations.temporary_folder(),
                "skipped",
                &label,
                list.as_bytes(),
            )
        }));
    }

    /// Has the GUI open the list once it is written.
    pub(super) fn poll_skipped(&mut self) -> bool {
        let Some(listing) = &self.listing_skipped else {
            return false;
        };
        match listing.poll() {
            Polled::Running => return false,
            Polled::Done(Ok(list)) => self.effects.push(Effect::OpenSkipped(list)),
            Polled::Done(Err(error)) => {
                error.report("could not write the list of skipped files");
                self.ask(Asking::SkippedNotOpened);
            }
            // It can only fail by panicking, which has been reported already.
            Polled::Lost => self.ask(Asking::SkippedNotOpened),
        }
        self.listing_skipped = None;
        true
    }
}
