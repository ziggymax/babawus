//! The list of skipped files that "Show skipped files" opens in the text editor: every one of
//! them, by reason. See "Show the skipped files" in Requirements.md.

use std::path::Path;

use crate::language::Language;
use crate::scan::Skipped;
use crate::text::Text;
use crate::time::ClockTime;
use crate::verdict_screen::{files_text, skip_text};

/// How many files `skipped` is. A folder that was skipped as a whole counts its files, and at
/// least one.
fn files(skipped: &[&Skipped]) -> u64 {
    skipped.iter().map(|each| each.files.max(1)).sum()
}

/// For example "Skipped: 3 files", or nothing if there are none.
pub(crate) fn skipped_count(skipped: &[Skipped], language: Language) -> Option<String> {
    let all: Vec<&Skipped> = skipped.iter().collect();
    let files = files_text(files(&all), language);
    (!all.is_empty()).then(|| Text::HistorySkipped.fill(language, &[("files", &files)]))
}

/// The whole list of `skipped`, which are in the home folder `home`, for the medium `label` at
/// the time `then`. The reasons come in the order they first came up.
pub(crate) fn skipped_list(
    skipped: &[Skipped],
    label: &str,
    then: ClockTime,
    home: &Path,
    language: Language,
) -> String {
    let mut groups: Vec<(Text, Vec<&Skipped>)> = Vec::new();
    for each in skipped {
        let reason = skip_text(each.reason);
        match groups.iter_mut().find(|(other, _)| *other == reason) {
            Some((_, members)) => members.push(each),
            None => groups.push((reason, vec![each])),
        }
    }
    let (date, time) = (then.date_text(), then.time_text());
    let title = Text::SkippedListTitle.fill(
        language,
        &[("date", &date), ("time", &time), ("label", label)],
    );
    let count = skipped_count(skipped, language).unwrap_or_default();
    let help = Text::SkippedListHelp.get(language);
    let mut list = format!("{title}\n{count}\n{help}\n");
    for (reason, members) in groups {
        let files = files_text(files(&members), language);
        let text = reason.without_number(language);
        let line = Text::SkippedGroup.fill(language, &[("reason", text), ("files", &files)]);
        list.push_str(&format!("\n{line}"));
        // The number ends the line rather than the reason (issue 153).
        if let Some(number) = reason.number() {
            list.push_str(&format!(" #{number}"));
        }
        list.push('\n');
        for member in members {
            list.push_str(&format!("    {}\n", path_text(member, home, language)));
        }
    }
    list
}

/// The full path in quotes, so that a space at its end shows, and for a folder how many files are
/// in it, if that is known: one that couldn't be read or written was not looked through.
fn path_text(skipped: &Skipped, home: &Path, language: Language) -> String {
    let path = printable(&home.join(&skipped.relative));
    let (text, files) = if !skipped.folder {
        (Text::SkippedFile, String::new())
    } else if skipped.files > 0 || skipped.reason.is_name() {
        (
            Text::SkippedFolderFiles,
            files_text(skipped.files, language),
        )
    } else {
        (Text::SkippedFolder, String::new())
    };
    // The path comes last, because it can hold anything, such as "{files}".
    text.fill(language, &[("files", &files), ("path", &path)])
}

/// `path` on one line, with "�" for what can't be shown: control characters, such as a line
/// break, and bytes that aren't text.
fn printable(path: &Path) -> String {
    path.to_string_lossy().replace(char::is_control, "\u{fffd}")
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    use std::path::PathBuf;

    use super::*;
    use crate::copy::Skip;

    fn file(relative: impl Into<PathBuf>, reason: Skip) -> Skipped {
        Skipped {
            relative: relative.into(),
            reason,
            files: 1,
            folder: false,
        }
    }

    fn folder(relative: &str, reason: Skip, files: u64) -> Skipped {
        Skipped {
            files,
            folder: true,
            ..file(relative, reason)
        }
    }

    fn english(skipped: &[Skipped]) -> String {
        let then = ClockTime {
            year: 2027,
            month: 1,
            day: 2,
            hour: 8,
            minute: 5,
            second: 9,
        };
        let home = Path::new("/home/usera");
        let language = crate::language::testing::english();
        skipped_list(skipped, "BACKUP-A", then, home, language)
    }

    /// The line for `skipped` alone.
    fn line(skipped: Skipped) -> String {
        let list = english(&[skipped]);
        list.lines().last().unwrap().trim_start().to_owned()
    }

    #[test]
    fn every_skipped_file_is_listed_under_its_reason() {
        let list = english(&[
            file("Documents/a.txt", Skip::Unreadable),
            file("b:c.txt", Skip::NameInvalidChars),
            folder("Private", Skip::Unreadable, 0),
            folder("Live?", Skip::NameInvalidChars, 1204),
        ]);

        assert_eq!(
            list,
            "Skipped files: BACKUP-A, 2027-01-02, 08:05:09\n\
             Skipped: 1,207 files\n\
             Look up a reason's number in Help to see what to do about it.\n\
             \n\
             Couldn't be read: 2 files #19\n    \
             “/home/usera/Documents/a.txt”\n    \
             “/home/usera/Private” (folder)\n\
             \n\
             Name has characters this stick can't store: 1,205 files #25\n    \
             “/home/usera/b:c.txt”\n    \
             “/home/usera/Live?” (folder, 1,204 files)\n"
        );
    }

    #[test]
    fn none_of_many_is_left_out() {
        let many: Vec<Skipped> = (0..5000)
            .map(|each| file(format!("{each}?"), Skip::NameInvalidChars))
            .collect();
        let list = english(&many);
        assert_eq!(list.matches("    “").count(), 5000);
        assert!(list.contains(": 5,000 files #25\n"));
    }

    #[test]
    fn an_empty_folder_with_a_bad_name_has_no_files() {
        assert_eq!(
            line(folder("Live.", Skip::NameTrailingDot, 0)),
            "“/home/usera/Live.” (folder, 0 files)"
        );
    }

    #[test]
    fn what_cannot_be_shown_is_replaced() {
        let path = OsString::from_vec(b"a\nb\xff{files}".to_vec());
        assert_eq!(
            line(file(path, Skip::NameNotUtf8)),
            "“/home/usera/a\u{fffd}b\u{fffd}{files}”"
        );
    }
}
