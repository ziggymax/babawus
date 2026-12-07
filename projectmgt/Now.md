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
- Names that not every supported system can read are no longer copied, on any stick: names that aren't valid Unicode, and names Windows doesn't allow, such as `CON` (T-206).
- The log window shows underscores on Ubuntu (T-148), can be read on a dark theme (T-163), and scrolls to the highlighted run (T-164).
- Only one Babawus per computer works on Fedora too: the lock moved to `/dev/shm` (T-150).
- "Prepare a stick" fits the screen: the stick is chosen on the start screen, which also lists the sticks that can't be used yet (T-151).
- Babawus opens dark on Ubuntu when the dark style is on (T-165, T-178).
- Help begins with a notice on the messages' numbers (T-162).
- The user guide says Babawus may only show up in the menu after the next login (T-161), and explains how older versions of a file are kept (T-176).

## Tasks

In the order to do them. State is Pending or In progress. T-198 to T-207 are done on the `rewrite` branch, each as one or more commits naming the task; the existing tests keep passing throughout.

| ID | Task, and when it is done | State | Links |
| --- | --- | --- | --- |
| T-198 | Split into crates: the core, a Linux platform crate, a Windows placeholder platform crate, a GTK GUI crate and the `babawus` app crate with `main()`; done when the packages build, the tests pass, and CI builds the core for Windows (R-1, R-3, R-14) | Pending | I-200 |
| T-199 | Ports as traits in the core, with fakes: Sticks, Identity, Locations, Clock, Randomness and Locks, beside Files; done when the core has no `cfg(target_os)` (R-4) | Pending | I-200 |
| T-200 | Linux Sticks on a private GLib thread: blocking calls, and a channel of "stick added/removed" events; done when neither the core nor the GUI touches GLib's main context for sticks (R-8) | Pending | I-200 |
| T-201 | A contract test suite for every port, run against its fake and the Linux implementation; done when each port has one (R-15) | Pending | I-200 |
| T-202 | The GUI reaches nothing but the G-interface: no `platform` or `RealFs` in the GTK crate, wiring only in `main()` (R-2, R-3) | Pending | I-200 |
| T-203 | Long work on the core's worker threads, with messages and cancel tokens; done when the GUI has no `gio::spawn_blocking` (R-7) | Pending | I-200 |
| T-204 | Flow logic out of `window.rs` into the core's screen models; done when the GUI only draws state and sends intents (R-5) | Pending | I-200 |
| T-205 | Domain errors; done when no operating system error text reaches the screen (R-9) | Pending | I-200 |
| T-206 | Names on every stick are Unicode, and Windows' reserved names are refused; Requirements.md and Help updated (R-11) | Pending | I-200 |
| T-207 | "Platform layer" in Requirements.md replaced by a link to the design document, keeping only behaviour | Pending | I-200 |
| T-153 | Version 1.3.0, the `rewrite` branch merged, then a smoke test on all three test VMs and the [release checklist](ReleaseChecklist.md) on Linux Mint 22.3, on CI's packages for that commit; done when both pass, or each failure has a task | Pending | |
| T-154 | The release checklist on Ubuntu 26.04, on the same packages | Pending | |
| T-155 | The release checklist on Fedora 45, on the same packages | Pending | |
| T-156 | Release 1.3.0: tag `v1.3.0` on the tested commit and a GitHub release with the same `.deb`, `.rpm` and `SHA256SUMS`, and notes the user has reviewed ("Making a release" in [TestSetup.md](../TestSetup.md)) | Pending | |
| T-157 | Check the published 1.3.0: the tag, the notes, and the files' sums match the tested ones | Pending | |

### Waiting

Problems seen once and not since. Each is closed if it can't be made to happen again.

| ID | Task | State | Links |
| --- | --- | --- | --- |
| T-043 | Find out why the buttons under "You on this computer" were once drawn squeezed under the line below them, after the setup was read again in another state | Pending | [#55](https://github.com/ziggymax/babawus/pull/55) |
| T-186 | Find out why two of `format_media`'s tests failed once on Fedora 45 (udisks2 found `/dev/loop0p1` busy, then couldn't set up a loop device); they passed when run again | Pending | |

## Open issues

An issue gives the question, the options with what speaks for each, and the tasks waiting for it. Its decision is written under it as "**Decided (date):**", and it then moves to history.

Nothing is waiting for a decision.
