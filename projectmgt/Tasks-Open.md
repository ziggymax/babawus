# Babawus open tasks

This is the central list of outstanding work. If something still needs doing, it is here. What is done is in [Tasks-Done.md](Tasks-Done.md).

## How this list works

- **One place.** Anything that comes up as "for later" gets a task here straight away, whether it is a feature, a test, a clean-up or a small to-do.
- **[Requirements.md](Requirements.md) says what Babawus does, [Issues-Unsettled.md](Issues-Unsettled.md) and [Issues-Resolved.md](Issues-Resolved.md) record questions and why they were decided, and this list says what is left to do.** A task links to those instead of repeating them, as "issue 132". An open question stays in Issues-Unsettled.md, with a task here to settle it.
- **IDs never change or get reused.** New tasks take the next free number, whatever section they go in. The next free number is the highest one in this list and in Tasks-Done.md, plus one; it is not written down anywhere, so there is nothing to keep up to date (issue 185).
- **To-dos in the code** are welcome, but each one names its task, so that nothing lives only in a comment: `// TODO(T-012): Show the free space too.`
- **Pull requests** mention the tasks they finish, and update this list. A finished task moves word for word to [Tasks-Done.md](Tasks-Done.md), and keeps its number. The pull request's title names each task it finishes, so `git log --grep "T-120\b"` finds it (issue 185). Elsewhere a task is referred to as just "T-063", so references don't go stale when it moves.

| Status | Meaning |
| --- | --- |
| Todo | Not started |
| In progress | Being worked on now |
| Blocked | Can't go on: the task says what it is waiting for |

Sections run from what comes next to what may never happen: the version being worked on, what needs a decision, what waits, and later versions. Within a section, tasks are in the order to do them.

## Now

Babawus 1.2.0 is released (T-146), for Linux Mint, Ubuntu and Fedora. Next is release 1.2.1, which fixes 1.2.0's two known issues and the "Prepare a stick" page (see "Release 1.2.1" in [ReleasePlanning.md](ReleasePlanning.md); issue 182). It is released as "A release, step by step" in [TestSetup.md](../TestSetup.md) says. The test VMs have accounts with test passwords, and are made by hand from a guide and checked and updated by scripts (T-166 to T-175; issue 192). Driving the window by a test suite is given up (issue 194): the widget IDs added for it are taken out again (T-183), and before 1.2.1 the release checklist is run by hand, helped by a script that takes the developer through it step by step (T-185). The user guide also explains how several versions of a file are kept (T-176).

| ID | Task | Status | Source |
| --- | --- | --- | --- |
| T-184 | Make the driver take a stick image by a relative path, made whole before it goes to libvirt, as on T-173's abandoned branch | Todo | Issue 194 |
| T-185 | Write the release test manager in `vms/`, which takes the developer through ReleaseChecklist.md step by step on a guest: each step ticked off with notes, what a step needs outside the window done through the driver, progress saved after every step, and the run written as the text of that guest's checklist issue; change "A release, step by step" in TestSetup.md to use it | Todo | Issue 194 |
| T-176 | Explain in the user guide, in general terms, how several versions of a file are kept | Todo | The user, 2026-11-29 |
| T-152 | Raise the version to 1.2.1, with its entry in the metainfo's `<releases>` for the planned day; the update step of ReleaseChecklist.md then raises the version from `1.2.1` to `1.2.2` | Todo | Issue 182 |
| T-153 | Run the smoke test on every guest, and the whole release checklist on Linux Mint 22.3, on the 1.2.1 packages GitHub built for T-152's commit, recorded in an issue "Release 1.2.1 checklist on Linux Mint 22.3" | Todo | Issue 182 |
| T-154 | Run the whole release checklist on Ubuntu 26.04, on the same packages, recorded in an issue "Release 1.2.1 checklist on Ubuntu 26.04" | Todo | Issue 182 |
| T-155 | Run the whole release checklist on Fedora 45, on the same packages, recorded in an issue "Release 1.2.1 checklist on Fedora 45" | Todo | Issue 182 |
| T-156 | Once the checklists have passed, set the day 1.2.1 is released in the metainfo, and run the smoke test on every guest on that commit's packages | Todo | Issue 182 |
| T-157 | Release 1.2.1: the annotated tag `v1.2.1` on T-156's commit, and a GitHub release with that commit's `.deb`, `.rpm` and `SHA256SUMS` and the notes with the fixed parts, reviewed by you; ReleasePlanning.md names 1.2.1 as the latest release | Todo | Issue 182 |

## Needs a decision

Nothing is waiting for a decision.

## Waiting

Problems seen once and not since. Each is closed if it can't be made to happen again.

| ID | Task | Status | Source |
| --- | --- | --- | --- |
| T-043 | Find out why the buttons under "You on this computer" were once drawn squeezed under the line below them, after the setup had been read again in another state. Seen once on the VM while checking T-040 ([#55](https://github.com/ziggymax/babawus/pull/55)), and not again in four tries; main may have it too. If it can't be made to happen again, close it | Todo | [#55](https://github.com/ziggymax/babawus/pull/55) |
| T-186 | Find out why two of `format_media`'s tests on real file systems failed once on Fedora 45, in the smoke test of 2026-11-30 for T-183: udisks2 found `/dev/loop0p1` busy when wiping it, and then couldn't set up a loop device; the same packages passed every test when run again. Perhaps the desktop mounting the old file system, as in issue 61. If it can't be made to happen again, close it | Todo | T-183 |

## Later versions

| ID | Task | Status | Source |
| --- | --- | --- | --- |
| T-177 | Give Babawus's widgets accessible names in every language, so that a screen reader can say what each of them is: the buttons with only an icon, the entry fields, the lists and the marks. Left out of T-172 | Todo | Issue 192 |
| T-027 | A "check this medium" function, for example using stored checksums | Todo | Requirements: "Not in Babawus yet" |
| T-028 | Detect moved files, to avoid storing them twice. An APT repository, so that updates arrive through the Update Manager, could come at the same time | Todo | Requirements: "Not in Babawus yet", "Packaging" |
