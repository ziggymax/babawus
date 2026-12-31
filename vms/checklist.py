#!/usr/bin/env python3
"""Takes you through the release test on a test VM, one step at a time (T-196, T-209, T-212,
T-217).

    vms/checklist.py <vm> <version> --packages <folder>

projectmgt/ReleaseChecklist.md is the law for a release; this script only helps carry it out, and
holds no steps of its own. It reads the steps from that file, every "- [ ]" line from "Installing"
to the end, and the table of what differs per distribution, so a change to the release test is
made there. A section with a line "Only on: `<vm>`" is left out on the other VMs. What the script
does itself must match the file: prepare() is the section "How checklist.py prepares a VM for the
release test", and act() the <!-- vm: … --> tags.

A new run first prepares the VM by itself, and stops with the reason if something isn't as it
should be. Then it shows the steps
one at a time, with this VM's own values from the checklist's table filled in where a step says
{{Key}}. Where a step has a hidden <!-- vm: … --> tag, it says what it will do, does it once the
tester presses Enter, and only then shows the step. Before each step it reads from the VM who is
logged in, whether Babawus runs and where the sticks are, and prints it on a "Now:" line. It can
type a step's commands, marked `$ …`, and the test passwords into the VM. The answers
go to target/checklist/<version>/<vm>.md. A run that is stopped takes up again at the first step
without an answer, without preparing again; delete that file to start over. Tags:

    revert          back to the clean snapshot, with the clock set
    plug A          stick A, <vm>-a.img, pulled out if it is in and plugged in again (B likewise)
    unplug A        stick A pulled out (B likewise)
    touch big.bin   ~/BabawusTest/Photos/big.bin changed, so that the next backup copies it again
    login ACCOUNT   the desktop logged in as an account in vms/accounts.toml
    newer-package   a package one patch version newer built on the host and copied into Downloads
"""

import argparse
import datetime
import json
import re
import readline  # gives input() line editing and a history
import subprocess
import sys
import textwrap
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHECKLIST = ROOT / "projectmgt" / "ReleaseChecklist.md"
DRIVER = [sys.executable, str(ROOT / "vms" / "driver.py")]
IMAGES = Path.home() / ".local/share/libvirt/images"  # as in driver.py
TAG = re.compile(r"\s*<!--\s*vm:\s*(.*?)\s*-->")
COMMAND = re.compile(r"`\$ ([^`]+)`")
PLACEHOLDER = re.compile(r"\{\{(.+?)\}\}")
ONLY = "Only on: "  # the line of a section that is done on one VM alone
FIRST_ACCOUNT = "tester"  # logged in when the VM is ready
SECOND_ACCOUNT = "standard"
KEYS = "p pass · f fail · n note · s screenshot · c command · w password · b back · r redo · t table · q quit"
HELP = """\
How to answer. After each step, type one letter and press Enter:
  p  the step passed: what it says after → is what you saw
  f  the step failed: something was different; it then asks what, and offers a screenshot
  n  add a note to this step, such as something odd, even if it passed
  s  save a screenshot of the VM with this step's answer
  c  list the step's commands, the texts marked `$ …`; c 2 types the second where the VM's
     focus is, such as in a terminal, without the "$ " and without Enter
  w  type the test password of the account logged in, and Enter, where the VM's focus is, such
     as in a password pop-up; w standard types standard's
  b  go back to the step before, to answer it again; nothing the script did is undone or done
     again
  r  do again what the script did for this step, such as plugging in a stick
  t  show this VM's values, such as how to install a package or where sticks are mounted
  q  stop for now: the next run takes up again at this step
Where the script does something on the VM for a step, such as plugging in a stick, it says what
first ("On Enter: …"), does it when you press Enter, and then shows the step. "Done for you:"
says what it did. "Start:" gives the state a section starts from, and "Now:" what the script
reads from the VM before each step: who is logged in, whether Babawus runs, and the sticks."""

TEST_FOLDER = r"""set -e; cd "$HOME"
if [ -d BabawusTest ]; then chmod -R u+rwx BabawusTest; rm -rf BabawusTest; fi
mkdir -p BabawusTest/Letters/old BabawusTest/Photos
echo 'Dear Anna, thank you for the letter.' > BabawusTest/Letters/anna.txt
echo 'A first draft.' > BabawusTest/Letters/old/draft.txt
echo 'Scratch notes.' > BabawusTest/Letters/notes.tmp
echo 'Notes from the meeting.' > 'BabawusTest/meeting: notes.txt'
echo 'Some extra lines.' > BabawusTest/aux.txt
head -c 2G /dev/urandom > BabawusTest/Photos/big.bin
echo 'Not for anyone.' > BabawusTest/secret.txt
chmod 000 BabawusTest/secret.txt"""

