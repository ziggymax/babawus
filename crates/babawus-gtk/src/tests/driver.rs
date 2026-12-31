//! Drives the real window in a test: Babawus on the core's fakes, with everything found by the
//! text the user sees.

use std::path::Path;
use std::sync::{Arc, Once};
use std::time::{Duration, Instant, SystemTime};

use babawus_core::config::{Config, save};
use babawus_core::fs::FileSystem;
use babawus_core::fs::fake::FakeFs;
use babawus_core::identity::computer_id;
use babawus_core::language::{self, Languages};
use babawus_core::media::{Block, Drive, Snapshot, Volume};
use babawus_core::ports::fake::{
    FakeClock, FakeIdentity, FakeLocations, FakeLocks, FakeRandomness, FakeSticks, UTC,
};
use babawus_core::ports::{Ports, Sticks};
use babawus_core::settings::Settings;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Button, CheckButton, Label, MenuButton, TreeExpander, Widget,
    gio, glib,
};

use crate::window;

/// How long something may take to show.
const PATIENCE: Duration = Duration::from_secs(10);
const ROOT: &str = "/media/usera/BACKUP-A";
const MACHINE: &str = "0123456789abcdef0123456789abcdef";

/// Babawus in a test, on a fake computer. Dropping it closes its windows.
pub struct Babawus {
    app: Application,
    ports: Arc<Ports>,
    files: Arc<FakeFs>,
    sticks: Arc<FakeSticks>,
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
        let connect = Arc::clone(&sticks);
        let ports = Arc::new(Ports {
            files: Arc::clone(&files) as Arc<dyn FileSystem>,
            identity: Arc::new(FakeIdentity::default()),
            locations: Arc::new(FakeLocations::default()),
            clock: Arc::new(FakeClock::at(
                SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
            )),
            randomness: Arc::new(FakeRandomness::new()),
            locks: Arc::new(FakeLocks::default()),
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
        }
    }

    /// Adds a file to the user's home folder.
    pub fn add_file(&self, path: &str, data: &[u8]) {
        let home = self.ports.locations.home_folder();
        self.files
            .add_file(home.join(path), data, SystemTime::UNIX_EPOCH);
    }

    /// Plugs in a stick that is set up for this computer and user.
    pub fn plug_in_stick(&self) {
        let id = computer_id(MACHINE).expect("a computer ID");
        let mut config = Config::new();
        config.add_computer(&id, "mint", "mint", &[]).unwrap();
        let user = glib::user_name();
        config.add_account(&id, &user.to_string_lossy()).unwrap();
        let root = Path::new(ROOT);
        self.files
            .add_file(root.join("holiday.jpg"), b"", SystemTime::UNIX_EPOCH);
        self.files.create_dir(&root.join(".babawus")).unwrap();
        save(&*self.files, &UTC, root, &config).unwrap();
        self.sticks.set(stick());
    }

    /// Opens the main window.
    pub fn start(&self) {
        window::show(&self.app, Arc::clone(&self.ports));
    }

    /// Closes the main window, as its close button does, and waits for every window to go.
    pub fn close(&self) {
        self.main_window().close();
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

/// A stick with one exFAT file system labelled BACKUP-A, mounted at [`ROOT`].
fn stick() -> Snapshot {
    let drive = "/org/freedesktop/UDisks2/drives/Kingston";
    let disk = "/org/freedesktop/UDisks2/block_devices/sdb";
    let volume = "/org/freedesktop/UDisks2/block_devices/sdb1";
    Snapshot {
        drives: vec![Drive {
            object_path: drive.to_owned(),
            id: "Kingston-DataTraveler-3.0-0001".to_owned(),
            vendor: "Kingston".to_owned(),
            model: "DataTraveler 3.0".to_owned(),
            size: 15_502_147_584,
            removable: true,
            connection_bus: "usb".to_owned(),
            can_power_off: true,
        }],
        volumes: vec![Volume {
            object_path: volume.to_owned(),
            drive: drive.to_owned(),
            label: "BACKUP-A".to_owned(),
            file_system: "exfat".to_owned(),
            mount_point: Some(ROOT.into()),
            read_only: false,
            size: 15_500_000_000,
        }],
        blocks: vec![
            Block {
                object_path: disk.to_owned(),
                drive: drive.to_owned(),
                size: 15_502_147_584,
                ..Block::default()
            },
            Block {
                object_path: volume.to_owned(),
                drive: drive.to_owned(),
                partition_of: Some(disk.to_owned()),
                size: 15_500_000_000,
                mount_points: vec![ROOT.into()],
                ..Block::default()
            },
        ],
    }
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
fn everywhere<T: IsA<Widget>>() -> Vec<T> {
    let windows = gtk4::Window::list_toplevels();
    windows.iter().flat_map(all::<T>).collect()
}

fn shown_texts() -> Vec<String> {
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
