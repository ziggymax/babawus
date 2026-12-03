#!/usr/bin/env python3
"""Takes you through the release checklist on a test VM, one step at a time (T-196).

    vms/checklist.py <vm> <version> [--packages <folder>]

It reads the steps of projectmgt/ReleaseChecklist.md from "Before you start" down. For each
step it shows the text, does what the step's hidden <!-- vm: … --> tag names, and asks how it
went. The answers are appended to target/checklist/<version>/<vm>.md, and a run that is stopped
takes up again at the first step without an answer. Tags:

    revert          back to the clean snapshot, with the clock set
    plug A          stick A, <vm>-a.img, pulled out if it is in and plugged in again (B likewise)
    unplug A        stick A pulled out (B likewise)
    test-folder     ~/BabawusTest made afresh, as "Before you start" describes it
    copy-package    the VM's package from --packages copied into Downloads
    login ACCOUNT   the desktop logged in as an account in vms/accounts.toml
"""

import argparse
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
TEST_FOLDER = r"""set -e; cd "$HOME"
if [ -d BabawusTest ]; then chmod -R u+rwx BabawusTest; rm -rf BabawusTest; fi
mkdir -p BabawusTest/Letters/old BabawusTest/Photos
echo 'Dear Anna, thank you for the letter.' > BabawusTest/Letters/anna.txt
echo 'A first draft.' > BabawusTest/Letters/old/draft.txt
echo 'Scratch notes.' > BabawusTest/Letters/notes.tmp
echo 'Notes from the meeting.' > 'BabawusTest/meeting: notes.txt'
head -c 2G /dev/urandom > BabawusTest/Photos/big.bin
echo 'Not for anyone.' > BabawusTest/secret.txt
chmod 000 BabawusTest/secret.txt"""


def read_checklist(vm):
    """The VM's column of the table, as (row, cell), and the steps, as (section, text, tags)."""
    text = CHECKLIST.read_text()
    rows = [[c.strip() for c in line.strip().strip("|").split("|")]
            for line in text.split("## What differs per distribution")[1].split("\n## ")[0].split("\n")
            if line.startswith("|") and not re.fullmatch(r"[|\s:-]+", line)]
    column = next((i for i, c in enumerate(rows[1]) if c.strip("`") == vm), None)
    if column is None:
        sys.exit(f"The checklist's table has no column for {vm}")
    table = [(row[0], row[column]) for row in rows]
    steps, section = [], ""
    for line in text[text.index("## Before you start"):].split("\n"):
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
    return table, steps


def driver(*args):
    result = subprocess.run(DRIVER + list(args), capture_output=True, text=True)
    if result.returncode != 0:
        raise RuntimeError(f"driver {args[0]}: {(result.stderr or result.stdout).strip()}")


def act(action):
    """Does what one tag names, through the driver."""
    vm, (verb, *rest) = args.vm, action.split()
    if verb == "revert":
        driver("revert", vm)
        driver("wait-ssh", vm)
        driver("run", vm, f"sudo date -s @{int(time.time())} > /dev/null")
    elif verb in ("plug", "unplug"):
        slot = rest[0].lower()
        try:
            driver("unplug", vm, "--slot", slot)
            time.sleep(2)
        except RuntimeError:
            pass  # it wasn't plugged in
        if verb == "plug":
            driver("plug", vm, f"{vm}-{slot}.img", "--slot", slot)
    elif verb == "test-folder":
        driver("run", vm, TEST_FOLDER)
    elif verb == "copy-package":
        name = dict(table)["Package"].strip("`").replace("<version>", args.version)
        package = Path(args.packages or "") / name
        if not args.packages or not package.exists():
            raise RuntimeError(f"no {name}: give its folder with --packages")
        driver("run", vm, "mkdir -p Downloads")
        driver("copy", vm, str(package), "Downloads/")
    elif verb == "login":
        driver("login", vm, rest[0])
    else:
        raise RuntimeError(f"unknown tag {action!r}")
    print(f"  [done: {action}]")


parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
parser.add_argument("vm")
parser.add_argument("version")
parser.add_argument("--packages", help="the folder with the .deb and the .rpm")
args = parser.parse_args()
table, steps = read_checklist(args.vm)
folder = ROOT / "target" / "checklist" / args.version
folder.mkdir(parents=True, exist_ok=True)
results = folder / f"{args.vm}.md"
if not results.exists():
    results.write_text(f"# Release {args.version} checklist on {table[0][1]}\n\n")
done = [int(n) for n in re.findall(r"^- (\d+) ", results.read_text(), re.M)]
print(f"{table[0][1]}, Babawus {args.version}. Answers go to {results}.")
print("p pass, f fail, n note, s screenshot, r redo the step's tags, t the table, q quit.\n")

for number, (section, text, tags) in enumerate(steps, 1):
    if number in done:
        continue
    print(f"\n── {number}/{len(steps)}  {section} ──")
    for paragraph in text.split("\n"):
        print(textwrap.fill(paragraph, 100, subsequent_indent="  "))
    redo, notes = True, []
    while True:
        for action in tags if redo else []:
            try:
                act(action)
            except RuntimeError as error:
                print(f"  [failed: {action}: {error}]")
        redo = False
        key = input("> ").strip().lower()
        if key in ("p", "f"):
            break
        if key == "n":
            notes.append(input("  note: ").strip())
        elif key == "s":
            name = f"{number:03d}-{len(notes)}.png"
            try:
                driver("screenshot", args.vm, str(folder / name))
                notes.append(f"screenshot {name}")
            except RuntimeError as error:
                print(f"  [failed: {error}]")
        elif key == "r":
            redo = True
        elif key == "t":
            print("\n".join(f"  {row}: {cell}" for row, cell in table[1:]))
        elif key == "q":
            sys.exit(0)
    first = text.split("\n")[0]
    with results.open("a") as out:
        out.write(f"- {number} {'PASS' if key == 'p' else 'FAIL'} ({section}) {first[:90]}\n")
        out.writelines(f"  - {note}\n" for note in notes)

text = results.read_text()
failed = re.findall(r"^- (\d+) FAIL", text, re.M)
passed = len(re.findall(r"^- \d+ PASS", text, re.M))
print(f"\n{table[0][1]}: {passed} of {len(steps)} steps passed"
      + (f", failed: {', '.join(failed)}" if failed else "") + f". See {results}.")
