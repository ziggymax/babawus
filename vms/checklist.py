#!/usr/bin/env python3
"""Takes you through the release checklist on a test VM, step by step (T-185, issue 194).

    vms/checklist.py <guest> <version> [--packages <folder>]

It reads the steps from projectmgt/ReleaseChecklist.md, from "Before you start" down, and
shows them in a full-screen terminal, with the guest's column of the table "What differs per
distribution" where a step points to the table. You do each step in the guest and answer it:
passed, failed, a note, a screenshot. What a step needs outside the window is done through the
driver when the step comes up, as a hidden comment after the step in the checklist names it,
such as <!-- vm: plug A -->:

    revert          back to the guest's clean snapshot, with its clock set
    plug A          stick A, <guest>-a.img in the images folder, pulled out if it is in and
                    plugged in again, so that the guest sees it arrive (B likewise)
    unplug A        stick A pulled out, as a user pulls it out of the port (B likewise)
    test-folder     ~/BabawusTest made afresh, as "Before you start" describes it
    copy-package    the guest's package from --packages copied into its Downloads folder
    login ACCOUNT   the desktop logged in as an account in vms/accounts.toml

The run is saved after every answer in target/checklist/<version>/<guest>/run.json, with the
screenshots beside it, so that it can be stopped and taken up again. issue.md beside it is the
text of the GitHub issue that records the run, always up to date: the checklist with each box
ticked that passed, and the notes and screenshots under their steps. You post it, and attach
the screenshots that matter. Only Python's standard library is used, and the driver.
"""

import argparse
import curses
import json
import locale
import os
import re
import subprocess
import sys
import textwrap
import time
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHECKLIST = ROOT / "projectmgt" / "ReleaseChecklist.md"
DRIVER = ROOT / "vms" / "driver.py"
RUNS = ROOT / "target" / "checklist"
TABLE_HEADING = "## What differs per distribution"
FIRST_SECTION = "## Before you start"
TAG = re.compile(r"\s*<!--\s*vm:\s*(.*?)\s*-->")
STICKS = {"A": "a", "B": "b"}

# The files that make ~/BabawusTest, as "Before you start" lists them.
TEST_FOLDER = r"""
set -e
cd "$HOME"
if [ -d BabawusTest ]; then chmod -R u+rwx BabawusTest; rm -rf BabawusTest; fi
mkdir -p BabawusTest/Letters/old BabawusTest/Photos
echo 'Dear Anna, thank you for the letter.' > BabawusTest/Letters/anna.txt
echo 'A first draft.' > BabawusTest/Letters/old/draft.txt
echo 'Scratch notes.' > BabawusTest/Letters/notes.tmp
echo 'Notes from the meeting.' > 'BabawusTest/meeting: notes.txt'
head -c 2G /dev/urandom > BabawusTest/Photos/big.bin
echo 'Not for anyone.' > BabawusTest/secret.txt
chmod 000 BabawusTest/secret.txt
"""


# The checklist

@dataclass
class Step:
    section: str
    lines: list          # the step's Markdown, without its tags
    actions: list        # such as ["plug A", "unplug B"]
    key: str = ""        # what the run knows it by
    number: int = 0      # 1 for the first step


@dataclass
class Checklist:
    distribution: str    # such as "Fedora 45"
    table: list          # (label, cell) for the guest, from "What differs per distribution"
    items: list          # the lines from "Before you start" down, and Steps among them
    steps: list = field(default_factory=list)
    sections: list = field(default_factory=list)


def cells(line):
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def read_table(lines, guest):
    start = lines.index(TABLE_HEADING)
    rows = []
    for line in lines[start + 1:]:
        if line.startswith("## "):
            break
        if line.startswith("|") and not re.fullmatch(r"[|\s:-]+", line):
            rows.append(cells(line))
    header, rows = rows[0], rows[1:]
    vm_row = next(row for row in rows if row[0].startswith("Test VM"))
    try:
        column = next(i for i, cell in enumerate(vm_row) if cell.strip("`") == guest)
    except StopIteration:
        sys.exit(f"ReleaseChecklist.md's table has no column for {guest}")
    return header[column], [(row[0], row[column]) for row in rows]


