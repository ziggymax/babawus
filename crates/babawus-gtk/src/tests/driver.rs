//! Drives the real window in a test: Babawus on the core's fakes, with everything found by the
//! text the user sees.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Once};
use std::time::{Duration, Instant, SystemTime};

use babawus_core::config::{Config, save};
use babawus_core::error::Kind;
use babawus_core::fs::fake::{FakeFs, Held};
use babawus_core::fs::{FileKind, FileSystem, read};
use babawus_core::identity::computer_id;
use babawus_core::language::{self, Languages};
use babawus_core::media::{Block, Drive, Snapshot, Volume};
use babawus_core::ports::fake::{
    FakeClock, FakeIdentity, FakeLocations, FakeLocks, FakeRandomness, FakeSticks, UTC,
};
use babawus_core::ports::{Clock, EjectError, Ejected, Locks, Ports, Sticks};
use babawus_core::settings::Settings;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Button, CheckButton, Label, ListBox, ListBoxRow, ListView,
    MenuButton, SingleSelection, SpinButton, TreeExpander, Widget, gio, glib,
};

use crate::window;

/// How long something may take to show.
const PATIENCE: Duration = Duration::from_secs(10);
const MACHINE: &str = "0123456789abcdef0123456789abcdef";

/// Babawus in a test, on a fake computer. Dropping it closes its windows.
pub struct Babawus {
    app: Application,
    ports: Arc<Ports>,
    files: Arc<FakeFs>,
    sticks: Arc<FakeSticks>,
    clock: Arc<FakeClock>,
    locks: Arc<FakeLocks>,
}

impl Babawus {
    /// A computer with no stick in, and English chosen. Babawus isn't started yet.
    pub fn new() -> Self {
        static LANGUAGES: Once = Once::new();
        let files = Arc::new(FakeFs::new());
        LANGUAGES.call_once(|| {
            // The languages come from the source tree, through a fake file system like the rest.
            let folder = language::folder(&FakeLocations::default());
            for file in std::fs::read_dir(&folder).expect("the languages folder") {
                let path = file.expect("a language file").path();
                let text = std::fs::read(&path).expect("a language file");
                files.add_file(&path, &text, SystemTime::UNIX_EPOCH);
            }
            let loaded = Languages::load(&*files, &folder).expect("the languages");
            window::set_languages(loaded.languages);
        });
        let sticks = Arc::new(FakeSticks::default());
        let locks = Arc::new(FakeLocks::default());
        let connect = Arc::clone(&sticks);
        // 15 January 2027, 8:00.
        let clock = Arc::new(FakeClock::at(
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
        ));
        let ports = Arc::new(Ports {
            files: Arc::clone(&files) as Arc<dyn FileSystem>,
            identity: Arc::new(FakeIdentity::default()),
            locations: Arc::new(FakeLocations::default()),
            clock: Arc::clone(&clock) as Arc<dyn Clock>,
            randomness: Arc::new(FakeRandomness::new()),
            locks: Arc::clone(&locks) as Arc<dyn Locks>,
            connect_sticks: Box::new(move || Ok(Arc::clone(&connect) as Arc<dyn Sticks>)),
        });
        let english = Settings {
            language: Some("en".to_owned()),
        };
        english
            .save(&*files, &ports.locations.settings_file())
            .expect("the settings");
        let app = Application::default();
        app.register(None::<&gio::Cancellable>)
            .expect("the application");
        Self {
            app,
            ports,
            files,
            sticks,
            clock,
            locks,
        }
    }

    /// Adds a file to the user's home folder.
    pub fn add_file(&self, path: &str, data: &[u8]) {
        self.files
            .add_file(self.in_home(path), data, self.clock.now());
    }

    /// Adds files of every kind that a backup treats in its own way: some that are backed
    /// up, two whose names a stick can't store, and one that is left out by its name.
    pub fn add_test_files(&self) {
        self.add_file("BabawusTest/Letters/anna.txt", b"Dear Anna");
        self.add_file("BabawusTest/Letters/notes.tmp", b"Scratch");
        self.add_file("BabawusTest/Letters/old/draft.txt", b"A draft");
        self.add_file("BabawusTest/Photos/big.bin", b"Big");
        self.add_file("BabawusTest/meeting: notes.txt", b"Notes");
        self.add_file("BabawusTest/aux.txt", b"More");
    }

