# Babawus now

Where Babawus stands, and the only list of open work and open questions. Only the current state is kept here: a task that is done or an issue that is resolved moves at once to `history/<version>.md` for the release it goes into. Later releases and ideas are in [Roadmap.md](Roadmap.md). How this file is kept is in [CLAUDE.md](../CLAUDE.md).

## Where things stand

- **Latest release:** 1.2.0 (tag `v1.2.0`), for Linux Mint 22.3, Ubuntu 26.04 and Fedora 45.
- **Next release:** 1.3.0. 1.2.1 is not released on its own: its changes go out in 1.3.0 (I-200).
- **The rewrite:** the code is being restructured to follow the [design baseline](../design_and_architecture/design_architecture.md), on one long-lived branch, `rewrite`, which is merged when it is done (I-200).
- **The project scaffold** was reset in December 2026 (I-198): this file, the roadmap, a history file per release and a short CLAUDE.md.

## Release 1.3.0

What is new, for the release notes:

- Babawus is restructured into layers, ready for other platforms. It behaves as before, apart from the names below (I-200).
- Names Windows can't read are no longer copied, on any stick: names that aren't valid Unicode, that have `" * : < > ? \ |` in them, that end with a dot or a space, or that Windows keeps for a device, such as `CON`. An Ext4 stick used only on Linux can allow them in its setup. A stick saved by 1.3 needs 1.3 on every computer that uses it (T-206).
- The log window shows underscores on Ubuntu (T-148), can be read on a dark theme (T-163), and scrolls to the highlighted run (T-164).
- Only one Babawus per computer works on Fedora too: the lock moved to `/dev/shm` (T-150).
- "Prepare a stick" fits the screen: the stick is chosen on the start screen, which also lists the sticks that can't be used yet (T-151).
- Babawus opens dark on Ubuntu when the dark style is on (T-165, T-178).
- Help begins with a notice on the messages' numbers (T-162).
- The user guide says Babawus may only show up in the menu after the next login (T-161), and explains how older versions of a file are kept (T-176).

## Tasks

In the order to do them. State is Pending or In progress. T-202 to T-207 are done on the `rewrite` branch, each as one or more commits naming the task; the existing tests keep passing throughout.

| ID | Task, and when it is done | State | Links |
| --- | --- | --- | --- |
| T-153 | Version 1.3.0, the `rewrite` branch merged, then a smoke test on all three test VMs and the [release checklist](ReleaseChecklist.md) on Linux Mint 22.3, on CI's packages for that commit; done when both pass, or each failure has a task | In progress | |
| T-213 | Find out why a stick the script plugs back in is sometimes not mounted by the desktop, so that Babawus shows "not mounted" and "The stick isn't opened #1": mostly the Ext4 stick B (steps 32, 59 and 102 of T-154 on Ubuntu 26.04; steps 49 and 52 of T-155 on Fedora 45), once a stick on Fedora (step 179), which opening it in the file manager mounted; it worked on Mint; and fix it; done when those steps pass on Ubuntu and Fedora | Pending | |
| T-214 | Find out why `anna.txt` was ticked again in "Choose what to back up" after the damaged setup was mended and saved (step 46 of T-154), though steps 56 and 57 found it left out, and fix it if it is Babawus; done when step 46 passes on Ubuntu | Pending | |
| T-216 | Find out why a stick the script plugs in was sometimes not there (steps 19 and 101 of T-154, step 100 on Mint), and why `w` didn't type `standard`'s password at the login screen in step 27, and fix `vms/checklist.py` or `vms/driver.py`; done when both work on Ubuntu | Pending | |
| T-218 | Correct the release test where the Fedora run of T-155 found it unclear: the Installing "Start:" line shows the package in double backticks; step 53 doesn't name stick B; step 77's path has to be typed, so it becomes a `$` command that opens the editor; step 164 should say Babawus closes; step 187 should say `sudo` may not ask again so soon; and `vms/checklist.py` names screenshots by step only, so one VM's overwrites another's; done when a dry run shows them right | Pending | |
| T-156 | Release 1.3.0: tag `v1.3.0` on the tested commit and a GitHub release with the same `.deb`, `.rpm` and `SHA256SUMS`, and notes the user has reviewed ("How to make a release" in [ReleaseChecklist.md](ReleaseChecklist.md)) | Pending | |
| T-157 | Check the published 1.3.0: the tag, the notes, and the files' sums match the tested ones | Pending | |

### Waiting

Problems seen once and not since. Each is closed if it can't be made to happen again.

| ID | Task | State | Links |
| --- | --- | --- | --- |
| T-043 | Find out why the buttons under "You on this computer" were once drawn squeezed under the line below them, after the setup was read again in another state | Pending | [#55](https://github.com/ziggymax/babawus/pull/55) |
| T-186 | Find out why two of `format_media`'s tests failed once on Fedora 45 (udisks2 found `/dev/loop0p1` busy, then couldn't set up a loop device); they passed when run again | Pending | |

## Open issues

An issue gives the question, the options with what speaks for each, and the tasks waiting for it. Its decision is written under it as "**Decided (date):**", and it then moves to history.

### I-203 Can the release test run by itself?

`vms/driver.py` can already click, type and plug sticks; what is missing is judging the screen cheaply. A first try with Claude driving each step cost too many tokens, and the run by hand (I-202) costs hours. Not before 1.3.0. The idea, cheapest check first:

- **Babawus says what it shows:** `--debug=screen` prints the page, its texts and which buttons can be pressed, as `--debug=sticks` does for the list. Exact, free, and something to wait on, but it checks what Babawus means to show, not what is drawn.
- **Text recognition** (such as `tesseract`) on the screenshot, to find a quoted text, click on it and wait for it. Free and local, but it misreads underscores, grey text, `…` and æøü.
- **A cheap vision model** for what only an eye can judge (colours, nothing cut off, wording), only as advice: a "no" or "unsure" goes to the tester.
- **The tester** looks through the flagged screenshots afterwards, not step by step.

Against it: ReleaseChecklist.md would need steps that can be carried out, not prose; waiting and races (Cancel during "Backing up…"), focus on Wayland and the three desktops' own dialogs make runs flaky; and every change of wording, layout or snapshot needs the tests changed. Some steps stay by hand (the stick's light, the reboot). To settle with a pilot: one section, such as Help or Formatting, on all three VMs, counting how often a run fails for reasons outside Babawus.
