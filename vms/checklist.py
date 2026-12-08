#!/usr/bin/env python3
"""Takes you through the release test on a test VM, one step at a time (T-196, T-209).

    vms/checklist.py <vm> <version> --packages <folder>

projectmgt/ReleaseChecklist.md is the law for a release; this script only helps carry it out, and
holds no steps of its own. It reads the steps from that file, every "- [ ]" line from "Installing"
to the end, and the table of what differs per distribution, so a change to the release test is
made there. What the script does itself must match the file: prepare() is the section "How
checklist.py prepares a VM for the release test", and act() the <!-- vm: … --> tags.

A new run first prepares the VM by itself, and stops with the reason if something isn't as it
should be. Then it shows the steps
one at a time, with this VM's own values from the checklist's table filled in where a step says
{{Key}}, does what a step's hidden <!-- vm: … --> tag names, and says what it did. The answers
go to target/checklist/<version>/<vm>.md. A run that is stopped takes up again at the first step
without an answer, without preparing again; delete that file to start over. Tags:

    revert          back to the clean snapshot, with the clock set
    plug A          stick A, <vm>-a.img, pulled out if it is in and plugged in again (B likewise)
    unplug A        stick A pulled out (B likewise)
    login ACCOUNT   the desktop logged in as an account in vms/accounts.toml
    newer-package   a package one patch version newer built on the host and copied into Downloads
"""

import argparse
import datetime
import re
import subprocess
import sys
import textwrap
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHECKLIST = ROOT / "projectmgt" / "ReleaseChecklist.md"
DRIVER = [sys.executable, str(ROOT / "vms" / "driver.py")]
TAG = re.compile(r"\s*<!--\s*vm:\s*(.*?)\s*-->")
PLACEHOLDER = re.compile(r"\{\{(.+?)\}\}")
SECOND_ACCOUNT = "standard"
KEYS = "p pass · f fail · n note · s screenshot · r redo · t table · q quit"
HELP = """\
How to answer. After each step, type one letter and press Enter:
  p  the step passed: what it says after → is what you saw
  f  the step failed: something was different (add a note first with n, saying what)
  n  add a note to this step, such as something odd, even if it passed
  s  save a screenshot of the VM with this step's answer
  r  do again what the script did for this step, such as plugging in a stick
  t  show this VM's values, such as how to install a package or where sticks are mounted
  q  stop for now: the next run takes up again at this step
Lines starting "Done for you:" say what the script did on the VM for that step."""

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

SESSION_TYPE = r"""s=$(loginctl list-sessions --no-legend | awk '$3 == "tester" && $4 ~ /seat/ {print $1; exit}')
loginctl show-session "$s" -p Type --value"""


class Stop(Exception):
    """Something the run can't go on without."""


def read_checklist(vm, version):
    """This VM's values from the table, by key, and the steps, as (section, text, tags)."""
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
    steps, section = [], ""
    for line in text[text.index("## Installing"):].split("\n"):
        if line.startswith("## "):
            section = line[3:]
        elif line.startswith("- [ ] "):
            steps.append([section, line[6:], []])
        elif line.startswith("  ") and line.strip() and steps:
            steps[-1][1] += "\n" + line.strip()
        else:
            continue
        if steps:
            steps[-1][2] += [a.strip() for tag in TAG.findall(line) for a in tag.split(";")]
            steps[-1][1] = TAG.sub("", steps[-1][1])
    unknown = {key for _, text, _ in steps for key in PLACEHOLDER.findall(text)} - table.keys()
    if unknown:
        sys.exit(f"The checklist uses {{{{…}}}} keys its table hasn't: {', '.join(sorted(unknown))}")
    return table, steps, newer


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
    kind = "rpm" if package_name().endswith(".rpm") else "deb"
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
                            [str(ROOT / "containers" / "package.sh"), kind]):
                if subprocess.run(command, cwd=ROOT, stdin=subprocess.DEVNULL, stdout=out,
                                  stderr=subprocess.STDOUT).returncode:
                    raise Stop(f"{' '.join(command)} failed: see {log}")
    finally:
        subprocess.run(["git", "checkout", "--", *files], cwd=ROOT, check=True)
    copy_package(ROOT / "target" / "containers" / "packages" / package_name().replace(ARGS.version, newer))
    return newer


