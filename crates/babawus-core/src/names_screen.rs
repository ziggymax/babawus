//! What is said about names that can't be stored on a medium, before a backup and while choosing
//! what to back up. See "Names that cannot be stored" in Requirements.md. The names themselves are
//! in the list of skipped files. The UI only puts these texts on the screen.

use crate::backup_screen::number;
use crate::language::Language;
use crate::scan::Skipped;
use crate::text::Text;

/// That there are names that can't be stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamesShown {
    /// For example "3 files and folders have names this stick can't store".
    pub title: String,
    /// What happens to them, and what to do about it.
    pub detail: &'static str,
}

/// What to show before a backup for `names`.
pub fn names_screen(names: &[Skipped], language: Language) -> NamesShown {
    names_shown(names, [Text::NamesDetailOne, Text::NamesDetail], language)
}

/// What to show for `names` in "Choose what to back up…", if there are any.
pub fn chosen_names(names: &[Skipped], language: Language) -> Option<NamesShown> {
    let details = [Text::ChooseNamesDetailOne, Text::ChooseNamesDetail];
    (!names.is_empty()).then(|| names_shown(names, details, language))
}

/// `details` says what to do about one name, and about more.
fn names_shown(
    names: &[Skipped],
    [detail_one, detail]: [Text; 2],
    language: Language,
) -> NamesShown {
    let (title, detail) = if names.len() == 1 {
        (Text::NamesTitleOne.get(language).to_owned(), detail_one)
    } else {
        let count = number(names.len() as u64, language);
        let title = Text::NamesTitle.fill(language, &[("names", &count)]);
        (title, detail)
    };
    NamesShown {
        title,
        detail: detail.get(language),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copy::Skip;
    use crate::language::testing::english;

    fn names(count: usize) -> Vec<Skipped> {
        let name = Skipped {
            relative: "a?".into(),
            reason: Skip::NameInvalidChars,
            files: 1,
            folder: false,
        };
        vec![name; count]
    }

    #[test]
    fn the_names_are_counted_with_what_to_do_about_them() {
        let one = names_screen(&names(1), english());
        assert_eq!(
            one.title,
            "1 file or folder has a name this stick can't store"
        );
        assert!(one.detail.starts_with("It won't"), "{}", one.detail);

        let many = names_screen(&names(1200), english());
        assert_eq!(
            many.title,
            "1,200 files and folders have names this stick can't store"
        );
        assert!(many.detail.starts_with("They won't"), "{}", many.detail);
    }

    #[test]
    fn while_choosing_the_advice_is_to_rename_or_untick() {
        let detail = |count| chosen_names(&names(count), english()).map(|shown| shown.detail);

        assert_eq!(detail(0), None);
        let one = detail(1).unwrap();
        assert!(one.contains("untick it"), "{one}");
        let two = detail(2).unwrap();
        assert!(two.contains("untick them"), "{two}");
    }
}
