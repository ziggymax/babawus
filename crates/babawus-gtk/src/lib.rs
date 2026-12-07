//! Babawus's window, in GTK 4. The app crate's `main()` runs it with [`run`].

mod backup_page;
mod choose_page;
mod format_page;
mod help_window;
mod icons;
mod info_page;
mod log_window;
mod restore_window;
mod scroll;
mod setup_page;
mod window;
mod work;
mod wrap;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;

use babawus_core::debug;
use babawus_core::language::{self, Languages};
use babawus_core::ports::{ComputerLock, Ports, Taken};
use babawus_core::reminder::{self, CHECK_OPTION};
use babawus_core::text::Text;
use babawus_core::time::local_clock;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, Label, Orientation, glib,
};

const APP_ID: &str = "io.github.ziggymax.Babawus";
const MARGIN: i32 = 24;
const LOGO_SIZE: i32 = 64;

/// Runs Babawus on the platform `ports`: reads the command line, and shows the window until it
/// closes.
pub fn run(ports: Ports) -> std::process::ExitCode {
    let ports = Arc::new(ports);
    let mut args: Vec<String> = std::env::args().collect();
    // `--debug=sticks` and the like print what Babawus sees, for tests (T-128).
    let (debugging, problems) = debug::take(&mut args);
    for problem in problems {
        eprintln!("Babawus: {problem}");
    }
    window::set_debug(debugging);
    // With `--checklastbackup`, Babawus only opens if the last backup is too long ago, and then
    // first asks (issue 137). That is decided before anything is shown, so that
    // otherwise it closes without a trace.
    let reminder_days = if args.iter().any(|arg| arg == CHECK_OPTION) {
        args.retain(|arg| arg != CHECK_OPTION);
        let noted = reminder::read(&*ports.files, &ports.locations.last_backup_file());
        let clock = |time| local_clock(&*ports.clock, time);
        match reminder::due(noted, SystemTime::now(), &clock) {
            Some(days) => Some(days),
            None => return std::process::ExitCode::SUCCESS,
        }
    } else {
        None
    };
    // Without a usable English file there are no texts to show, so Babawus only says so
    // (issue 147). Problems with other files go to standard error.
    let no_english = match Languages::load(&*ports.files, &language::folder(&*ports.locations)) {
        Ok(loaded) => {
            for problem in &loaded.problems {
                eprintln!("Babawus: {problem}");
            }
            window::set_languages(loaded.languages);
            None
        }
        Err(reason) => {
            eprintln!("Babawus can't start: {reason}");
            Some(reason)
        }
    };
    let app = Application::builder().application_id(APP_ID).build();
    // Kept until the application ends. The system releases it at the latest when the process ends.
    let lock = Rc::new(RefCell::new(None));
    let reminder = Cell::new(reminder_days);
    app.connect_activate(move |app| {
        if let Some(reason) = &no_english {
            show_no_english(app, reason);
            return;
        }
        match reminder.take() {
            Some(days) => show_reminder(app, &ports, days, &lock),
            None => activate(app, &ports, &lock),
        }
    });
    // GTK doesn't know the options, so they are left out of what GTK sees.
    app.run_with_args(&args).into()
}

/// Runs when Babawus starts, and when the same user starts it again: the session bus then hands
/// that start to this process, so all that is left to do is to bring the window to the front.
/// Another user has another session bus, which is why the lock is needed.
fn activate(app: &Application, ports: &Arc<Ports>, lock: &Rc<RefCell<Option<ComputerLock>>>) {
    if let Some(window) = app.windows().first() {
        window.present();
        return;
    }
    follow_dark_style();
    let username = glib::user_name();
    let username = username.to_string_lossy();
    match ports.locks.take_computer_lock(&username) {
        Ok(Taken::Ours(taken)) => {
            *lock.borrow_mut() = Some(taken);
            window::show(app, Arc::clone(ports));
        }
        Ok(Taken::AlreadyOpen(user)) => show_already_open(app, ports, &user),
        // The lock only guards against a second window. Each medium has a lock of its own, so
        // Babawus is more use open than closed.
        Err(error) => {
            eprintln!("Babawus could not take the computer lock: {error}");
            window::show(app, Arc::clone(ports));
        }
    }
}

/// Asks whether to back up now, because the last backup was `days` days ago. "Back up now"
/// opens Babawus as a normal start would; "Not now", or closing, closes it (issue
/// 137).
fn show_reminder(
    app: &Application,
    ports: &Arc<Ports>,
    days: i64,
    lock: &Rc<RefCell<Option<ComputerLock>>>,
) {
    let language = window::current_language(&*ports.files, &ports.locations.settings_file());
    let heading = Text::ReminderDays.fill(language, &[("days", &days.to_string())]);
    let not_now = Button::with_label(Text::ReminderNotNow.get(language));
    let back_up = Button::with_label(Text::ReminderBackUp.get(language));
    back_up.add_css_class("suggested-action");
    let window = message_window(
        app,
        Text::WindowTitle.get(language),
        &heading,
        Text::ReminderQuestion.get(language),
        &[&not_now, &back_up],
    );
    let closing = window.clone();
    not_now.connect_clicked(move |_| closing.close());
    let (opening, app, ports, lock) = (window.clone(), app.clone(), ports.clone(), lock.clone());
    back_up.connect_clicked(move |_| {
        // The reminder goes first, or the start would only bring it to the front. Babawus is
        // held meanwhile, so that it doesn't end without windows in between.
        let _held = app.hold();
        opening.close();
        activate(&app, &ports, &lock);
    });
    window.set_default_widget(Some(&back_up));
    window.present();
    back_up.grab_focus();
}