    /// Adds a file that can't be read to the user's home folder.
    pub fn add_unreadable_file(&self, path: &str) {
        self.add_file(path, b"Secret");
        self.files.fail_path(self.in_home(path), Kind::NoPermission);
    }

    pub fn in_home(&self, path: &str) -> PathBuf {
        self.ports.locations.home_folder().join(path)
    }

    /// What is in a file, if it is there.
    pub fn contents(&self, path: impl AsRef<Path>) -> Option<String> {
        let data = read(&*self.files, path.as_ref()).ok()?;
        Some(String::from_utf8(data).unwrap())
    }

    /// Every file in the folder and the folders in it. A folder that isn't there has none.
    pub fn files_below(&self, folder: &str) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut folders = vec![PathBuf::from(folder)];
        while let Some(folder) = folders.pop() {
            for name in self.files.read_dir(&folder).unwrap_or_default() {
                let path = folder.join(name);
                match self.files.metadata(&path).unwrap().kind {
                    FileKind::Dir => folders.push(path),
                    _ => found.push(path),
                }
            }
        }
        found
    }

    /// The names in a folder.
    pub fn names_in(&self, folder: impl AsRef<Path>) -> Vec<String> {
        let names = self.files.read_dir(folder.as_ref()).unwrap().into_iter();
        names.map(|name| name.into_string().unwrap()).collect()
    }

    /// Lets time pass.
    pub fn later(&self, time: Duration) {
        self.clock.set(self.clock.now() + time);
    }

    /// Keeps the file or the stick's flush at `path` waiting until what this gives is dropped.
    pub fn hold(&self, path: impl AsRef<Path>) -> Held {
        self.files.hold(path)
    }

    /// Pulls the stick out while a backup to it goes on, and lets go of `held`. The fake has one
    /// file system for the computer and the stick, so both fail until [`Self::put_back`].
    pub fn pull_out_during(&self, held: Held) {
        self.files.pull_at_step(self.files.steps() + 1);
        drop(held);
    }

    pub fn put_back(&self) {
        self.files.reinsert();
    }

    /// Presses the round Eject button of the stick named `name` in the list.
    pub fn press_eject(&self, name: &str) {
        let button = all::<Button>(&self.stick_row(name)).remove(0);
        assert!(button.is_sensitive());
        button.emit_clicked();
    }

    /// Ejects a stick with `press`, which leaves `left` plugged in. `during` is called while it is
    /// being ejected.
    pub fn eject(&self, press: impl FnOnce(), during: impl FnOnce(), left: &[Stick]) {
        // The fake ejects only once it can read its result.
        let result = self.sticks.ejected.lock().unwrap();
        let ejecting = || self.sticks.changed_drives.lock().unwrap().len();
        let before = ejecting();
        press();
        during();
        // The stick may go only once the thread that ejects it has found it.
        wait_for("the stick to be ejected", || {
            (ejecting() > before).then_some(())
        });
        self.plug_in(left);
        drop(result);
    }

    /// What ejecting a stick comes to from now on, if it fails.
    pub fn ejecting_fails(&self, error: EjectError) {
        *self.sticks.ejected.lock().unwrap() = Err(error);
    }

    pub fn ejecting_works(&self) {
        *self.sticks.ejected.lock().unwrap() = Ok(Ejected::PoweredOff);
    }

    /// Plugs in BACKUP-A, set up for this computer and user, with nothing chosen.
    pub fn plug_in_stick(&self) {
        self.set_up(A, &[]);
        self.plug_in(&[A]);
    }

    /// Sets up the stick for this computer and user, to back up `selected`.
    pub fn set_up(&self, stick: Stick, selected: &[&str]) {
        let user = glib::user_name();
        self.set_up_for(stick, &user.to_string_lossy(), selected);
    }

    /// Sets up the stick for the account `user` on this computer.
    pub fn set_up_for(&self, stick: Stick, user: &str, selected: &[&str]) {
        let id = computer_id(MACHINE).expect("a computer ID");
        let mut config = Config::new();
        config.add_computer(&id, "mint", "mint", &[]).unwrap();
        config.add_account(&id, user).unwrap();
        let account = &mut config.computers[0].accounts[0];
        account.selected = selected.iter().map(|path| (*path).to_owned()).collect();
        self.save_setup(stick, &config);
    }

    /// Puts an empty setup on the stick, as formatting does.
    pub fn prepare(&self, stick: Stick) {
        self.save_setup(stick, &Config::new());
    }

    /// Puts a file of the user's own on the stick.
    pub fn add_photo(&self, stick: Stick) {
        let path = Path::new(stick.root).join("holiday.jpg");
        self.files.add_file(path, b"", SystemTime::UNIX_EPOCH);
    }

    /// Whether the file of [`Self::add_photo`] is still there.
    pub fn has_photo(&self, stick: Stick) -> bool {
        let path = Path::new(stick.root).join("holiday.jpg");
        self.files.metadata(&path).is_ok()
    }

    fn save_setup(&self, stick: Stick, config: &Config) {
        let root = Path::new(stick.root);
        self.add_photo(stick);
        self.files.create_dir(&root.join(".babawus")).unwrap();
        save(&*self.files, &UTC, root, config).unwrap();
    }

    /// Makes `sticks` the ones that are plugged in.
    pub fn plug_in(&self, sticks: &[Stick]) {
        self.sticks.set(snapshot(sticks));
    }

    /// Formats the stick that is shown in "Prepare a stick", which becomes `stick` among
    /// `plugged_in`. `during` is called while it is being formatted.
    pub fn format(&self, stick: Stick, plugged_in: &[Stick], during: impl FnOnce()) {
        // The fake formats only once it can read its result.
        let mut result = self.sticks.formatted.lock().unwrap();
        *result = Ok(stick.root.into());
        press("Erase and format");
        during();
        // The system reports the new file system before formatting is done, which ends with
        // writing an empty setup.
        wait_for("formatting to start", || {
            (!self.sticks.changed_drives.lock().unwrap().is_empty()).then_some(())
        });
        self.plug_in(plugged_in);
        self.prepare(stick);
        drop(result);
        sees(&format!("{} is ready", stick.label.unwrap()));
    }

    /// The setup file on the stick.
    pub fn setup_file(&self, stick: Stick) -> String {
        let data = read(&*self.files, &setup_path(stick)).expect("a setup");
        String::from_utf8(data).unwrap()
    }

    /// Changes the setup file on the stick by hand, outside Babawus.
    pub fn change_setup_file(&self, stick: Stick, from: &str, to: &str) {
        let text = self.setup_file(stick);
        assert!(text.contains(from), "no {from:?} in {text}");
        let text = text.replace(from, to);
        self.files
            .add_file(setup_path(stick), text.as_bytes(), SystemTime::UNIX_EPOCH);
    }

    /// Selects the stick named `name` in the list.
    pub fn select(&self, name: &str) {
        let row = self.stick_row(name);
        let list = row.parent().and_downcast::<ListBox>().unwrap();
        list.select_row(Some(&row));
    }

    /// The name of the stick that is selected, once one is.
    pub fn selected(&self) -> String {
        wait_for("a selected stick", || {
            let row = self
                .stick_rows()
                .into_iter()
                .find(ListBoxRow::is_selected)?;
            Some(all::<Label>(&row).remove(0).text().to_string())
        })
    }

    /// The names of the sticks in the list.
    pub fn sticks(&self) -> Vec<String> {
        let rows = self.stick_rows().into_iter();
        rows.map(|row| all::<Label>(&row).remove(0).text().to_string())
            .collect()
    }

    /// The row of the stick named `name`, once it is in the list.
    pub fn stick_row(&self, name: &str) -> ListBoxRow {
        wait_for(&format!("the stick {name:?}"), || {
            self.stick_rows().into_iter().find(|row| {
                let labels = all::<Label>(row);
                labels.first().is_some_and(|label| label.text() == name)
            })
        })
    }

    /// Waits until the list shows `status` below the name of the stick named `name`.
    pub fn sees_in_list(&self, name: &str, status: &str) {
        wait_for(&format!("{name:?} with {status:?}"), || {
            let row = self.stick_row(name);
            (all::<Label>(&row)[1].text() == status).then_some(())
        });
    }

    fn stick_rows(&self) -> Vec<ListBoxRow> {
        let mut rows = all::<ListBoxRow>(&self.main_window());
        rows.retain(|row| row.has_css_class("babawus-stick-row"));
        rows
    }

    /// Whether the menu item `advanced` or `reminder` is ticked.
    pub fn is_ticked(&self, action: &str) -> bool {
        let state = self.main_window().action_state(action);
        state.and_then(|state| state.get()).unwrap()
    }

    /// Turns Advanced on, and says so when asked.
    pub fn turn_advanced_on(&self) {
        self.choose(&["Advanced"]);
        press("Continue");
        self.sees_marker();
    }

    /// Waits for the orange marker in the title bar.
    pub fn sees_marker(&self) {
        wait_for("the Advanced marker", || self.has_marker().then_some(()));
    }

    pub fn has_marker(&self) -> bool {
        let mut labels = all::<Label>(&self.main_window()).into_iter();
        labels.any(|label| label.has_css_class("babawus-advanced"))
    }

    /// From now on, the list of skipped files can't be written. One that is written would open in
    /// this computer's own text editor.
    pub fn writing_lists_fails(&self) {
        let list = "/run/user/1000/babawus-skipped-BACKUP-A.txt";
        self.files.fail_path(list, Kind::NoSpace);
    }

    /// Asks the main window to close, as its close button does.
    pub fn ask_to_close(&self) {
        self.main_window().close();
    }

    /// Who has Babawus open on this computer, if it is another account.
    pub fn locks(&self) -> Arc<FakeLocks> {
        Arc::clone(&self.locks)
    }

    /// The application, and what it runs on, to start it in another way.
    pub fn parts(&self) -> (&Application, &Arc<Ports>) {
        (&self.app, &self.ports)
    }

    /// The names of the menu's items.
    pub fn menu(&self) -> Vec<String> {
        let button = all::<MenuButton>(&self.main_window()).remove(0);
        let menu = button.menu_model().expect("a menu");
        (0..menu.n_items())
            .map(|index| label_of(&menu, index))
            .collect()
    }

    /// Opens the main window.
    pub fn start(&self) {
        window::show(&self.app, Arc::clone(&self.ports));
    }

    /// Closes the main window, as its close button does, and waits for every window to go.
    pub fn close(&self) {
        self.main_window().close();
        self.sees_it_closed();
    }

    /// Waits for every window to go.
    pub fn sees_it_closed(&self) {
        wait_for("every window to close", || {
            self.app.windows().is_empty().then_some(())
        });
    }

    fn main_window(&self) -> ApplicationWindow {
        self.app
            .windows()
            .into_iter()
            .find_map(|window| window.downcast::<ApplicationWindow>().ok())
            .expect("the main window")
    }

    /// The window titled `title`, once there is one.
    pub fn window(&self, title: &str) -> gtk4::Window {
        wait_for(&format!("the window {title:?}"), || {
            let mut windows = self.app.windows().into_iter();
            windows.find(|window| window.title().as_deref() == Some(title))
        })
    }

    pub fn window_count(&self) -> usize {
        self.app.windows().len()
    }

    /// The names in the submenu named `name` of the menu, in order, with a mark on the chosen one.
    pub fn submenu(&self, name: &str) -> Vec<String> {
        let (menu, index) = self.menu_item(&[name]);
        let submenu = menu.item_link(index, gio::MENU_LINK_SUBMENU).unwrap();
        (0..submenu.n_items())
            .map(|index| {
                let target = submenu.item_attribute_value(index, "target", None);
                let chosen = self.main_window().action_state("language") == target;
                let label = label_of(&submenu, index);
                if chosen { format!("{label} *") } else { label }
            })
            .collect()
    }

    /// Chooses an item in the menu, such as `["Language", "Dansk"]`.
    pub fn choose(&self, path: &[&str]) {
        let (menu, index) = self.menu_item(path);
        let action = menu
            .item_attribute_value(index, "action", None)
            .and_then(|action| action.get::<String>())
            .expect("the item does something");
        let target = menu.item_attribute_value(index, "target", None);
        let window = self.main_window();
        WidgetExt::activate_action(&window, &action, target.as_ref()).expect("a known action");
    }

    fn menu_item(&self, path: &[&str]) -> (gio::MenuModel, i32) {
        let button = all::<MenuButton>(&self.main_window()).remove(0);
        let mut menu = button.menu_model().expect("a menu");
        for (depth, name) in path.iter().enumerate() {
            let index = (0..menu.n_items())
                .find(|&index| label_of(&menu, index) == *name)
                .unwrap_or_else(|| panic!("no {name:?} in the menu"));
            if depth + 1 == path.len() {
                return (menu, index);
            }
            menu = menu
                .item_link(index, gio::MENU_LINK_SUBMENU)
                .expect("a submenu");
        }
        panic!("no item was named");
    }
}

