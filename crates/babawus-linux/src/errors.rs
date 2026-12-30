//! Linux's errors as the core's domain errors (R-9).

use std::io::{self, ErrorKind};

use babawus_core::error::{Error, Kind};

/// The domain error for `error`, with the system's own text as its detail.
pub(crate) fn domain(error: io::Error) -> Error {
    Error::new(kind_of(&error), error.to_string())
}

/// [`domain`], with what the error is about, such as a path, in front of the system's text.
pub(crate) fn domain_about(error: io::Error, about: impl std::fmt::Display) -> Error {
    Error::new(kind_of(&error), format!("{about}: {error}"))
}

fn kind_of(error: &io::Error) -> Kind {
    if is_medium_gone(error) {
        return Kind::Gone;
    }
    match error.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => Kind::NotFound,
        ErrorKind::AlreadyExists => Kind::AlreadyExists,
        ErrorKind::PermissionDenied => Kind::NoPermission,
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Kind::NoSpace,
        ErrorKind::ReadOnlyFilesystem => Kind::ReadOnly,
        ErrorKind::ResourceBusy => Kind::Busy,
        ErrorKind::Unsupported => Kind::NotSupported,
        _ => Kind::Failed,
    }
}

/// Whether `error` says that the medium has gone, for example because it was pulled out. `EIO`
/// doesn't: a pulled stick gives it, but so does a bad spot on one that is still there, so
/// `RealFs::is_there` tells them apart.
pub(crate) fn is_medium_gone(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(libc::ENODEV | libc::ENXIO))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pulled_out_medium_is_gone() {
        for code in [libc::ENODEV, libc::ENXIO] {
            assert_eq!(
                domain(io::Error::from_raw_os_error(code)).kind(),
                Kind::Gone
            );
        }
    }

    #[test]
    fn each_system_error_has_its_kind() {
        let kinds = [
            (libc::ENOENT, Kind::NotFound),
            (libc::ENOTDIR, Kind::NotFound),
            (libc::EEXIST, Kind::AlreadyExists),
            (libc::EACCES, Kind::NoPermission),
            (libc::EPERM, Kind::NoPermission),
            (libc::ENOSPC, Kind::NoSpace),
            (libc::EDQUOT, Kind::NoSpace),
            (libc::EROFS, Kind::ReadOnly),
            (libc::EBUSY, Kind::Busy),
            (libc::EIO, Kind::Failed),
            (libc::EISDIR, Kind::Failed),
            (libc::ENOTEMPTY, Kind::Failed),
        ];
        for (code, kind) in kinds {
            assert_eq!(
                domain(io::Error::from_raw_os_error(code)).kind(),
                kind,
                "{code}"
            );
        }
    }

    #[test]
    fn the_detail_is_the_system_text_after_what_it_is_about() {
        let error = domain_about(io::Error::from_raw_os_error(libc::ENOENT), "/x");
        assert!(error.detail().starts_with("/x: "));
    }
}
