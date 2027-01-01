"""One run through the installed Babawus, as a user would do it (T-254): it formats a blank stick,
sets it up, backs up, restores, backs up again and ejects, and checks what is on the stick and in
the home folder.

vms/smoke.py copies this into a test VM, starts it there in the logged-in user's account with
Babawus open and a blank stick plugged in, and is not meant to be started by hand. It uses the
window through the accessibility interface, AT-SPI, and finds everything by the text it shows.
The same script runs on every desktop, with no workaround for any of them.

It prints "ok ..." for each check, and "FAILED ..." with what Babawus showed for the first that
fails. GTK lets no other program move the focus, so it asks the host to press a key, with a line
"@key tab", and waits for a line back.
"""

import os
import shutil
import sys
import time
import warnings

warnings.simplefilter("ignore", DeprecationWarning)
from pathlib import Path

import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib  # noqa: E402

STATE = Atspi.StateType
HOME = Path.home()
FOLDER = HOME / "BabawusTest"
FILES = {
    "Letters/anna.txt": "Dear Anna",
    "Letters/old/draft.txt": "A first draft",
    "Letters/notes.tmp": "Left out by its name",
    "meeting: notes.txt": "Windows can't read this name",
    "aux.txt": "Windows keeps this name for a device",
    "secret.txt": "Not even for its owner",
}
BACKED_UP = ["Letters/anna.txt", "Letters/old/draft.txt"]
OLD = 1_700_000_000  # when the files were changed, in seconds since 1970


class Failed(Exception):
    pass


def press_key(key):
    print(f"@key {key}", flush=True)
    sys.stdin.readline()


# Finding things

def babawus():
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(index)
        if app and app.get_name() == "babawus":
            return app
    return None


def shown(top=None):
    """Everything that shows in Babawus's windows, or in `top`, from the top."""
    try:
        node = top or babawus()
        children = ([node.get_child_at_index(i) for i in range(node.get_child_count())]
                    if node else [])
    except GLib.Error:  # gone while it was read
        return
    for child in children:
        try:
            if not child or not child.get_state_set().contains(STATE.SHOWING):
                continue
        except GLib.Error:
            continue
        yield child
        yield from shown(child)


def has(node, state):
    return node.get_state_set().contains(state)


def texts():
    return [node.get_name() for node in shown() if node.get_name()]


def wait(what, ready, timeout=30):
    end = time.monotonic() + timeout
    while True:
        try:
            found = ready()
        except GLib.Error:
            found = None
        if found:
            return found
        if time.monotonic() > end:
            raise Failed(f"waited {timeout} s for {what}; Babawus shows: {texts()}")
        time.sleep(0.1)


def sees(text, timeout=30):
    """Waits until a text that shows contains `text`."""
    wait(f"{text!r}", lambda: any(text in each for each in texts()), timeout)


def button(name):
    return next((node for node in shown() if node.get_role_name() in ("button", "push button")
                 and node.get_name() == name), None)


def row(text):
    """The list row, in the list of sticks or a tree, with exactly this text in it."""
    return next((node for node in shown() if "list item" in node.get_role_name()
                 and any(each.get_name() == text for each in shown(node))), None)


# Doing things

def press(name):
    def ready():
        found = button(name)
        return found if found and has(found, STATE.SENSITIVE) else None
    act(wait(f"the button {name!r}", ready), "click")


def act(node, action):
    names = [node.get_action_name(i) for i in range(node.get_n_actions())]
    if action not in names:
        raise Failed(f"{node.get_name()!r} has no action {action!r}, only {names}")
    node.do_action(names.index(action))


def focus(node):
    """Moves the focus to the node with Tab: GTK doesn't let another program do it."""
    for _ in range(60):
        if has(node, STATE.FOCUSED):
            return
        was = [each for each in shown() if has(each, STATE.FOCUSED)]
        press_key("tab")
        end = time.monotonic() + 1
        while (time.monotonic() < end
               and [each for each in shown() if has(each, STATE.FOCUSED)] == was):
            time.sleep(0.05)
    raise Failed(f"Tab never reached {node.get_name()!r}")


def tick(node):
    """Ticks or unticks a tick box, or chooses a radio button, with the space bar."""
    before = has(node, STATE.CHECKED)
    focus(node)
    press_key("spc")
    wait("the tick box to change", lambda: has(node, STATE.CHECKED) != before, 5)


def tick_row(name):
    found = wait(f"the row {name!r}", lambda: row(name))
    tick(next(node for node in shown(found) if "check" in node.get_role_name()))


started = time.monotonic()


def ok(what, holds=True):
    if not holds:
        raise Failed(f"not so: {what}; Babawus shows: {texts()}")
    print(f"ok {what} ({time.monotonic() - started:.1f} s)", flush=True)


# The run

def make_files():
    shutil.rmtree(FOLDER, ignore_errors=True)
    for name, text in FILES.items():
        path = FOLDER / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        os.utime(path, (OLD, OLD))
    (FOLDER / "secret.txt").chmod(0)