impl Drop for Babawus {
    fn drop(&mut self) {
        for window in self.app.windows() {
            window.destroy();
        }
    }
}

/// A stick for the tests, with one exFAT file system if it has a label, and blank otherwise.
#[derive(Clone, Copy)]
pub struct Stick {
    drive: &'static str,
    pub label: Option<&'static str>,
    /// Where its file system is mounted.
    root: &'static str,
    size: u64,
}

/// A blank stick, which the list calls "15.5 GB".
pub const BLANK_A: Stick = Stick {
    drive: "a",
    label: None,
    root: "",
    size: 15_502_147_584,
};
/// The same stick, formatted.
pub const A: Stick = Stick {
    label: Some("BACKUP-A"),
    root: "/media/usera/BACKUP-A",
    ..BLANK_A
};
/// Another blank stick, which the list calls "31.0 GB".
pub const BLANK_B: Stick = Stick {
    drive: "b",
    label: None,
    root: "",
    size: 31_004_295_168,
};
/// The same stick, formatted.
pub const B: Stick = Stick {
    label: Some("BACKUP-B"),
    root: "/media/usera/BACKUP-B",
    ..BLANK_B
};

fn setup_path(stick: Stick) -> PathBuf {
    Path::new(stick.root).join(".babawus/babawus_config")
}