def parse(text, guest):
    lines = text.split("\n")
    distribution, table = read_table(lines, guest)
    body = lines[lines.index(FIRST_SECTION):]
    items, section, step = [], "", None
    for line in body:
        if step is not None and line.startswith((" ", "\t")) and line.strip():
            step.lines.append(line)
            continue
        step = None
        if line.startswith("## "):
            section = line[3:].strip()
            items.append(line)
        elif line.startswith("- [ ] "):
            step = Step(section, [line], [])
            items.append(step)
        else:
            items.append(line)
    checklist = Checklist(distribution, table, items)
    seen = {}
    for item in items:
        if isinstance(item, Step):
            tags = []
            kept = []
            for line in item.lines:
                tags += TAG.findall(line)
                stripped = TAG.sub("", line).rstrip()
                if stripped.strip():
                    kept.append(stripped)
            item.lines = kept
            item.actions = [action.strip() for tag in tags for action in tag.split(";")
                            if action.strip()]
            first = f"{item.section}\n{item.lines[0]}"
            seen[first] = seen.get(first, 0) + 1
            item.key = first if seen[first] == 1 else f"{first}\n{seen[first]}"
            item.number = len(checklist.steps) + 1
            checklist.steps.append(item)
            if item.section not in checklist.sections:
                checklist.sections.append(item.section)
    return checklist


def check_actions(checklist):
    """Every tag must name an action this script knows, so that a typo shows at once."""
    problems = []
    for step in checklist.steps:
        for action in step.actions:
            verb, *rest = action.split()
            ok = (verb in ("revert", "test-folder", "copy-package") and not rest) \
                or (verb in ("plug", "unplug") and rest in ([s] for s in STICKS)) \
                or (verb == "login" and len(rest) == 1)
            if not ok:
                problems.append(f"step {step.number} ({step.section}): unknown action {action!r}")
    return problems


# The run

class Run:
    def __init__(self, checklist, guest, version, packages):
        self.checklist, self.guest, self.version = checklist, guest, version
        self.packages = Path(packages).resolve() if packages else None
        self.folder = RUNS / version / guest
        self.folder.mkdir(parents=True, exist_ok=True)
        self.file = self.folder / "run.json"
        saved = json.loads(self.file.read_text()) if self.file.exists() else {}
        self.answers = saved.get("steps", {})
        self.started = saved.get("started", datetime.now().isoformat(timespec="minutes"))
        keys = {step.key for step in checklist.steps}
        self.lost = [key for key in self.answers if key not in keys]

    def answer(self, step):
        return self.answers.setdefault(step.key, {})

    def mark(self, step):
        return self.answers.get(step.key, {}).get("mark")

    def save(self):
        data = {"version": self.version, "guest": self.guest, "started": self.started,
                "steps": self.answers}
        temporary = self.file.with_suffix(".tmp")
        temporary.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")
        temporary.replace(self.file)
        (self.folder / "issue.md").write_text(self.issue_text())

    def issue_title(self):
        return f"Release {self.version} checklist on {self.checklist.distribution}"

    def issue_text(self):
        out = [f"Run with `vms/checklist.py {self.guest} {self.version}`, "
               f"started {self.started.replace('T', ' ')}.", ""]
        # The commit whose packages were tested, which ./release.py looks for (T-188).
        if self.packages and re.fullmatch(r"[0-9a-f]{40}", self.packages.name):
            out[0] += f" On the packages CI built for {self.packages.name}."
        for item in self.checklist.items:
            if not isinstance(item, Step):
                out.append(item)
                continue
            answer = self.answers.get(item.key, {})
            first = item.lines[0]
            if answer.get("mark") == "passed":
                first = "- [x] " + first[len("- [ ] "):]
            out.append(first)
            out += item.lines[1:]
            if answer.get("mark") == "failed":
                out.append("  - **Failed.**")
            out += [f"  - Note: {note}" for note in answer.get("notes", [])]
            out += [f"  - Screenshot: `{shot}`" for shot in answer.get("shots", [])]
        return "\n".join(out).rstrip("\n") + "\n"

    def counts(self):
        marks = [self.mark(step) for step in self.checklist.steps]
        return sum(m is not None for m in marks), marks.count("failed"), len(marks)


# What the driver does