def act(action):
    """Does what one tag names, and says so."""
    verb, *rest = action.split()
    if verb == "revert":
        driver("revert", VM, "clean")
        driver("wait-ssh", VM)
        driver("run", VM, f"sudo date -s @{int(time.time())} > /dev/null")
        done = "back to the clean snapshot, with the clock set"
    elif verb in ("plug", "unplug"):
        plug(rest[0].lower(), verb == "plug")
        done = f"stick {rest[0].upper()} " + ("plugged in" if verb == "plug" else "pulled out")
    elif verb == "login":
        driver("login", VM, rest[0])
        done = f"the desktop is logged in as {rest[0]}"
    elif verb == "newer-package":
        newer = newer_package()
        done = f"the {newer} package is built and copied into Downloads"
    else:
        raise Stop(f"unknown tag {action!r}")
    print(f"  Done for you: {done}.")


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
    print("  … making ~/BabawusTest, with a 2 GB file", flush=True)
    check("~/BabawusTest is made afresh", run(TEST_FOLDER)[0], "making it failed")
    package = Path(ARGS.packages) / package_name()
    check(f"{package.name} is among the packages", package.exists(), f"it isn't in {ARGS.packages}")
    copy_package(package)
    check(f"{package.name} is in Downloads", True, "")
    print("The VM is ready: no stick is plugged in, and Babawus isn't installed.\n")


parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
parser.add_argument("vm", help="such as mint-22.3")
parser.add_argument("version", help="the version being released, such as 1.3.0")
parser.add_argument("--packages", required=True, help="the folder with the .deb and the .rpm")
ARGS = parser.parse_args()
VM = ARGS.vm
TABLE, STEPS, NEWER = read_checklist(VM, ARGS.version)
NAME = TABLE.pop("")
FOLDER = ROOT / "target" / "checklist" / ARGS.version
FOLDER.mkdir(parents=True, exist_ok=True)
results = FOLDER / f"{VM}.md"
answered = [int(n) for n in re.findall(r"^- (\d+) ", results.read_text(), re.M)] \
    if results.exists() else []
print(f"{NAME}: the release checklist for Babawus {ARGS.version}, {len(STEPS)} steps. "
      f"Answers go to {results}.\n")
print(HELP + "\n")
try:
    if answered:
        print(f"Taking up again at step {max(answered) + 1}. The VM was prepared when this run "
              f"started; to start over from the beginning, delete {results}.")
    else:
        prepare()
        results.write_text(f"# Release {ARGS.version} checklist on {NAME}\n\n")
except Stop as error:
    sys.exit(f"\nStopped: {error}")

for number, (section, text, tags) in enumerate(STEPS, 1):
    if number in answered:
        continue
    print(f"\n── {number}/{len(STEPS)}  {section} ──")
    for paragraph in fill(text).split("\n"):
        print(textwrap.fill(paragraph, 100, subsequent_indent="  "))
    redo, notes = True, []
    while True:
        for action in tags if redo else []:
            try:
                act(action)
            except Stop as error:
                print(f"  Not done: {action}: {error}")
        redo = False
        key = input(f"[{KEYS}] > ").strip().lower()
        if key in ("p", "f"):
            break
        if key == "n":
            notes.append(input("  note: ").strip())
        elif key == "s":
            name = f"{number:03d}-{len(notes)}.png"
            try:
                driver("screenshot", VM, str(FOLDER / name))
                notes.append(f"screenshot {name}")
                print(f"  Saved {FOLDER / name}")
            except Stop as error:
                print(f"  Not saved: {error}")
        elif key == "r":
            redo = True
        elif key == "t":
            print("\n".join(f"  {row}: {cell}" for row, cell in TABLE.items()))
        elif key == "q":
            sys.exit(0)
        else:
            print("  Type one of the letters in the brackets, then Enter.")
    first = fill(text).split("\n")[0]
    with results.open("a") as out:
        out.write(f"- {number} {'PASS' if key == 'p' else 'FAIL'} ({section}) {first[:90]}\n")
        out.writelines(f"  - {note}\n" for note in notes)

text = results.read_text()
failed = re.findall(r"^- (\d+) FAIL", text, re.M)
passed = len(re.findall(r"^- \d+ PASS", text, re.M))
print(f"\n{NAME}: {passed} of {len(STEPS)} steps passed"
      + (f", failed: {', '.join(failed)}" if failed else "") + f". See {results}.")