/// What the system reports with `sticks` plugged in.
fn snapshot(sticks: &[Stick]) -> Snapshot {
    let mut snapshot = Snapshot::default();
    for stick in sticks {
        let drive = format!("/org/freedesktop/UDisks2/drives/{}", stick.drive);
        let disk = format!("/org/freedesktop/UDisks2/block_devices/sd{}", stick.drive);
        let volume = format!("{disk}1");
        snapshot.drives.push(Drive {
            object_path: drive.clone(),
            id: format!("Kingston-DataTraveler-3.0-{}", stick.drive),
            vendor: "Kingston".to_owned(),
            model: "DataTraveler 3.0".to_owned(),
            size: stick.size,
            removable: true,
            connection_bus: "usb".to_owned(),
            can_power_off: true,
        });
        snapshot.blocks.push(Block {
            object_path: disk.clone(),
            drive: drive.clone(),
            size: stick.size,
            ..Block::default()
        });
        let Some(label) = stick.label else { continue };
        snapshot.volumes.push(Volume {
            object_path: volume.clone(),
            drive: drive.clone(),
            label: label.to_owned(),
            file_system: "exfat".to_owned(),
            mount_point: Some(stick.root.into()),
            read_only: false,
            size: stick.size,
        });
        snapshot.blocks.push(Block {
            object_path: volume,
            drive,
            partition_of: Some(disk),
            size: stick.size,
            mount_points: vec![stick.root.into()],
            ..Block::default()
        });
    }
    snapshot
}

