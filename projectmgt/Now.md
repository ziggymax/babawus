# Babawus now

Where Babawus stands, and the only list of open work and open questions. Only the current state is kept here: a task that is done or an issue that is resolved moves at once to `history/<version>.md` for the release it goes into. Later releases and ideas are in [Roadmap.md](Roadmap.md). How this file is kept is in [CLAUDE.md](../CLAUDE.md).

## Where things stand

- **Latest release:** 1.2.0 (tag `v1.2.0`), for Linux Mint 22.3, Ubuntu 26.04 and Fedora 45.
- **Next release:** 1.2.1. Its code is done and its version raised. It will be released from commit 8d208bf (tag `before-simplification`); since then only documents, CI and the scripts in `vms/` have changed, not what goes into the packages.
- **The packages:** CI's packages for 8d208bf are what gets tested and released: `vms/fetch-packages.sh 8d208bf`. GitHub keeps them until 2027-03-02.
- **The project scaffold** was reset in December 2026 (I-198): this file, the roadmap, a history file per release and a short CLAUDE.md.

## Release 1.2.1

What is new, for the release notes:

- The log window shows underscores on Ubuntu (T-148), can be read on a dark theme (T-163), and scrolls to the highlighted run (T-164).
- Only one Babawus per computer works on Fedora too: the lock moved to `/dev/shm` (T-150).
- "Prepare a stick" fits the screen: the stick is chosen on the start screen, which also lists the sticks that can't be used yet (T-151).
- Babawus opens dark on Ubuntu when the dark style is on (T-165, T-178).
- Help begins with a notice on the messages' numbers (T-162).
- The user guide says Babawus may only show up in the menu after the next login (T-161), and explains how older versions of a file are kept (T-176).

## Tasks

In the order to do them. State is Pending or In progress.

| ID | Task, and when it is done | State | Links |
| --- | --- | --- | --- |
| T-196 | A trimmed ReleaseChecklist.md and a plain `vms/checklist.py`; done when a run on one test VM writes its results file | Pending | I-198 |
| T-153 | Smoke test on all three test VMs, then the release checklist on Linux Mint 22.3, on 8d208bf's packages; done when both pass, or each failure has a task | Pending | T-196 |
| T-154 | The release checklist on Ubuntu 26.04, on the same packages | Pending | T-196 |
| T-155 | The release checklist on Fedora 45, on the same packages | Pending | T-196 |
| T-156 | Release 1.2.1: tag `v1.2.1` on 8d208bf and a GitHub release with the same `.deb`, `.rpm` and `SHA256SUMS`, and notes the user has reviewed ("Making a release" in [TestSetup.md](../TestSetup.md)) | Pending | |
| T-157 | Check the published 1.2.1: the tag, the notes, and the files' sums match the tested ones | Pending | |

### Waiting

Problems seen once and not since. Each is closed if it can't be made to happen again.

| ID | Task | State | Links |
| --- | --- | --- | --- |
| T-043 | Find out why the buttons under "You on this computer" were once drawn squeezed under the line below them, after the setup was read again in another state | Pending | [#55](https://github.com/ziggymax/babawus/pull/55) |
| T-186 | Find out why two of `format_media`'s tests failed once on Fedora 45 (udisks2 found `/dev/loop0p1` busy, then couldn't set up a loop device); they passed when run again | Pending | |

## Open issues

An issue gives the question, the options with what speaks for each, and the tasks waiting for it. Its decision is written under it as "**Decided (date):**", and it then moves to history.

Nothing is waiting for a decision.
