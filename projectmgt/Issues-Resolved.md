# Babawus – Resolved issues

The questions about Babawus that have been decided, with why. A question starts in [Issues-Unsettled.md](Issues-Unsettled.md), where it gets its number, and moves here word for word once it is decided, keeping that number. Elsewhere it is referred to as just "issue 132", so references don't go stale when it moves. GitHub issues and pull requests are "#63".

The first issues came from the survey below; later ones were added as they came up, under headings saying where.

*Survey of README.md, Concept.md (revision 5) and Requirements.md, 2026-11-04. Items are ordered by priority within each section. Issues 1–6 were settled first, because each one changes what gets built, followed by issues 7–30. Their decisions are recorded below and in Concept.md (revision 8) and Requirements.md.*

## A. Contradictions and risks to the design

1. **Two computers can end up sharing one folder.** Many Mint installs keep a default hostname such as `mint`, and many accounts have the same username. Two such computers would write into the same `backup/mint/user` folder and mix their files without anyone noticing. That breaks the promise that backups are "always kept apart". One fix is to also store a machine ID in the config. ([Requirements.md](Requirements.md), "Source to target path conversion")
    - **Decided (2026-11-04):** Store a computer ID per computer (HMAC-SHA256 of a fixed Babawus app ID, keyed with `/etc/machine-id`, 128 bits), mapped in the config to a unique, lower-case folder name (`mint`, `mint-2`, …). The hostname is for display only. A reinstalled or replacement computer is linked to its existing entry. See Concept.md rev. 6 and Requirements.md.
2. **The config can't choose where backups go, but the concept says it does.** The concept says the config sets "where to put the backups on the medium" ([Concept.md](Concept.md), "Finalizing a USB medium"). The requirements fix the location to `backup/<host>/<user>/<path from home>`.
    - **Decided (2026-11-04):** Keep the fixed layout `backup/<computer folder>/<user>/<path relative to home>`; the concept is corrected. See Concept.md rev. 6 and Requirements.md.
3. **"Ext4 guarantees no problem with names or path lengths" isn't true.** Ext4 limits each name to 255 bytes, and a version name adds about 20 characters (`[YYYY-MM-DD_HHMMSS-n]`). So a long name can fail on Ext4 too. ([Concept.md](Concept.md), "Initial preparation")
    - **Decided (2026-11-04):** If a version name (or version folder name) would be too long, the file is not updated and is listed as skipped. Users are educated to keep names shorter. The Ext4 wording in the concept is corrected. See Concept.md rev. 6 and Requirements.md.
4. **A full medium or an interruption can leave a broken newest copy.** Step 2 of the versioning moves the current copy away before step 3 writes the new one. If the medium fills up or is pulled out in between, the newest copy is half-written or missing. Writes need to go to a temporary file that is then renamed, and the requirements should say how that temporary file is named. ([Requirements.md](Requirements.md), "Handling of file versioning")
    - **Decided (2026-11-04):** Write to a temporary file in `.babawus/tmp/`, `fsync`, move the old copy into the version folder, then rename. `.babawus/tmp/` is emptied at the start of each run. Free space is checked before each file. See Concept.md rev. 6 and Requirements.md.
5. **"Oldest version" isn't defined, so pruning can delete the wrong file.** A version's timestamp is the file's modification time, not when it was backed up. If a user restores an old file, the next backup can turn that copy into the "oldest" version and delete it first. Sorting is also unclear: the `-2` suffix sorts before the version without a suffix.
    - **Decided (2026-11-04):** Name versions by backup time. Each copy keeps its modification time. Prune by parsed timestamp and suffix, not by raw name order. See Concept.md rev. 6 and Requirements.md.
6. **Only the right user on the right computer can edit their entry.** Folders for an account can only be changed while running on that computer, as that user ([Requirements.md](Requirements.md), "Configure USB media"). So the poweruser has to sit at each computer, logged in as each user. That should be stated openly. It's also unclear whether "Add a computer or account" has the same limit.
    - **Decided (2026-11-04):** Adding, linking, renaming and changing an entry is done only on that computer, as that user. Other entries are read-only. See Concept.md rev. 6 and Requirements.md.

## B. Specification gaps

7. **Config file format.** The syntax, encoding, line endings, header text and a format version field are not defined. Without a version field, an older Babawus can't safely read a newer file. It's also unclear whether the "validation marker" and the checksum are the same thing.
    - **Decided (2026-11-04):** TOML, UTF-8, LF line endings, a marker line and header comments, `format = 1` (a newer format makes the medium "Needs attention" and it is never written), the checksum as the last comment line, which is the validation marker.
8. **Exclusion wildcards.** The syntax isn't defined: is `**` supported, and does a pattern match the name or the path relative to home? It's also unclear whether exclusions apply per account or to the whole medium, and whether some are built in, such as `.cache`, Trash, or cloud folders mounted inside home.
    - **Decided (2026-11-04):** Name patterns (`*`, `?`, `[…]`, matched against names at any depth) plus specific folders picked in the file explorer, per account. A visible, editable pre-filled list; no hidden built-in exclusions. No crossing into other file systems below a selected folder. Case-sensitive.
9. **The version limit N.** It's unclear whether N is set per medium or per account, what the default and allowed range are, and whether N = 0 is allowed. If N is lowered, it's also unclear when the extra versions are removed.
    - **Decided (2026-11-04):** One N per medium, range 1–99, default 10. Every run prunes each visited version folder down to N.
