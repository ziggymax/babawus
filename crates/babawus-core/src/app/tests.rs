use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use super::*;
use crate::choose_screen::Entry;
use crate::config::{Config, Loaded, load, save};
use crate::fs::fake::FakeFs;
use crate::fs::{FileKind, FileSystem};
use crate::identity::computer_id;
use crate::language::testing;
use crate::media::{Block, Drive, Snapshot, Volume};
use crate::names_screen::NamesShown;
use crate::ports::fake::{
    FakeClock, FakeIdentity, FakeLocations, FakeLocks, FakeRandomness, FakeSticks, UTC,
};
use crate::ports::{EjectError, Ejected, Locations};
use crate::restore::Item;

const ROOT: &str = "/media/usera/BACKUP-A";
const STICK: &str = "/org/freedesktop/UDisks2/drives/Kingston";
const VOLUME: &str = "/org/freedesktop/UDisks2/block_devices/sdb1";

fn languages() -> &'static Languages {
    static LANGUAGES: OnceLock<Languages> = OnceLock::new();
    LANGUAGES.get_or_init(testing::languages)
}

fn en() -> Language {
    testing::english()
}

fn drive() -> Drive {
    Drive {
        object_path: STICK.to_owned(),
        id: "Kingston-DataTraveler-3.0-0001".to_owned(),
        vendor: "Kingston".to_owned(),
        model: "DataTraveler 3.0".to_owned(),
        size: 15_502_147_584,
        removable: true,
        connection_bus: "usb".to_owned(),
        can_power_off: true,
    }
}

/// A stick with one exFAT file system labelled BACKUP-A, mounted at [`ROOT`].
fn stick() -> Snapshot {
    Snapshot {
        drives: vec![drive()],
        volumes: vec![Volume {
            object_path: VOLUME.to_owned(),
            drive: STICK.to_owned(),
            label: "BACKUP-A".to_owned(),
            file_system: "exfat".to_owned(),
            mount_point: Some(PathBuf::from(ROOT)),
            read_only: false,
            size: 15_500_000_000,
        }],
        blocks: vec![
            Block {
                object_path: "/org/freedesktop/UDisks2/block_devices/sdb".to_owned(),
                drive: STICK.to_owned(),
                size: 15_502_147_584,
                ..Block::default()
            },
            Block {
                object_path: VOLUME.to_owned(),
                drive: STICK.to_owned(),
                partition_of: Some("/org/freedesktop/UDisks2/block_devices/sdb".to_owned()),
                size: 15_500_000_000,
                mount_points: vec![PathBuf::from(ROOT)],
                ..Block::default()
            },
        ],
    }
}

/// [`stick`], with its file system not mounted, as when it was unmounted in the file
/// manager.
fn unopened_stick() -> Snapshot {
    let mut snapshot = stick();
    snapshot.volumes[0].mount_point = None;
    snapshot.blocks[1].mount_points.clear();
    snapshot
}

/// The drive and the file system of [`with_twin`]'s second stick.
const TWIN: &str = "/org/freedesktop/UDisks2/drives/Kingston_1";
const TWIN_VOLUME: &str = "/org/freedesktop/UDisks2/block_devices/sdc";

/// [`stick`], and a stick labelled PHOTOS that reports the same drive ID, as cards in two slots
/// of one card reader do (I-208).
fn with_twin() -> Snapshot {
    let mut snapshot = stick();
    snapshot.drives.push(Drive {
        object_path: TWIN.to_owned(),
        ..drive()
    });
    snapshot.volumes.push(Volume {
        object_path: TWIN_VOLUME.to_owned(),
        drive: TWIN.to_owned(),
        label: "PHOTOS".to_owned(),
        mount_point: Some(PathBuf::from("/media/usera/PHOTOS")),
        ..snapshot.volumes[0].clone()
    });
    snapshot.blocks.push(Block {
        object_path: TWIN_VOLUME.to_owned(),
        drive: TWIN.to_owned(),
        size: 15_502_147_584,
        mount_points: vec![PathBuf::from("/media/usera/PHOTOS")],
        ..Block::default()
    });
    snapshot
}

/// An app with fake ports, and the fakes a test changes.
struct Test {
    app: App,
    files: Arc<FakeFs>,
    sticks: Arc<FakeSticks>,
}

impl Test {
    /// Babawus started with `snapshot` plugged in.
    fn new(snapshot: Snapshot) -> Self {
        let files = Arc::new(FakeFs::new());
        files.add_file(
            "/home/usera/Documents/letter.txt",
            b"Dear",
            SystemTime::UNIX_EPOCH,
        );
        let sticks = Arc::new(FakeSticks::default());
        sticks.set(snapshot);
        let connect = Arc::clone(&sticks);
        let clock = Arc::new(FakeClock::at(
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
        ));
        let ports = Ports {
            files: Arc::clone(&files) as Arc<dyn FileSystem>,
            identity: Arc::new(FakeIdentity::default()),
            locations: Arc::new(FakeLocations::default()),
            clock,
            randomness: Arc::new(FakeRandomness::new()),
            locks: Arc::new(FakeLocks::default()),
            connect_sticks: Box::new(move || Ok(Arc::clone(&connect) as Arc<dyn Sticks>)),
        };
        let app = App::new(
            Arc::new(ports),
            languages(),
            en(),
            "usera",
            Debug::default(),
        );
        Self { app, files, sticks }
    }

    /// Babawus started with a Babawus stick plugged in, on which this computer and account
    /// are set up, once it has been checked.
    fn ready() -> Self {
        let mut test = Self::new(Snapshot::default());
        test.make_babawus_medium();
        test.sticks.set(stick());
        test.wait_for(|view| start_view(view).selected.is_some());
        test
    }

    fn make_babawus_medium(&self) {
        let id = computer_id("0123456789abcdef0123456789abcdef").unwrap();
        let mut config = Config::new();
        config.add_computer(&id, "mint", "mint", &[]).unwrap();
        config.add_account(&id, "usera").unwrap();
        self.files.add_file(
            Path::new(ROOT).join("holiday.jpg"),
            b"",
            SystemTime::UNIX_EPOCH,
        );
        self.files
            .create_dir(&Path::new(ROOT).join(".babawus"))
            .unwrap();
        save(&*self.files, &UTC, Path::new(ROOT), &config).unwrap();
    }