# A folder with one file in the second account's home, so that it has something to back up.
SECOND_TEST_FOLDER = f"""set -e; home=$(getent passwd {SECOND_ACCOUNT} | cut -d: -f6)
sudo rm -rf "$home/StandardTest"
sudo install -d -o {SECOND_ACCOUNT} -g {SECOND_ACCOUNT} "$home/StandardTest"
echo 'A note of my own.' | sudo -u {SECOND_ACCOUNT} tee "$home/StandardTest/note.txt" > /dev/null"""

STATE = r"""loginctl list-sessions --no-legend | awk '$4 ~ /seat/ {print "account", $3}'
ps -o user= -C babawus | sort -u | sed 's/^/babawus /'
lsblk -J -o SERIAL,LABEL,FSTYPE,MOUNTPOINT"""
FILE_SYSTEMS = {"exfat": "exFAT", "ext4": "Ext4", "vfat": "FAT"}

SESSION_TYPE = r"""s=$(loginctl list-sessions --no-legend | awk '$3 == "tester" && $4 ~ /seat/ {print $1; exit}')
loginctl show-session "$s" -p Type --value"""


class Stop(Exception):
    """Something the run can't go on without."""


def known_tag(action):
    """Whether this script knows the tag, with its argument."""
    verb, *rest = action.split()
    return (verb in ("revert", "newer-package") and not rest
            or verb in ("plug", "unplug") and len(rest) == 1 and rest[0].upper() in ("A", "B")
            or verb == "touch" and rest == ["big.bin"]
            or verb == "login" and len(rest) == 1)


def read_checklist(vm, version):
    """This VM's values from the table, by key, the steps, as (section, text, tags), and the
    "Start:" line of each section that has one. Sections only for another VM are left out."""
    text = CHECKLIST.read_text()
    rows = [[c.strip() for c in line.strip().strip("|").split("|")]
            for line in text.split("## What differs per distribution")[1].split("\n## ")[0].split("\n")
            if line.startswith("|") and not re.fullmatch(r"[|\s:-]+", line)]
    column = next((i for i, c in enumerate(rows[1]) if c.strip("`") == vm), None)
    if column is None:
        sys.exit(f"The checklist's table has no column for {vm}")
    major, minor, patch = version.split(".")
    newer = f"{major}.{minor}.{int(patch) + 1}"
    table = {row[0]: row[column].replace("<version>", version).replace("<newer version>", newer)
             for row in rows}
    vms = {cell.strip("`") for cell in rows[1][1:]}
    steps, section, starts, left_out = [], "", {}, False
    for line in text[text.index("## Installing"):].split("\n"):
        if line.startswith("## "):
            section, left_out = line[3:], False
        elif line.startswith(ONLY):
            only = line.removeprefix(ONLY).strip().strip("`")
            if only not in vms:
                sys.exit(f"The checklist's section {section} is only on {only}, which its table hasn't")
            left_out = only != vm
        elif left_out:
            continue
        elif line.startswith("Start: "):
            starts[section] = line
            continue
        elif line.startswith("- [ ] "):
            steps.append([section, line[6:], []])
        elif line.startswith("  ") and line.strip() and steps:
            steps[-1][1] += "\n" + line.strip()
        else:
            continue
        if steps:
            steps[-1][2] += [a.strip() for tag in TAG.findall(line) for a in tag.split(";")]
            steps[-1][1] = TAG.sub("", steps[-1][1])
    unknown = {key for text in [step[1] for step in steps] + list(starts.values())
               for key in PLACEHOLDER.findall(text)} - table.keys()
    if unknown:
        sys.exit(f"The checklist uses {{{{…}}}} keys its table hasn't: {', '.join(sorted(unknown))}")
    unknown = {action for _, _, tags in steps for action in tags if not known_tag(action)}
    if unknown:
        sys.exit(f"The checklist has tags this script doesn't know: {', '.join(sorted(unknown))}")
    return table, steps, newer, starts