def driver(*args, check=True):
    result = subprocess.run([sys.executable, str(DRIVER), *args], capture_output=True,
                            text=True)
    if check and result.returncode != 0:
        last = (result.stderr.strip() or result.stdout.strip() or "failed").splitlines()[-1]
        raise RuntimeError(f"driver {' '.join(args[:1])}: {last}")
    return result


def package_name(run):
    cell = dict(run.checklist.table).get("Package", "")
    return cell.strip("`").replace("<version>", run.version)


def do_action(run, action):
    """Does one action, and says what was done."""
    guest = run.guest
    verb, *rest = action.split()
    if verb == "revert":
        driver("revert", guest)
        driver("wait-ssh", guest)
        # The clock stood still in the snapshot; the reminder's steps count days by it.
        driver("run", guest, f"sudo date -s @{int(time.time())} > /dev/null")
        return "reverted to clean, with the clock set"
    if verb == "plug":
        slot = STICKS[rest[0]]
        if driver("unplug", guest, "--slot", slot, check=False).returncode == 0:
            time.sleep(2)
        driver("plug", guest, f"{guest}-{slot}.img", "--slot", slot)
        return f"plugged in stick {rest[0]}"
    if verb == "unplug":
        driver("unplug", guest, "--slot", STICKS[rest[0]], check=False)
        return f"pulled out stick {rest[0]}"
    if verb == "test-folder":
        driver("run", guest, TEST_FOLDER)
        return "made ~/BabawusTest"
    if verb == "copy-package":
        if run.packages is None:
            raise RuntimeError("no package folder: start again with --packages <folder>")
        package = run.packages / package_name(run)
        if not package.exists():
            raise RuntimeError(f"no {package}")
        driver("run", guest, "mkdir -p Downloads")
        driver("copy", guest, str(package), "Downloads/")
        return f"copied {package.name} into Downloads"
    if verb == "login":
        driver("login", guest, rest[0])
        return f"logged in as {rest[0]}"
    raise RuntimeError(f"unknown action {action!r}")


def screenshot(run, step):
    answer = run.answer(step)
    shots = answer.setdefault("shots", [])
    slug = re.sub(r"[^a-z0-9]+", "-", step.section.lower()).strip("-")
    name = f"{step.number:03d}-{slug}" + (f"-{len(shots) + 1}" if shots else "") + ".png"
    driver("screenshot", run.guest, str(run.folder / name))
    shots.append(name)
    return name


# The screen

KEYS = ("p pass  f fail  n note  s shot  u unmark  d setup  "
        "↑↓ step  ←→ section  g open  PgUp/Dn  q quit")


