use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use super::*;
use crate::fs::fake::FakeFs;
use crate::log::{last_backup, read_runs};
use crate::medium::LOG_FILE;
use crate::ports::fake::UTC;

const ID: &str = "0123456789abcdef0123456789abcdef";
const OTHER_ID: &str = "fedcba9876543210fedcba9876543210";

fn root() -> PathBuf {
    PathBuf::from("/medium")
}

/// 2026-11-13 11:43:40 UTC.
fn written() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_794_570_220)
}

fn config() -> Config {
    let mut config = Config::new();
    config.add_computer(ID, "mint", "mint", &[]).unwrap();
    config.add_account(ID, "usera").unwrap();
    config
}

fn text_of(config: &Config) -> String {
    config.to_text(&UTC, written())
}

/// The `[babawus]` table as written at [`written`].
fn header_table() -> String {
    header_table_in(FORMAT)
}

/// The `[babawus]` table as written at [`written`], but stating the format `format`.
fn header_table_in(format: u32) -> String {
    format!(
        "[babawus]\nconfig_format = {format}\nconfig_app_version = \"{}\"\n\
         config_update_local = \"{}\"\nconfig_update_utc = \"2026-11-13 11:43:40 UTC\"\n",
        crate::VERSION,
        log_timestamp(&UTC, written())
    )
}

/// An account table with the fields of format 1, and `extra` after them.
fn account_table(extra: &str) -> String {
    format!(
        "[[computer.account]]\nusername = \"usera\"\nolder_versions = 10\nrun_check_days = 7\n\
         selected = [\"Documents\"]\nexclude_patterns = []\nexclude_folders = []\n{extra}"
    )
}

/// A sealed file in the format `format`, with one computer that has the account table `account`.
fn file_in(format: u32, account: &str) -> String {
    sealed(&format!(
        "{}\n[[computer]]\nid = \"{ID}\"\nfolder = \"mint\"\nhostname = \"mint\"\n\n{account}\n",
        header_table_in(format)
    ))
}

/// A file with a correct checksum, whatever its fields say.
fn sealed(fields: &str) -> String {
    let body = format!("{MARKER}{HEADER}{fields}");
    let checksum = checksum(&body);
    format!("{body}{CHECKSUM_PREFIX}{checksum}\n")
}

fn parse_text(text: &str) -> Loaded {
    parse(text.as_bytes())
}

fn account(config: &Config) -> &Account {
    &config.computers[0].accounts[0]
}

fn account_mut(config: &mut Config) -> &mut Account {
    &mut config.computers[0].accounts[0]
}

fn os_names(names: &[&str]) -> Vec<OsString> {
    names.iter().map(OsString::from).collect()
}

