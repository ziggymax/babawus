# Babawus release checklist

This file is the one place that says how a release is made, and the law for it. **Only the first section, "How to make a release", is followed by hand.** The rest is the release test, run on each test VM (Linux Mint 22.3 and Ubuntu 26.04) on the very packages to be released. It covers what the automated tests can't: how the window looks and feels, real clicks, pulling out a stick, other accounts, and installing the package. Steps that the window tests or the smoke test's run through the app cover are left out (T-254, T-259).

You don't read the release test yourself: `vms/checklist.py` reads it from this file, every step from "Installing" to the end, and shows them to you one at a time. The script has no steps of its own, so running it is running this checklist. To change the release test, change this file; the script only needs changing for a new kind of `<!-- vm: … -->` tag, or when the preparation below changes.

## How to make a release

On the host, in the Babawus folder:

1. Raise the version in `Cargo.toml` (`[workspace.package]`) and for each `babawus` crate in `Cargo.lock`, bring the README's "Supported platforms" up to date, and merge it to `main`. That commit is the one tested and released.
2. Update every test VM and save it as its new `clean` snapshot: `vms/update.py mint-22.3 ubuntu-26.04`.
3. Download the packages CI built for that commit: `vms/fetch-packages.sh <commit>`. It prints their folder, `target/github-packages/<full commit>`.
4. Run the smoke test on them: `vms/smoke.py --packages target/github-packages/<full commit>`.
5. Run the release test on each VM, one after another:
   - `vms/checklist.py mint-22.3 <version> --packages target/github-packages/<full commit>`
   - `vms/checklist.py ubuntu-26.04 <version> --packages target/github-packages/<full commit>`

   Each prepares its VM by itself, then shows one step at a time: do what it says, compare with what it says after **→**, and answer with one letter, as it explains when it starts. Where a step has it do something on the VM for you, such as plugging in a stick, it says what first, does it when you press Enter, and then shows the step; "Done for you:" says it is done. Before each step, a line "Now:" says who is logged in, whether Babawus runs, and where the sticks are, as the script reads them from the VM. It can also type a step's commands and the test passwords into the VM for you, and go back a step. A run can be stopped with `q` and taken up again later. The answers go to `target/checklist/<version>/<vm>.md`, and the script prints a summary line at the end.
6. A step that failed gets a task in [Now.md](Now.md), and the release waits for it. Add each VM's summary line to the release's file in `projectmgt/history/`.
7. Write the release notes: what is new, which distributions are supported, how the files were tested, and that `sha256sum --check SHA256SUMS` checks the download. They are reviewed before the release is made.
8. Tag the tested commit and make the GitHub release with the same two files, built once and never again: `gh release create v<version> --target <full commit> --title "Babawus <version>" --notes-file <notes> target/github-packages/<full commit>/*`.

Everything below is what `vms/checklist.py` does and shows.

## What differs per distribution

The script puts this VM's value in place of each `{{key}}` in the steps.

| | Linux Mint 22.3 | Ubuntu 26.04 |
| --- | --- | --- |
| VM | `mint-22.3` | `ubuntu-26.04` |
| Desktop | Cinnamon | GNOME |
| Session | `x11` | `wayland` |
| Package | `babawus_<version>-1_amd64.deb` | `babawus_<version>-1_amd64.deb` |
| Installed? | `dpkg -s babawus` | `dpkg -s babawus` |
| Install | open the file manager, go to Downloads and double-click the `.deb`: Captain opens. Press "Install Package" | open the file manager, go to Downloads and double-click the `.deb`: App Center opens, with "Potentially unsafe" for a package from outside it. Press "Install" |
| Update | open the file manager, go to Downloads and double-click `babawus_<newer version>-1_amd64.deb`: Captain opens. Press "Install Package" | in the terminal, run `$ cd ~/Downloads && sudo apt install ./babawus_<newer version>-1_amd64.deb` (App Center only shows "Installed" for a package that is installed already) |
| Find | open the menu in the lower left, and type "Backup" | press the Super key (the one with the Windows logo), and type "Backup" |
| Switch | open the menu in the lower left, press its "Log out" button, then "Switch User" | open the system menu in the top right, press the power button, then "Switch User…" |
| Mounted | /media/tester | /run/media/tester |
| Uninstall | `$ sudo apt remove babawus` | `$ sudo apt remove babawus` |

## How checklist.py prepares a VM for the release test

A new run does all of this by itself before the first step, and checks each part. It stops with the reason when one isn't as it should be.

