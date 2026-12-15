# Babawus now

Where Babawus stands, and the only list of open work and open questions. Only the current state is kept here: a task that is done or an issue that is resolved moves at once to `history/<version>.md` for the release it goes into. Later releases and ideas are in [Roadmap.md](Roadmap.md). How this file is kept is in [CLAUDE.md](../CLAUDE.md).

## Where things stand

- **Latest release:** 1.3.0 (tag `v1.3.0`, on `8270729`, 2026-12-11), for Linux Mint 22.3, Ubuntu 26.04 and Fedora 45. What it holds is in [history/1.3.0.md](history/1.3.0.md).
- **Next release:** 1.3.1, with the known issue of 1.3.0, small improvements and clearer documents; its tasks are below. What is done for it so far is in [history/1.3.1.md](history/1.3.1.md).
- **The project scaffold** was reset in December 2026 (I-198): this file, the roadmap, a history file per release and a short CLAUDE.md.

## Tasks

For 1.3.1:

| ID | Task | State | Links |
| --- | --- | --- | --- |
| T-223 | In Help, Enter and Shift+Enter go to the next match and the one before also after a click in the Help's text. Cause: the click, such as one to come back from another window, moves the focus from the search field to the text, and only the field handles the two keys; coming back by the title bar or the field itself works. The text must still be selectable, to copy from. Checked on all three VMs, Mint too | Pending | |
| T-222 | Times shown have seconds: the last backup's, and the suggested name of a folder to restore into, which otherwise repeats within the same minute | Pending | |
| T-221 | One order for the log, oldest first, everywhere: the history without Advanced too, opening scrolled to the newest at the bottom | Pending | |
| T-225 | Concept.md says why Babawus writes in flushed chunks (`fsync`) and how well it works, and README.md says it in a sentence or two, with the figures from "Speed on a real stick" in [DevEnvSetup.md](../DevEnvSetup.md): no measurable cost for large files, but flushing each file does slow down many small ones | Pending | |
| T-226 | The verdict of a backup shows its average write speed, and the result of a restore its average read speed, roughly, such as "2.1 MB/s" or "177 KB/s", next to the files and size; nothing when no file was copied. The time counts from the first file until all is written, without the search for files | Pending | |
| T-227 | Before a backup copies anything, it shows how many files and folders have names that can't be stored, with the full path and reason of up to 10 | Waiting for I-206 | I-206 |
| T-228 | Choosing files and folders for a backup profile shows the same, by the rules of the stick being set up, and follows each change of the choice | Waiting for I-206 | I-206 |
| T-229 | Concept.md and README.md, and UserGuide.md where it helps, say that a stick is given over to Babawus: preparing it erases everything, so part of a stick in use can't be set aside for Babawus, and files a user adds next to Babawus's folders later are not guaranteed to be left untouched. README.md's "Babawus never deletes your files from the USB stick" is made to agree | Pending | |

### Waiting

Problems seen once and not since. Each is closed if it can't be made to happen again.

| ID | Task | State | Links |
| --- | --- | --- | --- |
| T-043 | Find out why the buttons under "You on this computer" were once drawn squeezed under the line below them, after the setup was read again in another state | Pending | [#55](https://github.com/ziggymax/babawus/pull/55) |
| T-186 | Find out why two of `format_media`'s tests failed once on Fedora 45 (udisks2 found `/dev/loop0p1` busy, then couldn't set up a loop device); they passed when run again | Pending | |

## Open issues

An issue gives the question, the options with what speaks for each, and the tasks waiting for it. Its decision is written under it as "**Decided (date):**", and it then moves to history.

### I-206 How are names that can't be stored shown before a backup?

Today they are only found by the search at the start of a run, after "Start backup" is pressed, and shown in the verdict, as a count per reason without the names. They are to be shown before anything is copied (T-227), and when files are chosen (T-228). "Names that can't be stored" are all the reasons in the table of that name in [Requirements.md](Requirements.md); a folder is one entry, with the number of files in it. Where to show them before a backup:

- **Stop after the search, each time there are any** (recommended): the list, with "Back up the rest" and "Cancel". Simple, and it can't be missed. Against it: one more button to press at every backup until the files are renamed or left out.
- **Stop only when there are names the last backup didn't have.** Less nagging, but Babawus must know what the last run skipped, and a name once waved through is only in the verdict afterwards.
- **Show the list without stopping,** on the backup screen while it copies. Nothing more to press, but it isn't really before the backup, and is easily missed.

Waiting for it: T-227, and T-228 for the look of the list.

### I-203 Can the release test run by itself?

`vms/driver.py` can already click, type and plug sticks; what is missing is judging the screen cheaply. A first try with Claude driving each step cost too many tokens, and the run by hand (I-202) costs hours. The idea, cheapest check first:

- **Babawus says what it shows:** `--debug=screen` prints the page, its texts and which buttons can be pressed, as `--debug=sticks` does for the list. Exact, free, and something to wait on, but it checks what Babawus means to show, not what is drawn.
- **Text recognition** (such as `tesseract`) on the screenshot, to find a quoted text, click on it and wait for it. Free and local, but it misreads underscores, grey text, `…` and æøü.
- **A cheap vision model** for what only an eye can judge (colours, nothing cut off, wording), only as advice: a "no" or "unsure" goes to the tester.
- **The tester** looks through the flagged screenshots afterwards, not step by step.

Against it: ReleaseChecklist.md would need steps that can be carried out, not prose; waiting and races (Cancel during "Backing up…"), focus on Wayland and the three desktops' own dialogs make runs flaky; and every change of wording, layout or snapshot needs the tests changed. Some steps stay by hand (the stick's light, the reboot). To settle with a pilot: one section, such as Help or Formatting, on all three VMs, counting how often a run fails for reasons outside Babawus.
