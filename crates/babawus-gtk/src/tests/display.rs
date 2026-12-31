//! The display that the window tests run on: GTK's own `gtk4-broadwayd`, which shows windows to a
//! web browser, or here to nobody. Nothing opens on the desktop, and plain `cargo test` is all it
//! takes.

use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::panic::UnwindSafe;
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Runs the server until its standard input closes, which happens when the tests end, however
/// they end, and then removes its folder. Ctrl+C reaches the shell too, which ignores it, or the
/// folder would stay. The server listens in that folder only, not on the network.
const SERVER: &str = r#"
trap '' INT
command -v gtk4-broadwayd > /dev/null || { rm -r "$XDG_RUNTIME_DIR"; exit 1; }
gtk4-broadwayd --unixsocket="$XDG_RUNTIME_DIR/http" :0 &
cat > /dev/null
kill $!
rm -r "$XDG_RUNTIME_DIR"
"#;

/// Runs `test` on GTK's thread, on the display, which the first test starts. The tests take turns.
pub fn on_display(test: impl FnOnce() + Send + UnwindSafe + 'static) {
    static DISPLAY: OnceLock<Child> = OnceLock::new();
    DISPLAY.get_or_init(start);
    gtk4::test_synced(test);
}

fn start() -> Child {
    let folder = std::env::temp_dir().join(format!("babawus-display-{}", std::process::id()));
    std::fs::create_dir(&folder).expect("a folder for the display");
    let mut server = Command::new("sh")
        .args(["-c", SERVER])
        .env("XDG_RUNTIME_DIR", &folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("a shell");
    let mut line = String::new();
    let output = server.stdout.take().expect("its output");
    BufReader::new(output).read_line(&mut line).unwrap();
    assert!(
        line.starts_with("Listening"),
        "gtk4-broadwayd didn't start. It is in the package libgtk-4-bin."
    );
    // The server says so just before it does, and goes on to end if it can't.
    let socket = folder.join("broadway1.socket");
    let deadline = Instant::now() + Duration::from_secs(10);
    while let Err(error) = UnixStream::connect(&socket) {
        assert!(
            Instant::now() < deadline,
            "gtk4-broadwayd doesn't answer on {}: {error}",
            socket.display()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    // SAFETY: GTK, which reads these, only starts after this, and no other test in this crate
    // reads or changes the environment.
    unsafe {
        std::env::set_var("XDG_RUNTIME_DIR", &folder);
        std::env::set_var("GDK_BACKEND", "broadway");
        std::env::set_var("BROADWAY_DISPLAY", ":0");
        // Nor does anything reach the desktop, or a Babawus that is running, over D-Bus.
        std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "disabled:");
    }
    server
}
