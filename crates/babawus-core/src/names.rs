//! Which names can be stored on a medium, and when exFAT sees two names as the same.

use std::ffi::{OsStr, OsString};

use crate::copy::Skip;
use crate::versions::{Format, has_version_folder_form};

/// The system's limit on a full path, in bytes.
pub const MAX_PATH: usize = 4096;

/// The rules a name on a stick must follow (decision 15 under issue 200).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameRules {
    /// Names Windows can read: valid Unicode, without its invalid characters, a dot or space at
    /// the end, or its reserved names. exFAT sticks always follow these.
    WindowsSafe,
    /// Any name the file system takes, which an Ext4 stick allows when its setting says so.
    Any,
}

impl NameRules {
    /// The rules for a stick with `format`, where `allow_any_names` is its setting.
    pub fn of(format: Format, allow_any_names: bool) -> Self {
        match format {
            Format::Ext4 if allow_any_names => Self::Any,
            _ => Self::WindowsSafe,
        }
    }
}

/// Why the source file or folder `name` can't be stored on a stick under `rules`, if so.
pub fn name_problem(name: &OsStr, rules: NameRules) -> Option<Skip> {
    if has_version_folder_form(name) {
        return Some(Skip::VersionFolderForm);
    }
    if rules == NameRules::Any {
        return None;
    }
    let Some(name) = name.to_str() else {
        return Some(Skip::NameNotUtf8);
    };
    if name.chars().any(is_invalid_on_windows) {
        return Some(Skip::NameInvalidChars);
    }
    if name.ends_with(['.', ' ']) {
        return Some(Skip::NameTrailingDot);
    }
    is_reserved_on_windows(name).then_some(Skip::NameReserved)
}

fn is_invalid_on_windows(character: char) -> bool {
    character < ' ' || "\"*:<>?\\|".contains(character)
}

/// Whether Windows keeps `name` for a device: `CON`, `PRN`, `AUX`, `NUL`, or `COM` or `LPT` with
/// a digit, in any case, alone or before an extension, and with spaces before the dot.
fn is_reserved_on_windows(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    let upper = stem.to_ascii_uppercase();
    if ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str()) {
        return true;
    }
    let mut characters = upper.chars();
    let prefix: String = characters.by_ref().take(3).collect();
    let digit = characters.as_str();
    (prefix == "COM" || prefix == "LPT")
        && digit.chars().count() == 1
        && digit
            .chars()
            .all(|digit| digit.is_ascii_digit() || "¹²³".contains(digit))
}

/// A form of `name` that is the same for all names that exFAT treats as the same.
///
/// exFAT compares names using a table of upper-case letters stored on the medium. This covers
/// every pair in the table `mkfs.exfat` writes, which `tests/exfat_case.rs` checks. It also folds
/// some pairs that the table doesn't, such as `ı` and `I`. That can only report a clash where
/// there is none, which is visible and safe, while the opposite could mix up two files.
pub fn fold(name: &str) -> String {
    name.chars().map(fold_char).collect()
}

fn fold_char(character: char) -> char {
    let code = u32::from(character);
    // Greek letters with a subscript iota, which Unicode upper-cases to two letters.
    let greek = match code {
        0x1F80..=0x1F87 | 0x1F90..=0x1F97 | 0x1FA0..=0x1FA7 => Some(code + 8),
        0x1FB3 | 0x1FC3 | 0x1FF3 => Some(code + 9),
        _ => None,
    };
    if let Some(upper) = greek.and_then(char::from_u32) {
        return upper;
    }
    let mut upper = character.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(upper), None) => upper,
        _ => character,
    }
}