fn label_of(menu: &gio::MenuModel, index: i32) -> String {
    menu.item_attribute_value(index, "label", None)
        .and_then(|label| label.get())
        .unwrap_or_default()
}

/// Lets GTK work until `ready` gives something, and gives that.
pub fn wait_for<T>(what: &str, ready: impl Fn() -> Option<T>) -> T {
    let deadline = Instant::now() + PATIENCE;
    loop {
        while glib::MainContext::default().iteration(false) {}
        if let Some(found) = ready() {
            return found;
        }
        assert!(
            Instant::now() < deadline,
            "waited in vain for {what}. The windows show:\n{}",
            shown_texts().join("\n")
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Every widget of the kind `T` that shows below `parent`, in order.
pub fn all<T: IsA<Widget>>(parent: &impl IsA<Widget>) -> Vec<T> {
    let mut found = Vec::new();
    let mut child = parent.first_child();
    while let Some(widget) = child {
        if widget.is_mapped() {
            found.extend(widget.clone().downcast::<T>());
            found.extend(all::<T>(&widget));
        }
        child = widget.next_sibling();
    }
    found
}

/// Every widget of the kind `T` that shows in any window.
pub fn everywhere<T: IsA<Widget>>() -> Vec<T> {
    let windows = gtk4::Window::list_toplevels();
    windows.iter().flat_map(all::<T>).collect()
}

pub fn shown_texts() -> Vec<String> {
    let labels = everywhere::<Label>().into_iter();
    labels.map(|label| label.text().to_string()).collect()
}

/// Waits until a label says exactly `text`.
pub fn sees(text: &str) {
    wait_for(&format!("{text:?}"), || {
        shown_texts()
            .iter()
            .any(|shown| shown == text)
            .then_some(())
    });
}

/// Waits until no label says `text`.
pub fn sees_no(text: &str) {
    wait_for(&format!("no {text:?}"), || {
        shown_texts()
            .iter()
            .all(|shown| shown != text)
            .then_some(())
    });
}

/// Waits until a text that shows contains `part`.
pub fn sees_part(part: &str) {
    wait_for(&format!("a text with {part:?}"), || {
        let texts = shown_texts();
        texts.iter().any(|text| text.contains(part)).then_some(())
    });
}

/// Presses the button that says `name`, or has it as its tooltip, once it can be pressed.
pub fn press(name: &str) {
    let button = wait_for(&format!("the button {name:?}"), || {
        everywhere::<Button>().into_iter().find(|button| {
            button.is_sensitive()
                && (button.label().as_deref() == Some(name)
                    || button.tooltip_text().as_deref() == Some(name))
        })
    });
    button.emit_clicked();
}

/// The button that says `name`, if it shows.
pub fn button(name: &str) -> Option<Button> {
    let mut buttons = everywhere::<Button>().into_iter();
    buttons.find(|button| button.label().as_deref() == Some(name))
}

/// Whether the button that says `name` can be pressed. It has to show.
pub fn can_press(name: &str) -> bool {
    button(name)
        .unwrap_or_else(|| panic!("no button {name:?}"))
        .is_sensitive()
}

/// Ticks or unticks the box that says `text`.
pub fn tick(text: &str) {
    let check = wait_for(&format!("the tick box {text:?}"), || {
        let mut checks = everywhere::<CheckButton>().into_iter();
        checks.find(|check| check.label().as_deref() == Some(text))
    });
    assert!(check.activate(), "the tick box can't be clicked");
}

/// The number field beside the text `name`.
pub fn number(name: &str) -> SpinButton {
    wait_for(&format!("the number beside {name:?}"), || {
        let label = everywhere::<Label>()
            .into_iter()
            .find(|label| label.text() == name)?;
        label.next_sibling().and_downcast::<SpinButton>()
    })
}

/// A row of the tree in "Choose what to back up…".
pub struct TreeRow {
    expander: TreeExpander,
    check: CheckButton,
    name: Label,
}

/// The row named `name`, once it shows.
pub fn row(name: &str) -> TreeRow {
    wait_for(&format!("the row {name:?}"), || {
        everywhere::<TreeExpander>()
            .into_iter()
            .find_map(|expander| {
                let label = all::<Label>(&expander)
                    .into_iter()
                    .find(|label| label.text() == name)?;
                Some(TreeRow {
                    check: all::<CheckButton>(&expander).pop()?,
                    name: label,
                    expander,
                })
            })
    })
}

impl TreeRow {
    /// Opens or closes the folder, as a click on its arrow does.
    pub fn open(&self) {
        self.expander
            .activate_action("listitem.toggle-expand", None)
            .expect("a folder");
    }

    /// Selects the row, as a click on it does.
    pub fn select(&self) {
        let view = self.expander.ancestor(ListView::static_type());
        let view = view.and_downcast::<ListView>().expect("a list");
        let model = view.model().and_downcast::<SingleSelection>().unwrap();
        let row = self.expander.list_row().expect("a row");
        model.set_selected(row.position());
    }

    /// Clicks the tick box.
    pub fn click(&self) {
        assert!(self.check.activate(), "the tick box can't be clicked");
    }

    /// How the row looks: `[x]`, `[ ]` or `[-]`, its name, crossed out as `~name~`, and its note.
    pub fn looks(&self) -> String {
        let check = match (self.check.is_inconsistent(), self.check.is_active()) {
            (true, _) => "[-]",
            (false, true) => "[x]",
            (false, false) => "[ ]",
        };
        let mut looks = format!("{check} {}", self.name.text());
        if self.name.label().starts_with("<s>") {
            looks = format!("{check} ~{}~", self.name.text());
        }
        for note in all::<Label>(&self.expander) {
            if note != self.name {
                looks = format!("{looks} ({})", note.text());
            }
        }
        looks
    }
}
