//! Files that Babawus writes only for the user to read, in their text editor: a copy of a stick's
//! log, and the list of skipped files.

use std::path::{Path, PathBuf};

use crate::error;
use crate::fs::FileSystem;

/// Writes `contents` to a file in the folder `to` on this computer, named after what it is,
/// `kind`, and the medium's `label`. It is write-protected, so that nobody changes it in the
/// belief that it matters, and replaces the one before. Gives where it is.
pub(crate) fn write_to_read(
    files: &dyn FileSystem,
    to: &Path,
    kind: &str,
    label: &str,
    contents: &[u8],
) -> error::Result<PathBuf> {
    // Another system can have given the stick any label.
    let label: String = label
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    let copy = to.join(format!("babawus-{kind}-{label}.txt"));
    match files.remove_file(&copy) {
        Err(error) if error.kind() != error::Kind::NotFound => return Err(error),
        _ => {}
    }
    let mut file = files.create_new(&copy)?;
    file.write_all(contents)?;
    file.set_read_only()?;
    Ok(copy)
}