/// Says that Babawus is open for another account already, as a message with an OK button that
/// closes it (`ui-review/UiReview.md` W06 at ccbfb96).
fn show_already_open(app: &Application, ports: &Ports, user: &str) {
    let language = window::current_language(&*ports.files, &ports.locations.settings_file());
    let message = Text::AlreadyOpen.fill(language, &[("user", user)]);
    let ok = Button::with_label(Text::Ok.get(language));
    ok.add_css_class("suggested-action");
    let window = message_window(
        app,
        Text::WindowTitle.get(language),
        &message,
        Text::AlreadyOpenDetail.get(language),
        &[&ok],
    );
    let closing = window.clone();
    ok.connect_clicked(move |_| closing.close());
    window.set_default_widget(Some(&ok));
    window.present();
    ok.grab_focus();
}

/// Says that Babawus can't start, because its English language file is missing or broken. With
/// no texts to show in any language, this message is in English, written here.
fn show_no_english(app: &Application, reason: &str) {
    if let Some(window) = app.windows().first() {
        window.present();
        return;
    }
    let close = Button::with_label("Close");
    close.add_css_class("suggested-action");
    let detail = format!(
        "Its English language file is missing or damaged, so it has no texts to show. \
         Installing Babawus again puts the file back.\n\n{reason}"
    );
    let window = message_window(app, "Backup", "Babawus can't start", &detail, &[&close]);
    let closing = window.clone();
    close.connect_clicked(move |_| closing.close());
    window.set_default_widget(Some(&close));
    window.present();
    close.grab_focus();
}

/// A small window titled `title`, with the logo, `heading` in bold, `detail`, and `buttons` at the bottom
/// right.
fn message_window(
    app: &Application,
    title: &str,
    heading: &str,
    detail: &str,
    buttons: &[&Button],
) -> ApplicationWindow {
    let heading = Label::builder()
        .use_markup(true)
        .label(format!("<b>{}</b>", glib::markup_escape_text(heading)))
        .wrap(true)
        .xalign(0.0)
        .build();
    let detail = Label::builder()
        .label(detail)
        .wrap(true)
        .xalign(0.0)
        .build();
    let row = GtkBox::new(Orientation::Horizontal, 8);
    row.set_halign(Align::End);
    for button in buttons {
        row.append(*button);
    }
    let texts = GtkBox::new(Orientation::Vertical, 8);
    texts.set_hexpand(true);
    texts.append(&heading);
    texts.append(&detail);
    texts.append(&row);
    let logo = icons::image(&icons::logo(), LOGO_SIZE);
    logo.set_valign(Align::Start);
    let content = GtkBox::new(Orientation::Horizontal, MARGIN);
    content.set_margin_top(MARGIN);
    content.set_margin_bottom(MARGIN);
    content.set_margin_start(MARGIN);
    content.set_margin_end(MARGIN);
    content.append(&logo);
    content.append(&texts);
    ApplicationWindow::builder()
        .application(app)
        .title(title)
        .default_width(480)
        .resizable(false)
        .child(&content)
        .build()
}

/// Makes Babawus dark while the desktop's style is dark, from the start and when the style
/// changes while Babawus is open. GTK 4.22, on Ubuntu 26.04, knows the style but draws its
/// theme light at start, and loads Ubuntu's theme again without its resources, so that the
/// window loses its background, when the style changes or when Babawus sets the style itself
/// (issues 191, 193). Asking for the theme's dark variant, as programs did before GTK had the
/// style, loads the theme properly, so that is kept the same as the style.
///
/// Nothing is done on GTK 4.24, on Fedora 45, which follows the style by itself, and where
/// asking for the dark variant sets the style for good, so that Babawus would stay dark when
/// the desktop turns light. Nor on GTK before 4.20, which has no such setting: there a dark
/// theme has a name of its own. GTK 4.20 wasn't tried, and is treated as 4.22.
fn follow_dark_style() {
    const SCHEME: &str = "gtk-interface-color-scheme";
    /// The first GTK 4 that follows the style by itself.
    const FOLLOWS_BY_ITSELF: u32 = 24;
    if gtk4::minor_version() >= FOLLOWS_BY_ITSELF {
        return;
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let Some(settings) = gtk4::Settings::default() else {
            return;
        };
        if settings.find_property(SCHEME).is_none() {
            return;
        }
        let follow = |settings: &gtk4::Settings| {
            let dark = glib::EnumValue::from_value(&settings.property_value(SCHEME))
                .is_some_and(|(_, value)| value.nick() == "dark");
            if settings.is_gtk_application_prefer_dark_theme() != dark {
                settings.set_gtk_application_prefer_dark_theme(dark);
            }
        };
        follow(&settings);
        settings.connect_notify_local(Some(SCHEME), move |settings, _| follow(settings));
    });
}