#[test]
fn a_written_file_looks_as_the_requirements_describe() {
    let mut config = config();
    let account = account_mut(&mut config);
    account.selected = vec!["Documents".to_owned(), "notes.txt".to_owned()];

    let text = text_of(&config);

    let expected = format!(
        "\
# Babawus configuration
# This file is written by Babawus. Change it with the Advanced functions in Babawus.
# If it is edited by hand, the medium needs attention until it has been saved in Babawus.
{}
[[computer]]
id = \"0123456789abcdef0123456789abcdef\"
folder = \"mint\"
hostname = \"mint\"

[[computer.account]]
username = \"usera\"
older_versions = 10
run_check_days = 7
selected = [\"Documents\", \"notes.txt\"]
exclude_patterns = [\".cache\", \"*.tmp\", \"*~\"]
exclude_folders = [\".local/share/Trash\"]
exclude_files = []

",
        header_table()
    );
    let (body, checksum_line) = text.split_at(expected.len());
    assert_eq!(body, expected);
    assert_eq!(checksum_line.len(), CHECKSUM_PREFIX.len() + 16 + 1);
    assert!(checksum_line.starts_with(CHECKSUM_PREFIX));
    assert!(checksum_line.ends_with('\n'));
}

#[test]
fn the_checksum_is_the_first_16_digits_of_sha256() {
    // Worked out separately, with `sha256sum`.
    assert_eq!(checksum("abc\n"), "edeaaff3f1774ad2");
}

#[test]
fn what_is_written_reads_back_the_same() {
    let mut config = config();
    account_mut(&mut config).older_versions = 99;
    account_mut(&mut config).run_check_days = 365;
    account_mut(&mut config).selected = vec!["Bilder \"gut\"/é.txt".to_owned()];
    account_mut(&mut config).exclude_files = vec!["Bilder/alt.txt".to_owned()];
    config
        .add_computer(OTHER_ID, "mint-2", "Mint", &[])
        .unwrap();

    assert_eq!(parse_text(&text_of(&config)), Loaded::Ready(config));
}

#[test]
fn writing_at_another_time_is_not_a_change() {
    let config = config();
    let later = config.to_text(&UTC, written() + Duration::from_secs(3600));

    assert_ne!(later, text_of(&config));
    assert_eq!(parse_text(&later), Loaded::Ready(config));
}

#[test]
fn a_new_configuration_with_no_computers_reads_back() {
    let config = Config::new();

    assert_eq!(parse_text(&text_of(&config)), Loaded::Ready(config));
}

#[test]
fn a_new_account_keeps_10_older_versions_and_reminds_after_7_days() {
    let config = config();

    assert_eq!(account(&config).older_versions, 10);
    assert_eq!(account(&config).run_check_days, 7);
}

#[test]
fn an_edit_makes_the_file_damaged_but_the_configuration_can_be_checked() {
    let config = config();
    let edited = text_of(&config).replace("older_versions = 10", "older_versions = 11");

    let Loaded::Damaged(Some(found)) = parse_text(&edited) else {
        panic!("the edit went unnoticed");
    };

    assert_eq!(account(&found).older_versions, 11);
}

#[test]
fn an_edit_keeps_what_is_left_out() {
    // The release test edits `older_versions` by hand, and expects the files and folders left
    // out to stay so (T-214).
    let mut config = config();
    let tester = account_mut(&mut config);
    tester.selected = vec!["BabawusTest".to_owned()];
    tester.exclude_folders = vec!["BabawusTest/Letters/old".to_owned()];
    tester.exclude_files = vec!["BabawusTest/Letters/anna.txt".to_owned()];
    let edited = text_of(&config).replace("older_versions = 10", "older_versions = 11");

    let Loaded::Damaged(Some(found)) = parse_text(&edited) else {
        panic!("the edit went unnoticed");
    };

    assert_eq!(account(&found).exclude_folders, ["BabawusTest/Letters/old"]);
    assert_eq!(
        account(&found).exclude_files,
        ["BabawusTest/Letters/anna.txt"]
    );
}

#[test]
fn saving_a_checked_configuration_clears_the_damage() {
    let edited = text_of(&config()).replace("mint\"\nhostname", "mint\"\nhostname ");
    let Loaded::Damaged(Some(found)) = parse_text(&edited) else {
        panic!("the edit went unnoticed");
    };

    assert_eq!(parse_text(&text_of(&found)), Loaded::Ready(found));
}

#[test]
fn the_checksum_may_be_in_upper_case() {
    let config = config();
    let text = text_of(&config);
    let (body, last) = text.rsplit_once(CHECKSUM_PREFIX).unwrap();
    let upper = format!("{body}{CHECKSUM_PREFIX}{}", last.to_uppercase());

    assert_eq!(parse_text(&upper), Loaded::Ready(config));
}

#[test]
fn a_changed_or_missing_checksum_line_is_damage() {
    let config = config();
    let text = text_of(&config);
    let without = text.rsplit_once(CHECKSUM_PREFIX).unwrap().0.to_owned();
    let wrong = format!("{without}{CHECKSUM_PREFIX}0000000000000000\n");
    let no_line_ending = text.strip_suffix('\n').unwrap().to_owned();
    let extra_line = format!("{text}\n");
    let crlf = text.replace('\n', "\r\n");

    for damaged in [without, wrong, no_line_ending, extra_line, crlf] {
        let expected = Loaded::Damaged(Some(config.clone()));
        assert_eq!(parse_text(&damaged), expected, "{damaged}");
    }
}

#[test]
fn a_file_without_the_marker_is_damaged_even_with_a_correct_checksum() {
    let body = header_table();
    let text = format!("{body}{CHECKSUM_PREFIX}{}\n", checksum(&body));

    assert_eq!(parse_text(&text), Loaded::Damaged(Some(Config::new())));
}

#[test]
fn a_file_that_can_not_be_parsed_can_only_be_replaced() {
    let halves = text_of(&config());
    let cut = halves.split_at(halves.len() / 2).0;

    for text in ["", "\n", "not toml", cut, "# Babawus configuration\n"] {
        assert_eq!(parse_text(text), Loaded::Damaged(None), "{text}");
    }
    assert_eq!(parse(b"\xff\xfe"), Loaded::Damaged(None));
}

#[test]
fn a_file_in_the_layout_of_0_1_0_is_damaged_and_can_only_be_replaced() {
    // There were no real users of 0.1.0, so its layout isn't read (issue 136).
    let text = sealed(
        "format = 1\nolder_versions = 10\n\n[[computer]]\nid = \"0123456789abcdef0123456789abcdef\"\n\
         folder = \"mint\"\nhostname = \"mint\"\n\n[[computer.account]]\nusername = \"usera\"\n\
         selected = []\nexclude_patterns = []\nexclude_folders = []\n\n",
    );

    assert_eq!(parse_text(&text), Loaded::Damaged(None));
}

#[test]
fn a_newer_format_is_recognised_whatever_the_rest_of_the_file_holds() {
    for rest in [
        "config_app_version = \"9.0.0\"\n",
        "new_field = \"something\"\n",
        "this isn't even toml\n",
    ] {
        let text = format!("{MARKER}{HEADER}[babawus]\nconfig_format = 4\n{rest}");
        assert_eq!(parse_text(&text), Loaded::NewerFormat, "{rest}");
    }
}

#[test]
fn a_newer_format_needs_the_marker() {
    let text = "[babawus]\nconfig_format = 4\n";

    assert_eq!(parse_text(text), Loaded::Damaged(None));
}

#[test]
fn the_format_is_only_looked_for_in_the_babawus_table() {
    let outside = sealed("config_format = 4\n\n[babawus]\nconfig_format = 3\n");
    let later_table = sealed(&format!(
        "{}\n[[computer]]\nconfig_format = 4\n",
        header_table()
    ));

    assert_eq!(parse_text(&outside), Loaded::Damaged(None));
    assert_eq!(parse_text(&later_table), Loaded::Damaged(None));
}

#[test]
fn a_header_that_breaks_the_rules_makes_the_file_unusable() {
    let good = header_table();
    let cases = [
        (
            "format 0",
            good.replace("config_format = 3", "config_format = 0"),
        ),
        ("no format", good.replace("config_format = 3\n", "")),
        (
            "empty version",
            good.replace(&format!("\"{}\"", crate::VERSION), "\"\""),
        ),
        (
            "unquoted version",
            good.replace(&format!("\"{}\"", crate::VERSION), "0.1"),
        ),
        (
            "local time in another form",
            good.replace(
                &log_timestamp(&UTC, written()),
                "Fri Nov 13 12:43:40 PM CET 2026",
            ),
        ),
        (
            "UTC time in another form",
            good.replace("2026-11-13 11:43:40 UTC", "2026-11-13 11:43:40"),
        ),
        ("unknown field", format!("{good}colour = \"red\"\n")),
        ("a list of tables", good.replace("[babawus]", "[[babawus]]")),
        ("no table", String::new()),
    ];
    for (name, header) in cases {
        assert_eq!(
            parse_text(&sealed(&header)),
            Loaded::Damaged(None),
            "{name}"
        );
    }
}

#[test]
fn values_that_break_the_rules_make_the_file_unusable() {
    let computer = |id: &str, folder: &str| {
        format!("[[computer]]\nid = \"{id}\"\nfolder = \"{folder}\"\nhostname = \"h\"\n")
    };
    let account_with =
        |username: &str, versions: &str, days: &str, patterns: &str, folders: &str| {
            format!(
                "[[computer.account]]\nusername = \"{username}\"\nolder_versions = {versions}\n\
             run_check_days = {days}\nselected = []\n\
             exclude_patterns = {patterns}\nexclude_folders = {folders}\nexclude_files = []\n"
            )
        };
    let account = |username: &str, patterns: &str, folders: &str| {
        account_with(username, "10", "7", patterns, folders)
    };
    let with_files = |files: &str| {
        account("a", "[]", "[]").replace("exclude_files = []", &format!("exclude_files = {files}"))
    };
    let good = computer(ID, "mint");
    let cases = [
        (
            "too few versions",
            format!("{good}{}", account_with("a", "0", "7", "[]", "[]")),
        ),
        (
            "too many versions",
            format!("{good}{}", account_with("a", "100", "7", "[]", "[]")),
        ),
        (
            "no number",
            format!("{good}{}", account_with("a", "\"ten\"", "7", "[]", "[]")),
        ),
        (
            "too many days",
            format!("{good}{}", account_with("a", "10", "366", "[]", "[]")),
        ),
        (
            "negative days",
            format!("{good}{}", account_with("a", "10", "-1", "[]", "[]")),
        ),
        ("bad id", computer("xyz", "mint")),
        ("upper-case id", computer(&ID.to_uppercase(), "mint")),
        ("dots", computer(ID, "..")),
        ("path", computer(ID, "../mint")),
        ("slash", computer(ID, "a/b")),
        ("empty folder", computer(ID, "")),
        ("upper case", computer(ID, "Mint")),
        ("not storable", computer(ID, "a:b")),
        ("version form", computer(ID, "a[]b")),
        ("too long", computer(ID, &"a".repeat(256))),
        ("same id", format!("{good}{}", computer(ID, "other"))),
        (
            "same folder",
            format!("{good}{}", computer(OTHER_ID, "mint")),
        ),
        ("unknown field", format!("{good}colour = \"red\"\n")),
        (
            "user with a path",
            format!("{good}{}", account("../x", "[]", "[]")),
        ),
        (
            "same user in another case",
            format!(
                "{good}{}{}",
                account("anna", "[]", "[]"),
                account("Anna", "[]", "[]")
            ),
        ),
        (
            "pattern with a slash",
            format!("{good}{}", account("a", "[\"a/b\"]", "[]")),
        ),
        (
            "empty pattern",
            format!("{good}{}", account("a", "[\"\"]", "[]")),
        ),
        (
            "empty excluded folder",
            format!("{good}{}", account("a", "[]", "[\"\"]")),
        ),
        (
            "absolute excluded folder",
            format!("{good}{}", account("a", "[]", "[\"/home\"]")),
        ),
        (
            "excluded folder with dots",
            format!("{good}{}", account("a", "[]", "[\"a/../b\"]")),
        ),
        (
            "empty excluded file",
            format!("{good}{}", with_files("[\"\"]")),
        ),
        (
            "absolute excluded file",
            format!("{good}{}", with_files("[\"/home/a.txt\"]")),
        ),
        (
            "excluded file with dots",
            format!("{good}{}", with_files("[\"a/../b.txt\"]")),
        ),
        (
            "missing field",
            format!("{good}[[computer.account]]\nusername = \"a\"\n"),
        ),
    ];
    for (name, tables) in cases {
        let text = sealed(&format!("{}\n{tables}\n", header_table()));
        assert_eq!(parse_text(&text), Loaded::Damaged(None), "{name}");
    }
    // The same file with good values is fine, so the cases above fail for their own reasons.
    let text = sealed(&format!(
        "{}\n{good}{}\n",
        header_table(),
        account_with("a", "99", "0", "[]", "[]")
    ));
    assert!(matches!(parse_text(&text), Loaded::Ready(_)));
}

#[test]
fn a_selection_with_dots_is_left_for_the_run_to_report() {
    let mut config = config();
    account_mut(&mut config).selected = vec!["../other".to_owned()];

    assert_eq!(parse_text(&text_of(&config)), Loaded::Ready(config));
}

#[test]
fn a_new_account_starts_with_the_suggested_exclusions() {
    let config = config();
    let account = account(&config);

    assert!(account.selected.is_empty());
    assert_eq!(account.exclude_patterns, [".cache", "*.tmp", "*~"]);
    assert_eq!(account.exclude_folders, [".local/share/Trash"]);
}

#[test]
fn the_suggested_exclusions_work() {
    let config = config();
    let selection = account(&config).selection(Path::new("/home/usera"));

    for path in [
        ".cache/x",
        "a/.cache",
        "a.tmp",
        "notes~",
        ".local/share/Trash/x",
    ] {
        assert!(selection.exclusions.excludes(Path::new(path)), "{path}");
    }
    assert!(!selection.exclusions.excludes(Path::new(".local/share/x")));
}

#[test]
fn an_account_becomes_what_the_scan_needs() {
    let mut config = config();
    let account = account_mut(&mut config);
    account.selected = vec!["Documents".to_owned()];

    let selection = account.selection(Path::new("/home/usera"));

    assert_eq!(selection.home, Path::new("/home/usera"));
    assert_eq!(selection.selected, [PathBuf::from("Documents")]);
}

#[test]
fn an_entry_is_found_by_computer_id_and_exact_user_name() {
    let config = config();

    let (computer, account) = config.account(ID, "usera").unwrap();
    assert_eq!(computer.folder, "mint");
    assert_eq!(account.username, "usera");
    assert!(config.account(OTHER_ID, "usera").is_none());
    assert!(config.account(ID, "userb").is_none());
    assert!(config.account(ID, "UserA").is_none());
}

#[test]
fn the_suggested_folder_is_the_hostname_in_lower_case() {
    assert_eq!(Config::new().suggest_folder("Mint", &[]), "mint");
}

#[test]
fn a_name_in_the_configuration_counts_as_used() {
    let mut config = config();

    assert_eq!(config.suggest_folder("mint", &[]), "mint-2");

    config
        .add_computer(OTHER_ID, "mint-2", "mint", &[])
        .unwrap();
    assert_eq!(config.suggest_folder("MINT", &[]), "mint-3");
}

#[test]
fn a_folder_on_the_medium_counts_as_used_without_regard_to_case() {
    let on_medium = os_names(&["MINT", "mint-2"]);

    assert_eq!(Config::new().suggest_folder("mint", &on_medium), "mint-3");
}

#[test]
fn a_hostname_that_is_no_valid_folder_gets_a_plain_name() {
    assert_eq!(Config::new().suggest_folder("", &[]), "computer");
    assert_eq!(Config::new().suggest_folder("bad:name", &[]), "computer");
    let on_medium = os_names(&["computer"]);
    assert_eq!(Config::new().suggest_folder("", &on_medium), "computer-2");
}

#[test]
fn a_computer_can_not_use_a_folder_that_is_taken() {
    let mut config = config();

    let in_config = config.add_computer(OTHER_ID, "MINT", "mint", &[]);
    let on_medium = config.add_computer(OTHER_ID, "old", "old", &os_names(&["old"]));

    assert!(matches!(in_config, Err(EntryError::Clash)));
    assert!(matches!(on_medium, Err(EntryError::Clash)));
    assert_eq!(config.computers.len(), 1);
}

#[test]
fn a_computer_can_not_be_added_twice() {
    let mut config = config();

    let result = config.add_computer(ID, "other", "other", &[]);

    assert!(matches!(result, Err(EntryError::Clash)));
    assert_eq!(config.computers.len(), 1);
}

#[test]
fn a_computer_needs_a_valid_id_and_folder() {
    let mut config = Config::new();

    let bad_id = config.add_computer("xyz", "mint", "mint", &[]);
    let bad_folder = config.add_computer(ID, "a/b", "mint", &[]);

    assert!(matches!(bad_id, Err(EntryError::Invalid)));
    assert!(matches!(bad_folder, Err(EntryError::Invalid)));
    assert!(config.computers.is_empty());
}

#[test]
fn an_account_can_not_be_added_twice_or_to_a_missing_computer() {
    let mut config = config();

    let twice = config.add_account(ID, "UserA");
    let missing = config.add_account(OTHER_ID, "usera");

    assert!(matches!(twice, Err(EntryError::Clash)));
    assert!(matches!(missing, Err(EntryError::NotFound)));
    assert_eq!(config.computers[0].accounts.len(), 1);
}

#[test]
fn an_account_needs_a_valid_name() {
    let mut config = config();

    let result = config.add_account(ID, "a/b");

    assert!(matches!(result, Err(EntryError::Invalid)));
}

#[test]
fn linking_a_computer_keeps_its_folder_and_accounts() {
    let mut config = config();

    config
        .link_computer("mint", OTHER_ID, "new-laptop")
        .unwrap();

    let (computer, _) = config.account(OTHER_ID, "usera").unwrap();
    assert_eq!(computer.folder, "mint");
    assert_eq!(computer.hostname, "new-laptop");
    assert!(config.computer(ID).is_none());
}

#[test]
fn linking_needs_an_existing_entry_and_a_free_id() {
    let mut config = config();
    config
        .add_computer(OTHER_ID, "mint-2", "mint", &[])
        .unwrap();
    let before = config.clone();

    let missing = config.link_computer("nothing", OTHER_ID, "x");
    let taken = config.link_computer("mint", OTHER_ID, "x");

    assert!(matches!(missing, Err(EntryError::NotFound)));
    assert!(matches!(taken, Err(EntryError::Clash)));
    assert_eq!(config, before);
}

#[test]
fn removing_entries_only_touches_those_entries() {
    let mut config = config();
    config.add_account(ID, "userb").unwrap();
    config
        .add_computer(OTHER_ID, "mint-2", "mint", &[])
        .unwrap();

    config.remove_account(ID, "usera").unwrap();
    assert!(config.account(ID, "usera").is_none());
    assert!(config.account(ID, "userb").is_some());

    config.remove_computer(ID).unwrap();
    assert!(config.computer(ID).is_none());
    assert!(config.computer(OTHER_ID).is_some());
}

#[test]
fn removing_a_missing_entry_is_reported() {
    let mut config = config();

    let computer = config.remove_computer(OTHER_ID);
    let account = config.remove_account(ID, "nobody");

    assert!(matches!(computer, Err(EntryError::NotFound)));
    assert!(matches!(account, Err(EntryError::NotFound)));
}

struct Medium {
    fake: FakeFs,
}

impl Medium {
    fn new() -> Self {
        let fake = FakeFs::new();
        fake.add_dir_on_device("/medium/.babawus", 0);
        Self { fake }
    }

    fn add_backup(&self, path: &str) {
        let path = root().join("backup").join(path);
        self.fake.add_file(path, b"data", SystemTime::UNIX_EPOCH);
    }

    fn has_backup(&self, path: &str) -> bool {
        let path = root().join("backup").join(path);
        self.fake.metadata(&path).is_ok()
    }

    fn save(&self, config: &Config) {
        save(&self.fake, &UTC, &root(), Format::ExFat, config).unwrap();
    }

    fn load(&self) -> Loaded {
        load(&self.fake, &root()).unwrap()
    }

    fn add_log(&self) {
        let log = "2026-11-03 17:54:00 +0100\t0123456789abcdef\tSTART\taccount=usera@mint\n\
                   2026-11-03 17:55:00 +0100\t0123456789abcdef\tEND\tverdict=ALL_GOOD\t\
                   reason=NONE\n";
        let path = root().join(LOG_FILE);
        self.fake
            .add_file(path, log.as_bytes(), SystemTime::UNIX_EPOCH);
    }

    fn last_backup(&self, account: &str) -> bool {
        let runs = read_runs(&self.fake, &root()).unwrap();
        last_backup(&runs, account).is_some()
    }

    fn link(&self, config: &mut Config, old: &str, new: &str) -> Result<(), EntryError> {
        link_account(
            &self.fake,
            &UTC,
            &root(),
            Format::ExFat,
            config,
            ID,
            old,
            new,
        )
    }
}

#[test]
fn a_medium_with_no_configuration_is_not_a_babawus_medium() {
    assert_eq!(Medium::new().load(), Loaded::Missing);
    assert_eq!(load(&FakeFs::new(), &root()).unwrap(), Loaded::Missing);
}

#[test]
fn a_read_error_is_not_taken_for_a_missing_file() {
    let medium = Medium::new();
    let path = root().join(CONFIG_FILE);
    medium.fake.fail_path(&path, error::Kind::NoPermission);

    assert!(load(&medium.fake, &root()).is_err());
}

#[test]
fn a_saved_configuration_can_be_loaded() {
    let medium = Medium::new();
    let config = config();

    medium.save(&config);

    assert_eq!(medium.load(), Loaded::Ready(config));
}

#[test]
fn saving_replaces_the_old_configuration() {
    let medium = Medium::new();
    let mut config = config();
    medium.save(&config);

    account_mut(&mut config).older_versions = 5;
    medium.save(&config);

    assert_eq!(medium.load(), Loaded::Ready(config));
}

#[test]
fn an_invalid_configuration_is_never_saved() {
    let medium = Medium::new();
    let mut config = config();
    account_mut(&mut config).older_versions = 0;

    let result = save(&medium.fake, &UTC, &root(), Format::ExFat, &config);

    assert!(matches!(result, Err(EntryError::Invalid)));
    assert_eq!(medium.load(), Loaded::Missing);
}

#[test]
fn pulling_the_medium_while_saving_never_damages_the_configuration() {
    let old = config();
    let mut new = old.clone();
    account_mut(&mut new).older_versions = 5;
    let steps = {
        let medium = Medium::new();
        medium.save(&old);
        let before = medium.fake.steps();
        medium.save(&new);
        medium.fake.steps() - before
    };
    for step in 1..=steps {
        for lose_unflushed in [false, true] {
            let medium = Medium::new();
            medium.save(&old);
            medium.fake.pull_at_step(medium.fake.steps() + step);

            assert!(save(&medium.fake, &UTC, &root(), Format::ExFat, &new).is_err());

            if lose_unflushed {
                medium.fake.reinsert_losing_unflushed();
            } else {
                medium.fake.reinsert();
            }
            let loaded = medium.load();
            assert!(
                loaded == Loaded::Ready(old.clone()) || loaded == Loaded::Ready(new.clone()),
                "step {step}: {loaded:?}"
            );
        }
    }
}

#[test]
fn the_folders_on_a_medium_are_listed() {
    let medium = Medium::new();
    assert!(folders_on_medium(&medium.fake, &root()).unwrap().is_empty());

    medium.add_backup("mint/usera/file");
    medium.add_backup("old/userb/file");

    let folders = folders_on_medium(&medium.fake, &root()).unwrap();
    assert_eq!(folders, os_names(&["mint", "old"]));
}

#[test]
fn linking_an_account_moves_its_backups_and_renames_the_entry() {
    let medium = Medium::new();
    let mut config = config();
    medium.add_backup("mint/usera/Documents/report.pdf");
    medium.add_backup("mint/usera/Documents/report[]pdf/report[2026-11-03_175400].pdf");

    medium.link(&mut config, "usera", "Anna").unwrap();

    assert!(medium.has_backup("mint/anna/Documents/report.pdf"));
    assert!(medium.has_backup("mint/anna/Documents/report[]pdf/report[2026-11-03_175400].pdf"));
    assert!(!medium.has_backup("mint/usera"));
    assert!(config.account(ID, "Anna").is_some());
    assert!(config.account(ID, "usera").is_none());
    assert_eq!(medium.load(), Loaded::Ready(config));
}

#[test]
fn linking_a_change_of_case_only_needs_no_rename() {
    let medium = Medium::new();
    let mut config = config();
    medium.add_backup("mint/usera/file");

    medium.link(&mut config, "usera", "UserA").unwrap();

    assert!(medium.has_backup("mint/usera/file"));
    assert!(config.account(ID, "UserA").is_some());
}

#[test]
fn an_account_that_never_made_a_backup_can_be_linked() {
    let medium = Medium::new();
    let mut config = config();

    medium.link(&mut config, "usera", "anna").unwrap();

    assert!(config.account(ID, "anna").is_some());
}

#[test]
fn linking_refuses_to_overwrite_an_existing_folder() {
    let medium = Medium::new();
    let mut config = config();
    medium.add_backup("mint/usera/mine");
    medium.add_backup("mint/anna/theirs");
    let before = config.clone();

    let result = medium.link(&mut config, "usera", "anna");

    assert!(matches!(result, Err(EntryError::Clash)));
    assert!(medium.has_backup("mint/usera/mine"));
    assert!(medium.has_backup("mint/anna/theirs"));
    assert_eq!(config, before);
    assert_eq!(medium.load(), Loaded::Missing);
}

#[test]
fn linking_needs_a_valid_free_name_and_an_existing_entry() {
    let medium = Medium::new();
    let mut config = config();
    config.add_account(ID, "taken").unwrap();
    let before = config.clone();

    let bad = medium.link(&mut config, "usera", "a/b");
    let taken = medium.link(&mut config, "usera", "taken");
    let missing = medium.link(&mut config, "nobody", "anna");

    assert!(matches!(bad, Err(EntryError::Invalid)));
    assert!(matches!(taken, Err(EntryError::Clash)));
    assert!(matches!(missing, Err(EntryError::NotFound)));
    assert_eq!(config, before);
}

#[test]
fn a_linked_account_keeps_its_last_backup() {
    let medium = Medium::new();
    let mut config = config();
    medium.add_log();

    medium.link(&mut config, "usera", "anna").unwrap();

    assert!(medium.last_backup("anna@mint"));
    assert!(!medium.last_backup("usera@mint"));
}

#[test]
fn an_interrupted_link_can_be_repeated() {
    let steps = {
        let medium = Medium::new();
        let mut config = config();
        medium.add_backup("mint/usera/file");
        medium.add_log();
        medium.save(&config);
        let before = medium.fake.steps();
        medium.link(&mut config, "usera", "anna").unwrap();
        medium.fake.steps() - before
    };
    for step in 1..=steps {
        for lose_unflushed in [false, true] {
            let medium = Medium::new();
            let mut config = config();
            medium.add_backup("mint/usera/file");
            medium.add_log();
            medium.save(&config);
            medium.fake.pull_at_step(medium.fake.steps() + step);

            assert!(medium.link(&mut config, "usera", "anna").is_err());

            if lose_unflushed {
                medium.fake.reinsert_losing_unflushed();
            } else {
                medium.fake.reinsert();
            }
            let Loaded::Ready(mut loaded) = medium.load() else {
                panic!("step {step}: the configuration was damaged");
            };
            if loaded.account(ID, "usera").is_some() {
                medium.link(&mut loaded, "usera", "anna").unwrap();
            }
            assert!(loaded.account(ID, "anna").is_some(), "step {step}");
            assert!(medium.has_backup("mint/anna/file"), "step {step}");
            assert!(medium.last_backup("anna@mint"), "step {step}");
        }
    }
}

#[test]
fn a_new_hostname_is_noted() {
    let mut config = config();

    assert!(config.note_hostname(ID, "new-laptop"));

    let computer = config.computer(ID).unwrap();
    assert_eq!(computer.hostname, "new-laptop");
    assert_eq!(computer.folder, "mint");
}

#[test]
fn the_same_hostname_changes_nothing() {
    let mut config = config();
    let hostname = config.computer(ID).unwrap().hostname.clone();

    assert!(!config.note_hostname(ID, &hostname));
}

#[test]
fn an_empty_hostname_changes_nothing() {
    let mut config = config();
    let before = config.clone();

    assert!(!config.note_hostname(ID, ""));
    assert_eq!(config, before);
}

#[test]
fn the_hostname_of_an_unknown_computer_changes_nothing() {
    let mut config = config();
    let before = config.clone();

    assert!(!config.note_hostname(OTHER_ID, "elsewhere"));
    assert_eq!(config, before);
}

#[test]
fn a_file_in_format_1_reads_as_having_no_excluded_files_and_is_written_in_the_newest_format() {
    let text = file_in(1, &account_table(""));

    let Loaded::Ready(config) = parse_text(&text) else {
        panic!("format 1 isn't read: {text}");
    };
    assert_eq!(account(&config).selected, ["Documents"]);
    assert!(account(&config).exclude_files.is_empty());
    let written = text_of(&config);
    assert!(written.contains("config_format = 3\n"), "{written}");
    assert!(written.contains("exclude_files = []\n"), "{written}");
}

#[test]
fn allowing_any_names_is_written_only_when_on() {
    let mut config = config();
    assert!(!text_of(&config).contains("[medium]"));

    config.allow_any_names = true;
    let written = text_of(&config);

    assert!(
        written.contains("\n[medium]\nallow_any_names = true\n"),
        "{written}"
    );
    assert_eq!(parse_text(&written), Loaded::Ready(config));
}

#[test]
fn the_medium_table_needs_format_3() {
    let account = account_table("exclude_files = []\n");
    let with_medium = |format| {
        sealed(&format!(
            "{}\n[medium]\nallow_any_names = true\n\n[[computer]]\nid = \"{ID}\"\n\
             folder = \"mint\"\nhostname = \"mint\"\n\n{account}\n",
            header_table_in(format)
        ))
    };

    assert!(matches!(parse_text(&with_medium(3)), Loaded::Ready(config) if config.allow_any_names));
    assert_eq!(parse_text(&with_medium(2)), Loaded::Damaged(None));
}

#[test]
fn an_unknown_setting_in_the_medium_table_makes_the_file_damaged() {
    let text = sealed(&format!("{}\n[medium]\ncolour = \"red\"\n", header_table()));

    assert_eq!(parse_text(&text), Loaded::Damaged(None));
}

#[test]
fn excluded_files_must_be_there_in_format_2_and_only_there() {
    let with_files = account_table("exclude_files = [\"Documents/a.txt\"]\n");

    let Loaded::Ready(config) = parse_text(&file_in(2, &with_files)) else {
        panic!("format 2 with excluded files isn't read");
    };
    assert_eq!(account(&config).exclude_files, ["Documents/a.txt"]);
    // Either way round, it is a field too many or too few, as in any other damaged file.
    assert_eq!(parse_text(&file_in(1, &with_files)), Loaded::Damaged(None));
    assert_eq!(
        parse_text(&file_in(2, &account_table(""))),
        Loaded::Damaged(None)
    );
}

#[test]
fn an_excluded_file_is_left_out_of_the_selection() {
    let mut config = config();
    let account = account_mut(&mut config);
    account.selected = vec!["Documents".to_owned()];
    account.exclude_files = vec!["Documents/secret.txt".to_owned()];

    let exclusions = account.selection(Path::new("/home/usera")).exclusions;

    assert!(exclusions.excludes(Path::new("Documents/secret.txt")));
    assert!(!exclusions.excludes(Path::new("Documents/other.txt")));
}

#[test]
fn a_ticked_home_folder_is_selected_as_the_home_folder_itself() {
    let account = Account {
        selected: vec![".".to_owned(), "./Documents".to_owned()],
        ..Account::new("anna")
    };

    let selection = account.selection(Path::new("/home/anna"));

    // Compared as text, because a path is equal to the same path with a slash after it.
    let selected: Vec<&OsStr> = selection
        .selected
        .iter()
        .map(|path| path.as_os_str())
        .collect();
    assert_eq!(selected, ["", "Documents"]);
}