class Screen:
    def __init__(self, stdscr, run):
        self.scr, self.run = stdscr, run
        self.steps = run.checklist.steps
        self.index = self.first_open()
        self.scroll = 0
        self.status = (f"{len(run.lost)} saved answers belong to steps no longer in the "
                       "checklist; they stay in run.json") if run.lost else ""

    def first_open(self, start=0):
        for i in range(start, len(self.steps)):
            if self.run.mark(self.steps[i]) is None:
                return i
        return min(start, len(self.steps) - 1)

    @property
    def step(self):
        return self.steps[self.index]

    def put(self, y, x, text, attr=0):
        height, width = self.scr.getmaxyx()
        if 0 <= y < height and x < width - 1:
            self.scr.addnstr(y, x, text, width - 1 - x, attr)

    def draw(self):
        scr, run, step = self.scr, self.run, self.step
        scr.erase()
        height, width = scr.getmaxyx()
        answered, failed, total = run.counts()
        self.put(0, 0, f" {answered}/{total} answered, {failed} failed   Babawus {run.version} "
                 f"checklist on {run.checklist.distribution} ({run.guest}) ".ljust(width),
                 curses.A_REVERSE)
        keys = [KEYS] if len(KEYS) < width else KEYS.split("  ↑↓ ", 1)
        if len(keys) == 2:
            keys[1] = "↑↓ " + keys[1]
        sections = run.checklist.sections
        self.put(1, 0, f"Section {sections.index(step.section) + 1} of {len(sections)}: "
                 f"{step.section}", curses.A_BOLD)
        in_section = [i for i, s in enumerate(self.steps) if s.section == step.section]
        list_height = max(3, min(len(in_section), (height - 6) // 3))
        here = in_section.index(self.index)
        top = max(0, min(here - list_height // 2, len(in_section) - list_height))
        for row, i in enumerate(in_section[top:top + list_height]):
            mark = {"passed": "x", "failed": "!"}.get(self.run.mark(self.steps[i]), " ")
            text = self.steps[i].lines[0][len("- [ ] "):]
            current = i == self.index
            self.put(2 + row, 0, f"{'>' if current else ' '} [{mark}] {text}",
                     curses.A_BOLD if current else 0)
        y0 = 2 + list_height
        self.put(y0, 0, "─" * (width - 1))
        detail = self.detail_lines(width - 2)
        room = height - y0 - 2 - len(keys)
        self.scroll = max(0, min(self.scroll, len(detail) - room))
        for row, (text, attr) in enumerate(detail[self.scroll:self.scroll + room]):
            self.put(y0 + 1 + row, 1, text, attr)
        if len(detail) > room:
            self.put(y0, width - 12, " more: PgDn " if self.scroll + room < len(detail)
                     else " end ")
        self.put(height - 1 - len(keys), 0, self.status, curses.A_BOLD)
        for row, line in enumerate(keys):
            self.put(height - len(keys) + row, 0, line, curses.A_DIM)
        scr.refresh()

    def detail_lines(self, width):
        step, answer = self.step, self.run.answers.get(self.step.key, {})
        out = []

        def wrap(text, attr=0, indent=""):
            for line in textwrap.wrap(text, width, subsequent_indent=indent) or [""]:
                out.append((line, attr))

        mark = answer.get("mark")
        wrap(f"Step {step.number}" + {"passed": ": passed", "failed": ": FAILED"}.get(mark, ""),
             curses.A_BOLD)
        for line in step.lines:
            text = line[len("- [ ] "):] if line.startswith("- [ ] ") else line.strip()
            wrap(text, indent="  ")
        if step.actions:
            out.append(("", 0))
            done = answer.get("setup")
            state = f"done: {done}" if done else "not done yet: press d"
            wrap(f"Setup ({'; '.join(step.actions)}) {state}", curses.A_BOLD)
        for note in answer.get("notes", []):
            wrap(f"Note: {note}", indent="  ")
        for shot in answer.get("shots", []):
            wrap(f"Screenshot: {self.run.folder / shot}")
        if "table" in " ".join(step.lines).lower():
            out.append(("", 0))
            wrap(f"The table, for {self.run.checklist.distribution}:", curses.A_BOLD)
            for label, cell in self.run.checklist.table:
                wrap(f"{label.replace('**', '')}: {cell}", indent="    ")
        return out

    def ask(self, prompt):
        """A line of text, or None if Esc is pressed."""
        curses.curs_set(1)
        text = []
        try:
            while True:
                height, width = self.scr.getmaxyx()
                row = height - 1 - (1 if len(KEYS) < width else 2)
                shown = prompt + "".join(text)
                shown = shown[-(width - 2):]
                self.scr.move(row, 0)
                self.scr.clrtoeol()
                self.put(row, 0, shown, curses.A_BOLD)
                self.scr.move(row, min(len(shown), width - 2))
                key = self.scr.get_wch()
                if key in ("\n", "\r", curses.KEY_ENTER):
                    return "".join(text).strip()
                if key == "\x1b":
                    return None
                if key in (curses.KEY_BACKSPACE, "\x7f", "\b"):
                    if text:
                        text.pop()
                elif isinstance(key, str) and key.isprintable():
                    text.append(key)
        finally:
            curses.curs_set(0)

    def working(self, text):
        self.status = text
        self.draw()

    def setup(self, step):
        """Does the step's actions, one after another, stopping at the first that fails."""
        if not step.actions:
            return
        done = []
        try:
            for action in step.actions:
                self.working(f"Working: {action}…")
                done.append(do_action(self.run, action))
        except RuntimeError as error:
            self.status = f"Setup stopped at {action!r}: {error}. Press d to try again."
            return
        self.run.answer(step)["setup"] = ", ".join(done)
        self.run.save()
        self.status = f"Setup done: {', '.join(done)}"

    def advance(self):
        if self.index + 1 >= len(self.steps):
            self.status = "That was the last step. issue.md is up to date."
            return
        self.index += 1
        self.scroll = 0
        step = self.step
        if self.run.mark(step) is None and not self.run.answers.get(step.key, {}).get("setup"):
            self.setup(step)

    def move_to(self, index):
        self.index = max(0, min(index, len(self.steps) - 1))
        self.scroll = 0
        self.status = ""

    def section_start(self, offset):
        sections = self.run.checklist.sections
        target = sections.index(self.step.section) + offset
        if 0 <= target < len(sections):
            self.move_to(next(i for i, s in enumerate(self.steps)
                              if s.section == sections[target]))

    def handle(self, key):
        run, step = self.run, self.step
        if key == "p":
            run.answer(step)["mark"] = "passed"
            run.save()
            self.status = ""
            self.advance()
        elif key == "f":
            run.answer(step)["mark"] = "failed"
            try:
                self.working("Taking a screenshot…")
                shot = screenshot(run, step)
            except RuntimeError as error:
                shot = f"no screenshot ({error})"
            run.save()
            note = self.ask(f"Failed ({shot}). What went wrong? (Enter to skip) ")
            if note:
                run.answer(step).setdefault("notes", []).append(note)
                run.save()
            self.status = ""
            self.advance()
        elif key == "n":
            note = self.ask("Note: ")
            if note:
                run.answer(step).setdefault("notes", []).append(note)
                run.save()
                self.status = "Note added."
        elif key == "s":
            try:
                self.working("Taking a screenshot…")
                self.status = f"Saved {screenshot(run, step)}"
                run.save()
            except RuntimeError as error:
                self.status = f"No screenshot: {error}"
        elif key == "u":
            run.answer(step).pop("mark", None)
            run.save()
            self.status = "Unmarked."
        elif key == "d":
            if not step.actions:
                self.status = "This step has no setup."
            elif run.answers.get(step.key, {}).get("setup") and \
                    self.ask(f"Do it again ({'; '.join(step.actions)})? y/n ") != "y":
                self.status = ""
            else:
                self.setup(step)
        elif key in (curses.KEY_UP, "k"):
            self.move_to(self.index - 1)
        elif key in (curses.KEY_DOWN, "j"):
            self.move_to(self.index + 1)
        elif key in (curses.KEY_LEFT, "h"):
            at_start = self.index == 0 or self.steps[self.index - 1].section != step.section
            self.section_start(-1 if at_start else 0)
        elif key in (curses.KEY_RIGHT, "l"):
            self.section_start(1)
        elif key == "g":
            self.move_to(self.first_open())
        elif key == curses.KEY_NPAGE:
            self.scroll += 10
        elif key == curses.KEY_PPAGE:
            self.scroll = max(0, self.scroll - 10)
        elif key == "q":
            return False
        return True

    def loop(self):
        curses.curs_set(0)
        while True:
            self.draw()
            key = self.scr.get_wch()
            if key == curses.KEY_RESIZE:
                continue
            if not self.handle(key):
                return


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("guest", help="such as fedora-45")
    parser.add_argument("version", help="the version being released, such as 1.2.1")
    parser.add_argument("--packages", help="the folder with the release's packages, such as "
                        "target/github-packages/<commit>")
    args = parser.parse_args()
    if not re.fullmatch(r"\d+\.\d+\.\d+", args.version):
        sys.exit(f"{args.version!r} isn't a version such as 1.2.1")
    checklist = parse(CHECKLIST.read_text(), args.guest)
    problems = check_actions(checklist)
    if problems:
        sys.exit("ReleaseChecklist.md:\n  " + "\n  ".join(problems))
    run = Run(checklist, args.guest, args.version, args.packages)
    run.save()
    locale.setlocale(locale.LC_ALL, "")
    os.environ.setdefault("ESCDELAY", "25")
    try:
        curses.wrapper(lambda stdscr: Screen(stdscr, run).loop())
    except KeyboardInterrupt:
        pass
    finally:
        run.save()
    answered, failed, total = run.counts()
    print(f"{answered} of {total} steps answered, {failed} failed. Saved in {run.folder}.")
    print(f"To post the issue: gh issue create --title \"{run.issue_title()}\" "
          f"--body-file {run.folder / 'issue.md'}")


if __name__ == "__main__":
    main()
