//! Sticks on Windows: a placeholder that can't connect, so none of its methods can be called.
//! See the crate root.

use babawus_core::error;
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use super::unsupported;
use babawus_core::media::{Drive, Snapshot};
use babawus_core::ports::{Changed, EjectError, Ejected, FormatError, Sticks};

pub struct RealSticks {
    never: Infallible,
}

impl RealSticks {
    pub fn connect() -> error::Result<Self> {
        Err(unsupported())
    }
}

impl Sticks for RealSticks {
    fn snapshot(&self) -> Snapshot {
        match self.never {}
    }

    fn changes(&self) -> Receiver<Changed> {
        match self.never {}
    }

    fn format(&self, _drive: &Drive, _label: &str) -> Result<PathBuf, FormatError> {
        match self.never {}
    }

    fn eject(&self, _drive: &Drive) -> Result<Ejected, EjectError> {
        match self.never {}
    }
}