    /// Polls, as the GUI's timer does, until `done` holds for the view.
    fn wait_for(&mut self, done: impl Fn(&View) -> bool) -> View {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            self.app.poll();
            let view = self.app.view();
            if done(&view) {
                return view;
            }
            assert!(Instant::now() < deadline, "still {view:#?}");
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn intent(&mut self, intent: Intent) -> View {
        self.app.intent(intent);
        self.app.view()
    }

    fn question(&self) -> Question {
        self.app.view().question.expect("a question")
    }
}

fn start_view(view: &View) -> &StartView {
    match &view.screen {
        Screen::Start(start) => start,
        other => panic!("not the start screen: {other:#?}"),
    }
}

#[test]
fn without_sticks_the_start_screen_says_to_plug_one_in() {
    let test = Test::new(Snapshot::default());
    let view = test.app.view();

    let start = start_view(&view);
    assert!(start.rows.is_empty());
    assert!(matches!(
        &start.details,
        DetailsView::Empty { text, notice: None, .. } if *text == Text::PlugIn.get(en())
    ));
    assert_eq!(view.question, None);
}

#[test]
fn a_set_up_stick_is_checked_selected_and_offers_start_backup() {
    let test = Test::ready();
    let view = test.app.view();

    let start = start_view(&view);
    assert_eq!(start.selected.as_deref(), Some(VOLUME));
    let [row] = start.rows.as_slice() else {
        panic!("{start:#?}")
    };
    assert_eq!(row.row.label, "BACKUP-A");
    assert!(row.start_backup.as_ref().is_some_and(|start| start.enabled));
    assert!(matches!(start.details, DetailsView::Stick { .. }));
}

#[test]
fn start_backup_is_greyed_out_while_files_are_restored_from_the_stick() {
    let mut test = Test::ready();
    // The restore waits for the question about the letter already there.
    let view = open_restore(&mut test, &[("Documents/letter.txt", b"Old")]);
    let documents = backed_up(&test, &view.home, "Documents");
    restore(&mut test, RestoreIntent::Toggle(documents));
    restore(&mut test, RestoreIntent::Restore);
    restore_wait(&mut test, |view| view.question.is_some());

    let view = test.app.view();
    let start = start_view(&view);
    let start_backup = start.rows[0].start_backup.as_ref().unwrap();
    assert!(!start_backup.enabled);
    assert_eq!(start_backup.tooltip, Text::RestoreRunning.get(en()));
    test.app.intent(Intent::StartBackup);
    assert!(matches!(test.app.view().screen, Screen::Start(_)));
}

#[test]
fn a_stick_that_leaves_closes_its_windows() {
    let mut test = Test::ready();
    test.app.take_effects();

    test.sticks.set(Snapshot::default());
    test.wait_for(|view| start_view(view).rows.is_empty());

    assert_eq!(
        test.app.take_effects(),
        vec![Effect::Gone(vec![VOLUME.to_owned()])]
    );
}

#[test]
fn ejecting_says_so_and_then_tells_how_it_went() {
    let mut test = Test::ready();
    *test.sticks.ejected.lock().unwrap() = Ok(Ejected::PoweredOff);

    let view = test.intent(Intent::Eject(VOLUME.to_owned()));
    let start = start_view(&view);
    assert!(!start.rows[0].eject_enabled);
    let ejecting = Text::Ejecting.fill(en(), &[("label", "BACKUP-A")]);
    assert!(matches!(
        &start.details,
        DetailsView::Stick { notice: Some(notice), .. } if *notice == ejecting
    ));

    let view = test.wait_for(|view| view.question.is_some());
    let question = view.question.unwrap();
    assert_eq!(
        question.message,
        Text::Ejected.fill(en(), &[("label", "BACKUP-A")])
    );
    assert_eq!(question.buttons, vec![Text::Ok.get(en())]);
    let view = test.intent(Intent::Answer(Some(0)));
    assert_eq!(view.question, None);
    assert!(start_view(&view).rows[0].eject_enabled);
}

#[test]
fn of_two_sticks_with_the_same_id_the_one_asked_for_is_ejected() {
    let mut test = Test::ready();
    test.sticks.set(with_twin());
    test.wait_for(|view| start_view(view).rows.len() == 2);

    test.app.intent(Intent::Eject(TWIN_VOLUME.to_owned()));
    test.wait_for(|view| view.question.is_some());

    assert_eq!(*test.sticks.changed_drives.lock().unwrap(), [TWIN]);
}

#[test]
fn an_empty_card_slot_is_not_listed() {
    let mut test = Test::ready();
    let mut snapshot = with_twin();
    // A slot of a card reader has a drive and a disk, both without a size, and no file system.
    let slot = "/org/freedesktop/UDisks2/drives/Generic";
    snapshot.drives.push(Drive {
        object_path: slot.to_owned(),
        id: "Generic-STORAGE-DEVICE-000000000002".to_owned(),
        size: 0,
        ..drive()
    });
    snapshot.blocks.push(Block {
        object_path: "/org/freedesktop/UDisks2/block_devices/sdd".to_owned(),
        drive: slot.to_owned(),
        ..Block::default()
    });

    test.sticks.set(snapshot);
    let view = test.wait_for(|view| start_view(view).rows.len() > 1);

    let names: Vec<_> = start_view(&view).rows.iter().map(|row| &row.name).collect();
    assert_eq!(names, [VOLUME, TWIN_VOLUME]);
}

#[test]
fn a_stick_the_desktop_didnt_open_isnt_listed() {
    let mut test = Test::ready();

    test.sticks.set(unopened_stick());
    let view = test.wait_for(|view| start_view(view).rows.is_empty());

    assert_eq!(start_view(&view).selected, None);
    assert!(matches!(
        &start_view(&view).details,
        DetailsView::Empty { text, .. } if *text == Text::PlugIn.get(en())
    ));
}

#[test]
fn a_busy_stick_is_not_ejected_and_says_why() {
    let mut test = Test::ready();
    *test.sticks.ejected.lock().unwrap() = Err(EjectError::Busy);

    test.app.intent(Intent::Eject(VOLUME.to_owned()));
    let view = test.wait_for(|view| view.question.is_some());

    assert_eq!(
        view.question.unwrap().message,
        Text::EjectBusy.fill(en(), &[("label", "BACKUP-A")])
    );
}

#[test]
fn advanced_is_turned_on_only_after_continue_and_off_at_once() {
    let mut test = Test::new(Snapshot::default());

    let view = test.intent(Intent::SwitchAdvanced);
    assert!(!view.menu.advanced_on);
    assert_eq!(view.question.unwrap().cancel, 0);
    let view = test.intent(Intent::Answer(None));
    assert!(!view.menu.advanced_on);

    test.app.intent(Intent::SwitchAdvanced);
    let view = test.intent(Intent::Answer(Some(1)));
    assert!(view.menu.advanced_on);
    assert!(view.advanced_marker.is_some());
    assert_eq!(
        view.menu.reminder,
        Some((Text::MenuReminder.get(en()), false))
    );

    let view = test.intent(Intent::SwitchAdvanced);
    assert!(!view.menu.advanced_on);
    assert_eq!(view.question, None);
}

#[test]
fn the_reminder_at_login_is_switched_in_the_autostart_folder() {
    let mut test = Test::new(Snapshot::default());
    test.app.intent(Intent::SwitchAdvanced);
    test.app.intent(Intent::Answer(Some(1)));

    let view = test.intent(Intent::SwitchReminder);

    assert!(view.menu.reminder.unwrap().1);
    let folder = FakeLocations::default().autostart_folder();
    assert!(autostart::is_on(&*test.files, &folder).unwrap());
}

#[test]
fn a_chosen_language_is_shown_and_saved_for_next_time() {
    let mut test = Test::new(Snapshot::default());
    let german = testing::german();

    let view = test.intent(Intent::ChooseLanguage(german));

    assert_eq!(view.language, german);
    assert_eq!(view.title, Text::WindowTitle.get(german));
    assert_eq!(view.menu.chosen, "de");
    let settings = Settings::load(&*test.files, &FakeLocations::default().settings_file());
    assert_eq!(settings.language.as_deref(), Some("de"));
}

#[test]
fn a_backup_shows_its_progress_and_then_its_verdict() {
    let mut test = Test::ready();

    let view = test.intent(Intent::StartBackup);
    assert!(matches!(view.screen, Screen::Backup(_)), "{view:#?}");
    let view =
        test.wait_for(|view| matches!(view.screen, Screen::Backup(BackupView::Verdict { .. })));
    let Screen::Backup(BackupView::Verdict {
        label, ejecting, ..
    }) = view.screen
    else {
        unreachable!()
    };
    assert_eq!(label, "BACKUP-A");
    assert!(!ejecting);

    let view = test.intent(Intent::Back);
    assert!(matches!(view.screen, Screen::Start(_)));
    // The list is checked again, since the run changed the last backup.
    test.wait_for(|view| {
        matches!(&start_view(view).details, DetailsView::Stick { details, .. } if details.last_backup.is_some())
    });
}

/// A stick that is ready, with a file to back up whose name it can't store.
fn with_a_bad_name() -> Test {
    let test = Test::ready();
    add_a_bad_name(&test);
    test
}

/// Adds a file whose name can't be stored to the documents, and chooses those.
fn add_a_bad_name(test: &Test) {
    let odd = "/home/usera/Documents/a: b.txt";
    test.files.add_file(odd, b"Odd", SystemTime::UNIX_EPOCH);
    let Ok(Loaded::Ready(mut config)) = load(&*test.files, Path::new(ROOT)) else {
        panic!("no configuration")
    };
    config.computers[0].accounts[0].selected = vec!["Documents".to_owned()];
    save(&*test.files, &UTC, Path::new(ROOT), &config).unwrap();
}

/// A backup that waits at a name that can't be stored.
fn at_the_names() -> (Test, NamesShown) {
    let mut test = with_a_bad_name();
    test.app.intent(Intent::StartBackup);
    let view =
        test.wait_for(|view| !matches!(view.screen, Screen::Backup(BackupView::Progress { .. })));
    let Screen::Backup(BackupView::Names { shown, .. }) = view.screen else {
        panic!("{view:#?}")
    };
    (test, shown)
}

fn copied(test: &Test) -> bool {
    let copy = Path::new(ROOT).join("backup/mint/usera/Documents/letter.txt");
    test.files.metadata(&copy).is_ok()
}

#[test]
fn names_that_cannot_be_stored_are_shown_before_the_rest_is_backed_up() {
    let (mut test, shown) = at_the_names();
    assert_eq!(shown.title, Text::NamesTitleOne.get(en()));
    assert!(!copied(&test));

    let view = test.intent(Intent::BackUpTheRest);
    assert!(!matches!(
        view.screen,
        Screen::Backup(BackupView::Names { .. })
    ));
    test.wait_for(|view| matches!(view.screen, Screen::Backup(BackupView::Verdict { .. })));
    assert!(copied(&test));
}

const SKIPPED_LIST: &str = "/run/user/1000/babawus-skipped-BACKUP-A.txt";

/// Presses "Show skipped files", and gives the list that it opens.
fn skipped_files(test: &mut Test) -> String {
    test.app.take_effects();
    test.app.intent(Intent::ShowSkipped);
    let deadline = Instant::now() + Duration::from_secs(10);
    let effects = loop {
        test.app.poll();
        let effects = test.app.take_effects();
        if !effects.is_empty() {
            break effects;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(2));
    };
    assert_eq!(
        effects,
        vec![Effect::OpenSkipped(PathBuf::from(SKIPPED_LIST))]
    );
    assert!(test.files.is_read_only(SKIPPED_LIST));
    let list = crate::fs::read(&*test.files, Path::new(SKIPPED_LIST)).unwrap();
    String::from_utf8(list).unwrap()
}

#[test]
fn skipped_files_are_listed_while_choosing_before_a_backup_and_after_it() {
    let bad_name = "stick can't store: 1 file #25\n    “/home/usera/Documents/a: b.txt”\n";
    let unreadable = "Couldn't be read: 1 file #19\n    “/home/usera/Documents/secret.txt”\n";
    let mut test = with_a_bad_name();
    test.files.add_dir_on_device("/run/user/1000", 1);
    let secret = "/home/usera/Documents/secret.txt";
    test.files
        .add_file(secret, b"Secret", SystemTime::UNIX_EPOCH);
    test.files.fail_path(secret, error::Kind::NoPermission);

    open_choose(&mut test);
    let list = skipped_files(&mut test);
    assert!(
        list.contains(bad_name) && !list.contains(unreadable),
        "{list}"
    );
    test.app.intent(Intent::CloseChoose(false));
    test.app.intent(Intent::Back);

    test.app.intent(Intent::SwitchAdvanced);
    test.wait_for(|view| matches!(view.screen, Screen::Start(_)));
    test.app.intent(Intent::StartBackup);
    test.wait_for(|view| matches!(view.screen, Screen::Backup(BackupView::Names { .. })));
    let list = skipped_files(&mut test);
    assert!(
        list.contains(bad_name) && !list.contains(unreadable),
        "{list}"
    );

    test.app.intent(Intent::BackUpTheRest);
    test.wait_for(|view| matches!(view.screen, Screen::Backup(BackupView::Verdict { .. })));
    let list = skipped_files(&mut test);
    assert!(
        list.contains(bad_name) && list.contains(unreadable),
        "{list}"
    );
    assert!(list.contains("\nSkipped: 2 files\n"), "{list}");
}

#[test]
fn a_list_of_skipped_files_that_cannot_be_opened_is_said() {
    let (mut test, _) = at_the_names();
    test.files.add_dir_on_device("/run/user/1000", 1);
    test.files.fail_path(SKIPPED_LIST, error::Kind::NoSpace);
    let message = Text::SkippedNotOpened.get(en());

    test.app.intent(Intent::ShowSkipped);
    let view = test.wait_for(|view| view.question.is_some());
    assert_eq!(view.question.unwrap().message, message);
    assert_eq!(test.intent(Intent::Answer(Some(0))).question, None);

    // No text editor.
    let view = test.intent(Intent::SkippedNotOpened);
    assert_eq!(view.question.unwrap().message, message);
    let view = test.intent(Intent::Answer(None));
    assert!(matches!(
        view.screen,
        Screen::Backup(BackupView::Names { .. })
    ));
}

#[test]
fn cancel_at_the_names_goes_back_without_a_question_or_a_verdict() {
    let (mut test, _) = at_the_names();

    let view = test.intent(Intent::StopBackup);
    assert_eq!(view.question, None);
    let view =
        test.wait_for(|view| !matches!(view.screen, Screen::Backup(BackupView::Progress { .. })));

    assert!(matches!(view.screen, Screen::Start(_)), "{view:#?}");
    assert!(!copied(&test));
}

#[test]
fn a_run_that_could_not_be_ended_properly_is_told_even_after_cancel_at_the_names() {
    let (mut test, _) = at_the_names();
    test.files.pull_at_step(test.files.steps() + 1);
    test.files
        .create_dir(&Path::new(ROOT).join("other"))
        .unwrap_err();

    test.app.intent(Intent::StopBackup);

    test.wait_for(|view| matches!(view.screen, Screen::Backup(BackupView::Verdict { .. })));
}

#[test]
fn a_question_whether_to_stop_gives_way_to_the_names() {
    let mut test = with_a_bad_name();
    // Nothing is polled in between, so the names come while the question is open.
    test.app.intent(Intent::StartBackup);
    assert!(test.intent(Intent::StopBackup).question.is_some());

    let view =
        test.wait_for(|view| matches!(view.screen, Screen::Backup(BackupView::Names { .. })));
    assert_eq!(view.question, None);

    test.app.intent(Intent::StopBackup);
    test.wait_for(|view| matches!(view.screen, Screen::Start(_)));
}

#[test]
fn closing_the_window_at_the_names_closes_it_once_the_run_has_ended() {
    let (mut test, _) = at_the_names();
    test.app.take_effects();

    assert_eq!(test.intent(Intent::Close).question, None);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !test.app.take_effects().contains(&Effect::Close) {
        assert!(Instant::now() < deadline);
        test.app.poll();
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn closing_the_window_without_anything_going_on_closes_it() {
    let mut test = Test::new(Snapshot::default());

    test.app.intent(Intent::Close);

    assert_eq!(test.app.take_effects(), vec![Effect::Close]);
}

#[test]
fn the_history_is_read_and_offers_the_log_in_advanced() {
    let mut test = Test::ready();
    test.app.intent(Intent::StartBackup);
    test.wait_for(|view| matches!(view.screen, Screen::Backup(BackupView::Verdict { .. })));
    test.app.intent(Intent::Back);
    test.wait_for(|view| start_view(view).selected.is_some());

    test.app.intent(Intent::Act(Action::ShowHistory));
    let view = test.wait_for(|view| matches!(view.screen, Screen::Info(InfoView::History { .. })));

    let Screen::Info(InfoView::History { rows, open_log, .. }) = view.screen else {
        unreachable!()
    };
    assert_eq!(rows.map(|rows| rows.len()), Some(1));
    assert!(!open_log);
    let view = test.intent(Intent::Back);
    assert!(matches!(view.screen, Screen::Start(_)));
}

const LOG: &str = "\
2026-11-12 16:24:07 +0100\t3c8d0c3f4316f9e0\tSTART\taccount=usera@mint\n\
2026-11-12 16:24:08 +0100\t3c8d0c3f4316f9e0\tEND\tverdict=ALL_GOOD\treason=NONE\n";

const LOG_COPY: &str = "/run/user/1000/babawus-log-BACKUP-A.txt";

/// Shows the history of the plugged-in stick, with one run in its log, under Advanced.
fn history_under_advanced(test: &mut Test) {
    test.files.add_file(
        Path::new(ROOT).join(crate::medium::LOG_FILE),
        LOG.as_bytes(),
        SystemTime::UNIX_EPOCH,
    );
    test.app.intent(Intent::SwitchAdvanced);
    test.app.intent(Intent::Answer(Some(1)));
    test.app.intent(Intent::Act(Action::ShowHistory));
    test.wait_for(|view| matches!(view.screen, Screen::Info(InfoView::History { .. })));
    test.app.take_effects();
}

/// Whether the history offers "Open the log", and what it says about it.
fn log_offer(view: &View) -> (bool, Option<Text>) {
    match &view.screen {
        Screen::Info(InfoView::History {
            open_log,
            log_problem,
            ..
        }) => (*open_log, *log_problem),
        other => panic!("not the history: {other:#?}"),
    }
}

#[test]
fn open_the_log_opens_a_write_protected_copy() {
    let mut test = Test::ready();
    test.files.add_dir_on_device("/run/user/1000", 1);
    history_under_advanced(&mut test);
    assert_eq!(log_offer(&test.app.view()), (true, None));

    // The second time replaces the first copy.
    for _ in 0..2 {
        test.app.intent(Intent::OpenLog);
        let deadline = Instant::now() + Duration::from_secs(10);
        while !test.app.poll() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(
            test.app.take_effects(),
            vec![Effect::OpenLog(PathBuf::from(LOG_COPY))]
        );
    }

    let copy = crate::fs::read(&*test.files, Path::new(LOG_COPY)).unwrap();
    assert_eq!(copy, LOG.as_bytes());
    assert!(test.files.is_read_only(LOG_COPY));
    let log = Path::new(ROOT).join(crate::medium::LOG_FILE);
    assert!(!test.files.is_read_only(log));
}

#[test]
fn a_log_that_cannot_be_opened_is_said_until_the_next_try() {
    let mut test = Test::ready();
    test.files.add_dir_on_device("/run/user/1000", 1);
    history_under_advanced(&mut test);
    test.files.fail_path(LOG_COPY, error::Kind::NoSpace);

    test.app.intent(Intent::OpenLog);
    let view = test.wait_for(|view| log_offer(view).1.is_some());
    assert_eq!(log_offer(&view), (true, Some(Text::LogNotOpened)));
    assert_eq!(test.app.take_effects(), vec![]);

    assert_eq!(log_offer(&test.intent(Intent::OpenLog)), (true, None));
    // No text editor.
    let view = test.intent(Intent::LogNotOpened);
    assert_eq!(log_offer(&view).1, Some(Text::LogNotOpened));

    let view = test.intent(Intent::SwitchAdvanced);
    assert_eq!(log_offer(&view), (false, None));
}

/// The user's backup on the plugged-in stick.
const BACKED_UP: &str = "/media/usera/BACKUP-A/backup/mint/usera";

/// Opens the Restore window of the plugged-in stick, on whose backup `files` are, and waits
/// for its count.
fn open_restore(test: &mut Test, files: &[(&str, &[u8])]) -> RestoreView {
    for (relative, contents) in files {
        test.files.add_file(
            Path::new(BACKED_UP).join(relative),
            contents,
            SystemTime::UNIX_EPOCH,
        );
    }
    test.app.intent(Intent::Act(Action::Restore));
    assert_eq!(
        test.app.take_effects(),
        vec![Effect::OpenRestore(VOLUME.to_owned())]
    );
    restore_wait(test, |view| !view.counting)
}

/// Polls until `done` holds for the Restore window's view.
fn restore_wait(test: &mut Test, done: impl Fn(&RestoreView) -> bool) -> RestoreView {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        test.app.poll();
        let view = test.app.restore_view(VOLUME).expect("the window is open");
        if done(&view) {
            return view;
        }
        assert!(Instant::now() < deadline, "still {view:#?}");
        thread::sleep(Duration::from_millis(2));
    }
}

fn restore(test: &mut Test, intent: RestoreIntent) {
    test.app.intent(Intent::Restore {
        name: VOLUME.to_owned(),
        intent,
    });
}

/// What the file at `path` holds.
fn contents(files: &FakeFs, path: &str) -> Vec<u8> {
    crate::fs::read(files, Path::new(path)).unwrap()
}

/// The item `name` in the folder `parent` of the backup.
fn backed_up(test: &Test, parent: &Item, name: &str) -> Item {
    let children = test.app.restore_children(VOLUME, parent);
    children
        .iter()
        .find(|item| item.name == name)
        .unwrap_or_else(|| panic!("{children:#?}"))
        .clone()
}

#[test]
fn restore_opens_a_restore_window_on_the_users_backup() {
    let mut test = Test::ready();
    let view = open_restore(&mut test, &[("Documents/note.txt", b"Hi")]);
    assert!(view.title.contains("BACKUP-A"), "{}", view.title);
    assert!(!view.restore_enabled);
    assert_eq!(view.restore_tooltip, Text::RestoreNothingTicked.get(en()));
    assert_eq!(view.folder_note, Text::RestoreFolderSuggested.get(en()));
    assert!(!view.into_folder_chosen);

    // Opening it again only brings it to the front.
    test.app.intent(Intent::Act(Action::Restore));
    assert_eq!(
        test.app.take_effects(),
        vec![Effect::OpenRestore(VOLUME.to_owned())]
    );
}

#[test]
fn a_ticked_file_is_restored_back_in_place() {
    let mut test = Test::ready();
    let view = open_restore(&mut test, &[("Documents/note.txt", b"Hi")]);
    let documents = backed_up(&test, &view.home, "Documents");
    let note = backed_up(&test, &documents, "note.txt");
    restore(&mut test, RestoreIntent::Select(Some(note.clone())));
    restore(&mut test, RestoreIntent::Toggle(note.clone()));
    assert!(test.app.restore_row(VOLUME, &note).unwrap().ticked);
    let view = restore_wait(&mut test, |view| !view.counting);
    assert!(view.restore_enabled);
    assert_eq!(view.versions.len(), 1);
    assert!(view.versions[0].active);

    restore(&mut test, RestoreIntent::Restore);
    assert!(test.app.restore_view(VOLUME).unwrap().busy);
    let view = restore_wait(&mut test, |view| !view.busy);

    assert_eq!(
        contents(&test.files, "/home/usera/Documents/note.txt"),
        b"Hi"
    );
    assert!(view.open_folder.is_some(), "{view:#?}");
    assert!(view.versions.is_empty());
    assert!(!test.app.restore_row(VOLUME, &note).unwrap().ticked);
    restore(&mut test, RestoreIntent::OpenFolder);
    assert_eq!(
        test.app.take_effects(),
        vec![Effect::OpenFolder(PathBuf::from("/home/usera"))]
    );
}

/// A restore that waits for an answer about a file already there, so that it is still going on.
fn restore_going_on(test: &mut Test) {
    let view = open_restore(test, &[("Documents/letter.txt", b"Old")]);
    let documents = backed_up(test, &view.home, "Documents");
    restore(test, RestoreIntent::Toggle(documents));
    restore(test, RestoreIntent::Restore);
    restore_wait(test, |view| view.question.is_some());
    test.app.take_effects();
}

#[test]
fn closing_babawus_during_a_restore_asks_first() {
    let mut test = Test::ready();
    restore_going_on(&mut test);

    let view = test.intent(Intent::Close);
    assert_eq!(test.app.take_effects(), vec![]);
    let question = view.question.unwrap();
    assert_eq!(question.message, Text::RestoreStopQuestion.get(en()));
    // Asking again doesn't put a second question behind the first.
    test.app.intent(Intent::Close);
    let view = test.intent(Intent::Answer(Some(0)));
    assert_eq!(view.question, None);
    assert!(test.app.restore_view(VOLUME).unwrap().busy);

    test.app.intent(Intent::Close);
    test.app.intent(Intent::Answer(Some(1)));
    test.app.poll();
    assert_eq!(test.app.take_effects(), vec![Effect::Close]);
    assert!(test.app.restore_view(VOLUME).is_none());
}

#[test]
fn babawus_closes_once_the_restore_it_stopped_has_ended() {
    let mut test = Test::ready();
    let view = open_restore(&mut test, &[("Documents/note.txt", b"Hi")]);
    let documents = backed_up(&test, &view.home, "Documents");
    restore(&mut test, RestoreIntent::Toggle(documents));
    restore(&mut test, RestoreIntent::Restore);
    test.app.take_effects();

    test.app.intent(Intent::Close);
    test.app.intent(Intent::Answer(Some(1)));
    // It is still going on until a poll hears that it has ended.
    assert_eq!(test.app.take_effects(), vec![]);
    assert!(test.app.restore_view(VOLUME).unwrap().busy);

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut effects = test.app.take_effects();
    while effects.is_empty() && Instant::now() < deadline {
        test.app.poll();
        effects = test.app.take_effects();
    }
    assert_eq!(effects, vec![Effect::Close]);
}

#[test]
fn a_backup_started_while_a_restore_stops_is_asked_about_before_closing() {
    let mut test = Test::ready();
    restore_going_on(&mut test);
    test.app.intent(Intent::Close);
    test.app.intent(Intent::Answer(Some(1)));

    // The stopped restore no longer blocks a backup from this stick.
    test.app.intent(Intent::StartBackup);
    assert!(test.app.backup_running());
    test.app.poll_restores();

    assert_eq!(test.app.take_effects(), vec![]);
    assert!(test.app.view().question.is_some());
}

#[test]
fn a_question_about_a_restore_that_has_ended_goes_away() {
    let mut test = Test::ready();
    restore_going_on(&mut test);
    assert!(test.intent(Intent::Close).question.is_some());

    restore(&mut test, RestoreIntent::Answer(Some(3)));

    // The window is only drawn again when a poll says that something changed.
    assert!(test.app.poll());
    assert_eq!(test.app.view().question, None);
    assert_eq!(test.app.take_effects(), vec![]);
}

#[test]
fn a_file_already_there_is_asked_about_once() {
    let mut test = Test::ready();
    let view = open_restore(&mut test, &[("Documents/letter.txt", b"Old")]);
    let documents = backed_up(&test, &view.home, "Documents");
    restore(&mut test, RestoreIntent::Toggle(documents));
    restore(&mut test, RestoreIntent::Restore);
    let view = restore_wait(&mut test, |view| view.question.is_some());
    let question = view.question.unwrap();
    assert_eq!(question.buttons[2], Text::RestoreSkip.get(en()));
    assert_eq!((question.cancel, question.default), (3, 1));

    restore(&mut test, RestoreIntent::Answer(Some(2)));
    restore_wait(&mut test, |view| !view.busy);
    assert_eq!(
        contents(&test.files, "/home/usera/Documents/letter.txt"),
        b"Dear"
    );
}

#[test]
fn a_folder_on_the_stick_is_refused() {
    let mut test = Test::ready();
    open_restore(&mut test, &[]);
    restore(&mut test, RestoreIntent::FolderChosen(PathBuf::from(ROOT)));
    let view = test.app.restore_view(VOLUME).unwrap();
    assert_eq!(view.result.as_deref(), Some(Text::RestoreOnStick.get(en())));
    assert!(!view.into_folder_chosen);

    restore(
        &mut test,
        RestoreIntent::FolderChosen(PathBuf::from("/home/usera/Old")),
    );
    let view = test.app.restore_view(VOLUME).unwrap();
    assert!(view.into_folder_chosen);
    assert_eq!(view.folder, "/home/usera/Old");
    assert_eq!(view.folder_note, Text::RestoreFolderChosen.get(en()));
}

#[test]
fn the_restore_window_closes_when_asked_or_when_its_stick_goes() {
    let mut test = Test::ready();
    open_restore(&mut test, &[]);
    restore(&mut test, RestoreIntent::Close);
    assert_eq!(
        test.app.take_effects(),
        vec![Effect::CloseRestore(VOLUME.to_owned())]
    );
    assert!(test.app.restore_view(VOLUME).is_none());

    open_restore(&mut test, &[]);
    test.sticks.set(Snapshot::default());
    let deadline = Instant::now() + Duration::from_secs(10);
    while test.app.restore_view(VOLUME).is_some() {
        assert!(Instant::now() < deadline);
        test.app.poll();
        thread::sleep(Duration::from_millis(2));
    }
    assert!(
        test.app
            .take_effects()
            .contains(&Effect::Gone(vec![VOLUME.to_owned()]))
    );
}

#[test]
fn the_restore_windows_close_with_babawus() {
    let mut test = Test::ready();
    open_restore(&mut test, &[]);
    test.app.intent(Intent::Close);
    assert_eq!(test.app.take_effects(), vec![Effect::Close]);
    assert!(test.app.restore_view(VOLUME).is_none());
}

/// The format view for the plugged-in stick, with Advanced on.
fn open_format(test: &mut Test) -> View {
    test.app.intent(Intent::SwitchAdvanced);
    test.app.intent(Intent::Answer(Some(1)));
    test.intent(Intent::Act(Action::Prepare))
}

#[test]
fn formatting_needs_a_good_label_and_the_users_understanding() {
    let mut test = Test::ready();

    let view = open_format(&mut test);
    let Screen::Format(FormatView::Choosing {
        target,
        can_format,
        warning,
        ..
    }) = view.screen
    else {
        panic!("{view:#?}")
    };
    assert!(target.is_some());
    assert!(warning.is_some());
    assert!(!can_format);

    test.app.intent(Intent::FormatUnderstood(true));
    let view = test.intent(Intent::FormatLabel("BAD/LABEL".to_owned()));
    let Screen::Format(FormatView::Choosing {
        can_format,
        label_problem,
        ..
    }) = view.screen
    else {
        panic!("{view:#?}")
    };
    assert!(!can_format);
    assert!(label_problem.is_some());

    let view = test.intent(Intent::FormatLabel("NEW".to_owned()));
    assert!(matches!(
        view.screen,
        Screen::Format(FormatView::Choosing {
            can_format: true,
            ..
        })
    ));
}

#[test]
fn formatting_runs_cannot_be_left_and_ends_with_its_result() {
    let mut test = Test::ready();
    open_format(&mut test);
    test.app.intent(Intent::FormatLabel("NEW".to_owned()));
    test.app.intent(Intent::FormatUnderstood(true));

    let view = test.intent(Intent::Erase);
    assert!(matches!(
        view.screen,
        Screen::Format(FormatView::Working { .. })
    ));
    assert!(!view.menu.advanced_enabled);
    // Until the app is polled again, formatting is still going on.
    test.app.take_effects();
    test.app.intent(Intent::Close);
    let view = test.intent(Intent::Back);
    assert!(matches!(
        view.screen,
        Screen::Format(FormatView::Working { .. })
    ));
    assert_eq!(test.app.take_effects(), vec![]);

    let view = test.wait_for(|view| matches!(view.screen, Screen::Format(FormatView::Result(_))));
    let Screen::Format(FormatView::Result(result)) = view.screen else {
        unreachable!()
    };
    assert!(result.succeeded);
    assert!(view.menu.advanced_enabled);
    let view = test.intent(Intent::Back);
    assert!(matches!(view.screen, Screen::Start(_)));
}

#[test]
fn of_two_sticks_with_the_same_id_the_selected_one_is_formatted() {
    let mut test = Test::ready();
    test.sticks.set(with_twin());
    test.wait_for(|view| start_view(view).rows.len() == 2);
    test.app
        .intent(Intent::Select(Some(TWIN_VOLUME.to_owned())));

    let view = open_format(&mut test);
    let Screen::Format(FormatView::Choosing { target, .. }) = view.screen else {
        panic!("{view:#?}")
    };
    assert_eq!(target.unwrap().contents, "PHOTOS (exFAT)");
    test.app.intent(Intent::FormatLabel("NEW".to_owned()));
    test.app.intent(Intent::FormatUnderstood(true));
    test.app.intent(Intent::Erase);
    test.wait_for(|view| matches!(view.screen, Screen::Format(FormatView::Result(_))));

    assert_eq!(*test.sticks.changed_drives.lock().unwrap(), [TWIN]);
}

#[test]
fn turning_advanced_off_leaves_the_format_view() {
    let mut test = Test::ready();
    open_format(&mut test);

    let view = test.intent(Intent::SwitchAdvanced);

    assert!(!view.menu.advanced_on);
    assert!(matches!(view.screen, Screen::Start(_)));
}

/// The setup of the ready stick, once it has been read.
fn open_setup(test: &mut Test) -> View {
    test.app.intent(Intent::Act(Action::ChangeSetup));
    test.wait_for(|view| matches!(view.screen, Screen::Setup(SetupView::Overview { .. })))
}

#[test]
fn the_setup_is_read_and_changes_wait_for_save() {
    let mut test = Test::ready();

    let view = open_setup(&mut test);
    let Screen::Setup(SetupView::Overview {
        shown,
        busy,
        notice,
        ..
    }) = view.screen
    else {
        unreachable!()
    };
    assert!(!busy);
    assert_eq!(notice, None);
    let account = &shown.computers[0].accounts[0];
    let (id, username) = (shown.computers[0].id.clone(), account.username.clone());

    test.app.intent(Intent::Setup(SetupEvent::Numbers {
        id,
        username,
        older_versions: 9,
        run_check_days: 3,
    }));
    test.app.intent(Intent::SaveSetup);
    let view = test.wait_for(|view| {
        matches!(
            &view.screen,
            Screen::Setup(SetupView::Overview {
                busy: false,
                notice: Some(_),
                ..
            })
        )
    });
    let Screen::Setup(SetupView::Overview { notice, .. }) = view.screen else {
        unreachable!()
    };
    assert_eq!(notice.as_deref(), Some(Text::SetupSaved.get(en())));
}

#[test]
fn leaving_the_setup_with_unsaved_changes_asks_first() {
    let mut test = Test::ready();
    let view = open_setup(&mut test);
    let Screen::Setup(SetupView::Overview { shown, .. }) = view.screen else {
        unreachable!()
    };
    test.app.intent(Intent::Setup(SetupEvent::Numbers {
        id: shown.computers[0].id.clone(),
        username: shown.computers[0].accounts[0].username.clone(),
        older_versions: 9,
        run_check_days: 3,
    }));

    test.app.intent(Intent::Back);
    let question = test.question();
    assert_eq!(question.message, Text::SetupDiscardQuestion.get(en()));
    let view = test.intent(Intent::Answer(Some(0)));
    assert!(matches!(view.screen, Screen::Setup(_)));

    test.app.intent(Intent::Close);
    let view = test.intent(Intent::Answer(Some(1)));
    assert!(matches!(view.screen, Screen::Start(_)));
    assert_eq!(test.app.take_effects(), vec![Effect::Close]);
}

fn choose_view(view: &View) -> &ChooseView {
    match &view.screen {
        Screen::Choose(choose) => choose,
        _ => panic!("{view:#?}"),
    }
}

/// Opens "Choose what to back up…", and waits for the totals.
fn open_choose(test: &mut Test) -> View {
    open_setup(test);
    test.app.intent(Intent::OpenChoose);
    test.wait_for(|view| !choose_view(view).counting)
}

#[test]
fn choose_what_to_back_up_opens_over_the_setup_and_its_choice_waits_for_save() {
    let mut test = Test::ready();
    let view = open_choose(&mut test);
    let choose = choose_view(&view);
    assert!(choose.heading.contains("usera"), "{}", choose.heading);

    test.app
        .intent(Intent::Choose(ChooseEvent::Pattern("*.bak".to_owned())));
    test.app.intent(Intent::Choose(ChooseEvent::AddPattern));
    test.app.intent(Intent::Back);
    assert_eq!(
        test.question().message,
        Text::SetupDiscardQuestion.get(en())
    );
    test.app.intent(Intent::Answer(Some(0)));

    let view = test.intent(Intent::CloseChoose(true));
    assert!(matches!(
        view.screen,
        Screen::Setup(SetupView::Overview { .. })
    ));
    test.app.intent(Intent::Back);
    assert_eq!(
        test.question().message,
        Text::SetupDiscardQuestion.get(en())
    );
}

#[test]
fn cancel_in_choose_what_to_back_up_drops_the_choice() {
    let mut test = Test::ready();
    open_choose(&mut test);
    test.app
        .intent(Intent::Choose(ChooseEvent::Pattern("*.bak".to_owned())));
    test.app.intent(Intent::Choose(ChooseEvent::AddPattern));

    let view = test.intent(Intent::CloseChoose(false));
    assert!(matches!(view.screen, Screen::Setup(_)));
    let view = test.intent(Intent::Back);
    assert!(view.question.is_none(), "{view:#?}");
}

#[test]
fn a_name_pattern_is_checked_and_the_field_emptied_once_added() {
    let mut test = Test::ready();
    open_choose(&mut test);
    let view = test.intent(Intent::Choose(ChooseEvent::Pattern("a/b".to_owned())));
    assert_eq!(choose_view(&view).pattern, "a/b");
    let view = test.intent(Intent::Choose(ChooseEvent::AddPattern));
    assert_eq!(
        choose_view(&view).pattern_problem,
        Some(Text::ChoosePatternSlash.get(en()))
    );
    let view = test.intent(Intent::Choose(ChooseEvent::Pattern("*.bak".to_owned())));
    assert_eq!(choose_view(&view).pattern_problem, None);

    let revision = choose_view(&view).revision;
    let view = test.intent(Intent::Choose(ChooseEvent::AddPattern));
    let choose = choose_view(&view);
    assert!(choose.patterns.contains(&"*.bak".to_owned()));
    assert_eq!(choose.pattern, "");
    assert!(choose.revision > revision);
    assert!(choose.counting);

    let view = test.intent(Intent::Choose(ChooseEvent::RemovePattern(
        "*.bak".to_owned(),
    )));
    assert!(!choose_view(&view).patterns.contains(&"*.bak".to_owned()));
}

#[test]
fn chosen_names_the_stick_cannot_store_follow_the_choice() {
    let mut test = with_a_bad_name();
    let view = open_choose(&mut test);
    let names = choose_view(&view).names.clone().expect("a name");
    assert_eq!(names.title, Text::NamesTitleOne.get(en()));
    let odd = Entry {
        name: "a: b.txt".to_owned(),
        relative: "Documents/a: b.txt".into(),
        kind: FileKind::File,
        text: true,
    };

    let view = test.intent(Intent::Choose(ChooseEvent::Toggle(odd.clone())));
    let choose = choose_view(&view);
    assert!(choose.counting);
    assert!(
        choose.names.is_some(),
        "it stays until the new ones are known"
    );
    let view = test.wait_for(|view| !choose_view(view).counting);
    assert_eq!(choose_view(&view).names, None);

    test.app.intent(Intent::Choose(ChooseEvent::Toggle(odd)));
    let view = test.wait_for(|view| !choose_view(view).counting);
    assert!(choose_view(&view).names.is_some());
}

#[test]
fn a_whole_home_folder_has_only_the_names_in_it_listed() {
    let mut test = with_a_bad_name();
    let view = open_choose(&mut test);
    let home = choose_view(&view).home.clone();
    test.app.intent(Intent::Choose(ChooseEvent::Toggle(home)));

    let view = test.wait_for(|view| !choose_view(view).counting);

    let names = choose_view(&view).names.clone().expect("a name");
    assert_eq!(names.title, Text::NamesTitleOne.get(en()));
}

#[test]
fn the_tree_lists_the_home_folder_and_a_click_ticks_a_row() {
    let mut test = Test::ready();
    let view = open_choose(&mut test);
    let home = choose_view(&view).home.clone();
    let children = test.app.choose_children(&home);
    let documents = children
        .iter()
        .find(|entry| entry.name == "Documents")
        .unwrap_or_else(|| panic!("{children:#?}"))
        .clone();
    assert!(!test.app.choose_row(&documents).unwrap().ticked);
    assert_eq!(choose_view(&view).totals, Text::ChooseNothing.get(en()));

    let view = test.intent(Intent::Choose(ChooseEvent::Toggle(documents.clone())));
    assert!(test.app.choose_row(&documents).unwrap().ticked);
    assert!(choose_view(&view).counting);
    let view = test.wait_for(|view| !choose_view(view).counting);
    assert_ne!(choose_view(&view).totals, Text::ChooseNothing.get(en()));
}

#[test]
fn removing_an_account_asks_first() {
    let mut test = Test::ready();
    let view = open_setup(&mut test);
    let Screen::Setup(SetupView::Overview { shown, .. }) = view.screen else {
        unreachable!()
    };
    let computer = &shown.computers[0];

    test.app.intent(Intent::Setup(SetupEvent::RemoveAccount {
        id: computer.id.clone(),
        folder: computer.folder.clone(),
        username: "usera".to_owned(),
    }));

    let question = test.question();
    assert_eq!(question.buttons[1], Text::SetupRemoveConfirm.get(en()));
    test.app.intent(Intent::Answer(Some(1)));
    test.app.intent(Intent::Back);
    assert_eq!(
        test.question().message,
        Text::SetupDiscardQuestion.get(en())
    );
}
