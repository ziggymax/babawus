# Babawus now

Where Babawus stands, and the only list of open work and open questions. Only the current state is kept here: a task that is done or an issue that is resolved moves at once to `history/<version>.md` for the release it goes into. Later releases and ideas are in [Roadmap.md](Roadmap.md). How this file is kept is in [CLAUDE.md](../CLAUDE.md).

## Where things stand

- **Latest release:** 1.3.0 (tag `v1.3.0`, on `8270729`, 2026-12-11), for Linux Mint 22.3, Ubuntu 26.04 and Fedora 45. What it holds is in [history/1.3.0.md](history/1.3.0.md).
- **Parked:** 1.3.1, built but neither tested nor released, at the tag `parked-1.3.1` on `24310fb` (I-207). What it holds is in [history/1.3.1.md](history/1.3.1.md).
- **Next release:** 2.0.0, Babawus back to its simple concept: exFAT sticks only, for Ubuntu LTS and Linux Mint, with Ext4, Fedora and the `.rpm` left behind (I-207, in [history/2.0.0.md](history/2.0.0.md)). Windows comes after it, from the roadmap.
- **The project scaffold** was reset in December 2026 (I-198): this file, the roadmap, a history file per release and a short CLAUDE.md.

## Tasks

In the order to do them. What the project audit of December 2026 led to is decided under I-210, in [history/2.0.0.md](history/2.0.0.md).

| ID | Task, and when it is done | State | Links |
| --- | --- | --- | --- |
| T-248 | The documents and the release test say what is true today: no `e2fsprogs` or `acl`, two test VMs and one package, no dead links, "Back" after "Save", and Windows as a goal in Concept.md; done when nothing on the audit's list is left | Pending | |
| T-249 | A test on a real exFAT file system backs up, restores and compares content, dates and an older version; done when it runs with the smoke test | Pending | |
| T-250 | The log window goes: "Show in the log" opens the log file in the text editor | Pending | |
| T-251 | Linking a renamed user account goes; linking a computer stays | Pending | |
| T-252 | English, German and Danish are built into the program, and language files are no longer read when Babawus starts; AddingALanguage.md says how to add one to the source | Pending | |
| T-253 | Window tests, with the real window on the core's fakes: first how to run them, then Help, Language and "Choose what to back up"; done when they run in CI on both GTK versions. An experiment first: stop and ask if it needs workarounds for one of them | Pending | |
| T-254 | One automated run through the installed app in `vms/smoke.py`, on both VMs: format, set up, back up, restore, eject; and the release test drops the steps that T-253 and this cover, and does those that don't depend on the desktop on one VM only. An experiment first, as T-253 | Pending | |
| T-241 | Version 2.0.0, then the smoke test and the release test on `mint-22.3` and `ubuntu-26.04`, on CI's packages for that commit; done when they pass, or each failure has a task | Pending | |
| T-242 | Release 2.0.0: tag `v2.0.0` on the tested commit and a GitHub release with the same files, and notes the user has reviewed | Pending | |
| T-255 | After 2.0.0: `history/` goes, the decisions still in force move to one short `decisions.md`, and CLAUDE.md says where finished tasks, decisions and the next free numbers are found | Pending | |

### Waiting

Problems seen rarely, and not yet explained. Each is closed if it can't be made to happen again.

| ID | Task | State | Links |
| --- | --- | --- | --- |
| T-043 | Find out why the buttons under "You on this computer" were once drawn squeezed under the line below them, after the setup was read again in another state. A lead from T-227: on Mint's GTK 4.14, a list that is emptied and filled again in place can keep its old height, and what follows is drawn on top of it. `here_actions` in `setup_page.rs` is filled that way. Filling a new box and swapping it in cured it on the backup screen | Pending | [#55](https://github.com/ziggymax/babawus/pull/55) |
| T-186 | Find out why two of `format_media`'s tests failed once on Fedora 45 (udisks2 found `/dev/loop0p1` busy, then couldn't set up a loop device); they passed when run again. Seen again on 2026-12-15, on Ubuntu 26.04: `formats_a_medium_again_after_unmounting_it` found `/dev/loop22p1` busy when the old partitions were wiped, and passed when run again | Pending | |

## Open issues

An issue gives the question, the options with what speaks for each, and the tasks waiting for it. Its decision is written under it as "**Decided (date):**", and it then moves to history.

None.