10. **Verdict rules.** Each of the four verdicts needs exact conditions. Unclear cases include a full medium, an account that isn't added, an invalid config and a medium removed during the scan. The "short text to read out or forward" has no content yet, and "forward" has no mechanism (clipboard?).
    - **Decided (2026-11-04):** Verdicts are defined by the next step (a full medium or an account that isn't added = Backup failed; interrupted or cancelled = Backup not finished). The worst verdict wins. Every bad verdict has a reason line, and a "Details for your poweruser" box with a Copy button (clipboard). A Cancel button with confirmation ends the run after the current file.
11. **"Last backup N days ago."** Unclear whether this counts per medium or per user and computer, given that a medium can be shared. It's also unclear whether "Some files were skipped" counts as successful, and what is shown before the first backup.
    - **Decided (2026-11-04):** Per account on this computer. "All good" and "Skipped" both count (with a warning mark for skipped files). "No backup yet" before the first backup. Log trimming keeps each account's latest counting session.
12. **Interrupted runs.** If the computer shuts down mid-run, the "Backup not finished" verdict can only be worked out on the next start, from a start entry in the log with no end entry. That rule should be written down.
    - **Decided (2026-11-04):** A session without an end entry is read as "Not finished", and closed with an end entry at the start of the next run (unless its lock is live). The start entry is flushed; damaged lines are ignored.
13. **Log content.** The concept lists files scanned and data used ([Concept.md](Concept.md), "Includes" 2), but the requirements leave them out. The history view needs a format it can parse. The log should store language-neutral codes so the history can be shown in either language. It also needs a safe way to trim it below 1 MB.
    - **Decided (2026-11-04):** Tab-separated fields (timestamp, session ID, type, `key=value` pairs, optional English text), language-neutral codes, an extended end entry, trimming via `.babawus/tmp/` and rename.
14. **Names that can't be stored.** The concept leaves these "to the design": characters exFAT forbids, names that aren't valid UTF-8, and length limits. The requirements should still fix the behaviour, which is to skip and report.
    - **Decided (2026-11-04):** Checked before copying, with precise reason codes (`NAME_INVALID_CHARS`, `NAME_TRAILING_DOT`, `NAME_NOT_UTF8`, `PATH_TOO_LONG`) and a catch-all for other write errors. A skipped folder counts as one entry; reasons are grouped in the verdict.
15. **Type and case changes.** Undefined cases:
    - A file becomes a folder with the same name, or the other way round.
    - On exFAT, a file renamed only in case (`report.pdf` → `Report.pdf`).
    - Files that change during copying, or can't be read.
    - Whether copies are read back to check them.
    - **Decided (2026-11-04):** File → folder versions the old file; folder → file is skipped (`TYPE_CONFLICT`). Case-only renames on exFAT count as the same file. Files changing during copy are retried once, then skipped. Unreadable files are skipped. No read-back verification in the first version.
16. **Mixed Ext4 permissions.** The root folder of a newly formatted Ext4 medium and `lost+found` belong to root. An existing Ext4 medium may not be writable by the user at all.
    - **Decided (2026-11-04):** The "use as is" option is removed for both file systems: Babawus always formats. Ext4 permissions are handled while formatting (`tune2fs -o acl`, root folder owned by the formatting user with mode `0777`, default ACL). `lost+found` is left alone; unwritable folders give `NOT_WRITABLE` skips.
17. **Formatting details.** Unclear whether Babawus writes a new partition table or only formats the partition, and what volume label it sets. Reserved blocks on Ext4 (5% by default) should be set to 0. Ejecting should be defined as unmount only, or unmount plus power-off.
    - **Decided (2026-11-04):** Whole device, MBR (GPT above 2 TiB), one partition. Ext4 with `-m 0` and full initialisation; exFAT with defaults. A label of up to 11 characters. Eject = unmount + power-off, falling back to unmount only.
18. **The media list.** How is a medium identified: label, vendor, size, or a name the poweruser gives it, which would help when rotating media? Unclear cases:
    - Sticks with several partitions.
    - Read-only media.
    - Media that aren't mounted.
    - A valid medium where this account hasn't been added.
    - **Decided (2026-11-04):** One row per mounted file system on a removable device. Label in large type, maker/model/size below it. A status per row, and only "Ready" can be clicked; "Not set up for you" rows can't be clicked.
19. **Several Babawus instances.** Two users on one computer, or two Babawus windows, could back up to the same medium at once. That probably needs a single running instance and a lock file on the medium.
    - **Decided (2026-11-04):** One Babawus window per computer (lock in `/run/lock/`). One lock per medium (`.babawus/lock`) covering every action that writes to the medium; locks that are out of date are removed automatically.
20. **Language setting.** Unclear where the choice is stored and what the default is (the system language?).
    - **Decided (2026-11-04):** Stored per user in `~/.config/babawus/settings.toml`. Defaults to the system language, otherwise English. Files on the medium stay in English. Switching takes effect at once.
21. **Gaps in scope:**
    - Renaming a computer or account appears in the requirements but not in the concept's includes or first-version criteria.
    - There's no story for removing a computer or account from a medium.
    - The concept says folders are selected; the requirements say "files and folders" ([Requirements.md](Requirements.md), "Configure USB media").
    - **Decided (2026-11-04):** "Link" is in the first version. Removing an entry keeps its backups and works from any computer. Both files and folders can be selected.

## C. Technical decisions to make at the start of design

22. **Language and UI toolkit.** For example GTK4 with Python, or Qt. This affects dependencies, tests and packaging.
    - **Decided (2026-11-05):** Rust with plain GTK 4 through gtk4-rs, without libadwaita, for the first version; Python with GTK 3 is the fallback. All logic lives in a library with no UI code, with a thin UI on top.
23. **Packaging.** A `.deb` package or something else. Flatpak's sandbox clashes with formatting, udisks and full access to home.
    - **Decided (2026-11-05):** A `.deb` package built with `cargo-deb`. Our own APT repository is a possible later addition.
24. **Formatting and eject.** Use udisks2/polkit or pkexec. Decide whether xxHash64 comes from a library or is written natively.
    - **Decided (2026-11-05):** udisks2 over D-Bus for everything, with no root code in Babawus; a single `pkexec` call is the fallback for anything udisks2 can't do (removed on 2026-11-07, because nothing needed it: see issue 39). The config checksum is SHA-256, first 16 hex digits, replacing xxHash64. Rust crates count under doctrine 3.
25. **Platforms.** Which Mint version and desktop to target, and whether to support Wayland, X11 or both.
    - **Decided (2026-11-05):** Supported: Mint 22.x Cinnamon on X11. Everything else is best effort. The target is reviewed when a new major Mint version comes out.
26. **Testing exFAT and Ext4 behaviour.** Loop devices need root; fake file systems may not behave like the real ones. Pick an approach.
    - **Decided (2026-11-05):** Three layers: unit tests with an in-memory fake and fault injection, integration tests on real file systems in loop-mounted image files, and a manual checklist on real sticks before each release. Automated tests can only ever format a loop device they created themselves.
27. **Speed.** Scanning, the live file and byte totals in the config editor, and comparing files must not freeze the UI on a large home folder.
    - **Decided (2026-11-05):** Plain worker threads with a message channel, one scan per backup, background live totals with "Counting…", screen updates limited to about 10 per second, and the byte counter moves during large files. The per-file `fsync` stays (see "Follow-ups").

## D. Document housekeeping

28. **Pick one source of truth.** Concept and Requirements repeat each other, which has already caused small differences (issues 2, 13 and 21).
    - **Decided (2026-11-05):** Concept.md explains what and why; Requirements.md is authoritative and wins any disagreement. Details are trimmed from Concept.md.
29. **Add a glossary.** For example "run" vs "session", "Babawus-ready", "newest copy" and "older version".
    - **Decided (2026-11-05):** A glossary at the start of Requirements.md with all relevant terms. "Run" is the single term, replacing "session"; "Ready" replaces "Babawus-ready".
30. **Small wording fix.** The concept's Includes say "allow the *user* to" format and set up media ([Concept.md](Concept.md), "Includes"); those are poweruser functions.
    - **Decided (2026-11-05):** The concept's Includes are split into one list for the user and one for the poweruser.

## Follow-ups

These decisions left three things to check on real hardware. The measurements are in [DevEnvSetup.md](../DevEnvSetup.md).

- **udisks2 and `mkfs` options:** verify that Mint 22's udisks2 passes on `-m 0` and the initialisation options to `mkfs.ext4`.
    - **Checked (2026-11-05):** It does, through the `mkfs-args` option of `Format`.
- **ACL default mount option:** verify whether `mkfs.ext4` already sets `acl` as a default mount option. If it doesn't, `tune2fs -o acl` needs the `pkexec` fallback.
    - **Checked (2026-11-05):** It does, so neither `tune2fs` nor `pkexec` is needed on Mint 22.
- **`fsync` per file:** measure backups of many small files on a real USB stick. Only if that's too slow, look at syncing in batches.
    - **Measured (2026-11-05):** About 60 small files per second on both file systems. One sync at the end is 1.3 times faster on Ext4 and 3.4 times faster on exFAT.
    - **Decided (2026-11-05):** Keep `fsync` per file. Safety matters more than speed: batching would risk losing more recent files if a stick is pulled, and the first backup is the only one that copies everything.

## Findings from testing on real hardware

Testing on the development VM and a real USB stick turned up these issues. All are now covered in Requirements.md, and Concept.md needed no changes. The measurements are in [DevEnvSetup.md](../DevEnvSetup.md).

31. **The verdict could appear before the data was on the medium.** After every file had its own `fsync`, Ext4 still needed 8.6 seconds to finish flushing.
    - **Decided (2026-11-05):** A run ends by flushing the whole medium, then writing and flushing the log's end entry, and only then showing the verdict.
32. **The byte counter would not show real progress.** Writes to a 512 MiB file finished in 0.6 seconds, and `fsync` then took 20.1 seconds.
    - **Decided (2026-11-05):** Files are copied in flushed chunks, and only flushed bytes count. Cancel is also checked between chunks, and a file still being copied to the temporary folder is simply discarded.
33. **Device names are not stable.** After a reboot, the stick and the system disk swapped `/dev/sda` and `/dev/sdb`.
    - **Decided (2026-11-05):** Drives are identified by their udisks2 drive ID, and checked again right before formatting.
34. **The format steps were in the wrong order.** Setting permissions needs the medium mounted, and nothing said to unmount it before formatting.
    - **Decided (2026-11-05):** Unmount, partition, format, mount, set permissions, then create the folders and configuration.
35. **"Removable" was not precise.** A USB stick has `MediaRemovable: false`, and a CD drive also counts as removable to the kernel.
    - **Decided (2026-11-05):** A USB medium is a drive with `Removable` set and `ConnectionBus` set to `usb`, in both the media list and the format view.
36. **Formatting can outlast the D-Bus timeout.** Ext4 took up to a minute on 16 GB, and the default timeout is 25 seconds.
    - **Decided (2026-11-05):** Formatting runs in the background with no short timeout, shows "Formatting…", and can't be cancelled once started.
37. **Partition types were not specified.**
    - **Decided (2026-11-05):** `0x07` for exFAT and `0x83` for Ext4 on MBR, with the matching GPT types.
    - **Checked (2026-11-07):** The integration tests write GPT on loop devices, and udisks2 sets both GPT types. That a device over 2 TiB gets GPT is a unit test.
38. **Formatting may need no password.** It ran without one from an SSH session, using an administrator's account.
    - **Decided (2026-11-05):** Accepted. udisks2 may or may not ask, and the explicit confirmation is the safeguard. The manual checklist covers formatting from an account without administrator rights.
39. **Powering off has not been tested.** The stick reports `CanPowerOff: true`, but that is all that is known.
    - **Checked (2026-11-07):** Babawus powered off the Kingston stick through udisks2's `PowerOff`, without a password, after unmounting it. udisks2 flushed the stick's cache, stopped it, and removed it from the USB bus. Partitioning, formatting, mounting and unmounting had already worked through udisks2, so nothing needs the `pkexec` fallback, and it is removed from Requirements.md.
40. **Files dated outside exFAT's range looked changed on every run.** exFAT moves times before 1980 and after 2107 to the nearest it can store, so each run copied such a file again, and pushed out a real older version.
    - **Decided (2026-11-05):** On exFAT, Babawus compares such a time as the time exFAT would store.
41. **The chunk size was not measured.**
    - **Decided (2026-11-05):** 4 MiB. Flushing in chunks made no measurable difference to the speed, and the byte counter never waited more than about 1.4 seconds.
42. **Control characters.** Only those below `0x20` are refused by exFAT, so "a control character" would have skipped files that can be stored.
    - **Decided (2026-11-06):** The rule now says below `0x20`.
43. **exFAT's idea of case is not Unicode's.** Simple upper-casing missed 27 pairs of Greek letters that exFAT treats as the same, so two files could have ended up as one.
    - **Decided (2026-11-06):** Babawus covers every pair in the table `mkfs.exfat` writes, and a test checks all 65,536 characters against it. A few harmless extra pairs remain, such as `ı` and `I`.
44. **Pruning after a rename in case.** On exFAT, a version folder keeps its old case, so versions in the old case were never pruned.
    - **Decided (2026-11-06):** On exFAT, versions are compared without regard to case.
45. **Gaps in what is copied.** The requirements didn't cover selections that no longer exist, selections inside excluded folders, overlapping selections, paths with `..`, or empty folders.
    - **Decided (2026-11-06):** See "What is copied" in Requirements.md. This also covers reporting a missing selection as skipped on every run, and accepting rare false clashes between names such as `ı.txt` and `I.txt`.
46. **A source file that disappears during a run**, between the scan and the copy.
    - **Decided (2026-11-06):** A new code, `DISAPPEARED`, says what happened more clearly than `UNREADABLE`. It covers a file or folder that vanishes at any point during a run.

## Findings before building the configuration and log

Comparing the requirements with what the configuration and log have to do turned up these gaps. All are now covered in Requirements.md.

47. **File names don't fit the file formats.** Linux names are bytes, but the configuration and log are UTF-8, and a name can hold a tab or a line ending, which would break a log line.
    - **Decided (2026-11-06):** Log values are escaped (`\t`, `\n`, `\\`, `\xNN`). The file explorer refuses to select anything whose path isn't valid UTF-8.
48. **The computer ID wasn't fully defined.** `/etc/machine-id` ends in a line ending, and the application ID was never given. Changing either later would disconnect every computer from its media.
    - **Decided (2026-11-06):** The key is the 32 hexadecimal digits as text, without the line ending. The message is `io.github.ziggymax.Babawus`.
49. **A half-written last line could swallow the next entry.** Appending straight after it would glue the new entry onto the garbage, and the whole line would then be ignored.
    - **Decided (2026-11-06):** A line ending is written first if the log doesn't end in one. A last line with no line ending never counts.
50. **Renaming an account lost "Last backup".** Runs are matched on `username@computer folder`, so a linked account would show "No backup yet".
    - **Decided (2026-11-06):** Linking an account also renames it in the log.
51. **A run that isn't set up has no computer folder** for its log entry or lock.
    - **Decided (2026-11-06):** The hostname is used in its place.
52. **"Below 1 MB" wasn't precise,** and a run adds entries after the log has been trimmed.
    - **Decided (2026-11-06):** The limit is 1,000,000 bytes. A log over 900,000 bytes at the start of a run is trimmed to that.
53. **The configuration's edge cases.** Saving wasn't required to be safe, and invalid files had no defined status.
    - **Decided (2026-11-06):** Saved through `.babawus/tmp/` and renamed. Any file at `.babawus/babawus_config` makes a Babawus medium, and one that isn't in order needs attention. `format` is checked first. A file that can't be parsed can only be replaced by a new configuration, which leaves the backups alone.
54. **The log's keys and codes weren't defined,** nor was the run ID, or what a failed prune means for the verdict.
    - **Decided (2026-11-06):** Listed in "Format of the log". A run ID is 16 random hexadecimal digits. A failed prune is an error that doesn't change the verdict.
55. **Older versions were named by local time, which can go backwards.** When the clocks change in autumn, or a computer moves west, a newer version could get a name that sorts as older, and pruning could remove the wrong one.
    - **Decided (2026-11-06):** Names use UTC, so they can differ from the local time by some hours. That matters little, because people rarely remember the exact time of a version and tend to try a few anyway, and each file keeps its own modification time, which a file manager shows in local time. The log keeps local time, because its entries carry the UTC offset. A computer whose clock is simply wrong can still put names out of order.
56. **A running process didn't prove that a lock was live.** If the medium is pulled during a backup and put back, the lock has the process ID of the Babawus that is still open. After a crash, another program can get the lock's process ID. Either would leave the medium locked until the next restart.
    - **Decided (2026-11-06):** The process must be Babawus, and a lock with Babawus's own process ID must belong to an action that is still going.
57. **What a run does when things are not as the media list showed.** The requirements didn't say what happens if the configuration is no longer usable or the lock has become live when a backup starts, or if the end entry or an error entry can't be written.
    - **Decided (2026-11-06):** A configuration that isn't usable gives "Backup failed", and the medium isn't touched. The reason is `NOT_ADDED` if there is no `.babawus` folder or no configuration file, and `CONFIG_DAMAGED` if there is a configuration file that can't be used, including one that needs a newer Babawus. The verdict says "the configuration is damaged or outdated". If the medium's root folder has gone, the reason is `MEDIUM_REMOVED`. A live lock gives no verdict, and the list shows "Backup in progress". An end entry that can't be written counts as `FLUSH_FAILED`. An error entry that can't be written doesn't stop the run.
58. **What if the lock in `/run/lock/` can't be used,** and how does a second start by the same user find the first?
    - **Decided (2026-11-06):** Babawus opens anyway, because each medium has a lock of its own. A second start by the same user goes through the session bus, which GTK does by itself. Without a session bus, it gets the message that Babawus is already open. So that the medium's lock doesn't depend on this lock, a new medium lock is read back, and only counts if it still holds its own run ID.
59. **The details of the language choice.** Unclear what happens with several system languages, a settings file that can't be used, or a choice that can't be saved.
    - **Decided (2026-11-06):** The first system language that is available counts. A settings file that is missing or can't be understood counts as no choice, and never stops Babawus. A choice that can't be saved still applies until Babawus is closed. Choosing a language in the menu is what makes it a choice: until then, nothing is saved, and Babawus follows the system.

## Findings while building formatting

60. **"In use" wasn't defined.** The requirements say a disk with a partition in use other than the medium itself is never offered for formatting, but not what "in use" means.
    - **Decided (2026-11-07):** In use means active swap, another device on top (encryption, LVM or RAID, from the kernel's `holders`), or mounted anywhere other than below `/media/` or `/run/media/`. A disk with `HintSystem` is never offered either. A file system the desktop mounted is the medium itself, and is unmounted first.
61. **The desktop mounted the old file system while formatting.** The new partition starts where the old one did, so it showed the old exFAT file system, and Cinnamon mounted it while udisks2 was wiping it. Formatting then failed with "Device or resource busy". This happened in about one test run in three, and could happen on a real stick.
    - **Decided (2026-11-07):** The signatures of every old partition are wiped before the new partition table is written. In the test runs since, and when reformatting the real stick, nothing mounted it.
62. **Which letters a label may use, and which label is suggested.**
    - **Decided (2026-11-07):** `A`–`Z`, `a`–`z`, digits and `-`, because Ext4 and exFAT store other characters differently, and some systems show them badly. Babawus suggests the first free label of `BACKUP-A` to `BACKUP-Z`, then `BACKUP-1` and so on, ignoring case.
63. **Ejecting a medium that is in use.** The requirements didn't say what happens if a program still has a file open on the medium, or a file manager window shows it.
    - **Decided (2026-11-07):** udisks2 refuses to unmount it, and Babawus leaves it mounted and asks the user to close that program and try again. If powering off fails after unmounting, the medium can still be pulled out safely, and Babawus says so. Only USB media are ever ejected.

## Decisions on the start screen

64. **One click started a backup.** The requirements had a click on a Ready medium start the backup, which left no room for anything else to do with a medium, and let a stray click start a run.
    - **Decided (2026-11-07):** The window has the media list on the left and the details of the selected medium on the right, with its actions below. A click only selects. The backup starts with "Start backup". If exactly one medium is Ready, it is selected already, so the usual case still takes one press.
65. **Two marks were not enough for six statuses.** A tick and a cross blur "needs your poweruser" with "can never be used".
    - **Decided (2026-11-07):** A green tick for Ready, an amber "!" for Not set up, Backup in progress and Needs attention, and a grey cross for Write-protected and Not a backup medium. The shapes differ as well as the colours. The stick itself is in colour for a Babawus medium and grey for anything else. A row shows only the label, the stick and the mark. The maker, model, size, free space and last backup are in the details, with a small logo in their upper right corner.
66. **Actions that don't apply.** Hiding them would leave the user wondering where "Start backup" went.
    - **Decided (2026-11-07):** "Start backup" is always shown, and greyed out with a tooltip giving the reason when the medium isn't Ready. Other actions only appear when they apply.
67. **How Advanced works, and whether it lasts.** If it were saved, the next user could meet "Prepare…" by chance.
    - **Decided (2026-11-07):** Advanced is a menu item that adds the poweruser's actions next to the user's. It is off at every start and never saved, and the title bar shows a clear marker while it is on. Eject is for everyone, on any medium in the list.
68. **How texts are translated.** The language must change at once without a restart, which gettext handles badly.
    - **Decided (2026-11-07):** A small catalogue of Babawus's own in the library, with a test that every text exists in every language. The UI sets its texts again when the language changes. No new dependency is needed.

## Decisions on the backup screen

69. **What the rest of the window does during a backup.** Leaving the list in view would let the user start a second backup or eject the medium mid-run.
    - **Decided (2026-11-07):** The backup screen fills the window until the run has ended and the user goes back.
70. **Closing the window during a backup.** Quitting there and then would end the run without its end entry, so the next run would report it as interrupted.
    - **Decided (2026-11-07):** Closing asks "Stop the backup?", like Cancel. On yes, the run is cancelled and the window closes once it has ended properly.

## Decisions on the verdict screen

71. **Which language the details for the poweruser are in.** The user's language is easiest to read, but the poweruser may not share it.
    - **Decided (2026-11-07):** The user's language, with the fixed codes from the log next to the verdict, the reason and each problem, so that the poweruser can look them up whatever the language.
72. **A mark for "Backup failed".** The start screen's grey cross means "can't be used", which is too mild for a run that failed.
    - **Decided (2026-11-07):** A red cross. "Some files were skipped" and "Backup not finished" get the amber "!", "All good" the green tick.

## Decisions on the history and "What's backed up"

73. **How the history shows when a run happened.** Month names would need translating, and "3 days ago" says little about a run months back.
    - **Decided (2026-11-09):** The start time, as "Today, 14:03", "Yesterday, 09:12" or "2026-11-03, 17:54". Today and yesterday are calendar days in local time, so a run at 23:50 is yesterday's even a few minutes after midnight.
74. **Whose runs the history shows on a medium shared by several computers or accounts.**
    - **Decided (2026-11-09):** Every run on the medium, newest first, each showing whose it was ("By anna on laptop"). A run with no end entry whose user holds the lock shows "Backup in progress" rather than "Backup not finished".
75. **What each row of the history shows besides the time and the verdict.**
    - **Decided (2026-11-09):** The reason in plain words, the files and bytes copied, and how many files were skipped.
76. **How the history and "What's backed up" open.**
    - **Decided (2026-11-09):** Each fills the window, like the backup screen, with "Back" to return to the start screen.
77. **What "What's backed up" lists for my account.**
    - **Decided (2026-11-09):** The selected files and folders, the excluded folders and the excluded name patterns. Each selection is looked up on this computer when the screen opens, and one that is missing gets an amber "!" and says so. So does one that backs up nothing for another reason: excluded, outside the home folder, a link, or unreadable.

## Decisions on the format view

78. **How the poweruser reaches the format view.** The media list only shows mounted file systems, so a blank or unmounted stick never appears in it. But the format view must list drives whether they are mounted or not.
    - **Decided (2026-11-09):** "Prepare…" opens a full-window view that lists every drive Babawus may format, mounted or not. The selected medium's drive is preselected if it may be formatted. While Advanced is on, "Prepare…" is shown whenever at least one drive may be formatted. That includes the empty page, so a blank stick can be reached even when the list has nothing to select.
79. **What the explicit "yes, I really want to do this" looks like.**
    - **Decided (2026-11-09):** The warning says what will be erased: the drive's name and size, every partition on it, and any Babawus backups on it. A checkbox, "I understand that everything on this stick will be erased", enables a red "Erase and format" button.
80. **How exFAT and Ext4 are offered.**
    - **Decided (2026-11-09):** Two choices, each with a line in plain words: exFAT also works on Windows and Mac, and Ext4 works on Linux only, but allows longer names and copes better with being pulled out. exFAT is preselected.
81. **What follows a successful format.** Adding this computer and account belongs to the configuration editor (T-018), which isn't built yet.
    - **Decided (2026-11-09):** A done screen says the stick is ready, and that it must now be set up for each computer and account. It has "Add this computer and account…", greyed out as "Not yet available" until T-018, and "Back", which returns to the start screen with the new stick selected.

## Decisions on the configuration editor

82. **What kind of file explorer chooses what is backed up and which folders are left out.**
    - **Decided (2026-11-09):** A tree of the home folder that expands folder by folder. Each row has a tick box for backing it up, and a folder also has a "Leave out" choice. What is selected or left out is marked in place, and the totals update as the poweruser ticks.
83. **How "Change setup…" is laid out.**
    - **Decided (2026-11-09):** A full-window overview with the number of older versions to keep (N) and every computer and account on the stick. This computer's account can be changed, and the others are read-only. Each entry can be removed. Adding or linking this computer and account is done here too. "Choose what to back up…" opens a second full-window screen with the tree, the name patterns and the live totals.
84. **When changes are written to the stick.**
    - **Decided (2026-11-09):** Changes collect in the editor until "Save". Saving takes the medium's lock, writes the file safely and releases the lock. "Cancel" discards the changes, and leaving with unsaved changes asks first. Removing an entry and linking an account each ask for their own confirmation.
85. **How T-018 is delivered.**
    - **Decided (2026-11-09):** In two pull requests. T-018 covers the overview, N, adding, linking and removing entries, Save and Cancel, a damaged configuration, starting a new configuration, and the format view's "Add this computer and account…". T-031 covers the tree, the exclusions and the live totals.

## Decisions on choosing what to back up

86. **What unticking a folder inside a ticked folder does.** Its tick is inherited from the folder above.
    - **Decided (2026-11-09):** Unticking it leaves it out: it becomes an excluded folder, and is shown crossed out. Ticking it again removes the exclusion. So one tick box per row does both, in place of the separate "Leave out" choice in issue 82. A file inside a ticked folder can't be unticked on its own, because only folders and name patterns can be excluded.
87. **Whether the tree shows hidden files and folders**, whose names start with a dot.
    - **Decided (2026-11-09):** Not at first. A "Show hidden files" switch above the tree shows them. A hidden item that is already selected or left out is always shown, so that nothing chosen is out of sight.
88. **How the name patterns are edited.**
    - **Decided (2026-11-09):** As a list, each pattern on its own row with "Remove", and a text field with "Add" below. An empty pattern, or one containing `/`, is refused with the reason.
89. **What the live totals count.**
    - **Decided (2026-11-09):** The files and bytes chosen, next to the free space on the stick, for example "Chosen: 12,345 files (4.2 GB) · 15.5 GB free on the stick". They are counted in the background with a spinner, and counting starts over on each change, so the window never freezes. When the total is more than the free space, a warning says so.

## Decisions on the German texts

90. **Whether German addresses the user as "Sie" or "du".**
    - **Decided (2026-11-09):** "du", for example "Steck deinen Backup-Stick ein".
91. **What "your poweruser" is in German.**
    - **Decided (2026-11-09):** "dein Betreuer", for example "Wende dich an deinen Betreuer". The Advanced marker is "Erweitert".
92. **How German dates look in the history.**
    - **Decided (2026-11-09):** The same as in English: "Heute, 14:03", "Gestern, 09:12" and "2026-11-03, 17:54". Only the words change.

## Decisions on "Last backup"

93. **Whether "Last backup" shows the time.** Several backups can be made in one day, and "today" doesn't say which was last.
    - **Decided (2026-11-09):** It shows when the last backup finished, after the words: "Last backup: today at 14:03", "Last backup: yesterday at 09:12", "Last backup: 47 days ago (2026-09-23 at 17:54)". The start screen and the verdict screen show it alike. Days are calendar days in local time, as in the history, so that a backup at 23:00 is never "today" the next morning. A time in the future, from a wrong clock, counts as today.

## Decisions on the release checklist

94. **How each release's run of the manual checklist is recorded.**
    - **Decided (2026-11-09):** The steps live in `ReleaseChecklist.md`. Before a release, they are pasted into a GitHub issue ("Release 0.1.0 checklist"), whose tick boxes are ticked as each step passes, with notes on anything odd. The repository keeps the steps, and GitHub keeps each run.
95. **How detailed each step is.**
    - **Decided (2026-11-09):** Each step says what to do and what should be seen, so that anyone can run it, not only whoever wrote Babawus.
96. **How the checklist relates to T-022, T-024 and T-025.**
    - **Decided (2026-11-09):** The checklist has steps for pulling out a stick mid-copy, formatting without administrator rights, and installing, updating and uninstalling the package. T-021 writes the checklist only. The other three tasks stay open as running their part for the first time and fixing what it finds, because each needs someone at the computer.

## Decisions on installing (T-025)

97. **Which icon the menu entry uses.** The package shipped a placeholder icon of a stick with an arrow, but the checklist expects the Babawus elephant.
    - **Decided (2026-11-10):** The elephant logo, `assets/BabawusLogo-plain.svg`, the same one the app shows inside its window. The placeholder goes.
98. **Where the uninstall notes go.**
    - **Decided (2026-11-10):** In an "Uninstalling" section of `README.md`. They are not shipped in the package.
99. **How the package is installed in the checklist's first run.**
    - **Decided (2026-11-10):** By double-clicking the `.deb` at the computer and entering the password, as the checklist says, so that the path a poweruser takes is the one tested.
100. **How the first run of the Installing, Updating and Uninstalling steps is recorded.** Issue 94 calls for one issue per release, but this run is not a release.
    - **Decided (2026-11-10):** In the description of the pull request for T-025. The "Release 0.1.0 checklist" issue is kept for the release itself.
101. **Why the menu entry showed a gear instead of the elephant.** Installed by double-clicking, with Mint's package installer Captain, the "Backup" entry in Cinnamon's menu showed a generic gear until the next login or a restart of Cinnamon. It happened on both installs that way, but on none of five installs with `apt` over SSH. The cause wasn't found: Cinnamon finds the icon by name afterwards, but its menu keeps the first miss for the rest of the session.
    - **Decided (2026-11-10):** The desktop entry names the icon file by its full path, `/usr/share/icons/hicolor/scalable/apps/io.github.ziggymax.Babawus.svg`, instead of by the icon name, so that the menu loads the file without asking the icon theme. Tested through Captain against a package that used the icon name: that one showed the gear, and the full path showed the elephant. The cost, that an icon theme can't replace the icon, doesn't matter for Babawus.

## Decisions on pulling out a stick (T-022)

102. **Which test files the first run uses.** `~/BabawusTest` on the VM lacked three of the checklist's files.
    - **Decided (2026-11-10):** All three are created (`Photos/big.bin` of 2 GB, `meeting: notes.txt`, and an unreadable `secret.txt`), so that the folder matches the checklist for later runs. A backup after the pull therefore says "Some files were skipped" for the last two.
103. **Whether the stick is also pulled out during "Finishing…".** The checklist pulls it while it says "Backing up…", but the final flush is a separate path in the code.
    - **Decided (2026-11-10):** Yes, once at each moment. If "Finishing…" is too short to hit, the run notes that. As for T-025 (issue 100), the run is recorded in the description of the pull request.
    - **Found (2026-11-10):** "Finishing…" can't be hit by hand. Copying the 2 GB `big.bin` to the Kingston stick took about 80 seconds, but "Finishing…" didn't show in screenshots taken every third of a second, because each file is already flushed as soon as it is copied. So the checklist has no step for it. The automated tests cover it: `check_pulling_at_every_step` pulls the medium at every step of a run, the final flush included, and a medium that can't be flushed gives "Backup not finished" with `FLUSH_FAILED`, as "Finishing a run" in Requirements.md says.

## Decisions on formatting without administrator rights (T-024)

104. **What the second account formats, with only one disposable stick.** The checklist formats a second stick as Ext4 from that account.
    - **Decided (2026-11-10):** The second account formats stick A as Ext4, which also tests the owner and default ACL that Babawus sets on an Ext4 medium (issue 16). Afterwards stick A is formatted back to exFAT from the administrator's account, so that later runs find it as the checklist expects.
    - **Done (2026-11-10):** Stick A was formatted back to exFAT as `BACKUP-A`, from the administrator's account, after the test in issue 106.
105. **How the second account is created.**
    - **Decided (2026-11-10):** As the checklist says: by the user, in Users and Groups, as a "Standard" account.
106. **Whether the first account also uses the stick that the second account formatted.**
    - **Decided (2026-11-10):** Yes. Before reformatting, the administrator's account adds itself to the stick and backs up once, to check that an Ext4 medium formatted by one account can be used by another (issue 16).
    - **Changed (2026-11-10):** After issue 108, only an administrator can format Ext4, so the test is turned round: the administrator's account formats stick A as Ext4, and the second account adds itself and backs up once. Stick A is then formatted back to exFAT, as issue 104 says.
107. **How this first run is recorded.**
    - **Decided (2026-11-10):** In the description of the pull request, as for T-025 and T-022 (issues 100 and 103).
108. **Ext4 from an account without administrator rights.** In the first run, the second account's Ext4 format replaced the partition table without a password, and then needed an administrator's password to create the file system, so the stick was left erased but not formatted. udisks2 asks for `modify-device-system` both for extra `mkfs` arguments (Babawus passes `-m 0` and the `lazy_*_init` options) and for `take-ownership`, and Babawus needs one of the two so that the root folder doesn't belong to root. exFAT needs neither, and worked without a password.
    - **Decided (2026-11-10):** In "Prepare a stick", Ext4 can only be chosen by an administrator, meaning an account in the `sudo` or `admin` group, the groups that polkit asks for on Mint. For anyone else it is greyed out, with a line saying why, so that formatting never starts what it can't finish.
    - **Decided (2026-11-24, T-120):** an administrator is an account in the `sudo`, `admin` or `wheel` group, the same list on every distribution. polkit's administrator groups are `sudo` and `admin` on Mint and Ubuntu (`49-ubuntu-admin.rules`), `sudo` on Debian 13 and `wheel` on Fedora 45 (`50-default.rules`), and each group exists only where it means administrator, so Babawus needn't know which distribution it runs on. udisks2 asks the same on all of them, an administrator's password for Ext4 and none for exFAT.
    - **Decided (2026-11-24, T-120):** the `empower` group, which Ubuntu 26.04 and Fedora 45 ship a polkit rule for, doesn't count. Its members may do anything without a password, but it is empty unless someone fills it, and they aren't administrators as the window describes them.
109. **Whether an administrator is told about the password.** polkit asks administrators for their password too (`auth_admin_keep`), except over SSH.
    - **Decided (2026-11-10):** Yes: when an administrator chooses Ext4, a short line says that it asks for their password while formatting.
110. **A stick that is still open for another account.** A mount stays after its account logs out. In the first run, stick A was mounted at `/media/steen/BACKUP-A` when the second account logged in, and `/media/steen` can only be opened by `steen`. Babawus took the "Permission denied" to mean that the stick isn't a Babawus medium, and offered only "Prepare…", which would erase it.
    - **Decided (2026-11-10):** A stick whose root folder this account can't open gets its own status, "Open for another account", with an amber "!" and the advice to pull out the stick and plug it back in, which mounts it for this account. Babawus doesn't guess what is on it, and offers neither a backup nor "Prepare…" for it. The fix goes into the pull request for T-024.

## Decisions on the package description (T-033)

111. **What the installer shows about Babawus.** Mint's installer Captain showed only the summary, title-cased by Python's `str.title()` as "Basic Backup With Usb Storage", with nothing below it.
    - **Decided (2026-11-10):** The summary stays "Basic backup with USB storage", which spells out the name, even though Captain shows "Usb". Below it comes a longer description for whoever installs Babawus: what it does, in plain words, and that the person who looks after the computer prepares the stick under Advanced. It is in English only, because a `.deb` package has one description.

## Decisions on the review of the look (T-032)

112. **How the user interface is reviewed.**
    - **Decided (2026-11-10):** In four steps, each a pull request of its own:
        1. `ui-review/UiReview.md` at ccbfb96 numbers every screen, state, dialog and menu a user can see.
        2. Babawus is run on the VM, and each item is screenshotted as `ui-review/<number>-<name>.png`. Claude drives the window, and the user does what needs hands: the stick, and the second account.
        3. The items are gone through one by one, and each one's comments and decision are written next to it in `UiReview.md`.
        4. The user interface is changed accordingly, in one or more pull requests, with new screenshots to compare.
    - **Done (2026-11-10):** Steps 1 to 3 are done. Step 4 is carried by tasks T-035 to T-041, and the review's outcome is summed up at the top of `UiReview.md`.
    - **Removed (2026-11-25, T-131):** `ui-review/UiReview.md` was deleted once the review was done. It is in git history, at commit ccbfb96 for example, which every reference to it names.
113. **Where the review keeps its decisions.**
    - **Decided (2026-11-10):** In `ui-review/UiReview.md` at ccbfb96, next to each item, rather than one by one in this file. This item points there. Changes still to make become tasks in Tasks.md.
114. **Whether the screenshots are committed.**
    - **Decided (2026-11-10):** No. `UiReview.md` is committed, and the screenshots stay on the VM (`ui-review/*.png` is in `.gitignore`). The document refers to each screenshot by its number, and says enough in words that a decision can be understood without the picture.
115. **Which languages are screenshotted.**
    - **Decided (2026-11-10):** Every item in English. German too for the screens with the longest texts, where cut-off text or wrapping is likeliest.
116. **Which window size the screenshots use.**
    - **Decided (2026-11-10):** The size Babawus opens with. A few key screens are also taken with the window as small as it goes, to check the 1366 × 768 limit.
117. **Whether users copy diagnostic details for the poweruser.** The verdict screen had "Details for your poweruser" with a Copy button, which largely repeats what the log on the stick records. Found while reviewing the look (T-032, `ui-review/UiReview.md` item V04 at ccbfb96).
    - **Decided (2026-11-10):** No. The details and Copy are removed from the verdict screen. The log is the single place for diagnosing: it is always there, and doesn't depend on a user doing anything. So the log must be enough on its own: each run's start also records Babawus's version and the computer's hostname, and every skipped file and error is logged, instead of the first 20 and then only a count. (Issue 124 changed this to the first 100.) The log is already trimmed by size, so it can't grow without limit. The README says where the log is and that it is plain text.
118. **The window's size.** Requirements.md said the window fits on a 1366 × 768 screen with room to spare. At the size it opened with, 848 × 635, "Prepare a stick" had to be scrolled to reach the warning and the button. Found while reviewing the look (T-032, `ui-review/UiReview.md` items F01 and G03 at ccbfb96).
    - **Decided (2026-11-10):** Babawus opens at 1024 × 768, assuming that no screen smaller than Full HD (1920 × 1080) is used. Having to scroll to find buttons or read text is avoided at that size. The window can still be made smaller, down to what each screen needs.
119. **What the screen calls an entry.** Names of entries such as "laptop" can be read as ordinary words: "Link this computer to laptop?" reads as "link this computer to this computer" for someone at a laptop. Found while reviewing the look (T-032, `ui-review/UiReview.md` item C10 at ccbfb96).
    - **Decided (2026-11-10):** The screen calls an entry a **backup profile**, and always marks its name as a name: "Link this computer to the backup profile called “laptop”?". The term becomes official where the screen starts using it, in T-040: the glossary in Requirements.md gets "Backup profile" next to "Entry", and Concept.md says what it is, so that the code, the documents and the texts use the same words. T-040 also settles whether both computer and account entries are called that on screen, and uses the same words on the setup page as in its questions.

## Decisions on the start screen (T-038)

120. **How large the list's stick pictures, their labels and the logo are.** The review asked for larger pictures, a smaller label taking the same width, and a slightly larger logo (`ui-review/UiReview.md` G01 at ccbfb96 and S06).
    - **Decided (2026-11-10):** The stick picture grows from 32 to 48 pixels. The label shrinks from 15 pt to the normal text size, still bold. The logo grows from 64 to 80 pixels.
121. **What the empty page says while a stick is plugged in but not listed.** `ui-review/UiReview.md` S02 at ccbfb96 decided on "The stick isn't opened. Pull it out and plug it back in." for a stick that may be formatted but isn't opened. A blank stick, with no file system on it, isn't listed either, and plugging it back in doesn't help.
    - **Decided (2026-11-10):** A stick that has a file system that isn't opened gets the S02 text. A stick with no file system Babawus can open gets its own text: "The stick that is plugged in can't be used yet. Your poweruser can prepare it." Both show whether Advanced is on or off; "Prepare…" still shows only with Advanced on. On the screen, the first sentence is the large heading and the second, what to do, sits below it in the normal text style, so that a word isn't left alone on a line of the large text.

## Decisions on the setup texts (T-040)

122. **What a backup profile is, and how the setup page names things.** Issue 119 introduced the term, and left open whether computers and accounts are both called that.
    - **Decided (2026-11-10):** A **backup profile** is the settings and backups of one account on one computer: an account's entry in the configuration, inside its computer's entry. A computer is not a backup profile; it holds them. In German, "Sicherungsprofil". On screen:
        - Names of computers and backup profiles are quoted in sentences, questions and buttons: "the computer called “laptop”", "the backup profile for “anna”", "Link to “laptop”…". The list rows stay unquoted, because there a name stands on its own.
        - The setup page's list is headed "Backup profiles on this stick".
        - The button that adds this computer says "Add this computer and your account", and the line above it gives the folder name it will be added as.
        - Linking a computer asks "Link this computer to the computer called “laptop”?"; linking an account asks "Link your account to the backup profile for “anna”?". Removing asks "Remove the computer called “laptop” and its backup profiles from the setup?" or "Remove the backup profile for “anna” on “laptop” from the setup?".
        - The glossary in Requirements.md gets "Backup profile", and Concept.md says what it is.

## Decisions on choosing what to back up (T-041)

123. **When a folder's tick box is partly ticked.** `ui-review/UiReview.md` T02 at ccbfb96 decided that a ticked folder with something left out inside it shows a partly ticked box.
    - **Decided (2026-11-10):** A folder's box is partly ticked when the folder is backed up but a file or folder inside it has been unticked by hand, or when it isn't backed up but a file or folder inside it has been ticked. What a name pattern leaves out doesn't count, or almost every folder would look partly ticked. Clicking the box does what it did before: it ticks or unticks the folder.

## Decisions on the log (T-036)

124. **How many errors a run logs one by one.** Issue 117 said every skipped file and error is logged, relying on trimming to bound the log. But trimming happens at the next run's start and always keeps each account's last backup, so one run with, say, 100,000 unreadable files would leave a log of several megabytes that never shrinks.
    - **Decided (2026-11-10):** The first 100 skipped files and errors of a run are logged one by one, instead of the first 20; then one `MULTIPLE_ERRORS` entry, and the rest are only counted. Many errors are most likely caused by the same problem, and if they have different causes, the poweruser fixes what caused the first 100 and runs the backup again. Each start entry also records Babawus's version and the computer's hostname, as issue 117 decided.

## Decisions on the start screen's buttons (T-045)

125. **How the user's buttons fit and wrap.** In German, the four buttons need about 722 pixels, and the details pane had about 712 at 1024 × 768. So Eject wrapped onto a line of its own, and GTK's wrapping row lined the other three up in wide columns.
    - **Decided (2026-11-10):** Both: the stick list narrows from 260 to 240 pixels, so that all four fit on one line at 1024 × 768 in German too, and the buttons wrap like words in a narrower window, each at its own width and close to the one before, instead of in columns.

## Decisions after trying the new look (T-046 to T-048)

The user tried the package built from pull request 59 on the VM: formatting as Ext4, setting up, several backups, and ejecting and plugging back in. Everything worked; these came up.

126. **The title of the name patterns' section.** "Leave out by name" doesn't say what is left out.
    - **Decided (2026-11-11):** "Files to leave out by name", in German "Dateien nach Namen auslassen" (T-046).
127. **What the setup page says after saving.** "Saved." on its own is easy to miss the meaning of.
    - **Decided (2026-11-11):** "Stick setup saved.", in German "Einrichtung des Sticks gespeichert.", using the same word as the page's heading, "Setup of this stick", rather than "configuration" (T-047).
128. **How the start screen tells how ejecting went.** After Eject, the empty page said "Plug in your backup stick" with "You can pull out BACKUP-A now." in smaller type below it, which read confusingly.
    - **Decided (2026-11-11):** Every outcome of Eject is a pop-up with an OK button: "You can pull out BACKUP-A now.", or that it is still in use by a program, was already pulled out, or couldn't be ejected. "Ejecting BACKUP-A…" stays in the explanation while it goes on. Once the pop-up is closed, the start screen shows what is plugged in, for example "Plug in your backup stick". The verdict screen's "Eject BACKUP-A" uses the same pop-up, and after a successful eject Babawus goes back to the start screen; after a failed one, the verdict screen stays, so that Eject can be tried again (T-048).

## Decisions from the 0.1.0 checklist run ([#63](https://github.com/ziggymax/babawus/issues/63))

129. **What keeps a stick busy.** The checklist's "still in use" step opened stick A in the file manager and pressed Eject. On Linux Mint 22 the stick ejected anyway: Nemo watches a folder without keeping anything open on the stick, and closes its window when the stick goes. A text editor showing the stick's log didn't stop it either, because it reads the whole file and closes it. So Babawus was right to eject: nothing was using the stick in a way that could lose data. But the step and the message both name a file manager window as an example.
    - **Decided (2026-11-11):** The checklist makes the stick busy with a terminal whose current folder is on the stick (`cd` into it), which reliably keeps it in use. The message no longer names a file manager: "BACKUP-A is still in use by a program, for example a terminal or a file being copied. Close it, or wait until it has finished, and try again.", in English and German, and Requirements.md says the same (T-051).
130. **When and how 0.1.0 is released.** The checklist run ([#63](https://github.com/ziggymax/babawus/issues/63)) passed, apart from the "still in use" step of issue 129.
    - **Decided (2026-11-11):** T-051 is fixed first, so that 0.1.0 has the right wording; the rest of the run doesn't need repeating for it. 0.1.0 is then published as a git tag `v0.1.0` on main and a GitHub release with the `.deb` attached and short notes, linking [#63](https://github.com/ziggymax/babawus/issues/63) (T-052).

## Decisions on the logos (T-053)

131. **Which logo goes where.** The user made a second logo, the elephant without the name below it: `assets/BabawusLogo-NoText.svg`, with `assets/BabawusLogo-NoText-plain.svg` as the plain SVG that Babawus uses.
    - **Decided (2026-11-12):** The logo with the name is only shown in the upper right corner of the start screen, which includes the page shown when no stick is plugged in. Everywhere else shows the logo without the name: the menu icon the package installs (and so the window's icon in the panel), the About pop-up, and the "already open" message. Both SVG files are kept in git, as for the logo with the name.

## Decisions on About (T-054)

132. **How About explains the name.** The user asked for the comment in About to show the letters that spell Babawus in bold. The German comment, "Einfache Sicherung auf USB-Sticks", doesn't spell it.
    - **Decided (2026-11-12):** The English long form, in title case, with the name's letters in bold: "**Ba**sic **Ba**ckup **w**ith **U**SB **S**torage". It is shown in every language, because it is where the name comes from. In any language other than English, that language's own comment follows on the line below, so that the name is still explained; in German "Einfache Sicherung auf USB-Sticks".

## Decisions on the stick's details (T-055)

133. **Where the file system is shown.** The user asked for the start screen's details to name the stick's file system.
    - **Decided (2026-11-12):** It is the last item of the details line, for every user, not only under Advanced: "Kingston DataTraveler 3.0 · 15.5 GB · 15.5 GB free · exFAT". It is named as people know it, the same in every language: exFAT, Ext4 (as on the format page), FAT, NTFS, and Ext2 or Ext3; any other file system as udisks2 names it, and nothing if udisks2 reports none.

## Decisions on the start screen's new layout (T-056)

134. **Start backup and Eject in the stick list.** The user drew two mock-ups of the start screen after trying 0.1.0, one for a user and one with Advanced on. Every stick in the list has its own round Eject button, and the selected Babawus stick has a large "Start backup" button right below its row. The details on the right keep their texts, and the remaining buttons come right after the texts, below a thin line.
    - **Decided (2026-11-12):**
        - The status mark in each row (the tick, "!" or cross) is dropped: Eject takes its place. The selected stick's status and mark are in the details, as before. A spinner still shows in a row while its stick is being checked.
        - "Start backup" shows only under the selected stick, and only once it is known to be a Babawus stick. If no backup can start, for example while another account is backing up to it or when it isn't set up for this account, the button is greyed out, and its tooltip says why, as before.
        - The poweruser's buttons, "Prepare…" and "Change setup…", go on the same row as the user's, after them, wrapping like words in a narrow window. They no longer have a row and a line of their own; this replaces part of the start screen in `ui-review/UiReview.md` at ccbfb96 decision (T-038).
        - The Eject button of a stick that isn't selected ejects that stick at once, and the selection stays where it was. While a stick is being ejected, every Eject button is greyed out.
        - If the selected stick has none of the remaining buttons, the line below the texts isn't shown either.

## Decisions on the log window (T-057)

135. **A log window for the poweruser.** The user asked for a "pretty listing" of a stick's log, opened from a run in the history, with that run's lines highlighted, in a window of its own that isn't modal and follows changes to the log.
    - **Decided (2026-11-12):**
        - Right-clicking a run in the history offers it only while Advanced is on; otherwise right-clicking does nothing. The offer is a small menu at the pointer with one item, "Show in the log".
        - The window shows the log one row per line, as close to the file as possible, in a fixed-width font: the timestamp as written, the first 8 digits of the run ID, the entry type, the `key=value` pairs as "key value", and any closing English text, dimmed. `ERROR` is red, and `END` takes the colour of its verdict's mark. Each run's lines are shaded alike, alternating from run to run, and the clicked run's lines are highlighted, with the window scrolled to them. Garbled or incomplete lines are shown dimmed, as they are in the file, so that nothing is hidden.
        - The window follows the log: when the file changes, it is read again, the highlight stays on the same run, and the view keeps its place.
        - When the stick is ejected or pulled out, its log window closes by itself.
    - **Decided by Claude, as the obvious defaults (2026-11-12):** there is at most one log window per stick; choosing "Show in the log" for another run of that stick moves the highlight and brings the window to the front. The window is titled "Log of BACKUP-A", opens at a size of its own, and closes when Babawus does. Its texts are in the language chosen when it opened. Long lines don't wrap: the window scrolls sideways too.

## For the next version: the configuration and a reminder at login (T-058, T-059)

The user asked on 2026-11-13, after trying the build with T-053 to T-057, for two more things before the next release. Their sample of the new configuration:

    # Babawus configuration
    # This file is written by Babawus. Change it with the Advanced functions in Babawus.
    # If it is edited by hand, the medium needs attention until it has been saved in Babawus.

    [[babawus]]
    config_format = 1
    config_app_version = 0.1.1
    config_update_local = "Fri Nov 13 12:43:40 PM CET 2026"
    config_update_utc = "Fri Nov 13 11:43:40 AM UTC 2026"

    [[computer]]
    id = "69cc641079d85ec2d1b909e0bc3d3a2a"
    folder = "steen-virtualbox"
    hostname = "steen-VirtualBox"

    [[computer.account]]
    username = "steen"
    older_versions = 20
    run_check_days = 7
    selected = ["Documents"]
    exclude_patterns = [".cache", "*.tmp", "*~"]
    exclude_folders = [".local/share/Trash", "Documents/Backups"]

    # checksum: 2cbbee54a52d7feb

136. **The new configuration format (T-058).** A `babawus` table with the format, the version of Babawus that last wrote the file, and when, in local time and UTC; and per account the number of older versions to keep (instead of one N for the whole medium) and `run_check_days`, the most days that may pass before the reminder of T-059.
    - **Open:**
        - The sample needs two small changes to be valid TOML that reads as meant: `[babawus]` rather than `[[babawus]]`, which would be a list of tables; and the version in quotes, `"0.1.1"`.
        - The times: as in the sample, or in the log's form (`2026-11-13 12:43:40 +0100`, and `2026-11-13 11:43:40 UTC`), which sorts and reads the same in every language.
        - Whether the file also keeps when it was first created, or only when it was last written.
        - The format number: the new layout is format 2, so that 0.1.0 shows a stick with it as "Needs attention" (a newer Babawus is needed) instead of misreading it. Today the format is found before the first table; with `[babawus]` first, reading it needs to change.
        - Sticks set up with 0.1.0 (format 1): read as they are, and written in the new format the next time they are saved, or upgraded at once. Each account then starts with the old N, and with a default for `run_check_days`.
        - The range and default of `run_check_days`, and whether 0 means "never remind".
        - Older versions per account: each account's versions are kept apart already (under `backup/<computer folder>/<username>`), so pruning follows the account's own N. "Change setup…" sets N per account instead of once for the stick, and Requirements.md's user story about N changes with it.
    - **Decided (2026-11-13):**
        - The table is `[babawus]`, first in the file, with `config_format = 1`, `config_app_version` (in quotes, for example `"0.1.0"`), and `config_update_local` and `config_update_utc`, the time the file was last written, in the log's form: `"2026-11-13 12:43:40 +0100"` and `"2026-11-13 11:43:40 UTC"`. Only the last write is kept, as in the user's sample. Every write sets all three.
        - The format number stays 1. There are no real users of Babawus yet, only test sticks, so a file in the 0.1.0 layout isn't read or upgraded: it is damaged, like a file edited by hand, and the poweruser starts a new configuration on that stick. That only replaces the file: the backups stay. Babawus carries no code for older layouts until it has real users.
        - Each account has `older_versions` (1 to 99, 10 for a new account) and `run_check_days` (0 to 365, 7 for a new account; 0 means never remind). Pruning uses the account's own number.
        - "Change setup…" shows the two numbers for every backup profile in "Backup profiles on this stick", each with fields to change them, not only for the account that is logged in. The single field for the whole stick goes.
137. **A reminder at login when the last backup is too long ago (T-059).** Babawus started with `--checklastbackup` looks at when this account last made a backup. If that is more than `run_check_days` ago, it shows a small window with the logo, "X days have passed since your last backup. Do you want to back up now?", with Yes, which opens the normal window, and No, which closes Babawus. Otherwise, or if no backup has been noted yet, it closes without showing anything. Each successful backup notes its time in a file under `~/.local/state`.
    - **Open:**
        - The file: `$XDG_STATE_HOME/babawus/last_backup` (by default `~/.local/state/babawus/last_backup`), the standard place for state like this.
        - The stick is usually not plugged in at login, so `run_check_days` can't be read from it then. The state file would also note the account's `run_check_days` from the stick at each backup, and with several sticks, the one from the latest backup counts.
        - Whether "Some files were skipped" counts as a backup here, as it does for "Last backup" (Requirements.md, "See when I last made a backup").
        - How Babawus gets started at login: the package could install an entry in `/etc/xdg/autostart` for every account, the poweruser could add it by hand in "Startup Applications", or "Change setup…" could offer it per account.
        - What happens if Babawus is already open, for this account or another (only one runs per computer), and whether the reminder counts calendar days, as "Last backup" does.
    - **Decided (2026-11-13):**
        - Babawus doesn't start itself at login. The poweruser adds `babawus --checklastbackup` in "Startup Applications" for each account that wants the reminder; the README says how.
        - A backup counts if it finished, even with skipped files ("All good" or "Some files were skipped"), as for "Last backup". Days are calendar days in local time, as for "Last backup": with `run_check_days = 7`, the reminder comes from the 8th day after the backup on. `run_check_days = 0` never reminds.
        - The reminder shows the logo without the name, "Your last backup was 9 days ago." in bold, "Do you want to back up now?", and the buttons "Back up now" and "Not now". "Back up now" opens the normal window, as a normal start would; "Not now", or closing the reminder, closes Babawus.
    - **Decided by Claude, as the obvious defaults (2026-11-13):** the file is `$XDG_STATE_HOME/babawus/last_backup` (`~/.local/state/babawus/last_backup` by default), a small TOML file with the time the last counted backup finished, in the log's form, and the account's `run_check_days` from the stick it went to, so that the reminder works without the stick. It is written after each counted backup, by whichever stick it went to; a file that can't be read counts as no file. Whether to remind is decided before anything is shown, so that Babawus closes without a trace when no reminder is due. If Babawus is already open, `--checklastbackup` brings its window forward like any other start.

138. **Square logos (T-062).** The menu and panel icon sometimes looked stretched in height, because the elephant without the name was 87.4 × 60.6 mm, and the desktop fits icons into a square. The user redrew all four logos as 90 × 90 mm squares, with a white rounded background, and added PNG exports of both plain logos (340 × 340 pixels).
    - **Decided (2026-11-13):** Babawus keeps using the plain SVGs, `assets/BabawusLogo-plain.svg` and `assets/BabawusLogo-NoText-plain.svg`, under the same names, so the code and the package don't change: an SVG stays sharp at every size the desktop picks. The PNGs are kept in git as exports for other uses, such as the website, and aren't installed. Checked on the VM: the panel icon and About show the square elephant on its white tile, and the start screen shows the logo with the name in its corner.

139. **The menu icon is larger than the other apps' icons (T-063).** With the square logos of 0.2.0, the white tile fills the whole icon. Mint-Y's app icons leave a margin: their tile covers 42 of 48 pixels, 7/8 of the icon, at the size the panel uses. So the Babawus icon looked larger than the others in the menu and the panel.
    - **Decided by Claude, as the obvious fix (2026-11-14):** the package installs its own copy of `assets/BabawusLogo-NoText-plain.svg`, `crates/babawus/assets/io.github.ziggymax.Babawus.svg`, with the same drawing and only a larger page: 102.857 mm instead of 90, with the logo in the middle. That is a margin of 1/16 of the size on each side, as Mint-Y has. The logos inside the window don't change. A unit test checks that the copy is the logo with only the page changed, so a new logo needs a new copy too. Checked on the VM: in the panel and the menu the tile is now the same size as Firefox's and Timeshift's.

140. **How to release 0.2.1 (T-064).** Since 0.2.0, only the icon in the menu and the panel changed (T-063).
    - **Decided (2026-11-14):** Only the installing steps of the release checklist are run: 0.2.1 is installed over the released 0.2.0 as an update, the menu and panel show the new icon, and Babawus starts with its sticks and history as before. There is no checklist issue; the release notes say what was checked. One pull request raises the version and records the release in Tasks.md; the tag `v0.2.1` goes on its merge commit, and the GitHub release follows straight after.

## Decisions on 1.0.0-alpha.1, the document cleanup (T-065 to T-071)

141. **How the document cleanup of 1.0.0-alpha.1 is done.** ReleasePlanning.md lists Concept, Requirements, Issues, Tasks, DevEnvSetup and ReleaseChecklist for cleaning up, with Issues and Tasks each split in two.
    - **Decided (2026-11-15):**
        - One task and one pull request per document, in this order: Issues (T-065), Tasks (T-066), Concept (T-067), Requirements (T-068), DevEnvSetup (T-069) and ReleaseChecklist (T-070).
        - Our issues are referred to as "issue 132", and tasks as "T-063", without a file name. GitHub issues and pull requests are always "#63", linked where possible, so the two never clash; the existing "issue 63" and "issue 75" become "#63" and "#75".
        - "Clean up and consolidate" means: describe Babawus as it is in 0.2.1, fix what is out of date, drop the "first version" and step-by-step history, and remove repetition between the documents. The poweruser wording stays until 1.0.0-alpha.3. Claude proposes the changes, and the user reviews each pull request.
        - A resolved issue moves to Issues-Resolved.md word for word, including any old "Open:" options, so its history stays complete. Only references are updated.
        - A last task (T-071) raises the version to 1.0.0-alpha.1 and updates ReleasePlanning.md. After it is merged, Claude tags `v1.0.0-alpha.1` on main, with no GitHub release and no `.deb`.

## Decisions on splitting the task list (T-066)

142. **How Tasks-Open.md is organised.** Tasks.md had sections for the first version's parts (logic, udisks2, user interface, release) and the next version, all done or nearly empty, with T-061 and T-043, two problems seen once, left in them.
    - **Decided (2026-11-15):** By version: "Now", the version being worked on (1.0.0-alpha.1), "Needs a decision", "Waiting" for problems seen once and not since (T-061 and T-043), and "Later versions" (T-027 and T-028). The empty sections go. Tasks-Done.md keeps the done tasks word for word, in the order they were done, with "pull request 61" written as #61, as issue 141 decided.

## Decisions on cleaning up Concept.md (T-067)

143. **How far Concept.md is trimmed.** It repeated much of the exact behaviour that Requirements.md also states, such as the configuration file's name and checksum, how computer folders are named, the formatting warning, the rules for versions and the verdicts' wording.
    - **Decided (2026-11-15):** Keep the why, cut the how. Every section and its reasoning stays: who Babawus is for, what it protects against, why exFAT or Ext4, why there is no restore function. Exact details that Requirements.md owns are cut, and the text points there instead. The revision history and the "First version" section go, and what had changed since is brought up to date: the login reminder, the log in place of a text to copy, the start screen's list, and N per backup profile.

## Decisions on cleaning up Requirements.md (T-068)

144. **Whether Requirements.md's repetition is merged away.** It was mostly up to date, but its Introduction explained the two roles again, as Concept.md and the glossary do, and two user stories, "Provide feedback after a backup operation" and "Recover from an interrupted backup", said less than "Get a clear verdict" and "Interrupted runs in the log".
    - **Decided (2026-11-15):** Merge them. The Introduction points at Concept.md and the glossary, and the two thin stories are folded into "Get a clear verdict"; no behaviour is lost. Besides that, only what is out of date or history is fixed: `config_format` in the glossary, the Python fallback, "Not in the first version" (now "Not in Babawus yet"), the issues for the German wording, and the claim that a backup tells the user at its start not to pull out the stick, which only "Finishing…" does.

## Decisions on cleaning up DevEnvSetup.md (T-069)

145. **How the guide signs in to GitHub.** It said to use a fine-grained token limited to this repository, but the VM is signed in through `gh auth login` in the browser, with an OAuth token whose scopes include `repo` and `workflow`, and which reaches every repository of the account.
    - **Decided (2026-11-15):** The guide describes the browser sign-in, as used: GitHub.com, HTTPS, web browser, and approving the request in the browser, since a request that isn't approved ends with `access_denied`. The security notes say that the token reaches every repository, and how to revoke it. Besides that, the guide is brought up to date with the VM as it is: a 32 GB disk, two test sticks, `automount-open` turned off, and the size of `target/`; and dated history is dropped from the discoveries, which are kept.

## Decisions on cleaning up ReleaseChecklist.md (T-070)

146. **Whether the release checklist says how to pick a partial run.** It always assumes a full run from a clean install, but for 0.2.1 only the installing steps were run, as an update (issue 140).
    - **Decided (2026-11-15):** No. The checklist stays the full run. Whether a small release runs only part of it is decided for each release and recorded as an issue, as for 0.2.1. Otherwise only history is removed: the task numbers in the headings, and the versions 0.1.0 and 0.1.1 in the examples.

## Decisions on 1.0.0-alpha.2, language files (T-072 to T-075)

147. **How 1.0.0-alpha.2 is set up.** ReleasePlanning.md says the texts move into language files loaded at runtime, with English as one of them, and that a broken or incomplete file is rejected, with the reason "written to the log". It leaves open the file format, where the files are kept, which log is meant, and how numbers are written in each language. Today the 262 texts, in English and German, are compiled into `text.rs`, and the separators in numbers are in the code for those two languages only.
    - **Decided (2026-11-15):**
        - Four tasks: T-072 compares the formats in issue 148, and the user chooses; T-073 loads the language files at runtime, moves English and German into them and installs them with the `.deb`, in one pull request, since it can't land halfway; T-074 writes a short guide to adding a language; T-075 raises the version to 1.0.0-alpha.2, after which Claude tags it.
        - The language files are kept in one place only, `/usr/share/babawus/languages/`, installed by the `.deb`. Adding a language means copying a file there with `sudo`, a poweruser job. An upgrade keeps the files it didn't install.
        - Babawus's log is on the stick, but the language files are read at start, without a stick. So the reason a file is rejected is written to standard error, which the desktop puts in `~/.xsession-errors`. A poweruser sees it by running `babawus` in a terminal, as the guide explains.
        - Each language file states the language's code, its name for the Language menu, and its decimal and thousands separators, so that a new language needs no code.

148. **Which format the language files have (T-072).** The texts move into one file per language, loaded at runtime (issue 147). The format must allow switching the language at once, without a restart; placeholders such as `{files}`, checked against the English ones; and a broken or incomplete file must be found and rejected. It should be easy to edit by hand and to have translated by machine or AI, and, by doctrine 3, add as few dependencies as possible. The 262 texts already have names (`StartBackup`, `CantStart`), and plurals are done as now with a text for one and a text for many (`OneFile`, `Files`), which fits English and German but not every language: Polish, for example, has a third form for 2 to 4.
    - **TOML:** one file per language, for example `de.toml`, with a `[language]` table (`code`, `name`, `decimal`, `thousands`) and a `[texts]` table of `StartBackup = "Sicherung starten"`. Babawus reads TOML already, through the `toml` crate, so there is no new dependency, and a syntax error comes with its line. Checking for missing texts and placeholders is a few lines. Any text editor, and any AI, handles it. Few translation tools read it, and plurals stay one form and many.
    - **gettext (`.po`):** the long-standing format of Linux translations, with the best tool support: Poedit, Weblate and Lokalize, and `msgfmt` checks `{name}` placeholders. But Babawus can't use the system's gettext, which can't switch language without a restart, so it would read the files itself, either with a reader of its own for `.po` (a hundred lines or so, for the escapes and lines split in two) or with the `gettext` crate, which reads only compiled `.mo` files and brings 9 crates. In gettext, English is the source text rather than a language file like the others, which goes against issue 147, unless each text's name is the key. Real plural forms need the file's `Plural-Forms` formula to be worked out, which is more code.
    - **Fluent (`.ftl`):** Mozilla's format, made for switching at runtime, with real plural forms for every language and placeholders written `{ $files }`. Through the `fluent-bundle` crate it brings 24 crates. Weblate and Pontoon read it. It is the most capable of the three, and the most to depend on, while Babawus's texts are mostly plain sentences.
    - **Recommendation:** TOML. It meets every need with no new dependency, it keeps the texts' names, and English is a file like the others. If a language with more plural forms is added later, plurals can be revisited then.
    - **Decided (2026-11-15):** TOML, as recommended. Asked whether a long text, such as a built-in help of a few hundred lines, also works well: it does, as a multi-line string, which keeps its lines and blank lines and needs no escaping beyond a backslash or three quotes in a row, while gettext would make it one entry that goes out of date with any change to the English, and Fluent wants every line indented. Whether the help sits in the language file or in a file of its own is decided in 1.0.0-alpha.3.

## Decisions on loading the language files (T-073)

149. **The details of loading the language files.** Issues 147 and 148 settled the format, the folder and where a rejected file's reason goes. Three things were left: what to do with texts a file has that Babawus doesn't know, where a build run with cargo finds its files, and the order of the Language menu.
    - **Decided (2026-11-15):**
        - A file whose only fault is unknown texts is accepted, and each unknown text is named on standard error, so that a file made for a newer Babawus still works with an older one. A misspelt name leaves the real text missing, so that file is rejected anyway.
        - A debug build reads the `languages/` folder of the source tree it was built from; a release build, as in the `.deb`, reads `/usr/share/babawus/languages/`. There is no setting for it.
        - The Language menu lists the languages sorted by their own names, as shown: Dansk, Deutsch, English, Español.

## Decisions on the guide to adding a language (T-074)

150. **Where the guide to adding a language goes.** It is for powerusers and translators, and covers making a language file from `en.toml`, by hand or with an AI, checking it, installing it, and finding out why a file is rejected.
    - **Decided (2026-11-15):** In a file of its own, `AddingALanguage.md` in the repository's root, linked from README.md, so that README.md doesn't grow.

## Decisions on 1.0.0-alpha.3, Advanced features and Help (T-076 to T-080)

151. **How 1.0.0-alpha.3 is set up.** ReleasePlanning.md replaces the poweruser with "Advanced features": choosing Advanced shows a warning with "Cancel" and "Continue", and no text in Babawus says anything about how or where to get help. A small built-in Help, in a window of its own that isn't modal, explains the what, why and how of Babawus. Today 13 English texts mention a poweruser or "whoever looks after this computer", the 13 German ones say "Betreuer", and Concept.md and Requirements.md use "poweruser" as a role.
    - **Decided (2026-11-15):**
        - Five tasks: T-076, the warning when choosing Advanced; T-077, new wording for every text in English and German, the `.deb` description, and an audit of all texts for any other such wording; T-078, Concept.md and Requirements.md without the poweruser role; T-079, the built-in Help; T-080, raising the version to 1.0.0-alpha.3, after which Claude tags it.
        - Instead of "Contact your poweruser.", a text says what is wrong and where it is fixed under Advanced, without saying who does it, for example "It can be set up under Advanced." Where Advanced can't fix it, such as udisks2 not running or a computer without an ID, the text says what is wrong, and Help explains more.
        - The documents have one user and two kinds of use: everyday functions (back up, history, status, language) and advanced functions (format, set up, link, remove), the latter behind Advanced and its warning. The user may do both, or have someone else do the advanced part. Installing and restoring are described as tasks, not tied to a person.
        - The Help text is one more text in each language file, a multi-line string, checked like every other text (issue 148).
        - The Help is plain text: a line starting with "# " is a heading, shown in bold; blank lines separate paragraphs; a line starting with "- " is a bullet. The Help window has a simple plain-text search.
        - The user asked, too, that every warning and error message carry a number, so that it can be looked up in Help. Each text that tells of a problem (the stick explanations, the verdicts' reasons, the skip reasons, and the setup, format and eject errors) gets a fixed number in the code, never changed or reused. Babawus adds it after the translated text, as in "This stick is full. #14", so a translation can't lose or change it, and it is the same in every language. The numbers come with T-077; Help's entries for them with T-079.
        - When a language's Help has no entry for a number, Babawus names it on standard error, but still offers the language. A test makes sure that English and German cover every number.

## Decisions on the warning for Advanced (T-076)

152. **What the warning says when Advanced is chosen.**
    - **Decided (2026-11-15):** It shows each time Advanced is chosen to turn it on, but not when turning it off. "Turn on the advanced functions?", then "They can erase a stick, and change what is backed up to it and for whom. A mistake can cost backups. Only continue if you know what you are doing.", with "Cancel" and "Continue". "Cancel" has the focus, so Enter or Esc keeps Advanced off. In German: „Erweiterte Funktionen einschalten?“, „Mit ihnen kann ein Stick gelöscht und geändert werden, was auf ihn gesichert wird und für wen. Ein Fehler kann Sicherungen kosten. Mach nur weiter, wenn du weißt, was du tust.“, „Abbrechen“ and „Weiter“.

## Decisions on the new wording and the numbered messages (T-077)

153. **The new wording, and which messages are numbered.** Claude drafted new English and German wording for the 13 texts that mentioned a poweruser, a "Betreuer" or whoever looks after the computer, and a list of the messages to number (issue 151). The audit of all other texts found no more such wording: "Ask them to close it, or switch to their account" is about another user of the computer, and the Ext4 text about an administrator stays, as ReleasePlanning.md says.
    - **Decided (2026-11-15):**
        - The wording as drafted. Where Advanced fixes the problem, the text says so and names the button, for example "It can be set up under Advanced, with “Change setup…”." Where it doesn't, the text says what is wrong, plus what the user can try: "Restarting the computer usually starts it again." for udisks2, and "Close any program that uses it, and try again." for a stick that can't be ejected.
        - The user pointed out that "look up the number above in Help" suggests that the number is shown above the message, while it comes at its end. So a verdict's next step says "Look up its number in Help to see what to do.", or "Run the backup again. If it happens again, look up its number in Help." The text `NextContact` is renamed `NextLookUp`.
        - The `.deb` description says "Preparing a stick and choosing what is backed up are advanced functions, under Advanced in the menu."
        - 56 messages are numbered, #1 to #56: the stick explanations, the verdicts' reasons, every skip reason, and the eject, history, log, format, setup and choose errors, plus "more than the free space". Where a message has a heading and an advice line, the number follows the advice; in the list of skipped files it ends each line, as in "Couldn't be read: 3 files #19". Not numbered: "You stopped the backup.", "Some files could not be backed up.", whose skipped lines have their own numbers, the short statuses in the list, and the hints while choosing files or typing a pattern.

## Decisions on the built-in Help (T-079)

154. **How the Help window, its search and its entries for the numbered messages work.**
    - **Decided (2026-11-15):**
        - Help is opened with "Help" in the menu, between Advanced and About, and with F1. It opens a window of its own, "Help" ("Hilfe"), about 640 × 700, which isn't modal. Opening it again brings the open one to the front. It follows a change of language at once, and closes with Babawus.
        - Searching is find as you type: a search field at the top of the window highlights every match, ignoring upper and lower case, and scrolls to the first; Enter goes to the next, Shift+Enter to the one before. Next to the field, "2 of 5" or "Not found". Searching "#14" lands on that message's entry.
        - After the sections on what Babawus does, why and how, comes "# Messages", with one entry per number, in order: a line such as "#14 The stick is full.", shown in bold, then a short paragraph on what it means and what to do. A line starting with "#" and a number is such an entry, and Babawus checks that each number has one (issue 151).
        - The user reviewed Claude's English draft of the Help and approved it, with one change: #40 says "Formatting as Ext4 needs an account with sudo rights and the password for that account. Choose exFAT instead, or prepare the stick from an administrator's account."

## Decisions on the Danish language file (T-081)

155. **Danish before 1.0.0.** The user asked for a Danish language file, `da.toml`, to come with Babawus from 1.0.0, next to English and German.
    - **Decided (2026-11-16):**
        - The stick is "USB-stik" ("USB-stikket", plural "USB-stik"), the word the user chose over "USB-nøgle".
        - A backup is "backup" ("backuppen", plural "backupper"), as most Danes say, rather than the formal "sikkerhedskopi".
        - Danish says "du" to the user, as German does (issue 90). Quotations use »…«, the Danish form, and numbers use "," for decimals and "." for thousands.
        - Claude translates from the English file, including the Help with all its numbered entries. The user reviews the Danish wording in the pull request.

156. **Moving between matches in the Help.** While trying the Danish Help, the user found nothing in the window that says how to go to the next or the previous match: only the search field's tooltip names Enter and Shift+Enter. The counter, "2 of 5", was already there.
    - **Decided (2026-11-16):** The user suggested a fixed text listing the keys, or arrows, and preferred arrows. Next to the counter are two linked buttons, ↑ and ↓, as in GNOME's own search bars, which go to the previous and the next match, round from the end to the start. Their tooltips name the keys: "Previous match (Shift+Enter)" and "Next match (Enter)", in each language (`HelpPrevious`, `HelpNext`). They are greyed out while nothing is found. This goes into the same pull request as the Danish file (T-082).

## Decisions on releasing 1.0.0 (T-083 to T-086)

157. **How 1.0.0 is released.** The three versions before 1.0.0 are done (tagged `v1.0.0-alpha.1` to `v1.0.0-alpha.3`), and Danish was added after them (issue 155). 1.0.0 is the first stable release, and Babawus follows semantic versioning from it on (ReleasePlanning.md). 0.2.0 was released by raising the version, running the full release checklist on that build and recording the run in an issue, then tagging and publishing a GitHub release with the `.deb`.
    - **Decided (2026-11-16):**
        - 1.0.0 is released the same way, in four tasks: T-083 brings ReleaseChecklist.md up to date, T-084 raises the version to 1.0.0, T-085 runs the checklist, and T-086 tags and publishes the release.
        - The checklist gets steps for what came since 0.2.1: a Help section (Menu and F1, the search with "#25" and a word, Enter, Shift+Enter and the arrows, "Not found", following a change of language, closing with Babawus); Danish in the Language section; and adding a language by hand with `sudo`, as AddingALanguage.md says, including a broken file that isn't offered and says why in the terminal. Updating checks that the hand-added file is kept, and uninstalling that it stays behind.
        - The run is recorded in an issue "Release 1.0.0 checklist", as before. Claude drives the GUI steps on the VM with xdotool and ticks them, with what it saw; the user does what needs hands or a person: pulling out and plugging in sticks, logging in to the second account, and typing passwords. A failed step gets a task before the release goes ahead.
        - Claude drafts the release notes in the form of 0.2.0's: a line that 1.0.0 is the first stable release and follows semantic versioning from now on, "What's new" since 0.2.1, "Installing" with the SHA-256 of the package, and "Tested" linking the checklist issue. The user reviews the draft before the release is published.
        - Added later the same day: T-087, letting the Help refer to texts instead of copying them (issue 158), comes before T-084.
        - After the release, ReleasePlanning.md names 1.0.0 as the latest release, drops the 1.0.0 plan, which lives on in the issues and tasks, and says the next release isn't planned yet. "Future releases" stays as it is.

## Decisions on the Help referring to texts (T-087)

158. **The Help copies texts, which can drift (T-087).** The user found that a Help heading such as "#1 USB-stikket er ikke åbnet." repeats a text, here `StickNotOpened`, and nothing checks that the two stay the same. Today the checks on a language file are: valid TOML, `code` the same as the file name, `name` and `decimal` not empty, every English text present and not empty, the same placeholders as English, a warning for unknown texts, and a warning for each number the Help has no entry for. Texts are never compared with each other. Of the 56 Help headings in English, 29 are exact copies of the numbered text, 3 of another text, 9 the numbered text's first sentence, and 15 have their own wording, shortened or without a placeholder; Danish #24 has already drifted from `SkipVersionNameTooLong`. The body of the Help also copies button names, such as "Change setup…".
    - **Proposed (2026-11-16):** the Help refers to texts, for example `#1 {StickNotOpened}.`, and Babawus fills them in when it loads the file, rejecting a file with a reference to an unknown text or to one with a placeholder. To do this before 1.0.0, as the language file format is then something others build on.
    - **Decided (2026-11-16):**
        - **Babawus writes each entry's heading.** An entry in the file is a line with only "#14", then the explanation. Babawus puts the whole message above it, as the user sees it: "#14 The stick is full." A placeholder, such as `{label}`, shows as "…". For #1, #2 and #4 the message on screen is a headline and an advice, and the heading is both: "#1 The stick isn't opened. Pull it out and plug it back in." Some headings get longer, and explanations that repeat the message are trimmed. Text after the number is warned about and left out.
        - **A numbered text's name carries its number,** as the user proposed: `ReasonMediumFull_14`, `StickNotOpenedAdvice_1`. Someone editing a file then sees which message each entry explains, and Babawus checks it, because a name with the wrong number is unknown, and the right one is then missing.
        - **The Help refers to other texts** as `{ChangeSetup}`, and Babawus fills them in when it loads the file. Any text without a placeholder may be referred to, a numbered one by its full name, such as `{ReasonMediumFull_14}`, without its number. A reference to an unknown text, to the Help, or to a text with a placeholder makes the file not offered, with the reason. Button and menu names in the Help become references; "Eject" stays typed, as its text has the stick's name in it.
        - **Quotation marks:** the Help is written with plain "" in every language file, the one convention the user asked for. A new line in `[language]`, `quotes`, gives the language's own marks, such as `quotes = ["»", "«"]`, and Babawus shows the Help's quotes with them. A " with a space on both sides is shown as it is, as in the list of characters exFAT can't store. A line whose quotes don't pair up is shown as written, with a warning. The one-line texts keep their own marks, as a plain " there has to be written \".
        - **Strictness:** a bad reference rejects the file; everything else in the Help, such as a missing entry, is warned about, and the language is still offered.

## Decisions on the logo's fly-by text (T-089)

159. **How the fly-by text on the logo appears (T-089).** ReleasePlanning.md plans 1.1.0-alpha.1: when the mouse rests on the Babawus logo in the main window, the text "Babawus never forgets" appears, in each language. The logo in the upper right of the details already has a tooltip, the text `Logo` ("Babawus"). The options were the normal tooltip with the new text, or a bubble of its own that fades in; and keeping the name `Logo` or renaming it `LogoTooltip`, like `EjectTooltip`, which would make a language file added by hand no longer offered, since a file that lacks a text, or has an unknown one, isn't.
    - **Decided (2026-11-17):**
        - It is the logo's normal tooltip, which shows after the usual short pause and looks like every other tooltip.
        - The text is "Babawus never forgets", "Babawus vergisst nie" and "Babawus glemmer aldrig", without a full stop, like the other tooltips that aren't sentences. The user reviews the wording in the pull request.
        - The text keeps its name, `Logo`; only its value changes, so a language file added by hand still loads and shows "Babawus" until it is updated.

## Decisions on leaving out single files (T-091 to T-093)

160. **How a single file is left out in "Choose what to back up" (T-091, T-092).** ReleasePlanning.md plans 1.1.0-alpha.2: adding or skipping single files in the tree. A single file can already be ticked on its own, and a ticked folder ticks everything in it, but a file inside a ticked folder can't be unticked. The questions were how a left-out file is stored (in the existing `exclude_folders` list, which Babawus 1.0.0 already honours for a file; a new list `exclude_files`, which needs a new configuration format; or a name pattern, which leaves out that name in every folder), how it is done in the tree, whether ticking a file that a name pattern or a left-out folder leaves out should make an exception for it, and, with a new list, when the new format is written.
    - **Decided (2026-11-17):**
        - Left-out files go in a new list of their own, `exclude_files`, next to `exclude_folders`, as exact paths relative to the home folder. That makes the configuration format 2.
        - Babawus 1.1 always writes format 2, whether or not a file is left out. It still reads format 1, as having no left-out files. Babawus 1.0.0 shows a stick saved by 1.1 as needing a newer Babawus, so every computer that uses a stick needs 1.1 once 1.1 has saved it.
        - In the tree it works like folders: unticking a file inside a ticked folder leaves it out and crosses out its name; ticking it again takes the exclusion back.
        - What a name pattern or a left-out folder leaves out stays left out and can't be ticked, as in 1.0.0; there are no exceptions.

## Decisions on the Restore window (T-094 to T-096)

161. **How files are got back from a stick (T-094, T-095).** ReleasePlanning.md plans 1.1.0-alpha.3: a separate window that shows the files and folders in a backup, much as "Choose what to back up" does, where one or more files can be restored, and where a file's earlier versions can be seen and picked. Until now Babawus has no restore function: the Help says to copy files back from the stick in the file manager. The questions were where the window is opened and for whom, whose backups it shows, where restored files go, how versions are seen and picked, how files are picked, whether files no longer on the computer are shown, how Babawus asks about files that are already in place, and what a file kept next to an existing one is called.
    - **Decided (2026-11-17):**
        - **Opening.** A button "Restore files…" sits next to "Show history" and "What's backed up", for every user, without Advanced: getting files back is an everyday function. It opens a window of its own, which can be resized on its own.
        - **Whose backups.** Only the user's own backup profile on this computer, the same one as "What's backed up". A new computer gets at the old backups by being linked under Advanced, as before.
        - **Picking** follows the logic of "Choose what to back up": ticking a folder ticks everything in it, and unticking a file or folder inside a ticked one leaves it out of the restore.
        - **Versions.** The tree is on the left. Selecting a file shows its versions in a side pane on the right: the newest copy, and each older version with the date and time it was replaced. Every ticked file restores its newest copy, unless an older version is picked for it in the side pane; its row then shows that version's date. One "Restore" button restores everything ticked, each file in its chosen version.
        - **Files no longer on the computer** are shown, marked, for example "Not on this computer": getting back a deleted file is a main reason to restore.
        - **Destination.** Each file goes back where it was in the home folder.
        - **Files already in place.** Babawus asks once, before anything is copied, for example "12 of the files are already on this computer", with Replace them, Keep both, Skip them, and Cancel.
        - **Keep both** gives the restored file the date and time of its copy, such as "report (2026-11-03 17.54).pdf": the time it was last changed for the newest copy, or the time it was replaced for an older version. A number follows if that name is taken too.
    - **Added later the same day (2026-11-17), at the user's request:** the user chooses where restored files go.
        - **Back where they were**, the default, or **into another folder**, where the files keep their folders below it: `Documents/report.pdf` goes to `<folder>/Documents/report.pdf`. The question about files already there is asked about that folder.
        - The choice sits below the tree, next to "Restore": "Back where they were", chosen at first, and "Into another folder", with the folder's name and "Choose…".
        - **Wording changed the same day, at the user's request**, to make restoring two steps, picking the files and then where they go: the choice has the heading "Decide where to place the restored files:", and the options are "Put them back in the folders they came from" and "Put them in this folder:".
        - Babawus suggests a new folder in the home folder, such as "Restored from BACKUP-A 2026-11-17 15.02", and makes it when restoring. "Choose…" opens the system's folder dialog to pick or make another one.
        - The folder may be anywhere the user can write, also on another disk, but never on the stick being restored from, because restoring never writes to the stick.
        - It goes into T-094 (the logic) and T-095 (the window).
    - **Decided when T-095 began (2026-11-17):**
        - **While restoring**, the window shows below the tree "Restoring… 3 of 12 files", a progress bar by bytes, and "Cancel"; the tree is greyed out meanwhile. Closing the window asks whether to stop the restore.
        - **Left-over temporary files** (added the same day, at the user's request): a restore stopped by a crash or a power cut leaves its hidden temporary file, `.babawus-restore-<process>-<number>`, where the real file never appeared. The next restore removes such files of another process in every folder it writes to, before it copies.
        - **Afterwards** it shows the result below the tree, "12 files restored." or "10 of 12 files restored", listing those that weren't and why, with "Open folder" to see them in the file manager. The ticks are cleared, and the window stays open for more.
    - **Proposed by Claude, confirmed by the user (2026-11-17), when 1.1.0 was planned (issue 162):**
        - Restoring only reads the stick. While a restore runs, "Start backup" for that stick is greyed out, and the Restore button is greyed out while a backup to the stick runs; only one Babawus runs on a computer.
        - Restored files keep their modification times, and missing folders are created. Each file is written to a temporary name next to its place and then renamed, so that an interrupted restore never leaves half a file under the real name.
        - The window is titled "Restore from BACKUP-A", isn't modal, and closes when the stick is ejected or pulled out.

## Decisions on releasing 1.1.0 (T-098 to T-101)

162. **How 1.1.0 is released.** The three versions before 1.1.0 are done (tagged `v1.1.0-alpha.1` to `v1.1.0-alpha.3`), and the user found one fault after them, a Restore window opened again showing an empty frame, fixed in T-097. 1.0.0 was released in four tasks (issue 157): bring the checklist up to date, raise the version, run the checklist in an issue, then tag and publish. Since 1.1.0 always saves a stick's setup in format 2, which 1.0.0 refuses, the checklist could also test updating from 1.0.0. Claude's proposals in issue 161 were still to be confirmed, and Claude wrote the German and Danish texts of the new features.
    - **Decided (2026-11-17):**
        - 1.1.0 is released the same way, in four tasks: T-098 brings ReleaseChecklist.md up to date, T-099 raises the version to 1.1.0, T-100 runs the whole checklist in an issue "Release 1.1.0 checklist", with Claude driving the GUI on the VM and the user doing hands and passwords, and T-101 tags `v1.1.0` and publishes the GitHub release with the `.deb`, with notes drafted by Claude in the form of 1.0.0's and reviewed by the user.
        - Updating from 1.0.0 gets no steps of its own: the checklist installs 1.1.0 fresh, the existing "Updating" step covers installing over an older build, and the automated tests cover reading format 1.
        - Claude's proposals in issue 161 are confirmed as built.
        - The German and Danish texts are checked in the checklist run: the Language steps name the Restore window and leaving out a single file among the screens to look through. Wording the user doesn't like becomes a task before the release.
        - The checklist also checks that the Restore window can be closed and opened again (T-097).

## Decisions on what the 1.1.0 checklist run found (T-102)

163. **Cancel during a restore, and two oddities (T-102).** The 1.1.0 checklist run ([#118](https://github.com/ziggymax/babawus/issues/118)) found three things:
    - Pressing "Cancel" while `big.bin` (2 GB) was restored ended with "1 file restored.". On the VM the file comes from the cache in under a second and the whole restore takes about 3 seconds, so the click most likely came after the restore had finished. With the cache emptied first, "Cancel" stops it as it should. But the code also didn't look at "Cancel" while a file was flushed to disk, which can take long, nor after it: a file whose flush had begun was always finished.
    - A file with only one version showed a square checkbox in the side pane instead of a round radio button, because GTK draws a check button that isn't in a group as a checkbox.
    - With Advanced on, "Change setup…" wrapped onto a second line. In English it did so only because the run made the window 897 wide; at 1024 it fits. In German, "Einrichtung ändern …" wraps at 1024 too.
    - **Decided (2026-11-17):**
        - "Cancel" pressed while a file is flushed is honoured after the flush, which can't be broken off: the temporary file is removed, and the restore ends "The restore was stopped." Nothing changes on screen while the file is flushed.
        - A lone version gets a round radio button too, like the others.
        - The main window opens 1100 wide instead of 1024, which fits a stick's five buttons on one line in all three languages. A narrower window still wraps them, as issue 125 decided.
        - The checklist empties the file cache before the steps that cancel a restore, so that the restore takes long enough.

## Decisions on the restore folder's language (T-103)

164. **The suggested restore folder keeps its language (T-103).** The 1.1.0 checklist run ([#118](https://github.com/ziggymax/babawus/issues/118)) found that the folder suggested for "Put them in this folder:" is named when the Restore window opens, in the language then. After a change from Danish to German it still said "Gendannet fra BACKUP-A …", and a restore would have made a folder with a Danish name.
    - **Decided (2026-11-17):** fixed before 1.1.0 is released. When the language changes, the Restore window suggests a new folder in the new language, with the time then. A folder the user chose with "Choose…" is kept as it is, and so is the folder of a restore that is going on.

## Decisions on the button row, the window's width, and turning Advanced off (T-104 and T-105)

165. **Buttons that wrap, a narrower window, and Advanced turned off on an advanced page (T-104, T-105).** After the 1.1.0 checklist run the user found that the window's width had been tuned twice (issues 125 and 163) to keep a stick's buttons on one line, and more languages would mean more of that, while there is plenty of room below the buttons. Trying sizes, the user also found that turning Advanced off on an advanced page left that page, with its advanced functions, in use.
    - **Decided (2026-11-17):**
        - A stick's buttons fill as much of a line as fits, and wrap like words onto the next lines, as before; now each line is centred. Only this row changes: the bottom rows of the pages stay left-aligned.
        - The main window opens at 700 × 768 instead of 1100 × 768 (T-102), so the buttons often take two lines, more or fewer depending on the language. Its height stays, so that no page needs scrolling at the start size (issue 118). A page that needs more width still makes the window wider, as before.
        - Turning Advanced off on "Prepare a stick", or on the setup of a stick or its "Choose what to back up", goes back to the start page. With unsaved changes to the setup it asks "Leave without saving?" first; "Keep editing" keeps the page, the changes and Advanced on.
        - While a stick is formatted, which can't be stopped, Advanced is greyed out in the menu, and can be turned off once the stick is ready.


## Decisions on the platform layer (T-106)

166. **How the shared code reaches the Linux-specific parts (T-106).** Release 1.1.1 moves the Linux-specific code of `babawus-core` behind a platform layer (ReleasePlanning.md, "Step 0").
    - **Decided (2026-11-18):** a `platform` module whose `linux` submodule is chosen at compile time with `#[cfg(target_os = "linux")]`, offering plain types and functions. There is no `Platform` trait passed around. Tests keep using `FileSystem` with `FakeFs`, and pure functions that take plain data; a trait is added only where a fake is really needed.
    - **Decided (2026-11-18):** one file per area. `platform.rs` chooses the operating system. `platform/linux/` holds `sticks.rs` (where `udisks.rs` moves), `identity.rs`, `flush.rs` (flushing and locking) and `paths.rs`; later `platform/windows/` gets the same four files. Shared logic, such as `media.rs` and `format.rs`, stays where it is.
    - **Decided (2026-11-18):** neutral names. The platform layer offers `platform::Sticks` (connecting, formatting, ejecting, …) with its result and error types, so the UI crate never names udisks2 and needs no change per operating system. On Linux, `Sticks` is built on udisks2 in `platform/linux/sticks.rs`.
    - **Decided (2026-11-18):** `RealFs` stays in `fs/real.rs`, the one implementation for every operating system. Its three Linux-only methods, `set_mode`, `free_space` and `sync_medium`, call functions in the platform layer. The `FileSystem` trait and `FakeFs` don't change.
    - **Decided when T-107 began (2026-11-18):** the result and error types of `platform::Sticks` (`Step`, `FormatError` with its `nothing_erased` rule, `Ejected` and `EjectError`) are defined once in `platform.rs`, outside the submodules, so that every operating system's `Sticks` returns the same types and the UI is written once.
    - **Decided when T-108 began (2026-11-18):** the platform layer gives the raw machine ID (`platform::machine_id`, from `/etc/machine-id` on Linux). The HMAC that makes the computer ID, and the check of the machine ID's form, stay shared in `identity.rs`, so that every operating system makes its computer ID the same way.
    - **Decided when T-108 began (2026-11-18):** `platform::is_administrator()` answers whether the user is an administrator, which decides whether Ext4 can be chosen. On Linux it reads the user's groups and looks for `sudo` or `admin`, from Mint's polkit rules; that rule is tested in `platform/linux/identity.rs`. The UI only asks yes or no, since other systems use other groups (Fedora: `wheel`) or none (Windows).
    - **Decided when T-109 began (2026-11-18):** the whole computer lock (`ComputerLock` and `Taken`) moves into `platform/linux/flush.rs`, with its tests, and `computer_lock.rs` goes away. It relies on how Linux handles locks (an advisory lock, `O_NOFOLLOW` and mode 0666 in the shared `/run/lock/`, and reading another user's name from the locked file), so each operating system writes its own.
    - **Decided when T-109 began (2026-11-18):** T-109 also moves the Unix-only parts of `RealFs` that the design missed: the mode and device number in `metadata` go through `platform/linux/flush.rs`, and `read_dir` sorts names by `as_encoded_bytes()`, which works everywhere. The error codes by which `copy.rs` recognises a pulled-out stick (`EIO`, `ENODEV`, `ENXIO`) become `platform::is_medium_gone`.
    - **Decided when T-110 began (2026-11-18):** the platform layer gives whole paths through functions: `platform::settings_file()`, `platform::last_backup_file()`, `platform::computer_lock_file()` and `platform::installed_languages_folder()`. On Linux they read `$XDG_CONFIG_HOME`, `$XDG_STATE_HOME` and `$HOME` themselves, so the UI no longer builds paths from glib. They are functions, not constants, because on other systems they depend on the environment. The XDG rule stays a pure function, tested as before.
    - **Decided when T-110 began (2026-11-18):** the platform layer also gives the home folder, `platform::home_folder()`, and the UI uses it everywhere instead of `glib::home_dir()`, so that the home that is backed up and the home of the last-backup file come from one place.
    - **Decided when T-110 began (2026-11-18):** the rule that a debug build reads the source tree's `languages/` folder, so that `cargo run` works (issue 149), stays shared in `language::folder()`. Otherwise it asks `platform::installed_languages_folder()`, which only says where an installed Babawus keeps its language files.
    - **Decided when T-114 began (2026-11-18):** the Windows placeholder in `platform/windows/` never panics. Its functions that return a `Result` give an `Unsupported` error, "Windows isn't supported yet", and `Sticks::connect` fails that way, so the UI would say it can't list the sticks. The few functions without a `Result` give plain defaults. For now only `cargo check` builds it.
    - **Decided when T-114 began (2026-11-18):** the shared code reads file names as bytes with `as_encoded_bytes()`, which works everywhere and gives the same bytes on Linux. A name is made from bytes with `platform::name_from_bytes`, in `paths.rs` (`OsString::from_vec` on Linux), so there is no `unsafe` and each operating system decides how bytes, such as those read back from the log, become a name.
    - **Decided when T-114 began (2026-11-18):** `time.rs` works out UTC dates and times of day in plain Rust (the inverse of `days_from_civil` is added, with tests). The platform layer only gives the UTC offset at a given time, `platform::utc_offset` (from `localtime_r` on Linux), and local time is UTC plus that offset, so the time zone rules stay with the system and the date arithmetic is written once.
    - **Decided when T-114 began (2026-11-18):** a fifth file per operating system, `platform/linux/system.rs`, holds what the system gives that isn't sticks, identity, flushing or paths: `platform::random_bytes` for run IDs (`getrandom` on Linux) and `platform::utc_offset`. No new dependency. With that, `libc` too becomes a Linux-only dependency, and the free space on the start screen uses `platform::free_space` instead of its own `statvfs`.
    - **Decided when T-112 began (2026-11-18):** the 1.1.1 run covers the whole of ReleaseChecklist.md, as 1.1.0's did (issue #118), because every area went through the platform layer. Since no texts changed, the German and Danish look-through can be brief.

## Decisions on the Restore window's count (T-115)

167. **A count of what is ticked in the Restore window (T-115).** After 1.1.1 the user found that the Restore window, unlike "Choose what to back up", shows no count of the files and bytes ticked while they are picked; the files are only counted once "Restore" is pressed.
    - **Decided (2026-11-19):** the Restore window shows "Chosen: {files} ({size})", the text "Choose what to back up" shows without a stick, counted again at every change: a tick, or a version picked in the side pane. Each file counts with the size of the version that would be restored. With nothing ticked it says "Nothing is chosen yet."
    - **Decided (2026-11-19):** count only, without the free space where the files go and without a warning. Going back in place, most files replace or skip ones that are there, so a comparison would often warn wrongly, and a full disk already stops the restore with message #60.
    - **Decided (2026-11-19):** the count is a row right below the tree and the versions pane, above the line and "Decide where to place the restored files:", with a spinner and "Counting…" while it counts off the main thread, as in "Choose what to back up".

## Decisions on the Restore window's other folder (T-117)

168. **Making clear that the other folder is only a suggestion (T-117).** While T-115 was built, the user found that "Put them in this folder:" with a suggested folder and a button "Choose…" next to it reads as if the button were for choosing the suggested folder. It isn't clear that the folder is only a suggestion, nor that the button picks a folder of one's own.
    - **Decided (2026-11-19):** the radio button says "Put them in another folder:", and the button "Choose another folder…" (German „Anderen Ordner auswählen…“, Danish »Vælg en anden mappe…«).
    - **Decided (2026-11-19):** a grey line below the folder, in line with the radio button's label, says "This is a suggestion: a new folder that Babawus makes when it restores. To pick a folder yourself, click “Choose another folder…”.", and "You chose this folder yourself." once a folder has been chosen with the button.

## Decisions on where Babawus is developed (1.2.0)

169. **Developing on the host instead of the Mint VM.** Until now Babawus was developed, built and tested on the Linux Mint VM, because Mint was the only target. With 1.2.0 adding Ubuntu, Debian and Fedora, the VMs become test machines.
    - **Decided (2026-11-19):** general development moves to the host, the computer that runs the VMs, which runs Ubuntu 24.04 or newer with GNOME. The VMs, the Mint one included, are used only for tests that need a real stick or desktop, and for release checklists.
    - **Decided (2026-11-19):** the host builds and tests Babawus in a podman container for each supported distribution, the same as CI does on GitHub, so that a failure on one distribution can be found without waiting for GitHub.
    - **Decided (2026-11-19):** 1.2.0 has two interim versions. 1.2.0-alpha.1 makes Babawus build, test and package on every distribution: a container for each in CI and on the host, an `.rpm` for Fedora, and Fedora's `wheel` group counting as administrator. 1.2.0-alpha.2 adds the GNOME parts: under Advanced, Babawus can add the reminder at login to `~/.config/autostart/`, and the user guide covers GNOME. Then the release checklist runs on a VM for each distribution.
    - **Decided (2026-11-19):** one `.deb`, built on Ubuntu 24.04, the oldest of the distributions, for Linux Mint 22, Ubuntu 24.04 and 26.04 and Debian stable, as today. Fedora gets one `.rpm`.
    - **Decided (2026-11-19):** on the distributions with GNOME, the release checklist runs on Wayland, as users get it. Claude can't click or take screenshots there, so the user does the steps in the window, and Claude prepares and checks the rest over SSH: installing, files, sticks and the log. On Mint, Claude drives the window as before.
    - **Decided (2026-11-19, T-118):** the host has no passwordless `sudo` and no polkit rule for udisks2, because it is a computer that matters. On the host Claude runs `cargo test`, clippy and the containers. The tests on real file systems (`cargo test -- --include-ignored`) run in CI and, when needed, on the Mint VM over SSH.
    - **Decided (2026-11-19, T-118):** Rust is installed on the host with rustup in the user's home, as on the VM and in CI, with `cargo-deb` from `cargo install`.
    - **Decided (2026-11-19, T-118):** T-118 sets up the host and its SSH connection to the Mint VM. The Ubuntu, Debian and Fedora VMs for the 1.2.0 checklists are made in a task of their own, T-124, before the checklists run.
    - **Decided (2026-11-24, T-119):** the containers use pinned image tags: `ubuntu:24.04`, `ubuntu:26.04`, `debian:13` and `fedora:45`, the newest Fedora released. A new Debian or Fedora is taken up deliberately, in a task of its own, so that CI never starts failing without a change in Babawus.
    - **Decided (2026-11-24, T-119):** CI builds the same Containerfiles as the script on the host, with podman on the runner, so that each distribution's packages are listed in one place, and a pass on the host means a pass in CI.
    - **Decided (2026-11-24, T-119):** CI has no Ubuntu 24.04 container job, because the existing job already runs on an Ubuntu 24.04 runner and does more: formatting, the Windows check and the tests on real file systems. The 24.04 container is kept for the script on the host.
    - **Decided (2026-11-24, T-119):** the containers install Rust with rustup, stable, as on the host and in CI, so that only the distribution's libraries differ. Debian 13's own Rust, 1.85, is likely too old for Babawus's dependencies.
    - **Decided (2026-11-24, T-121):** the `.rpm` is built with `cargo-generate-rpm`, from settings in `crates/babawus/Cargo.toml` next to `cargo-deb`'s, with the same files and dependencies, in the Fedora 45 container.
    - **Decided (2026-11-24, T-121):** CI's Fedora 45 job also builds the `.rpm`, installs it with dnf in a clean Fedora 45 image, and checks that `ldd` finds every library, so that a broken dependency shows on the pull request that causes it.
    - **Decided (2026-11-24, T-122):** the `.deb` built in the Ubuntu 24.04 container is installed with apt in clean images of Ubuntu 24.04, Ubuntu 26.04 and Debian 13. Ubuntu 24.04 is included because Mint 22 is built on it.
    - **Decided (2026-11-24, T-122):** CI checks the `.deb` on every pull request in a job of its own, "package (deb)", which runs the same script as the host, because no other CI job has an Ubuntu 24.04 container.
    - **Decided (2026-11-25, T-123):** an interim version such as 1.2.0-alpha.1 is numbered `1.2.0~alpha.1` in both packages, because neither format allows a `-` in a version, and `~` sorts it before 1.2.0. cargo-deb does this on its own; `containers/package.sh` gives the `.rpm` its version.

## Decisions on the test set-up for all platforms (1.2.0 and later)

170. **The development, test and release set-up for all platforms.** The research paper "Cross-platform VM test setup" (2026-11-24) proposes KVM/QEMU under libvirt in place of VirtualBox, with every guest driven from the host the same way: libvirt for snapshots, screenshots and plugging in sticks, VNC for mouse and keyboard, and SSH for commands. The questions were how much of it Babawus takes up, and when. The tasks are T-124 to T-129.
    - **Not decided (2026-11-24):** the UI toolkit on Windows stays open, as ReleasePlanning.md has it. The paper takes GTK 4, built with gvsbuild and MSVC, as settled; its parts on gvsbuild and AccessKit apply only if GTK 4 is chosen.
    - **Decided (2026-11-24):** Claude does the steps in the window on every guest, the GNOME ones on Wayland included, because clicks and screenshots made below the guest work there too. The user does only what needs hands, such as pulling out a real stick, and types passwords. This replaces issue 169's decision that the user clicks on the Wayland guests. It depends on the driver working as the paper describes, which is proved on the first guest before it is relied on.
    - **Decided (2026-11-24):** the window is tested by the release checklist, driven by Claude, plus a small automated smoke test that runs on every guest without Claude: install the package, start Babawus, plug in an emulated stick, check that it shows up, and run the tests on real file systems. There is no automated suite for the window and no accessibility helper in the guests, because the screen logic is already tested in `babawus-core`. A suite can be added later on the same driver.
    - **Decided (2026-11-24):** the VMs move from VirtualBox to libvirt before the checklists of 1.2.0, in place of T-124 as it is written now. The four new VMs are made in libvirt from the start, and the Mint VM moves over too. T-119 to T-123 come first and are unchanged. The driver is proved on one guest first, so that a delay shows early.
    - **Decided (2026-11-24):** macOS is not planned. The set-up is designed for Linux and Windows guests only.
    - **Decided (2026-11-24):** the VMs run in libvirt's user session (`qemu:///session`), not the system one, so that nothing about them runs as root and the user needs no membership of the `libvirt` group, which is close to root on a computer that matters (issue 169). The user is already in the `kvm` group. What the user session can't do as easily is checked on the first guest (T-126): the network is QEMU's own, with a forwarded port for SSH, and passing a real stick through needs the user to have access to its device, likely through one udev rule.
    - **Decided (2026-11-24):** the research paper and its `research/` folder are not kept in the repository. Babawus gets its own description of the set-up, as a document in the project (T-125).
    - **Decided (2026-11-24):** the guests are installed by hand first and described in DevEnvSetup.md. Building them from scripts (Packer or similar), an automated test suite for the window and accessible names for its widgets are ideas for later, in ReleasePlanning.md.
    - **Decided (2026-11-25, T-125):** Babawus's description of the set-up is `TestSetup.md`, at the top of the repository beside DevEnvSetup.md. TestSetup.md explains the design and how the parts fit together; DevEnvSetup.md stays the steps for setting up each machine.
    - **Decided (2026-11-25, T-125):** it describes the whole set-up as planned, and marks each part that has not been tried yet with the task that proves it, such as "not tried yet (T-126)". A mark goes when its task makes the part work.
    - **Decided (2026-11-25, T-125):** it carries only Babawus's own choices and their reasons, with the decisions of this issue, and not the alternatives the research paper weighed, its Windows tooling or macOS.
    - **Decided (2026-11-25, T-126):** the driver is written in Python, with only the standard library and the distribution's `python3-libvirt`, and nothing from PyPI.
    - **Decided (2026-11-25, T-126):** clicks and keys go to QEMU through libvirt (`input-send-event`), below the guest as VNC would be, with nothing more to install. The driver then has two channels, libvirt and SSH. Each guest keeps its VNC graphics, so that the user can watch it in virt-manager.
    - **Decided (2026-11-25, T-126):** the driver and the guests' libvirt definitions live in `vms/` in the repository. Disk images stay out of it.
    - **Decided (2026-11-25, T-126):** the guests' disks and the stick images are kept where libvirt's user session puts them, in `~/.local/share/libvirt/images/`.
    - **Found (2026-11-25, T-126):** passt, libvirt's network for the user session, can't be used on Ubuntu 26.04. Its AppArmor profile doesn't let libvirt or the user send it signals, so it outlives its guest and keeps the forwarded port until root stops it, and the guest got no DHCP answer from it. The guests use QEMU's own network (slirp) instead, which reaches the internet through the host, and the driver forwards the SSH port through QEMU's monitor each time it starts a guest, since libvirt forwards ports only for passt. This is still QEMU's own network, as decided above.
    - **Found (2026-11-25, T-126):** the guests use BIOS, not UEFI, because libvirt can't take an internal snapshot of a guest with UEFI firmware, and an internal snapshot of the running guest lets a revert return to a desktop that is logged in. Windows 11, which needs UEFI, will need external snapshots when its time comes.
    - **Decided (2026-11-25, T-126):** the user removed VirtualBox and its Linux Mint VM from the host on 2026-11-25. Whether VirtualBox and KVM can run at the same time no longer matters, and T-127 installs Mint anew in libvirt rather than converting the old disk.
    - **Decided (2026-11-25, T-126):** the test user in each guest, `tester`, has passwordless `sudo`, as on the Mint VM, so that the smoke test can install the package and run the tests on real file systems without anyone typing a password. The guest is a throwaway machine on the host's private network, and the host is untouched. The updates are installed before the `clean` snapshot is taken.
    - **Decided (2026-11-25, T-126):** a real stick is passed through by a udev rule on the host, `vms/70-babawus-usb-storage.rules`, which gives the user logged in at the computer access to every USB storage device for as long as they are logged in (`uaccess`), so that QEMU, running as that user, can open it. It covers all USB storage rather than a list of test sticks, so that a new test stick needs no change.
    - **Decided (2026-11-25, T-127):** the Mint guest is Linux Mint 22.3 with Cinnamon, as the old VM was, made as the Ubuntu one with SSH and VNC on the next ports (2602, 5962). In every guest the screen never blanks, locks or sleeps, and the file manager opens no window for a stick, which on the old VM could keep a stick busy. With the VirtualBox VM gone, DevEnvSetup.md keeps only its discoveries.
    - **Decided (2026-11-25, T-124):** the guests for Ubuntu 24.04, Debian 13 and Fedora 45 are the newest releases of each on 2026-11-25 (24.04.5, 13.8, Fedora 45 Workstation), with GNOME on Wayland as each ships it, in American English with the Europe/Copenhagen time zone, as the others. Babawus picks its language from the system, so every guest starts in English. Ubuntu 24.04 is kept from upgrading itself to 26.04 (`Prompt=never`), since it exists to test 24.04.
    - **Decided (2026-11-26, T-128):** the smoke test checks that Babawus shows the emulated stick by asking Babawus itself, not by comparing screenshots: started with `--debug=sticks`, the window prints the label of each stick it lists to standard error each time the list changes, and the smoke test reads that from the guest's journal. It also saves a screenshot for a person to look at. This proves that the window's own code saw the stick, the same way on every desktop.
    - **Decided (2026-11-26, T-128):** test and debug output is turned on by one option, `--debug=<topics>`, a comma-separated list such as `--debug=sticks`, so that more topics can be added later without more options. An unknown topic is reported on standard error and ignored. Like `--checklastbackup`, it is taken out before GTK sees the arguments. It is not in the Help or the README, since it is for testing; TestSetup.md describes it.
    - **Decided (2026-11-26, T-128):** the polkit rule that lets `tester` use udisks2 from SSH, and the tools the tests on real file systems need, are installed by the smoke test on each run, after Babawus is installed and the stick is checked, and are not part of the `clean` snapshot. The clean guest stays as a user's computer is, so that the release checklist runs with no rights a user wouldn't have, and a dependency missing from a package isn't hidden by a tool installed for the tests.
    - **Decided (2026-11-26, T-128):** run on several guests, the smoke test does them one after another, and leaves each running as the test left it, for a look afterwards; the next run reverts it anyway.
    - **Decided (2026-11-26, T-133):** the test set-up was too costly for what it added: five VMs, and on 2026-11-26 a CI run of PR #149 that was cancelled after 30 minutes. Of the `.deb` distributions, only Linux Mint 22.3 and Ubuntu 26.04 keep a VM. Mint is built on Ubuntu 24.04's own archive, so it proves the `.deb` on 24.04's exact libraries, with Cinnamon on X11; Ubuntu 26.04 has the newest libraries, with GNOME on Wayland. The Ubuntu 24.04 VM is dropped, since only GNOME 46 on Wayland is lost with it. The `.deb` is still built in the Ubuntu 24.04 container and installed in clean Ubuntu 24.04 and 26.04 images on every pull request.
    - **Decided (2026-11-26, T-133):** Debian is no longer supported. It loses its VM, its container and its CI job, and the `.deb` is no longer installed on it in CI. This replaces issue 169's list of distributions. The administrator groups stay as they are (issue 108), since Ubuntu's `sudo` group is the same.
    - **Found (2026-11-26, T-133):** the cancelled run spent about 20 minutes in each job that built an Ubuntu container image, downloading packages from a slow Ubuntu mirror; the Debian and Fedora jobs took 1 to 3 minutes. The runner's own apt already had a short timeout and retries for this, the containers' apt didn't. **Decided:** the containers' apt gets the same timeout and retries, and in CI the Ubuntu images use the runner's own mirror (`UBUNTU_MIRROR`), so that a slow day on Ubuntu's mirror doesn't stop CI. Also found: the runner's older podman has no `pull --policy`, which `package.sh` used.
    - **Decided (2026-11-26, T-133):** T-133 goes into the pull request of T-128 (#149), so that its CI runs with the fix and the smoke test lands with the three guests that are kept.
    - **Decided (2026-11-26, T-129):** GitHub builds a release's packages in CI, which already builds the `.deb` and the `.rpm` on every run: it now keeps them, with a `SHA256SUMS` file, as the run's artifact `packages`. There is no separate release workflow. For a release, the smoke test and the checklist run on the artifact of main's commit, and only then is that commit tagged and the same files, `SHA256SUMS` included, attached to the GitHub release. The tag still comes after the checklist, as before, and interim versions, which get no GitHub release, need nothing new.
    - **Decided (2026-11-26, T-129):** the artifact is kept for 90 days for a push to main, and for 7 days for a pull request, so that a pull request's packages can be tried on a VM before it is merged.
    - **Decided (2026-11-26, T-134):** CI keeps only the newest packages of each branch. Each run made three artifacts of about 3.6 MB together, and main's `packages` were kept for 90 days per merge, which at the pace of 2026-11-26 would have grown to more than a gigabyte, though GitHub doesn't bill a public repository for it. The `packages` job now deletes its run's two hand-off artifacts as soon as it has kept both packages, and the `packages` of older runs on the same branch, older by run ID, so that a slow older run can never delete a newer one's. That needs `actions: write` for that job only. A release is fetched from main's newest commit, and `vms/fetch-packages.sh` keeps a local copy that the smoke test, the checklist and the release all use, so a newer run replacing the artifact meanwhile doesn't matter.

## Decisions on Babawus's licence (T-121)

171. **Babawus's licence.** Babawus had none: no LICENSE file, and none in Cargo.toml. An `.rpm` must name one, unlike a `.deb`. Nothing Babawus uses forces one on it: the 72 crates compiled into it are MIT, Apache-2.0 or both; GTK 4, GLib, Pango and cairo are LGPL system libraries, linked dynamically and installed by the distribution; and udisks2, exfatprogs, e2fsprogs and acl are GPL programs that Babawus uses through D-Bus or not at all, as separate works.
    - **Decided (2026-11-24):** Babawus is under the MIT licence, "Copyright (c) 2026 Steen Kroeyer", in a LICENSE file at the top of the repository, named in Cargo.toml, and installed with both packages.
    - **Decided (2026-11-24):** the MIT and Apache licences of the crates ask for their notices to go with the binary, which neither package does yet. Before 1.2.0 is released, a file of third-party licences is generated and installed with both packages (T-130).
    - **Decided (2026-11-25):** the file is made with `cargo-about`, which also refuses a licence that is not on the accepted list in `about.toml` (T-130).
    - **Decided (2026-11-25):** it is generated each time a package is built, in the container by `containers/package.sh`, so that it always matches Cargo.lock; it is not kept in the repository (T-130).
    - **Decided (2026-11-25):** it is one plain-text file, `THIRD-PARTY-LICENSES`, each licence text once with the crates under it (T-130).
    - **Decided (2026-11-25):** the `.deb` installs it in `/usr/share/doc/babawus/`, and the `.rpm` in `/usr/share/licenses/babawus/`, beside Babawus's own LICENSE, as each distribution does (T-130).

## Decisions on tidying the repository (T-131)

172. **What happens to obsolete files, and where the project's own documents live.** The user asked to delete `ui-review/`, `research/` and two unused PNG logos in `assets/`, and to move the documents that manage the project into a folder of their own, `projectmgt/`: Concept.md, Issues-Resolved.md, Issues-Unsettled.md, ReleaseChecklist.md, ReleasePlanning.md, Requirements.md, Tasks-Done.md and Tasks-Open.md. README.md, UserGuide.md, DevEnvSetup.md and AddingALanguage.md stay at the top.
    - **Decided (2026-11-25):** the references to `ui-review/UiReview.md`, in code comments and in these documents, name the commit that still has it, ccbfb96, so that the reasons they point to stay findable.
    - **Decided (2026-11-25):** code comments keep naming the documents without their folder, as in "See "Platform layer" in Requirements.md", the same way issues and tasks are referred to. Links in Markdown files follow the move.

## Decisions on the windows' size (T-132)

173. **The windows' default height.** The main window opens 768 high, title bar included (issue 118), which on the test VMs' 1280 × 800 screens runs from GNOME's top bar to the bottom edge, and past Mint's bottom panel, so screenshots of it are cut off. Help and Restore open 700 high, which is tight on Mint. Since a stick's buttons wrap onto centred lines (issue 165), the main window needs much less height, as long as no more than two or three sticks are plugged in at a time. Raised by the user while the smoke test was made (T-128).
    - **Decided (2026-11-26):** the main window opens at 700 × 680, and Help and Restore 640 high, title bar included, so that every window fits on an 800-high screen with a top bar or a bottom panel. This replaces the 768 of issue 118. 600 was decided first, but on the guest "Prepare a stick" then hid its erase warning and the "I understand" box that "Erase and format" waits for, 73 px below the fold; 680 is just enough for it, so no page needs scrolling at the size Babawus opens with, as issue 118 wanted.
    - **Decided (2026-11-26):** it is a task and pull request of its own, T-132, apart from the smoke test.

## Decisions on 1.2.0-alpha.2, GNOME (T-136 to T-140)

174. **What 1.2.0-alpha.2 holds, and how the reminder at login is set up on GNOME.** GNOME has no "Startup Applications", where the user guide says to add `babawus --checklastbackup` (issue 137), and shows no icons on the desktop. ReleasePlanning.md planned that Babawus can add the reminder itself, in `~/.config/autostart/`, which every desktop reads. The user also asked that the README say which platforms are supported and how and where the packages were tested, and that every release keep the README and the release message up to date on that.
    - **Decided (2026-11-26):** alpha.2 is five tasks, each with a pull request of its own: T-136, the reminder switch; T-137, the user guide for GNOME and Fedora; T-138, what differs per distribution in ReleaseChecklist.md; T-139, the README's platforms and testing, the Document map sorted by who a document is for (Everyone, Users, Translators, Testers, Developers), and a fixed step in the release procedure that brings the README's platforms up to date and puts the same, with how and where the packages were tested, into the release message; T-140, the version 1.2.0-alpha.2 and its tag.
    - **Decided (2026-11-26):** the switch is a tick item "Remind me at login" in the menu, between Advanced and Help, shown only while Advanced is on, since it covers the account on this computer, not a stick. The number of days stays in each stick's profile.
    - **Decided (2026-11-26):** any entry in `~/.config/autostart/` that runs `babawus --checklastbackup` counts as the reminder being on, whether Babawus or the user made it, for example in Mint's "Startup Applications", which writes there too. Turning it off removes Babawus's own entry and turns off any other with `X-GNOME-Autostart-enabled=false`, as the off switch of "Startup Applications" does, which then shows it as off; GNOME and Cinnamon both skip such an entry at login. Turning the reminder on again switches such an entry back on, rather than adding a second one. So the user never gets two reminders, and nothing of theirs is deleted.
    - **Found (2026-11-26, T-136):** `Hidden=true`, which the first version of the decision above named, is how Mint's "Startup Applications" removes an entry: it leaves it out of its list altogether (`cs_startup.py` in Cinnamon). Its switch uses `X-GNOME-Autostart-enabled` instead, so the decision was changed to that, with the user's agreement.
    - **Decided (2026-11-26):** the user guide gives Babawus's switch as the way on every desktop, and keeps the desktop's own way, "Startup Applications", as an alternative in a short paragraph (T-137).
    - **Decided (2026-11-26, T-138):** the release checklist is run in full on every guest, Linux Mint 22.3, Ubuntu 26.04 and Fedora 45, each run recorded in an issue of its own. What differs per distribution, such as how the package is installed and where sticks are mounted, is in a table at the top that the steps refer to.
    - **Found (2026-11-26, T-138):** installing as a user would differs. On Mint a double-clicked `.deb` opens Captain, and on Ubuntu 26.04 App Center, with an "Install" button, a "Potentially unsafe" warning for a package from outside it, and "License: unknown". On Fedora 45, GNOME Software can't open a local `.rpm` at all, "Unable to Show App Details", not even one of Fedora's own (`tree`), so a Fedora user installs Babawus in a terminal with `sudo dnf install`. The README says so (T-139).
    - **Decided (2026-11-26, T-139):** every release keeps the README and the release message up to date on the supported platforms. The README's "Supported platforms" is brought up to date in the pull request that raises the version, before the packages are built and tested, because the tag goes on the very commit whose packages were tested, and a change after the checklist would land on a later one. The release message always has "Supported platforms", "How these files were tested", with the CI run, the smoke test and a link to each distribution's checklist issue, and "Checking the download". A distribution the checklist was not run on is not listed as supported. The steps are in "A release, step by step" in TestSetup.md, and the last box of ReleaseChecklist.md checks them.

## Decisions on AppStream metadata (T-141)

175. **What the packages tell software centres about Babawus.** On Ubuntu 26.04, App Center shows a double-clicked `.deb` as "babawus", "Unknown publisher", "License: unknown" and a blank icon (issue 174). T-141 was to fix that with AppStream metadata, `io.github.ziggymax.Babawus.metainfo.xml` in `/usr/share/metainfo/`.
    - **Found (2026-11-26, T-141):** App Center doesn't read the metainfo in a local `.deb`. With a test package that had it, the page before installing was unchanged: name, publisher, licence and icon come from PackageKit, which gives the licence of any local `.deb` as unknown, and the description from the package's own control fields. Nor does App Center list the installed Babawus under "Installed apps". Fedora 45's GNOME Software, which can't open a local `.rpm` (issue 174), does read the metainfo of the installed Babawus: its page then shows the developer, the description, "released under the MIT license", the project website and the age rating.
    - **Decided (2026-11-26):** both packages get the metainfo, for GNOME Software, and the `.deb` a `Homepage` and the `.rpm` a `URL`, the project's GitHub page. That App Center can't show the licence or icon of a local `.deb` is recorded here, and the release checklist expects what it does show.
    - **Decided (2026-11-26):** the metainfo names one screenshot, the README's `assets/screenshot-main.png` on GitHub's main branch, so that it follows the README's. GNOME Software fetches it over the network.
    - **Decided (2026-11-26):** the summary and description are in English only, like the `.deb`'s description and the `.rpm`'s summary.
    - **Decided (2026-11-26):** the metainfo lists Babawus's releases from 1.2.0 on, each with its version and date. The pull request that raises the version to a release adds its entry, as a fixed step in "A release, step by step" in TestSetup.md, and a test checks that a release version has its entry. Interim versions, such as 1.2.0-alpha.2, get none.

## Decisions on releasing 1.2.0 (T-142 to T-146)

176. **How 1.2.0 is released.** The first release made as "A release, step by step" in TestSetup.md says, on the packages CI built, with the smoke test and the release checklist on three guests.
    - **Decided (2026-11-26):** the release is five tasks, as 1.1.1's were: T-142 raises the version, and in the same pull request brings the README's "Supported platforms" up to date and adds the metainfo's first release; T-143 to T-145 run the smoke test and the checklist, one issue per distribution; T-146 tags T-142's commit and makes the GitHub release.
    - **Decided (2026-11-26):** the metainfo gives 1.2.0's date as 2026-11-26, the day the release is planned for. The tagged commit carries it, so it isn't changed afterwards.
    - **Decided (2026-11-26):** the README's note "Until 1.2.0 is released, the latest release, 1.1.1, runs on Linux Mint 22.x only" goes in T-142, since the tagged commit is the one the README is read from.
    - **Found (2026-11-26, T-143):** on the Linux Mint checklist, "Start backup" twice seemed to do nothing after a stick was pulled out and plugged back in. It was the test driver's doing, not Babawus's: the row's tooltip had opened over the button, and `vms/driver.py` pressed at once, so the press went to the tooltip (recorded in the checklist issue, #162). Nothing to fix.

## Decisions on a stick full of older versions (T-147)

177. **Lowering "Older versions to keep" doesn't free room for a file that doesn't fit.** Found on the Linux Mint checklist for 1.2.0 (T-143, #162): stick A had filled up with older versions of a 2 GB test file, and the next backup said "The stick is full. #14". Help #14 says first to keep fewer older versions under Advanced, but after lowering N from 10 to 2 the next backup removed none and stopped the same way. A file's older versions beyond N are only removed after its new copy has been written (step 5 of "Handling of file versioning"), and the check that the file fits comes before that, so the file that needs the room never gets it. The backup code is the same as in 1.1.1, so this isn't new in 1.2.0.
    - **Decided (2026-11-26):** it is fixed before 1.2.0 is released, as T-147, with new packages, the smoke test again, and the affected steps of the Mint checklist checked again.
    - **Decided (2026-11-26):** before a changed file is copied, its older versions beyond N are removed, so that lowering N frees room first. This removes only versions that would be removed after the copy anyway, so no copy is lost that the user wanted kept. The extra version the copy adds is removed after it, as before.

## Decisions on the log window's underscores (T-148)

178. **Underscores don't show in the log window on Ubuntu.** Found on the Ubuntu 26.04 checklist for 1.2.0 (T-144, #165): in "Log of …", on every line but the last, `NAME_INVALID_CHARS` reads "NAME INVALID CHARS". The monospace font there, DejaVu Sans Mono, draws its underscore just below the line, and the next line's background, the shading or the highlight, is painted over it. On Linux Mint, whose monospace font differs, they show.
    - **Decided (2026-11-26):** it doesn't hold up 1.2.0, since it is only how an Advanced window shows the log, and the log file is right. It is fixed in 1.2.1 (T-148), and the 1.2.0 release notes name it as a known issue.
    - **Found (2026-11-27, T-145, #166):** Fedora 45 isn't affected: its monospace font, Noto Sans Mono, shows the underscores on every line. So the known issue is Ubuntu's.
    - **Fixed (2026-11-27, T-148):** each line of the log window has 2 pixels of room below it, inside its own background, so that the next line's shading or highlight starts below the underscore. Checked on all three guests with the log of each one's 1.2.0 checklist stick: the underscores show on every line, shaded, highlighted or plain.

## Decisions on updating on Ubuntu (T-146)

179. **App Center can't update Babawus.** Found on the Ubuntu 26.04 checklist for 1.2.0 (T-144, #165): with 1.2.0 installed, a double-clicked 1.2.1 `.deb` opens App Center showing version 1.2.1-1 but a greyed-out "Installed" button, and no way to update. It only checks that a package of that name is installed. The README said to install a newer version "the same way". `sudo apt install ./babawus_<version>-1_amd64.deb` in a terminal updates it, keeping the language, the sticks and a language file added by hand.
    - **Decided (2026-11-26):** the README, the user guide and the release checklist say that on Ubuntu an update is installed in a terminal with `sudo apt install ./…deb`, as Fedora's is with `dnf`; changed in the release's pull request (T-146). The checklist's Updating step on Ubuntu 26.04 was done that way.
    - **Decided (2026-11-27):** the change goes in T-149's pull request instead, which sets 1.2.0's release date (issue 180), so that the commit that is tagged carries it.

## Decisions on the release date in the metainfo (T-149)

180. **The metainfo gives 1.2.0 a release date before the release.** The version's pull request (T-142, #161) put `<release version="1.2.0" date="2026-11-26"/>` into the AppStream metadata, as step 1 of "A release, step by step" in TestSetup.md said: "the day it is released". That is a guess made before the smoke test and the checklists, and 1.2.0 wasn't released on 2026-11-26, since the Fedora checklist (T-145) was still to run. The date is built into the tested packages of 0e14136, and GNOME Software shows it as the release date, so correcting it needs a new commit, whose packages haven't been through the checklists.
    - **Decided (2026-11-27):** once the checklists have passed and the release day is known, a last pull request sets the real date (T-149). Its packages get the smoke test on every guest, and that commit is tagged and released. The checklists run on the earlier commit still count, since only the date in the metainfo differs; the release notes name both commits. For 1.2.0, the same pull request carries issue 179's changes to the README, the user guide and the release checklist, which change no package.
    - **Decided (2026-11-27):** every release is made this way from now on. The version's pull request adds the entry with the planned day, and the last pull request sets the real one; TestSetup.md says so.

## Decisions on the computer lock on Fedora (T-150)

181. **The lock for one Babawus per computer can't be taken on Fedora.** Found on the Fedora 45 checklist for 1.2.0 (T-145, #166): every start prints "Babawus could not take the lock in /run/lock/babawus.lock: Permission denied (os error 13)". On Fedora 45, `/run/lock` is `0755 root:root`, from systemd's `legacy.conf`, where Linux Mint and Ubuntu have `1777`, so no user can create the file. Babawus opens anyway, as issue 58 decided; a second start by the same user still finds the first through the session bus, and each stick keeps its own lock, so nothing on a stick is at risk. What is lost on Fedora is the message "Babawus is already open for <user> on this computer." for a second user, and two users can have Babawus open at once. No step of the release checklist covers that.
    - **Decided (2026-11-27):** it doesn't hold up 1.2.0. It is fixed in 1.2.1 (T-150), with a lock every user can create on every distribution, and the 1.2.0 release notes name it as a known issue.
    - **Decided (2026-11-27):** the lock moves to `/dev/shm/babawus.lock` on every distribution. `/dev/shm` is open to every user (mode 1777) on Linux Mint, Ubuntu and Fedora alike, lives in memory and is emptied at boot, as `/run/lock` is, and systemd doesn't clean it by age, as it may `/tmp`, which could split the lock of a Babawus left open for days. The lock works as before: `flock`, with the user name in the file, opened before it is created because of `fs.protected_regular`. A package rule making a folder in `/run/lock`, and an abstract socket instead of a file, were weighed and not chosen: the first needs more packaging, the second new code on both sides.
    - **Found (2026-11-27, T-150):** logind removes a user's files in `/dev/shm` when their last session ends (`RemoveIPC=yes`, systemd's default, and Ubuntu 26.04's). If the user whose Babawus made the lock file logs out while another user's Babawus is open on it, the file goes, and a further start makes a new one and opens a second window instead of the message.
    - **Decided (2026-11-27):** this is accepted and written down in Requirements.md: it is rare, and only loses the message, since each medium has a lock of its own (issue 58). A Babawus that checks now and then that its lock file is still there, and moving the lock to `/var/tmp`, whose files systemd removes after 30 days unused, were weighed and not chosen.
    - **Fixed (2026-11-27, T-150):** the lock is `/dev/shm/babawus.lock`. Checked on Linux Mint 22.3, Ubuntu 26.04 and Fedora 45 with the packages built from the branch: Babawus makes the file `-rw-rw-rw-` and holds it while it is open, a second user can't take it until it is closed, and Fedora no longer reports that the lock can't be taken. On Mint, a second user's start showed "Babawus is already open for tester on this computer." and no second window. The release checklist gains that step for every distribution.

## Decisions on release 1.2.1

182. **What 1.2.1 holds, and how it is released.** 1.2.0 has two known issues, the log window's hidden underscores on Ubuntu (issue 178) and the computer lock on Fedora (issue 181), and the Fedora checklist (#166) noted that "Prepare a stick" can be taller than the screen (issue 183).
    - **Decided (2026-11-27):** 1.2.1 fixes all three, T-148, T-150 and T-151, with no interim version.
    - **Decided (2026-11-27):** it is released as 1.2.0 was ("A release, step by step" in TestSetup.md): the version, then the smoke test and the whole release checklist on Linux Mint 22.3, Ubuntu 26.04 and Fedora 45, each in an issue of its own, then the release date and the smoke test on that commit's packages, then the tag and the GitHub release. The checklist gains a step for a second user starting Babawus while it is open, in T-150.

183. **"Prepare a stick" can be taller than the screen.** Found on the Fedora 45 checklist for 1.2.0 (T-145, #166): as a standard account, with "Only an administrator can choose Ext4, …" below Ext4, the page was taller than the window at its opening size on the 1280 × 800 screen, and the box "I understand that everything on this stick will be erased" scrolled out of sight, so that it had to be reached with Tab or by scrolling. T-132 had made the page fit at 680 high without that message.
    - **Decided (2026-11-27):** fixed in 1.2.1 (T-151): the page fits at the window's opening size with the Ext4 message showing, checked on all three guests.
    - **Decided (2026-11-28):** the page is tightened, and the window keeps opening at 700 × 680, so that it also fits a laptop's 1366 × 768 screen: the field for the stick's name goes beside its heading instead of below it, and the page's top margin is smaller. Opening the window taller, and shortening the message to one line, were weighed and not chosen: the first runs under the panel on a 768-high screen again (issue 173), the second saves too little and a translation may still wrap.
    - **Decided (2026-11-28):** the test VMs keep their 1280 × 800 screens, which the user had thought of raising to 1440 × 900. The small screen is what found this, and it stands in for 768-high laptops; a bigger one would hide the next page that grows too tall.
    - **Found (2026-11-28, T-151):** measured on Fedora 45 with 1.2.0 as an account that is no administrator. With one blank stick the page fits, with 24 px to spare. It is 47 px too tall with the checklist's two sticks plugged in, which adds a second row to the list of drives, and a warning of three lines ("BACKUP-A (exFAT), with Babawus backups"). The tightening above saves 47 px, so nothing would be to spare, and the German texts are three or four lines longer than the English.
    - **Decided (2026-11-28):** on the user's proposal, "Prepare a stick" no longer lists the drives. The stick is selected on the main page before "Prepare…" is pressed, as for everything else done with a stick, and the page names it at the top, highlighted, with what is on it. That saves the list's height, and a stick can no longer be selected on the main page and another prepared by mistake. To choose another stick, the user goes back. The tightening above stays, for the longer languages.
    - **Decided (2026-11-28):** so that a blank or unmounted stick can be selected, the main page lists every drive Babawus may format, also one it can't use yet, such as "No file system" or "BACKUP-B (Ext4), not mounted", marked as not usable yet and offering only "Prepare…", while Advanced is on. Taking the single such drive from the empty page, and keeping the list of drives for that case only, were weighed and not chosen: the first can't reach a blank stick beside a prepared one, the second keeps two ways of choosing.
    - **Decided (2026-11-28):** this is still T-151, reworded, and part of 1.2.1, whose whole checklist on the three guests tests it before the release (issue 182). Fixing the box above the buttons in 1.2.1 and redesigning later was weighed and not chosen.
    - **Fixed (2026-11-28, T-151):** as decided. A stick that can't be used yet is named in the list by the first name its file systems have, or else its size, such as "2.1 GB", which the user chose over its maker and model, since the list cut those short; it shows "The stick isn't opened" or "Not a backup medium", and is selected already when it is the only row. "Prepare…" on the empty page is gone, since such a stick now has a row. If the stick is pulled out while "Prepare a stick" is open, message #39 says so, reworded to "This stick is no longer plugged in, or Babawus may no longer format it."; its number stays. What is on the stick is now told in the new language when the language is changed on the page, which 1.2.0 didn't do. Checked on Linux Mint 22.3, Ubuntu 26.04 and Fedora 45 with the packages built from the branch, at 1280 × 800. As an account without the administrator's groups, with the 1.2.0 checklist's two sticks plugged in and the three-line warning, the page fits in English and German on each, and in Danish on Fedora, with 28 px or more to spare where 1.2.0 was 47 px too tall. As the test user, a blank stick was selected in the list, prepared with exFAT and came back selected as BACKUP-B, on each. Babawus was started without the groups from an SSH session for the first check, where polkit refuses to format, so formatting as an account that is no administrator is left to the release checklist.

## Decisions on the way of working

184. **The way of working was written down only in Claude's notes.** A look at the project as a whole (2026-11-27) found that the rules each task follows, such as branching, recording decisions before building, checking on every guest and asking before each pull request, lived in Claude's memory on the host, outside the repository: not reviewed, not versioned, and gone with a new computer.
    - **Decided (2026-11-27):** they go into `CLAUDE.md` at the top of the repository (T-158), which Claude Code reads at the start of every session. It says how the work is done and points to the other documents rather than repeating them. Claude's notes keep only what belongs to the host, such as how the guests are reached.

185. **Each pull request carried bookkeeping that the repository already holds.** The same look at the project (2026-11-27) found that 146 of 156 commits changed the project's documents. Each pull request moved its task to Tasks-Done.md with a link to itself, so that its number had to be predicted before it existed, and raised "the next free number" in Tasks-Open.md or Issues-Unsettled.md by hand, a line that two open branches would both change. The squash commits' titles already name their tasks and pull requests.
    - **Decided (2026-11-27):** Tasks-Done.md stays, and a finished task still moves there word for word, but from T-159 on without a link to its pull request. The pull request's title names each task it finishes, written out one by one, so that `git log --grep "T-120\b"` finds it. The links up to T-158 stay. Generating the file from the commits, and retiring it, were weighed and not chosen: both would lose the readable list, and the first also the notes some tasks carry on what they found.
    - **Decided (2026-11-27):** the next free task and issue numbers are no longer written down. They are the highest number in the files plus one, by the commands in `CLAUDE.md`, run on a fresh `origin/main`. What is lost is the conflict that showed when two branches took the same number, so a branch made while another is unmerged counts that one's numbers too.

186. **Each pull request was approved twice.** The same look at the project (2026-11-27) found that the user said yes to each pull request in chat, and then merged it by hand, half of them within 4 minutes of opening, as an administrator past a rule asking for a review that nobody else could give. CI was not among the rule's conditions, so nothing but habit kept a red pull request out of main.
    - **Decided (2026-11-27):** the user's yes in chat is the one approval. Claude then opens the pull request and sets it to merge by itself, squashed, once CI has passed (T-160). Claude merges in no other way. If CI fails, Claude turns the auto-merge off before anything else, says what failed, and asks before pushing a fix, so that nothing merges that the user hasn't said yes to.
    - **Decided (2026-11-27):** on GitHub, the repository allows auto-merge and deletes a branch once it is merged, and the rule for `main` asks for a pull request and for CI's five jobs (`check`, `check (ubuntu-26.04)`, `check (fedora-45)`, `package (deb)`, `packages`) to pass, without an approving review and without the branch having to be up to date. The user sets these, since they are the repository's protection.

## More for release 1.2.1 (T-161 to T-163)

187. **Babawus may not be in the menu until the next login.** Found by the user (2026-11-28) on the host, which runs Kubuntu, a desktop Babawus isn't tested on: after the package was installed, "Backup" was not in the desktop's menu until the user had logged out and in again. The user guide only says that "the desktop may need a few seconds before its search finds it".
    - **Decided (2026-11-28):** nothing is changed in Babawus or its packages; there is probably nothing to do about it. The user guide says that on some desktops Babawus only shows up in the menu after logging out and in again (T-161), before 1.2.1 is released.

188. **Help doesn't say what the numbers after the messages are for.** A message that tells of a problem ends with its number, as in "The stick is full. #14", and Help explains each one under that number (issues 151 and 153). Help itself doesn't say so: only the tooltip of its search field mentions that a message's number can be typed there. Raised by the user (2026-11-28).
    - **Decided (2026-11-28):** Help begins with a short notice, perhaps in italics so that it stands out, which says what the numbers are and why they are there, and how to search Help for the number of a message one has seen (T-162), in every language, before 1.2.1 is released.
    - **Decided (2026-11-28):** the notice is one paragraph in italics before "What Babawus does". It says what the numbers are, why they are there (to look a message up, and to name it when asking for help, in any language), and to type the number with its # in the search field, which then shows its entry. The sentence under "Messages" stays. A headed section at the top, and moving the sentence up from "Messages", were weighed and not chosen.
    - **Decided (2026-11-28):** on review, the user shortened the English notice to what the numbers are for and how to search for one, leaving out that they are the same in every language and can be named when asking for help. German and Danish follow it.

189. **In the log window, a highlighted run can't be read on a dark desktop.** Found by the user (2026-11-28) on the host, Kubuntu with a dark theme, with 1.1.1's log of BACKUP-A. Babawus follows the desktop's theme, which is as it should be, so the log's values are drawn in the theme's light text colour. The run that "Show in the log" highlights has a fixed pale yellow background (`#fff1a8`), on which that text is nearly white on yellow. The user's screenshot shows the same for every other run, which is shaded with a fixed light grey (`#f0f0f0`): its values can't be read either. The colours of the words (time, run ID, START, ERROR, END, keys) are fixed too, and were chosen for a light background.
    - **Decided (2026-11-28):** fixed before 1.2.1 is released (T-163): the highlight, and the shading of every other run, can be read on a dark theme as well as on a light one. How, for example backgrounds chosen by the theme's brightness, or mixed from the theme's own colours, is decided in the task. None of the test VMs has a dark theme set, so the check needs one switched on.
    - **Decided (2026-11-28):** the log window has a second set of colours for a dark theme, which Babawus chooses by whether the theme is dark, also when the theme changes while the window is open: a dark shading and a dark amber highlight, and brighter colours for the time, the run ID, START, ERROR, END and the keys, which were chosen for a light background too. Changing only the backgrounds, and backgrounds mixed from the theme's own colours without telling dark from light, were weighed and not chosen.
    - **Decided (2026-11-28):** T-161, T-162 and T-163 go into one pull request, with one check on the three guests.
    - **Found (2026-11-28, T-163):** a test of the contrast of every coloured word on every background showed that the light theme's green END, `#26a269`, has only 2.85:1 on the grey shading, below the 3:1 WCAG asks of large or bold text. It becomes `#1f8a57`, 3.8:1. Every other colour of either set passes, and the values in the theme's own text colour have 4.5:1 or more on every background.
    - **Fixed (2026-11-28, T-163):** as decided. The dark set's shading is `#3d3d45`: the first choice, `#303036`, was barely set off from Mint-Y-Dark's own background, so the runs hardly alternated. Babawus tells a dark theme by the log view's own text colour, and changes set when the desktop's settings change. Checked with the packages built from the branch on Fedora 45 (GNOME's dark style), Linux Mint 22.3 (Mint-Y-Dark-Aqua) and Ubuntu 26.04 (Yaru-dark), and on each by switching back to the light theme with the log window open: every word can be read on the shading and on the highlight in both sets. The theme of each guest was set back afterwards.

## Found while T-161 to T-163 were checked (T-164, T-165)

190. **The log window may not scroll to the highlighted run.** Found on Fedora 45 (2026-11-28), also with main's own build before T-163: "Show in the log" for the second newest run of a log of 33 lines, in a window showing 27, highlighted its lines 26 to 29 but left the window at the top, so that only the first two lines of the run showed, at the bottom edge. Requirements.md says the window scrolls to the run if it isn't in view (issue 135). On Linux Mint and Ubuntu, where the window showed the whole log, there was nothing to scroll.
    - **Options:** fix it in 1.2.1, since it is a small fault in what 1.2.0 promises; or leave it for a later version, since the run is highlighted and one scroll shows it.
    - **Waits:** T-164.
    - **Decided (2026-11-28):** fixed in 1.2.1 (T-164), before its version is raised.
    - **Fixed (2026-11-28, T-164):** the window looked only at the run's first line to tell whether the run was in view. On Fedora that line was just above the bottom edge, so it counted as in view, and the window didn't scroll. It now scrolls unless every line of the run is in view. Checked with the packages built from the branch on Fedora 45, where the run is now shown with every line, and on Linux Mint 22.3 and Ubuntu 26.04, where the whole log fits and the window doesn't move.

191. **On Ubuntu 26.04, Babawus opens light while the dark style is on.** Found on Ubuntu 26.04 (2026-11-28). First written down, wrongly, as Babawus not following GNOME's dark style at all; the user found that it follows along at once when the style is toggled while Babawus is open. Narrowed down the same day: when Babawus is started while "Dark Style" is already on, from the Activities search as a user would or by the test driver, its window is light; toggling the style once while it is open then makes it dark, and it follows from then on. On Fedora 45, Babawus opens dark when the dark style is on. Ubuntu has GTK 4.22, Fedora 4.24, and Babawus doesn't use libadwaita, which is what follows the style in most GNOME apps.
    - **Options:** fix it in 1.2.1, which needs finding out why GTK 4.22 misses the style at startup, and a check on every guest; or leave it for a later version, since one toggle of the style, or a dark GTK theme such as Yaru-dark, makes Babawus dark, and its light look can be read.
    - **Waits:** T-165.
    - **Decided (2026-11-28):** fixed in 1.2.1 (T-165), before its version is raised.
    - **Fixed (2026-11-28, T-165):** GTK 4.22 reports at start that the style is dark (`gtk-interface-color-scheme` is dark), but draws the theme light until the setting changes. When the setting isn't the default at start, Babawus now sets it to the default and at once hands it back to the desktop, which is such a change; it then follows the style as before. GTK before 4.20 has no such setting, and nothing is done there. Checked with the packages built from the branch: started with the dark style on, it opens dark on Ubuntu 26.04 and Fedora 45, and with Mint-Y-Dark-Aqua on Linux Mint 22.3; started with the light style, it opens light on all three; on Ubuntu it still follows the style when it is toggled while Babawus is open.

## Decisions on automating the test VMs (T-166 to T-173)

192. **The test VMs can do more of the work.** Raised by the user (2026-11-28), before 1.2.1's checklists. The guests run in libvirt's user session with no more rights than any other program of the user's, are installed by hand (issue 170), and have one account, `tester`, whose password the user types. The release checklists, driven by Claude through screenshots, take much time and many tokens. The user asked for: a fixed set of accounts with known passwords, so that logging in and out and typing a password can be automated; DevEnvSetup.md to explain how a guest is reset and how a stick is plugged in; the guests updated before release testing, and saved as the new `clean` without Babawus; building the guests to be automated, from fetching the ISO to the stick images; and a way to test release candidates with less time and fewer tokens.
    - **Decided (2026-11-28):** every guest has two accounts, each with a test password kept in the repository, in `vms/accounts.toml`: `tester`, an administrator (`sudo` or `wheel`), as today, and `standard`, without administrator rights, for the checklist's steps as an account that is no administrator. A second administrator, and keeping one account, were weighed and not chosen.
    - **Decided (2026-11-28):** Claude doesn't type passwords into a login screen, a `sudo` prompt or a password dialog, test passwords included. Scripts in `vms/` do, from `vms/accounts.toml`, when the user runs them or starts an unattended run. So that few prompts need a password at all, commands go over SSH, where `tester` needs none, and switching the account that is logged in goes through the display manager's automatic login, changed over SSH, so that nothing is typed at a login screen. What remains to be typed is a password Babawus itself asks for, such as Ext4's, and `standard`'s `sudo`.
    - **Decided (2026-11-28):** the guests are built by the distributions' own unattended installers, from a script, `vms/build.py <guest>`: it downloads the ISO and checks its SHA-256, installs with Ubuntu's autoinstall, Fedora's kickstart or Linux Mint's preseed, and then runs one step shared by all, which makes the accounts, SSH, `sudo`, automatic login and the desktop's settings, updates the system, makes the stick images the tests start from, and takes the `clean` snapshot. Mint's installer is the least scriptable, so a few clicks through the driver may remain there. Only Python's standard library and libvirt are used, as for the driver. Installing by hand with a script for the rest, and Packer, were weighed and not chosen; the shared step is written first, and brings the existing guests into line before they are built anew.
    - **Decided (2026-11-28):** before release testing, each guest is updated by a script: back to `clean`, the system upgraded, checked that Babawus isn't installed, restarted and logged in, and saved as the new `clean`, with the one before it kept as `clean-previous` until the release is made, and the package versions written down.
    - **Decided (2026-11-28):** release candidates are tested by a suite in `vms/`, run in each guest, that drives Babawus's window through the accessibility interface, AT-SPI: it finds the widgets by accessible names, which Babawus gives them, presses them and reads their texts. It works the same on X11 and Wayland, isn't thrown off by the layout, the theme or the language, and the names help screen-reader users too. The steps it can do become one command per guest; the user runs it, since it types test passwords, and Claude reads its report and looks only at what failed or needs a person. A script for the steps outside the window only, and a hidden interface in Babawus for tests, were weighed and not chosen: the first saves less, the second tests the logic, which `babawus-core`'s unit tests already do, rather than what the user sees.
    - **Decided (2026-11-28):** all of it comes before the 1.2.1 release (T-152 to T-157), whose checklists are then run with the suite, on freshly built and updated guests. Building first and the suite after 1.2.1, and releasing 1.2.1 first, were weighed and not chosen. This takes up the ideas that issue 170 left for later.
    - **Decided (2026-11-28, T-167):** the test passwords are committed in `vms/accounts.toml`, though the repository is public: the guests listen only on the host's `127.0.0.1`, so they expose nothing beyond the host, and any checkout can build and drive the guests. Claude makes up passwords that are easy to type on a US layout; `tester`'s present one, which the user typed, is replaced. A git-ignored file with an example, and passwords given by the user, were weighed and not chosen.
    - **Decided (2026-11-28, T-167):** the account `second`, made by hand on Linux Mint and Fedora for the 1.2.0 checklists, is removed; `standard` takes its place, and the checklist's steps as a second account use `standard`. Every guest then has exactly the accounts in `vms/accounts.toml`.
    - **Decided (2026-11-28, T-167):** `standard` gets the host's SSH key too, so that the driver and the release test suite can run commands in its session without a password. It has no `sudo`.
    - **Done (2026-11-28, T-166):** DevEnvSetup.md has a section "How the guests work": where a guest's files are, what the internal `clean` snapshot holds, what a revert throws away and what it brings back (the snapshot's clock, no stick plugged in), and how emulated sticks, their three slots, and real sticks work. Checked on the guests while it was written: a stick plugged in before a revert is gone after it; Ubuntu 26.04 mounts a stick under `/run/media/tester`, as Fedora does, and Linux Mint under `/media/tester`; and taking a snapshot of a running guest took five minutes.
    - **Decided (2026-11-28, T-168):** the update writes the guest's whole package list into a file next to its disk, `babawus-<guest>-clean.packages` in libvirt's images folder, replaced at each update, and prints a short summary (the release, the kernel, GTK, GLib, udisks2), which the release checklist's issue for that guest records. Committing the lists, and keeping only the summary, were weighed and not chosen.
    - **Done (2026-11-28, T-167):** `vms/accounts.toml` holds `tester` and `standard` with test passwords that Claude made up, and `vms/setup.py <guest>` makes a guest have exactly those accounts: their passwords (sent on standard input, never on a command line), the administrators' group and `sudo` without a password for `tester`, no `sudo` for `standard`, the host's SSH key for both, no welcome on their first login (GNOME's initial setup, Ubuntu's welcome to a new release, whose marker is `~/.config/gnome-initial-setup/upgrade-<version>-done`, Linux Mint's welcome, GNOME's tour), the desktop's defaults through dconf for every account, and `tester` logged in automatically; any other account is removed. The driver gains `--as <account>` for `run`, `launch` and `copy`, `login <guest> <account>`, which changes the display manager's automatic login and restarts it, and `password <guest> <account>`, which types a test password and which only the user runs. Applied to Linux Mint 22.3, Ubuntu 26.04 and Fedora 45 from their `clean` snapshots, and each saved as the new `clean`, logged in as `tester`. Checked on each: `standard` is logged in and back to `tester` with no welcome screen, it has no `sudo`, and its screen doesn't lock. On Ubuntu, an extra account was removed by a second run. `second`, which issue 192 removes, was never in a `clean` snapshot. `password` was checked by the user on Linux Mint 22.3: it typed `tester`'s password into a `sudo` prompt, which accepted it.
    - **Done (2026-11-28, T-168):** `vms/update.py <guest> …` updates guests side by side, each in a process of its own: back to `clean` with the clock set, `clean` kept as `clean-previous`, Babawus checked not to be installed, the system upgraded (apt or dnf, with snaps and flatpaks, tried again after a minute if a mirror refuses), restarted until `tester` is logged in, `vms/setup.py`'s step again, Babawus checked again, the package list written to `babawus-<guest>-clean.packages` with the summary at its top, and saved as `clean`. The driver gains `save_snapshot`, `revert_to`, `wait_for_ssh` and `wait_for_login` for scripts, and `vms/setup.py` a `setup` function. Run on Linux Mint 22.3, Ubuntu 26.04 and Fedora 45 together: about 16 minutes, the guests paused while each snapshot was written. Each is logged in as `tester` in its new `clean`, without Babawus. Mint printed Perl's warning that the host's locale isn't set in the guest, which did no harm.
    - **Decided (2026-11-28, T-169):** a guest is built in place: `vms/build.py <guest> --replace` moves the old guest's disk aside, as `babawus-<guest>.qcow2.before-build`, with its domain's and snapshots' definitions, so that it can be put back; the user deletes it once the new guest is trusted. The script deletes nothing. Building beside it under another name, and building without keeping the old one, were weighed and not chosen.
    - **Decided (2026-11-28, T-169):** `xorriso` is allowed on the host, besides Python's standard library and libvirt, to take the installer's kernel out of an ISO and to make the small seed ISO the unattended install reads. A reader for ISO 9660 in Python, with the install's answers served over HTTP, was weighed and not chosen.
    - **Decided (2026-11-28, T-169):** Ubuntu's guest is built from the Ubuntu Desktop ISO, with its own autoinstall, so that it has what a user's installation has. Ubuntu Server's autoinstall with the `ubuntu-desktop` package was weighed and not chosen.
    - **Done (2026-11-28, T-169):** `vms/build.py <guest> [--replace]` builds a guest from scratch, so far `ubuntu-26.04`, with its answers in `vms/ubuntu-26.04.autoinstall.yaml`: the ISO checked against Ubuntu's SHA256SUMS, the old guest put aside, the installer's kernel booted from the ISO with `autoinstall ds=nocloud` and the answers on a seed ISO labelled `CIDATA`, then `vms/setup.py`'s step, the update, a restart, two empty 16 GB stick images `<guest>-a.img` and `<guest>-b.img`, the package list, and `clean`. The driver gains `template_xml`, `define` and `eject` for scripts. Ubuntu Desktop's installer honours the autoinstall without asking: it installed in 15 minutes, turned the guest off, and the whole build took about half an hour. Found on the way: the new guest's SSH host key differs from the old one's, which SSH refused; `vms/build.py` now forgets the old key for the guest's port. The new Ubuntu guest passed the smoke test on main's packages (b8aa3bb), with every test on real file systems, and `standard` is logged in on it without a welcome. The old guest is kept as `babawus-ubuntu-26.04.qcow2.before-build`, for the user to delete.
    - **Decided (2026-11-28, T-170):** Fedora's guest is built from Fedora's Everything netinstall ISO with a kickstart that installs `@^workstation-product-environment`, Workstation's package set, from Fedora's mirrors. The Workstation Live ISO can't take a kickstart: Anaconda reads one only when the installer image boots (`inst.ks=`, or `ks.cfg` on a volume labelled `OEMDRV`), and the Live ISO starts its installer from the live desktop. Clicking through the Live ISO's installer with the driver was weighed and not chosen. Unlike a user's install, the packages come from the repositories at their newest, rather than copied from the Live image and then updated.
    - **Done (2026-11-28, T-170):** `vms/build.py fedora-45` builds Fedora from the Everything netinstall ISO, checked against Fedora's CHECKSUM list, with `vms/fedora-45.ks` as `ks.cfg` on a seed labelled `OEMDRV`, and `inst.ks`, `inst.text` and `inst.noninteractive` on the command line. `vms/build.py` takes each guest's answers file, seed label and checksum format from a table, and puts the guest's own ISO in its drive while it installs. The first build stopped at the restart: installing in text mode had left the guest booting to a text login, with no GDM to log `tester` in; the kickstart now has `xconfig --startxonboot`. `--replace` now throws away a guest with no snapshot at all, which can only be a build that didn't finish, instead of putting it aside. The second build installed in 6 minutes and took about 20 in all. The update after it still upgraded 576 packages, though Anaconda's log shows it added the `updates` repository; it does no harm, since the update catches up. The new Fedora guest passed the smoke test on main's packages (b8aa3bb), with every test on real file systems, boots to `graphical.target`, and `standard` is logged in on it without a welcome. The hand-installed guest is kept as `babawus-fedora-45.qcow2.before-build`, for the user to delete.
    - **Found (2026-11-28, T-171):** Linux Mint's Ubiquity installed unattended from a preseed put into a copy of the ISO, and logged `tester` in automatically, but never ran `ubiquity/success_command`, so the guest got no SSH server, and the build couldn't go on. The `apt-get update` that failed on the install disc's `deb cdrom:` line was Ubiquity's own, not the command's. Mint's Update Manager also showed a welcome on the first login, and its refresh can hold apt's lock.
    - **Decided (2026-11-28):** building the guests by script is given up, on the user's judgement: each distribution needed its own mechanism, each first build broke on something new (Ubuntu's host key, Fedora's text-mode boot target, Mint's Ubiquity ignoring the final command), and a new ISO would likely break it again, while a guest is made only once per development computer. The guests are made by hand instead, from a detailed step-by-step guide in DevEnvSetup.md (T-174), and `vms/driver.py check <guest>` reports what a hand-made guest lacks (T-175). What is used many times stays: the accounts and `vms/setup.py` (T-167), `vms/update.py` (T-168), and the driver's `login` and `password`. T-169 and T-170 are reverted, `vms/build.py`, its answer files and `xorriso` going with them, and T-171 is dropped. Two fixes found on the way stay, since they help hand-made guests too: `vms/update.py` waits up to ten minutes for apt's lock, and `vms/setup.py` turns off Linux Mint's Update Manager welcome for every account. Keeping the built guests of Ubuntu and Fedora, which passed the smoke test, was weighed and not chosen: the three hand-made guests are put back, with their `clean` and `clean-previous`, so that every guest is made as the guide says.
    - **Decided (2026-11-28):** the check is a read-only command of the driver, `vms/driver.py check <guest>`, which reports, item by item, what a guest has and lacks, and which step of the guide fixes each gap. A report-only mode of `vms/setup.py` was weighed and not chosen, since it would leave out what isn't `setup.py`'s, such as the snapshot and the screen.
    - **Decided (2026-11-29, T-174):** the guide is written for a person alone: every step is the user's, the clicks in the installer's window and the commands in a terminal on the host, with no steps marked for Claude, so that it works without Claude. Keeping the split, with Claude clicking through the installer with the driver, was weighed and not chosen.
    - **Decided (2026-11-29, T-174):** the guide is written from the notes of the installs of 2026-11-25 and what the distributions document, naming the choice to make on each screen, and says so, with the ISOs it was last followed with; nothing is installed to write it. Its first real use, with T-175's check, corrects it. Claude walking each installer on a scratch guest, about an hour and 20 GB a guest, and the user walking them from a draft, were weighed and not chosen.
    - **Done (2026-11-29, T-174):** DevEnvSetup.md's "Making a guest by hand" has eleven numbered steps: libvirt, the ISO downloaded and checked against the distribution's SHA-256 list, `define` and `start`, the installer screen by screen for Ubuntu 26.04, Linux Mint 22.3 and Fedora 45, SSH turned on in the guest, the host's key with `ssh-copy-id` and `sudo` without a password over `ssh -t`, so that both passwords are typed in the host's terminal, `vms/setup.py` and a restart, the first `clean`, `vms/update.py`, which upgrades the guest and leaves the first snapshot as `clean-previous`, the stick images `<guest>-a.img` and `<guest>-b.img` of 16 GB, and a check that ends with the smoke test. The addresses of the three ISOs and their SHA-256 lists answered on 2026-11-29. No guest was made from it yet.
    - **Done (2026-11-29, T-175):** `vms/driver.py check <guest>` reports each item as `ok` or `LACKS`, with the fix: the `clean` snapshot and that it was taken of the running guest, the screen size, the host's SSH forward, SSH as each account, the accounts and their groups, `sudo`, the automatic login and who is on the screen, the desktop's defaults as each account reads them from dconf, the keyboard layout, and Babawus. It asks the guest through one script over SSH that changes nothing, and exits with 1 if anything is lacking. GNOME's tour marker passes with any value, since GNOME replaces the default with its own version at the first login. Run on Linux Mint 22.3, Ubuntu 26.04 and Fedora 45 as they ran: all had lost their SSH forward, which `start` put back; after that each lacked one thing, the default that turns off Linux Mint's Update Manager welcome, which `vms/setup.py` gained on 2026-11-28 after the guests were last set up, so `vms/setup.py` was run on each from its `clean`, and each saved as the new `clean`, which the check then found to have everything. `vms/setup.py` and `vms/update.py` weren't executable, though the documents run them as commands, and now are. The report for a missing forward was tried on Fedora by removing the forward and putting it back. The reports for the other gaps were not provoked.