/// The file name made of `bytes`, as names are read with `as_encoded_bytes()`. On Unix a name is
/// any bytes, which an Ext4 stick that allows any name can hold; elsewhere it must be text.
pub fn name_from_bytes(bytes: Vec<u8>) -> OsString {
    #[cfg(unix)]
    {
        std::os::unix::ffi::OsStringExt::from_vec(bytes)
    }
    #[cfg(not(unix))]
    {
        String::from_utf8_lossy(&bytes).into_owned().into()
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    use super::*;

    use NameRules::{Any, WindowsSafe};

    fn problem(name: &str, rules: NameRules) -> Option<Skip> {
        name_problem(OsStr::new(name), rules)
    }

    #[test]
    fn exfat_always_follows_the_windows_rules() {
        assert_eq!(NameRules::of(Format::ExFat, false), WindowsSafe);
        assert_eq!(NameRules::of(Format::ExFat, true), WindowsSafe);
        assert_eq!(NameRules::of(Format::Ext4, false), WindowsSafe);
        assert_eq!(NameRules::of(Format::Ext4, true), Any);
    }

    #[test]
    fn ordinary_names_are_fine() {
        for name in [
            "report.pdf",
            "a b",
            " lead",
            "[x]",
            "😀",
            "del\u{7f}",
            "..x",
            "console",
            "CONS.txt",
            "COM",
            "COM10",
            "LPT1x",
            "my CON",
            "x.CON",
        ] {
            assert_eq!(problem(name, WindowsSafe), None, "{name}");
        }
    }

    #[test]
    fn the_windows_rules_refuse_its_invalid_characters() {
        for name in [
            "a\"b", "a*b", "a:b", "a<b", "a>b", "a?b", "a\\b", "a|b", "a\tb", "a\u{1}b",
        ] {
            assert_eq!(
                problem(name, WindowsSafe),
                Some(Skip::NameInvalidChars),
                "{name}"
            );
            assert_eq!(problem(name, Any), None, "{name}");
        }
    }

    #[test]
    fn the_windows_rules_refuse_a_dot_or_space_at_the_end() {
        for name in ["name.", "name..", "name ", "name. "] {
            assert_eq!(
                problem(name, WindowsSafe),
                Some(Skip::NameTrailingDot),
                "{name}"
            );
            assert_eq!(problem(name, Any), None, "{name}");
        }
    }

    #[test]
    fn the_windows_rules_refuse_its_reserved_names() {
        for name in [
            "CON",
            "con",
            "Prn",
            "AUX",
            "nul",
            "COM0",
            "com9",
            "LPT1",
            "lpt0",
            "COM¹",
            "LPT³",
            "NUL.txt",
            "con.tar.gz",
            "AUX .txt",
        ] {
            assert_eq!(
                problem(name, WindowsSafe),
                Some(Skip::NameReserved),
                "{name}"
            );
            assert_eq!(problem(name, Any), None, "{name}");
        }
    }

    #[test]
    fn the_windows_rules_refuse_a_name_that_is_not_utf8() {
        let name = OsString::from_vec(b"caf\xe9".to_vec());

        assert_eq!(name_problem(&name, WindowsSafe), Some(Skip::NameNotUtf8));
        assert_eq!(name_problem(&name, Any), None);
    }

    #[test]
    fn both_refuse_the_form_of_a_version_folder() {
        for rules in [WindowsSafe, Any] {
            assert_eq!(problem("report[]pdf", rules), Some(Skip::VersionFolderForm));
        }
    }

    #[test]
    fn folding_ignores_case() {
        assert_eq!(fold("Report.PDF"), fold("report.pdf"));
        assert_eq!(fold("ÉCOLE"), fold("école"));
        assert_ne!(fold("report"), fold("reports"));
    }

    #[test]
    fn folding_does_not_expand_letters() {
        assert_ne!(fold("ß"), fold("SS"));
        assert_ne!(fold("ﬁ"), fold("FI"));
    }

    #[test]
    fn folding_covers_greek_letters_with_a_subscript_iota() {
        assert_eq!(fold("ᾀ"), fold("ᾈ"));
        assert_eq!(fold("ᾳ"), fold("ᾼ"));
    }
}