def fill(text):
    """The text with this VM's values in place of its {{Key}}s."""
    return PLACEHOLDER.sub(lambda match: TABLE[match.group(1)], text)


def driver(*args):
    """Runs a driver command, and gives what it printed."""
    result = subprocess.run(DRIVER + list(args), capture_output=True, text=True,
                            stdin=subprocess.DEVNULL)
    if result.returncode != 0:
        raise Stop(f"driver {args[0]}: {(result.stderr or result.stdout).strip()}")
    return result.stdout


def run(script):
    """Runs a shell script in the VM, and gives whether it succeeded and what it printed."""
    result = subprocess.run(DRIVER + ["run", VM, script], capture_output=True, text=True,
                            stdin=subprocess.DEVNULL)
    return result.returncode == 0, result.stdout.strip()


def package_name():
    return TABLE["Package"].strip("`")


def copy_package(path):
    driver("run", VM, "mkdir -p Downloads")
    driver("copy", VM, str(path), "Downloads/")
    if not run(f"test -f 'Downloads/{path.name}'")[0]:
        raise Stop(f"{path.name} isn't in the VM's Downloads folder")


def plug(slot, back_in=True):
    try:
        driver("unplug", VM, "--slot", slot)
        time.sleep(2)
    except Stop:
        pass  # it wasn't plugged in
    if back_in:
        driver("plug", VM, f"{VM}-{slot}.img", "--slot", slot)


def newer_package():
    """Builds the VM's package one patch version newer, and copies it into Downloads. Cargo.toml
    and Cargo.lock are put back afterwards."""
    newer = NEWER
    files = ["Cargo.toml", "Cargo.lock"]
    if subprocess.run(["git", "diff", "--quiet", "--", *files], cwd=ROOT).returncode != 0:
        raise Stop("Cargo.toml or Cargo.lock has changes that aren't committed: commit or stash them")
    log = FOLDER / f"{VM}-newer-package.log"
    print(f"  Building the {newer} package (a few minutes; the output goes to {log})…", flush=True)
    try:
        toml = (ROOT / "Cargo.toml").read_text()
        if f'version = "{ARGS.version}"' not in toml:
            raise Stop(f"Cargo.toml's version isn't {ARGS.version}: check out the commit being released")
        (ROOT / "Cargo.toml").write_text(toml.replace(f'version = "{ARGS.version}"',
                                                       f'version = "{newer}"', 1))
        with log.open("w") as out:
            for command in (["cargo", "update", "--workspace", "--offline"],
                            [str(ROOT / "containers" / "package.sh"), "deb"]):
                if subprocess.run(command, cwd=ROOT, stdin=subprocess.DEVNULL, stdout=out,
                                  stderr=subprocess.STDOUT).returncode:
                    raise Stop(f"{' '.join(command)} failed: see {log}")
    finally:
        subprocess.run(["git", "checkout", "--", *files], cwd=ROOT, check=True)
    copy_package(ROOT / "target" / "containers" / "packages" / package_name().replace(ARGS.version, newer))
    return newer


def describe(action, done=True):
    """What one tag does, in words: as done, or as what will be done."""
    verb, *rest = action.split()
    will = "" if done else "will be "
    if verb == "revert":
        what = f"the VM {'went' if done else 'will go'} back to its clean snapshot, with the clock set"
    elif verb in ("plug", "unplug"):
        what = f"stick {rest[0].upper()} {will}" + ("plugged in" if verb == "plug" else "pulled out")
    elif verb == "touch" and rest == ["big.bin"]:
        what = f"big.bin {will}changed (touch ~/BabawusTest/Photos/big.bin)"
    elif verb == "login":
        what = (f"every desktop session {'ended' if done else 'will be ended'}, and the desktop "
                f"{will}logged in as {rest[0]}")
    elif verb == "newer-package":
        what = (f"the {NEWER} package {will}built and copied into Downloads"
                + ("" if done else " (a few minutes)"))
    else:
        raise Stop(f"unknown tag {action!r}")
    return what


def act(action):
    """Does what one tag names, and says so."""
    verb, *rest = action.split()
    done = describe(action)
    if verb == "revert":
        driver("revert", VM, "clean")
        driver("wait-ssh", VM)
        driver("run", VM, f"sudo date -s @{int(time.time())} > /dev/null")
    elif verb in ("plug", "unplug"):
        plug(rest[0].lower(), verb == "plug")
        if verb == "plug":
            wait_for_stick(rest[0].lower())
    elif verb == "touch":
        if not run("touch ~/BabawusTest/Photos/big.bin")[0]:
            raise Stop("touching big.bin failed")
    elif verb == "login":
        driver("login", VM, rest[0])
    elif verb == "newer-package":
        newer_package()
    print(f"  Done for you: {done}.")


