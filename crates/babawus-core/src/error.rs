//! The domain errors that every port returns (R-9).
//!
//! The platform crate turns the operating system's errors into an [`Error`]: a [`Kind`] that
//! the core decides on, and the system's own text as a detail. The detail is only written to
//! stderr, with what was being done, and never reaches the screen or the stick: [`Error`] has
//! no `Display`, so that it can't be put into a message by mistake. What the user sees comes
//! from the kind, in their language.

use std::fmt;

use crate::language::Language;
use crate::text::Text;

/// What went wrong, the same on every platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// The file or folder isn't there, or a folder on its way isn't one.
    NotFound,
    /// Something is already there by that name.
    AlreadyExists,
    /// The system doesn't allow it.
    NoPermission,
    /// The medium or disk is full.
    NoSpace,
    /// The file system can only be read.
    ReadOnly,
    /// The medium has gone, for example because it was pulled out.
    Gone,
    /// Another program is using it.
    Busy,
    /// The system or file system can't do it.
    NotSupported,
    /// Anything else.
    Failed,
}

impl Kind {
    /// What the kind means for the user, as the end of a sentence such as "The setup couldn't
    /// be saved: …".
    pub fn text(self) -> Text {
        match self {
            Kind::NotFound => Text::ErrorNotFound,
            Kind::AlreadyExists => Text::ErrorAlreadyExists,
            Kind::NoPermission => Text::ErrorNoPermission,
            Kind::NoSpace => Text::ErrorNoSpace,
            Kind::ReadOnly => Text::ErrorReadOnly,
            Kind::Gone => Text::ErrorGone,
            Kind::Busy => Text::ErrorBusy,
            Kind::NotSupported => Text::ErrorNotSupported,
            Kind::Failed => Text::ErrorFailed,
        }
    }

    /// [`text`](Self::text) in `language`.
    pub fn describe(self, language: Language) -> &'static str {
        self.text().get(language)
    }
}

/// A domain error: its kind, and the operating system's own text.
#[derive(Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    detail: String,
}

impl Error {
    pub fn new(kind: Kind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }

    /// An error of `kind` with no more to say, as the fakes and the core itself make them.
    pub fn of(kind: Kind) -> Self {
        Self::new(kind, String::new())
    }

    /// A [`Kind::Failed`] error, with `detail` as its text.
    pub fn failed(detail: impl fmt::Display) -> Self {
        Self::new(Kind::Failed, detail.to_string())
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The operating system's own text, only for stderr.
    pub fn detail(&self) -> &str {
        &self.detail
    }

    /// Writes the error to stderr, after what was being done, such as "could not save the
    /// setup of BACKUP-A".
    pub fn report(&self, doing: &str) {
        eprintln!("Babawus {doing}: {self:?}");
    }
}

impl From<Kind> for Error {
    fn from(kind: Kind) -> Self {
        Self::of(kind)
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.detail.is_empty() {
            write!(formatter, "{:?}", self.kind)
        } else {
            write!(formatter, "{:?} ({})", self.kind, self.detail)
        }
    }
}

/// The result of a call to a port.
pub type Result<T> = std::result::Result<T, Error>;
