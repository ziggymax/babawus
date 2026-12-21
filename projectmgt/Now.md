# Babawus now

Where Babawus stands, and the only list of open work and open questions. Only the current state is kept here: a task that is done or an issue that is resolved moves at once to `history/<version>.md` for the release it goes into. Later releases and ideas are in [Roadmap.md](Roadmap.md). How this file is kept is in [CLAUDE.md](../CLAUDE.md).

## Where things stand

- **Latest release:** 1.3.0 (tag `v1.3.0`, on `8270729`, 2026-12-11), for Linux Mint 22.3, Ubuntu 26.04 and Fedora 45. What it holds is in [history/1.3.0.md](history/1.3.0.md).
- **Parked:** 1.3.1, built but neither tested nor released, at the tag `parked-1.3.1` on `24310fb` (I-207). What it holds is in [history/1.3.1.md](history/1.3.1.md).
- **Next release:** 2.0.0, Babawus back to its simple concept: exFAT sticks only, for Ubuntu LTS and Linux Mint, with Ext4, Fedora and the `.rpm` left behind (I-207, in [history/2.0.0.md](history/2.0.0.md)). Windows comes after it, from the roadmap.
- **The project scaffold** was reset in December 2026 (I-198): this file, the roadmap, a history file per release and a short CLAUDE.md.

## Tasks

In the order to do them. Ext4 and Fedora go one pull request at a time, each leaving everything working, and the history keeps what they were.

| ID | Task, and when it is done | State | Links |
| --- | --- | --- | --- |
| T-236 | Drop Fedora and the `.rpm`: CI, `containers/`, the `fedora-45` guest and `vms/`, and every document that names them; done when CI builds and tests only the `.deb`, and the smoke test passes on `mint-22.3` and `ubuntu-26.04` | Pending | |
| T-237 | Drop Ext4 from `babawus-core`: the choice of format, "Allow names Windows can't read", and owners and permissions where only Ext4 needed them; done when the core knows only exFAT and its tests pass | Pending | |
| T-238 | Drop Ext4 from `babawus-linux` and `babawus-gtk`: formatting, mounting, the window's choices and the real-system tests; done when nothing outside the history names Ext4, and the smoke test passes on both guests | Pending | |
| T-239 | Simplify what Ext4 forced on the rest, such as case-sensitive names, ownership and the configuration's fields; each simplification found in T-237 and T-238 gets a line here first | Pending | |
| T-240 | Bring Requirements.md, the design document, Concept.md, README.md, UserGuide.md and the release test to exFAT on Ubuntu and Mint; done when none of them describes Ext4 or Fedora | Pending | |
| T-241 | Version 2.0.0, then the smoke test and the release test on `mint-22.3` and `ubuntu-26.04`, on CI's packages for that commit; done when they pass, or each failure has a task | Pending | |
| T-242 | Release 2.0.0: tag `v2.0.0` on the tested commit and a GitHub release with the same files, and notes the user has reviewed | Pending | |

### Waiting

Problems seen rarely, and not yet explained. Each is closed if it can't be made to happen again.

| ID | Task | State | Links |
| --- | --- | --- | --- |
| T-043 | Find out why the buttons under "You on this computer" were once drawn squeezed under the line below them, after the setup was read again in another state. A lead from T-227: on Mint's GTK 4.14, a list that is emptied and filled again in place can keep its old height, and what follows is drawn on top of it. `here_actions` in `setup_page.rs` is filled that way. Filling a new box and swapping it in cured it on the backup screen | Pending | [#55](https://github.com/ziggymax/babawus/pull/55) |
| T-186 | Find out why two of `format_media`'s tests failed once on Fedora 45 (udisks2 found `/dev/loop0p1` busy, then couldn't set up a loop device); they passed when run again. Seen again on 2026-12-15, on Ubuntu 26.04: `formats_a_medium_again_after_unmounting_it` found `/dev/loop22p1` busy when the old partitions were wiped, and passed when run again | Pending | |

## Open issues

An issue gives the question, the options with what speaks for each, and the tasks waiting for it. Its decision is written under it as "**Decided (date):**", and it then moves to history.

### I-203 Can the release test run by itself?

`vms/driver.py` can already click, type and plug sticks; what is missing is judging the screen cheaply. A first try with Claude driving each step cost too many tokens, and the run by hand (I-202) costs hours. The idea, cheapest check first:

- **Babawus says what it shows:** `--debug=screen` prints the page, its texts and which buttons can be pressed, as `--debug=sticks` does for the list. Exact, free, and something to wait on, but it checks what Babawus means to show, not what is drawn.
- **Text recognition** (such as `tesseract`) on the screenshot, to find a quoted text, click on it and wait for it. Free and local, but it misreads underscores, grey text, `…` and æøü.
- **A cheap vision model** for what only an eye can judge (colours, nothing cut off, wording), only as advice: a "no" or "unsure" goes to the tester.
- **The tester** looks through the flagged screenshots afterwards, not step by step.

Against it: ReleaseChecklist.md would need steps that can be carried out, not prose; waiting and races (Cancel during "Backing up…"), focus on Wayland and the three desktops' own dialogs make runs flaky; and every change of wording, layout or snapshot needs the tests changed. Some steps stay by hand (the stick's light, the reboot). To settle with a pilot: one section, such as Help or Formatting, on all three VMs, counting how often a run fails for reasons outside Babawus.