def sticks_seen():
    """The sticks the VM sees, by slot, each with its file system's label, type and mount point,
    if it has one; and who is logged in and runs Babawus."""
    ok, out = run(STATE)
    if not ok or "{" not in out:
        raise Stop("the VM's state couldn't be read")
    head, _, listing = out.partition("{")
    lines = [line.split() for line in head.splitlines() if len(line.split()) == 2]
    sticks = {}
    for device in json.loads("{" + listing)["blockdevices"]:
        found = re.fullmatch(r"babawus-stick-([ab])", device.get("serial") or "")
        if found:
            parts = [device] + device.get("children", [])
            sticks[found.group(1)] = next((part for part in parts if part.get("fstype")), {})
    accounts = [name for kind, name in lines if kind == "account"
                and name in (FIRST_ACCOUNT, SECOND_ACCOUNT)]
    running = [name for kind, name in lines if kind == "babawus"]
    return sticks, accounts, running


def wait_for_stick(slot):
    """Waits until the VM sees the stick just plugged in, and has opened it if it has a file
    system, so that the next "Now:" line shows it."""
    for _ in range(15):
        time.sleep(1)
        stick = sticks_seen()[0].get(slot)
        if stick is None:
            continue
        fstype = stick.get("fstype")
        if not fstype or stick.get("mountpoint"):
            return
    if stick is None:
        raise Stop(f"the VM doesn't see stick {slot.upper()}")


def plugged_in():
    """The slots libvirt has a stick in, whether or not the VM sees it."""
    xml = subprocess.run(["virsh", "-c", "qemu:///session", "dumpxml", f"babawus-{VM}"],
                         capture_output=True, text=True).stdout
    return set(re.findall(r"alias name=.ua-stick-([ab]).", xml))


def now():
    """The "Now:" line: who is logged in, whether Babawus runs, and the sticks."""
    try:
        sticks, accounts, running = sticks_seen()
    except Stop as error:
        return f"Now: not known, as {error}."
    parts = [f"{' and '.join(accounts) or 'nobody'} logged in",
             f"Babawus running for {' and '.join(running)}" if running else "Babawus not running"]
    plugged = plugged_in()
    for slot in "ab":
        stick = sticks.get(slot)
        if stick is None:
            parts.append(f"stick {slot.upper()} "
                         + ("plugged in but not seen, as after ejecting" if slot in plugged else "out"))
        elif not stick.get("fstype"):
            parts.append(f"stick {slot.upper()} in, blank")
        else:
            kind = FILE_SYSTEMS.get(stick["fstype"], stick["fstype"])
            parts.append(f"stick {slot.upper()} in: {stick.get('label') or 'no name'}, {kind}, "
                         + ("opened" if stick.get("mountpoint") else "not opened"))
    return "Now: " + "; ".join(parts) + "."


def snapshot_date():
    """When the VM's clean snapshot was made, if that can be found."""
    listing = subprocess.run(["virsh", "-c", "qemu:///session", "snapshot-list", f"babawus-{VM}"],
                             capture_output=True, text=True).stdout
    found = re.search(r"^\s*clean\s+(\d{4}-\d\d-\d\d)", listing, re.M)
    return datetime.date.fromisoformat(found.group(1)) if found else None