def format_stick():
    sees("Not a backup medium")
    # A stick that isn't set up isn't selected by itself.
    stick = next(node for node in shown() if "list item" in node.get_role_name())
    stick.get_parent().select_child(stick.get_index_in_parent())
    window = next(node for node in shown() if node.get_role_name() in ("frame", "window"))
    act(window, "win.advanced")
    sees("Turn on the advanced functions?")
    press("Continue")
    press("Prepare…")
    sees("Prepare a stick")
    erase = wait("the button to format", lambda: button("Erase and format"))
    ok("formatting has to be confirmed", not has(erase, STATE.SENSITIVE))
    tick(wait("the confirmation", lambda: next(
        (node for node in shown() if (node.get_name() or "").startswith("I understand")
         and "check" in node.get_role_name()), None)))
    press("Erase and format")
    sees("BACKUP-A is ready", 60)
    press("Back")
    sees("Not set up for you")
    ok("a blank stick is formatted")


def set_up():
    press("Change setup…")
    press("Add this computer and your account")
    sees("(you)")
    press("Choose what to back up…")
    tick_row("BabawusTest")
    sees("2 files and folders have names this stick can't store")
    press("Done")
    sees("1 file or folder chosen")
    press("Save")
    sees("Stick setup saved.")
    press("Back")
    sees("No backup yet")
    ok("the stick is set up")


def mounted():
    return next(path for path in (Path("/media") / HOME.name / "BACKUP-A",
                                  Path("/run/media") / HOME.name / "BACKUP-A") if path.is_dir())


def back_up():
    press("Start backup")
    press("Back up the rest")
    sees("Some files were skipped", 60)
    sees("Skipped: 3 files")


def on_stick():
    """The files backed up, by their path below BabawusTest, with their text."""
    top = mounted() / "backup"
    return {str(path).split("/BabawusTest/")[1]: path.read_text()
            for path in top.rglob("*") if path.is_file()}


def first_backup():
    back_up()
    found = on_stick()
    ok(f"the backup holds {sorted(found)}", found == {name: FILES[name] for name in BACKED_UP})
    log = (mounted() / ".babawus/babawus_log.txt").read_text()
    ok("the log has the run", all(word in log for word in
                                  ("NAME_INVALID_CHARS", "NAME_RESERVED", "UNREADABLE",
                                   "verdict=SKIPPED")))
    press("Back")


def restore():
    shutil.rmtree(FOLDER)
    press("Restore files…")
    sees("Restore from BACKUP-A")
    tick_row("BabawusTest")
    press("Restore")
    sees("2 files restored")
    found = {str(path.relative_to(FOLDER)): (path.read_text(), path.stat().st_mtime)
             for path in FOLDER.rglob("*") if path.is_file()}
    ok("both files are back, with their text and dates",
       found == {name: (FILES[name], OLD) for name in BACKED_UP})


def second_backup():
    make_files()
    (FOLDER / "Letters/anna.txt").write_text("Dear Anna, once more")
    back_up()
    found = on_stick()
    older = {name: text for name, text in found.items() if name not in BACKED_UP}
    ok(f"the changed file is backed up, and its older version kept as {sorted(older)}",
       found["Letters/anna.txt"] == "Dear Anna, once more"
       and list(older.values()) == [FILES["Letters/anna.txt"]])


def window_titles():
    desktop = Atspi.get_desktop(0)
    apps = [desktop.get_child_at_index(i) for i in range(desktop.get_child_count())]
    return [app.get_child_at_index(i).get_name() or ""
            for app in apps if app for i in range(app.get_child_count())]


def skipped_files():
    # The editor takes the focus, so nothing after this can press a key in Babawus.
    press("Show skipped files")
    name = "babawus-skipped-BACKUP-A"
    wait("the text editor with the list", lambda: any(name in each for each in window_titles()))
    path = Path(os.environ["XDG_RUNTIME_DIR"]) / f"{name}.txt"
    text = path.read_text()
    ok("the text editor shows the skipped files, each below its reason", all(
        f"{number}\n    “{FOLDER / file}”\n" in text for number, file in (
            ("#25", "meeting: notes.txt"), ("#64", "aux.txt"), ("#19", "secret.txt"))))
    ok("the list is write-protected", not path.stat().st_mode & 0o222)


def eject():
    press("Eject BACKUP-A")
    sees("You can pull out BACKUP-A now.")
    press("OK")
    sees("Plug in your backup stick")
    ok("the stick is ejected", not any(
        "/BACKUP-A " in line for line in Path("/proc/mounts").read_text().splitlines()))


def main():
    try:
        make_files()
        for step in (format_stick, set_up, first_backup, restore, second_backup,
                     skipped_files, eject):
            step()
    except Failed as failure:
        print(f"FAILED {failure}", flush=True)
        sys.exit(1)


if __name__ == "__main__":
    main()