- The VM goes back to its `clean` snapshot, with the clock set, so nothing from an earlier test is left in it, such as the smoke test's polkit rule. The snapshot should be from this release's `vms/update.py`; the script warns if it is more than a week old. It checks that the desktop runs on `{{Session}}`.
- It checks that the account without administrator rights, `standard`, is there, and that Babawus isn't installed.
- It plugs in the two stick images, **stick A** (`<vm>-a.img`) and **stick B** (`<vm>-b.img`), checks that both are seen, pulls them out again, and empties them, so that each run starts with two blank sticks and no name from an earlier run.
- It makes `~/BabawusTest` afresh, holding `Letters/anna.txt` and `Letters/old/draft.txt` (small texts), `Letters/notes.tmp`, `meeting: notes.txt` (with a `:`, which Windows can't read), `aux.txt` (a name Windows keeps for a device), `Photos/big.bin` (2 GB, so that a copy takes long enough to pull out a stick), and `secret.txt`, which can't be read.
- It makes `StandardTest/note.txt` afresh in the home folder of `standard`, so that this account has a file to back up.
- It copies {{Package}} into `~/Downloads`.

When it says "The VM is ready", no stick is plugged in, Babawus isn't installed, and you are logged in as `tester`, with administrator rights; its password is in `vms/accounts.toml`.

## How to read a step

Each step says what to do, then **→** what should be seen. Texts in quotes are what Babawus shows in English. Run the whole list in English, except where a step says otherwise.

- Each step ends with what to check. What has to be done first, and is checked by the automated tests, the step says before that.
- A section with a line "Only on:" is done on that VM alone, and the script leaves it out on the other: it tests Babawus more than the desktop, so once is enough (T-254).
- Each step starts where the one before ended, and each section opens with a line "Start:", the state it starts from: who is logged in, whether Babawus runs, whether Advanced is on, and the sticks.
- Where the script does something on the VM for a step, such as plugging in a stick, it does it when you press Enter, before it shows the step, so that the step says what it did: "Stick A has been plugged in for you."
- A command to type in a terminal is written `$ like this`. The `$ ` isn't typed: `c` in the script types the command for you. Where a password is asked for, `w` types it.

## Installing

Start: `tester` logged in; Babawus isn't installed; no stick in; {{Package}} in `~/Downloads`.

- [ ] Install {{Package}}: {{Install}}. → On Mint, Captain shows "Basic Backup With Usb Storage" (it capitalises every word), and on Ubuntu, App Center shows "babawus" and "Basic backup with USB storage"; below it, three short paragraphs about Babawus. (App Center also shows "License: unknown" and a blank icon, as for every package from outside it.) It installs after asking for your password. The dependencies (`udisks2`, `exfatprogs`, `librsvg2-common`, the GTK 4 libraries) are already there or come with it.
- [ ] Close Captain or App Center, if it is open. Find Babawus: {{Find}}. → An entry "Backup" with the Babawus elephant icon is there, straight away, without logging out first. Right after installing, the search may need a few seconds to find it.
- [ ] Click "Backup" to start it. → A window titled "Backup" opens. With no stick plugged in, it says "Plug in your backup stick".
- [ ] While it is open, start it again the same way: {{Find}}, and click "Backup". → No second window: the open one comes to the front.
- [ ] Open a terminal, and keep it open: later steps use it. Run `$ ls /usr/share/babawus/languages`. → `da.toml  de.toml  en.toml`.

## Formatting (Advanced)

Start: `tester` logged in; Babawus running, in English, Advanced off; no stick in.

- [ ] Stick A has been plugged in for you, alone. → It appears in the list, with a round Eject button, and with a grey stick and "Needs formatting", as it is blank. <!-- vm: unplug B; plug A -->
- [ ] Choose Menu → Advanced, and press Esc at the question. → The question closes, and there is no marker in the title bar.
- [ ] Choose Menu → Advanced again, press "Continue", select stick A, and press "Prepare…". → An orange "Advanced" marker in the title bar. "Prepare a stick" names the stick in a highlighted frame at the top, and nothing on the page needs scrolling.
- [ ] Keep the name `BACKUP-A`, tick "I understand that everything on this stick will be erased", and press "Erase and format", which turns red. → After a few seconds, "BACKUP-A is ready", with a green tick.
- [ ] Press "Back". Stick B has been plugged in for you: the one with a grey stick and no name. Select it, press "Prepare…", keep the name `BACKUP-B`, tick "I understand…", and press "Erase and format". → "BACKUP-B is ready". <!-- vm: plug B -->
- [ ] Press "Back". → The start screen, with both sticks, each amber, with "Not set up for you" below its name. The selected one has a greyed-out green "Start backup" below its row. At the start size, the buttons in the details wrap onto a second line, and each line is centred.

## Another account

Start: `tester` logged in; Babawus running; stick A (BACKUP-A) and stick B (BACKUP-B) in, both formatted and not set up.

- [ ] With Babawus open, switch to the account `standard` without logging out: {{Switch}}, choose `standard`, and type its password (`w standard`). Start Babawus there ({{Find}}, and click "Backup"). → No second window, but a message with Babawus's logo: "Babawus is already open for <your user name> on this computer.", with an OK button.
- [ ] Without administrator rights: the script has ended every desktop session, `tester`'s and `standard`'s, which closed Babawus too, and logged the desktop in as `standard`, with both sticks still in. Start Babawus, and turn Advanced on. → Both sticks show "Open for another account", in amber, and only their Eject buttons. <!-- vm: login standard -->
- [ ] Both sticks have been pulled out and plugged back in for you. → Both sticks show "Not set up for you". <!-- vm: plug A; plug B -->
- [ ] Select stick A, press "Prepare…", keep the name `BACKUP-A`, tick "I understand…", and press "Erase and format". → No password is asked for, and "BACKUP-A is ready".
- [ ] Press "Back", select stick B, which `tester` formatted, press "Change setup…" and "Add this computer and your account", choose `StandardTest` with "Choose what to back up…", and press "Done" and "Save". → "Stick setup saved."
- [ ] Press "Back", and "Start backup". → "All good", and no password was asked for.
- [ ] The script has ended `standard`'s session, which closed Babawus too, logged the desktop back in as `tester`, and pulled out both sticks and plugged them back in. Start Babawus. → Both sticks are listed as "Not set up for you". <!-- vm: login tester; plug A; plug B -->

## Backing up

Start: `tester` logged in; Babawus running, Advanced off; stick A (BACKUP-A, not set up) and stick B (BACKUP-B, set up for `standard`) in.

- [ ] Turn Advanced on, select stick A, press "Change setup…", "Add this computer and your account" and "Choose what to back up…", tick `BabawusTest`, and open it and `Letters` in it. → The tree is easy to read: `notes.tmp` is crossed out, and below the totals are an amber "!" and "2 files and folders have names this stick can't store".
- [ ] Press "Done", "Save" and "Back", and then "Start backup". → "2 files and folders have names this stick can't store", what to do about them, and "Back up the rest", "Show skipped files" and "Cancel".
- [ ] Press "Back up the rest". → "Backing up…", with the bar and the counters moving evenly, and then "Finishing…".
- [ ] Wait for the verdict. → "Some files were skipped", with an amber "!", and "Skipped: 3 files".
- [ ] Press "Show skipped files", and close the text editor again. → It opened a list that is easy to read: three reasons, each with its number and below it the file: `aux.txt`, `meeting: notes.txt` and `secret.txt`.
- [ ] Press "Back", "Show history" and "Open the log". → The text editor opens `babawus-log-BACKUP-A.txt`, with this run, and it can't be saved over.
- [ ] Close the text editor, press "Back", and turn Advanced off. → The start screen, with stick A "Ready".

## Restoring

Only on: `ubuntu-26.04`

Start: `tester` logged in; Babawus running; stick A, with a backup of `BabawusTest`, and stick B in.

- [ ] Select stick A, press "Restore files…", open `BabawusTest`, and tick `Letters`. → A window "Restore from BACKUP-A", easy to read, with nothing cut off.
- [ ] Choose "Put them in another folder:", press "Restore", and then "Open folder". → The file manager shows the new folder, with `BabawusTest/Letters/old/draft.txt` in it, with its old modification date.
- [ ] Close the file manager, press "Choose another folder…" in the Restore window, and pick a folder. → The system's folder dialog opens, and the folder you picked shows in the window.
- [ ] Press "Close", and delete the restored files in a terminal: `$ rm -r ~/"Restored from BACKUP-A"*`. → The Restore window closes, and the command gives no output.

## Every screen in German and Danish

Only on: `ubuntu-26.04`

Start: `tester` logged in; Babawus running, in English; stick A in, with a backup, so that every screen can be reached.

- [ ] Turn Advanced on, and choose Menu → Language → Deutsch. Look through the screens once, as far as you like, and at least these two: select stick A and press "Restore files…", then close it; and press "Change setup…" and "Choose what to back up…", then "Cancel" and "Back", choosing to leave without saving if asked. End on the start screen. → No English left, no text cut off, and wording that reads well. Note any wording to change.
- [ ] Choose Menu → Language → Dansk, and look through the same screens, ending on the start screen. → No English or German left, no text cut off, and wording that reads well. Note any wording to change.
- [ ] Choose Menu → Language → English, and turn Advanced off. → Back to English, with Advanced off.

## Help

Only on: `ubuntu-26.04`

Start: `tester` logged in; Babawus running, in English.

- [ ] Press F1, and type `stick`. → The Help opens with the search field ready to type in. Every "stick" is yellow, and the first is orange.
- [ ] Press Enter, then Shift+Enter, and close the Help. → The orange match moves on, and back again.

## Pulling out a stick

Only on: `ubuntu-26.04`

Start: `tester` logged in; Babawus running, on the start screen; stick A, with a backup, and stick B in.

- [ ] `big.bin` has been changed for you, so that a backup has 2 GB to copy. Select stick A, press "Start backup", and "Back up the rest". As soon as it says "Backing up…", pass this step: the next one pulls stick A out when you press Enter. → "Backing up…", with the bar moving. <!-- vm: touch big.bin -->
- [ ] Stick A has been pulled out for you, in the middle of the backup. → "Backup not finished", "The stick was removed. #10". "Show skipped files" lists files that were skipped before the pull, such as `meeting: notes.txt`, but nothing that the pull caused: no "Couldn't be written". <!-- vm: unplug A -->
- [ ] Stick A has been plugged back in for you. Press "Back", select stick A, press "Start backup", and "Back up the rest". → It finishes, catching up on `big.bin`, and "Copied:" ends with "about" and a speed in MB/s. <!-- vm: plug A -->
- [ ] Press "Back". → The start screen, with stick A "Ready".

There is no step for pulling out a stick during "Finishing…": it lasted less than a third of a second, too short to hit by hand. The automated tests cover it.

## Ejecting

Start: `tester` logged in; Babawus running, on the start screen; stick A and stick B in.

- [ ] Open a terminal, and go onto the stick: `$ cd {{Mounted}}/BACKUP-A`. Then press stick A's Eject button in the list. → A pop-up: "BACKUP-A is still in use by a program, for example a terminal or a file being copied. Close it, or wait until it has finished, and try again. #33"
- [ ] Press OK, leave the stick in the terminal: `$ cd ~`, and press stick A's Eject button again. → A pop-up: "You can pull out BACKUP-A now.", and the stick has left the file manager.
- [ ] Press OK. → Stick A has left the list.

## The reminder at login

Start: `tester` logged in; Babawus running; stick A ejected, after a backup today; a terminal open.

- [ ] Turn Advanced on, tick "Remind me at login" in the menu, and close Babawus. In the terminal, run `$ babawus --checklastbackup`. → Nothing shows, and the command ends at once, as the last backup was today.
- [ ] Make the last backup 9 days old: `$ sed -i "s/^last_backup = .*/last_backup = \"$(date -d '9 days ago' '+%Y-%m-%d %H:%M:%S %z')\"/" ~/.local/state/babawus/last_backup`. Then restart the VM: `$ sudo systemctl reboot`. It logs in as `tester` by itself. → After login, a small window with the elephant: "Your last backup was 9 days ago.", "Do you want to back up now?", "Not now" and "Back up now".
- [ ] Press "Back up now". → The normal window opens.
- [ ] Turn Advanced on, and open the menu. → "Remind me at login" is ticked. Untick it.
- [ ] Close Babawus. **Linux Mint only:** open the menu in the lower left, type "Startup Applications" and open it. Press "+", choose "Custom command", enter "Babawus reminder" as the name and `babawus --checklastbackup` as the command, and press "Add". Start Babawus, and turn on Advanced. → "Remind me at login" is ticked. (On Ubuntu, pass this step.)
- [ ] **Linux Mint only:** untick "Remind me at login". → In "Startup Applications", "Babawus reminder" is still listed, switched off. Select it, press "−" to remove it, close "Startup Applications", and close Babawus. (On Ubuntu, pass this step.)

## Updating

Start: `tester` logged in; Babawus closed, or open on Ubuntu; stick A ejected, stick B in.

- [ ] The script has built a package one patch version newer on the host, and copied it into Downloads. Close Babawus, if it is open, and open a terminal. {{Update}}. → It installs over the old one, as an update. <!-- vm: newer-package -->
- [ ] Stick A has been plugged in for you. Start Babawus. → It runs, in English, with stick A listed. <!-- vm: plug A -->
- [ ] Select stick A, and press "Show history". → The history is as before.
- [ ] Run `$ ls /usr/share/babawus/languages`. → `da.toml  de.toml  en.toml`.

## Uninstalling

Start: `tester` logged in; Babawus running; stick A in; a terminal open.

- [ ] Close Babawus. In the terminal, run {{Uninstall}}. → It removes Babawus. It may not ask for your password, as `sudo` doesn't ask again for a few minutes after it last did.
- [ ] {{Find}}. → No "Backup" entry.
- [ ] Run `$ ls /usr/share/babawus`. → "No such file or directory": nothing of the program is left.
- [ ] Run `$ ls -a {{Mounted}}/BACKUP-A`. → `.babawus` and `backup` are still there: uninstalling changes nothing on a stick.
- [ ] Run `$ ls ~/.config/babawus ~/.local/state/babawus`. → `last_backup` is still in `~/.local/state/babawus`, and on Ubuntu `settings.toml` in `~/.config/babawus`: uninstalling can't reach into home folders. (On Mint there is no `~/.config/babawus`, as Babawus only makes it when a language is chosen.)