def prepare():
    """What "How checklist.py prepares a VM for the release test" in ReleaseChecklist.md says,
    each part checked, so that the first step finds the VM ready. Stops at the first thing that
    isn't as it should be. A change here changes that section too, and the other way round."""
    print(f"Preparing {VM} for the checklist. This takes a few minutes.")

    def check(what, ok, why):
        if not ok:
            raise Stop(f"{what}: {why}")
        print(f"  ✓ {what}")

    made = snapshot_date()
    age = (datetime.date.today() - made).days if made else None
    check("The VM's clean snapshot is there", made is not None, "run vms/update.py first")
    if age > 7:
        print(f"  ! The clean snapshot is {age} days old: vms/update.py {VM} makes a fresh one.")
    act("revert")
    session = TABLE["Session"].strip("`")
    ok, out = run(SESSION_TYPE)
    check(f"The desktop runs on {session}", out == session, f"it runs on {out or 'nothing'}")
    check(f"The account without administrator rights, {SECOND_ACCOUNT}, is there",
          run(f"id -u {SECOND_ACCOUNT}")[0], f"vms/setup.py {VM} adds it")
    installed = TABLE["Installed?"].strip("`")
    check("Babawus isn't installed", not run(installed)[0], f"`{installed}` finds it in the clean snapshot")
    for slot in "ab":
        plug(slot)
    seen = 0
    for _ in range(20):
        seen = int(run("lsblk -nrdo TRAN | grep -c usb")[1] or 0)
        if seen >= 2:
            break
        time.sleep(1)
    check("Stick A and stick B are seen when plugged in", seen >= 2, f"only {seen} seen")
    for slot in "ab":
        plug(slot, back_in=False)
        # Blank, so that no name from an earlier run makes the two sticks look alike.
        image = IMAGES / f"{VM}-{slot}.img"
        size = image.stat().st_size
        with open(image, "r+b") as file:
            file.truncate(0)
            file.truncate(size)
    check("Stick A and stick B are emptied", True, "")
    print("  … making ~/BabawusTest, with a 2 GB file", flush=True)
    check("~/BabawusTest is made afresh", run(TEST_FOLDER)[0], "making it failed")
    check(f"{SECOND_ACCOUNT}'s StandardTest/note.txt is made afresh", run(SECOND_TEST_FOLDER)[0],
          "making it failed")
    package = Path(ARGS.packages) / package_name()
    check(f"{package.name} is among the packages", package.exists(), f"it isn't in {ARGS.packages}")
    copy_package(package)
    check(f"{package.name} is in Downloads", True, "")
    print("The VM is ready: no stick is plugged in, and Babawus isn't installed.\n")


parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
parser.add_argument("vm", help="such as mint-22.3")
parser.add_argument("version", help="the version being released, such as 1.3.0")
parser.add_argument("--packages", required=True, help="the folder with the .deb")
ARGS = parser.parse_args()
VM = ARGS.vm
TABLE, STEPS, NEWER, STARTS = read_checklist(VM, ARGS.version)
NAME = TABLE.pop("")
FOLDER = ROOT / "target" / "checklist" / ARGS.version
FOLDER.mkdir(parents=True, exist_ok=True)
results = FOLDER / f"{VM}.md"


def answered():
    """The steps with an answer in the results."""
    return {int(n) for n in re.findall(r"^- (\d+) ", results.read_text(), re.M)} \
        if results.exists() else set()


def forget(number):
    """Takes a step's answer, and its notes, out of the results."""
    results.write_text(re.sub(rf"^- {number} .*\n(?:  - .*\n)*", "", results.read_text(),
                              flags=re.M))


def go_back(number):
    """Forgets the answer of the step before, and gives its number, or None if there is none."""
    before = [n for n in answered() if n < number]
    if not before:
        print("  No step before this one has an answer.")
        return None
    forget(max(before))
    print(f"  Back to step {max(before)}. Nothing the script did is undone or done again; r does "
          "the step's own part again.")
    return max(before)


def account_at(number):
    """The account the desktop is logged in as once the step's tags are done."""
    account = FIRST_ACCOUNT
    for _, _, tags in STEPS[:number]:
        for action in tags:
            verb, *rest = action.split()
            account = rest[0] if verb == "login" else FIRST_ACCOUNT if verb == "revert" else account
    return account


def screenshot(number, notes):
    name = f"{VM}-{number:03d}-{len(notes)}.png"
    try:
        driver("screenshot", VM, str(FOLDER / name))
        notes.append(f"screenshot {name}")
        print(f"  Saved {FOLDER / name}")
    except Stop as error:
        print(f"  Not saved: {error}")


def do(tags):
    """Does what a step's tags name, and says so."""
    for action in tags:
        try:
            act(action)
        except Stop as error:
            print(f"  Not done: {action}: {error}")


