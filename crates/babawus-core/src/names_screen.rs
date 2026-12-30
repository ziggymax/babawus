//! How names that can't be stored on a medium are shown, before a backup and while choosing what
//! to back up. See "Names that cannot
//! be stored" in Requirements.md. The UI only puts these texts on the screen.

use std::path::Path;

use crate::backup_screen::number;
use crate::language::Language;
use crate::scan::Skipped;
use crate::text::Text;
use crate::verdict_screen::{files_text, skip_text};

/// How many names are shown. The rest are only counted.
pub const MOST_NAMES: usize = 10;

/// The names that can't be stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamesShown {
    /// For example "3 files and folders have names this stick can't store".
    pub title: String,
    /// What happens to them, and what to do about it.
    pub detail: String,
    pub names: Vec<NameShown>,
    /// For example "…and 12 more", if there are more than are shown.
    pub more: Option<String>,
}

/// A file or folder whose name can't be stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameShown {
    /// The full path in quotes, so that a space at its end shows, and for a folder how many
    /// files are in it.
    pub path: String,
    /// Why, with the number to look up in Help.
    pub reason: String,
}

/// What to show before a backup for `names`, which are files and folders in the home folder
/// `home`.
pub fn names_screen(names: &[Skipped], home: &Path, language: Language) -> NamesShown {
    let details = [Text::NamesDetailOne, Text::NamesDetail];
    names_shown(names, details, home, language)
}

/// What to show for `names` in "Choose what to back up…", if there are any.
pub fn chosen_names(names: &[Skipped], home: &Path, language: Language) -> Option<NamesShown> {
    let details = [Text::ChooseNamesDetailOne, Text::ChooseNamesDetail];
    (!names.is_empty()).then(|| names_shown(names, details, home, language))
}

/// `details` says what to do about one name, and about more.
fn names_shown(
    names: &[Skipped],
    [detail_one, detail]: [Text; 2],
    home: &Path,
    language: Language,
) -> NamesShown {
    let (title, detail) = if names.len() == 1 {
        let title = Text::NamesTitleOne.get(language).to_owned();
        (title, detail_one)
    } else {
        let count = number(names.len() as u64, language);
        let title = Text::NamesTitle.fill(language, &[("names", &count)]);
        (title, detail)
    };
    let left = names.len().saturating_sub(MOST_NAMES);
    NamesShown {
        title,
        detail: detail.get(language).to_owned(),
        names: names
            .iter()
            .take(MOST_NAMES)
            .map(|name| shown(name, home, language))
            .collect(),
        more: (left > 0).then(|| {
            let count = number(left as u64, language);
            Text::NamesMore.fill(language, &[("names", &count)])
        }),
    }
}

fn shown(name: &Skipped, home: &Path, language: Language) -> NameShown {
    let path = printable(&home.join(&name.relative));
    let path = if name.folder {
        let files = files_text(name.files, language);
        Text::NamesFolder.fill(language, &[("files", &files), ("path", &path)])
    } else {
        Text::NamesFile.fill(language, &[("path", &path)])
    };
    NameShown {
        path,
        reason: skip_text(name.reason).get(language).to_owned(),
    }
}

/// `path` on one line, with "�" for what can't be shown: control characters, such as a line
/// break, and bytes that aren't text.
pub(crate) fn printable(path: &Path) -> String {
    path.to_string_lossy().replace(char::is_control, "\u{fffd}")
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    use std::path::PathBuf;

    use super::*;
    use crate::copy::Skip;

    fn name(relative: impl Into<PathBuf>, reason: Skip) -> Skipped {
        Skipped {
            relative: relative.into(),
            reason,
            files: 1,
            folder: false,
        }
    }

    fn english(names: &[Skipped]) -> NamesShown {
        names_screen(
            names,
            Path::new("/home/usera"),
            crate::language::testing::english(),
        )
    }

    #[test]
    fn one_name_has_its_full_path_and_reason() {
        let shown = english(&[name("Documents/a: b.txt", Skip::NameInvalidChars)]);

        assert_eq!(
            shown.title,
            "1 file or folder has a name this stick can't store"
        );
        assert_eq!(
            shown.names,
            [NameShown {
                path: "“/home/usera/Documents/a: b.txt”".to_owned(),
                reason: "Name has characters this stick can't store #25".to_owned(),
            }]
        );
        assert!(shown.detail.starts_with("It won't"), "{}", shown.detail);
        assert_eq!(shown.more, None);
    }

    #[test]
    fn a_folder_is_one_name_with_its_files() {
        for (files, text) in [(0, "0 files"), (1, "1 file"), (1204, "1,204 files")] {
            let mut folder = name("Live.", Skip::NameTrailingDot);
            folder.folder = true;
            folder.files = files;

            let shown = english(&[folder]);

            assert_eq!(
                shown.names[0].path,
                format!("“/home/usera/Live.” (folder, {text})")
            );
        }
    }

    #[test]
    fn only_the_first_ten_are_shown() {
        let names: Vec<Skipped> = (0..12)
            .map(|each| name(format!("{each}?"), Skip::NameInvalidChars))
            .collect();

        let ten = english(&names[..10]);
        assert_eq!((ten.names.len(), ten.more), (10, None));

        let twelve = english(&names);
        assert_eq!(
            twelve.title,
            "12 files and folders have names this stick can't store"
        );
        assert!(twelve.detail.starts_with("They won't"), "{}", twelve.detail);
        assert_eq!(twelve.names.len(), 10);
        assert_eq!(twelve.names[9].path, "“/home/usera/9?”");
        assert_eq!(twelve.more.as_deref(), Some("…and 2 more"));
    }

    #[test]
    fn while_choosing_the_advice_is_to_rename_or_untick() {
        let language = crate::language::testing::english();
        let home = Path::new("/home/usera");
        let names = [
            name("a?", Skip::NameInvalidChars),
            name("b?", Skip::NameInvalidChars),
        ];
        let detail = |names| chosen_names(names, home, language).map(|shown| shown.detail);

        assert_eq!(detail(&[]), None);
        let one = detail(&names[..1]).unwrap();
        assert!(one.contains("untick it"), "{one}");
        let two = detail(&names).unwrap();
        assert!(two.contains("untick them"), "{two}");
    }

    #[test]
    fn a_name_that_cannot_be_shown_stays_on_one_line() {
        let odd = OsString::from_vec(b"caf\xe9\n{files}.txt".to_vec());

        let shown = english(&[name(odd, Skip::NameNotUtf8)]);

        assert_eq!(
            shown.names[0].path,
            "“/home/usera/caf\u{fffd}\u{fffd}{files}.txt”"
        );
    }
}