def ask(number, again=False):
    """Shows a step, does its tags when the tester says so, and writes the answer. A step gone
    back to (again) has its tags done only with r. Gives the number of the step to show next,
    and whether it is one gone back to."""
    section, text, tags = STEPS[number - 1]
    print(f"\n── {number}/{len(STEPS)}  {section} ──")
    if section in STARTS and (number == 1 or STEPS[number - 2][0] != section):
        print(textwrap.fill(fill(STARTS[section]), 100, subsequent_indent="  "))
    if tags and again:
        print(f"  Done for you before: {'; '.join(describe(action) for action in tags)}. "
              "r does it again.")
    elif tags:
        print(f"  On Enter: {'; '.join(describe(action, done=False) for action in tags)}.")
        while True:
            key = input("[Enter do it · b back · q quit] > ").strip().lower()
            if not key:
                break
            if key == "b":
                back = go_back(number)
                if back:
                    return back, True
            elif key == "q":
                sys.exit(0)
            else:
                print("  Press Enter, or type b or q, then Enter.")
        do(tags)
    print(now())
    for paragraph in fill(text).split("\n"):
        print(textwrap.fill(paragraph, 100, subsequent_indent="  "))
    commands = COMMAND.findall(fill(text))
    notes = []
    while True:
        key, _, argument = input(f"[{KEYS}] > ").strip().partition(" ")
        key, argument = key.lower(), argument.strip()
        if key in ("p", "f"):
            break
        if key == "n":
            notes.append(input("  note: ").strip())
        elif key == "s":
            screenshot(number, notes)
        elif key == "c" and not argument:
            print("\n".join(f"  {i}  {command}" for i, command in enumerate(commands, 1))
                  or "  This step has no commands.")
        elif key == "c":
            if argument.isdigit() and 1 <= int(argument) <= len(commands):
                try:
                    driver("type", VM, "--", commands[int(argument) - 1])
                    print("  Typed. Check it, and press Enter in the VM.")
                except Stop as error:
                    print(f"  Not typed: {error}")
            else:
                print(f"  c and a number from 1 to {len(commands)}; c alone lists them.")
        elif key == "w":
            try:
                print("  " + driver("password", VM, argument.lower() or account_at(number),
                                    "--enter").strip())
            except Stop as error:
                print(f"  Not typed: {error}")
        elif key == "b":
            back = go_back(number)
            if back:
                return back, True
        elif key == "r":
            do(tags)
            print(now())
        elif key == "t":
            print("\n".join(f"  {row}: {cell}" for row, cell in TABLE.items()))
        elif key == "q":
            sys.exit(0)
        else:
            print("  Type one of the letters in the brackets, then Enter.")
    if key == "f":
        what = input("  What was different? (Enter skips) ").strip()
        if what:
            notes.append(what)
        if input("  Screenshot? [Y/n] ").strip().lower() in ("", "y"):
            screenshot(number, notes)
    first = fill(text).split("\n")[0]
    with results.open("a") as out:
        out.write(f"- {number} {'PASS' if key == 'p' else 'FAIL'} ({section}) {first[:90]}\n")
        out.writelines(f"  - {note}\n" for note in notes)
    return number + 1, False


def first_unanswered():
    done = answered()
    return next((n for n in range(1, len(STEPS) + 1) if n not in done), len(STEPS) + 1)


print(f"{NAME}: the release checklist for Babawus {ARGS.version}, {len(STEPS)} steps. "
      f"Answers go to {results}.\n")
print(HELP + "\n")
try:
    if answered():
        steps = re.search(r"^Steps: (\d+)$", results.read_text(), re.M)
        if not steps or int(steps.group(1)) != len(STEPS):
            sys.exit(f"{results} has answers for a checklist with "
                     f"{steps.group(1) if steps else 'another number of'} steps, and this one has "
                     f"{len(STEPS)}: rename it to start over")
        print(f"Taking up again at step {first_unanswered()}. The VM was prepared when this run "
              f"started; to start over from the beginning, delete {results}.")
    else:
        prepare()
        results.write_text(f"# Release {ARGS.version} checklist on {NAME}\n\nSteps: {len(STEPS)}\n\n")
except Stop as error:
    sys.exit(f"\nStopped: {error}")

number, again = first_unanswered(), False
while number <= len(STEPS):
    number, again = ask(number, again)
    while number in answered():
        number += 1

text = results.read_text()
failed = re.findall(r"^- (\d+) FAIL", text, re.M)
passed = len(re.findall(r"^- \d+ PASS", text, re.M))
print(f"\n{NAME}: {passed} of {len(STEPS)} steps passed"
      + (f", failed: {', '.join(failed)}" if failed else "") + f". See {results}.")
