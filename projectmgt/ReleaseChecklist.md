# Babawus release checklist

This file is the one place that says how a release is made, and the law for it. **Only the first section, "How to make a release", is followed by hand.** The rest is the release test, run on each test VM (Linux Mint 22.3, Ubuntu 26.04 and Fedora 45) on the very packages to be released. It covers what the automated tests can't: the window, formatting, pulling out a stick, ejecting, and installing the package.

You don't read the release test yourself: `vms/checklist.py` reads it from this file, every step from "Installing" to the end, and shows them to you one at a time. The script has no steps of its own, so running it is running this checklist. To change the release test, change this file; the script only needs changing for a new kind of `<!-- vm: … -->` tag, or when the preparation below changes.

## How to make a release

On the host, in the Babawus folder:

1. Raise the version in `Cargo.toml` (`[workspace.package]`) and for each `babawus` crate in `Cargo.lock`, bring the README's "Supported platforms" up to date, and merge it to `main`. That commit is the one tested and released.
2. Update every test VM and save it as its new `clean` snapshot: `vms/update.py mint-22.3 ubuntu-26.04 fedora-45`.
3. Download the packages CI built for that commit: `vms/fetch-packages.sh <commit>`. It prints their folder, `target/github-packages/<full commit>`.
4. Run the smoke test on them: `vms/smoke.py --packages target/github-packages/<full commit>`.
5. Run the release test on each VM, one after another:
   - `vms/checklist.py mint-22.3 <version> --packages target/github-packages/<full commit>`
   - `vms/checklist.py ubuntu-26.04 <version> --packages target/github-packages/<full commit>`
   - `vms/checklist.py fedora-45 <version> --packages target/github-packages/<full commit>`

   Each prepares its VM by itself, then shows one step at a time: do what it says, compare with what it says after **→**, and answer with one letter, as it explains when it starts. Where a step has it do something on the VM for you, such as plugging in a stick, it says what first, and does it when you press Enter; "Done for you:" says it is done. It can also type a step's commands and the test passwords into the VM for you, and go back a step. A run can be stopped with `q` and taken up again later. The answers go to `target/checklist/<version>/<vm>.md`, and the script prints a summary line at the end.
6. A step that failed gets a task in [Now.md](Now.md), and the release waits for it. Add each VM's summary line to the release's file in `projectmgt/history/`.
7. Write the release notes: what is new, which distributions are supported, how the files were tested, and that `sha256sum --check SHA256SUMS` checks the download. They are reviewed before the release is made.
8. Tag the tested commit and make the GitHub release with the same three files, built once and never again: `gh release create v<version> --target <full commit> --title "Babawus <version>" --notes-file <notes> target/github-packages/<full commit>/*`.

Everything below is what `vms/checklist.py` does and shows.

## What differs per distribution

The script puts this VM's value in place of each `{{key}}` in the steps.

| | Linux Mint 22.3 | Ubuntu 26.04 | Fedora 45 |
| --- | --- | --- | --- |
| VM | `mint-22.3` | `ubuntu-26.04` | `fedora-45` |
| Desktop | Cinnamon | GNOME | GNOME |
| Session | `x11` | `wayland` | `wayland` |
| Package | `babawus_<version>-1_amd64.deb` | `babawus_<version>-1_amd64.deb` | `babawus-<version>-1.x86_64.rpm` |
| Installed? | `dpkg -s babawus` | `dpkg -s babawus` | `rpm -q babawus` |
| Install | open the file manager, go to Downloads and double-click the `.deb`: Captain opens. Press "Install Package" | open the file manager, go to Downloads and double-click the `.deb`: App Center opens, with "Potentially unsafe" for a package from outside it. Press "Install" | open a terminal and run `cd ~/Downloads && sudo dnf install ./babawus-<version>-1.x86_64.rpm` (GNOME Software can't open a local `.rpm`) |
| Update | open the file manager, go to Downloads and double-click `babawus_<newer version>-1_amd64.deb`: Captain opens. Press "Install Package" | open a terminal and run `cd ~/Downloads && sudo apt install ./babawus_<newer version>-1_amd64.deb` (App Center only shows "Installed" for a package that is installed already) | open a terminal and run `cd ~/Downloads && sudo dnf install ./babawus-<newer version>-1.x86_64.rpm` |
| Find | open the menu in the lower left, and type "Backup" | press the Super key (the one with the Windows logo), and type "Backup" | press the Super key (the one with the Windows logo), and type "Backup" |
| Switch | open the menu in the lower left, press its "Log out" button, then "Switch User" | open the system menu in the top right, press the power button, then "Switch User…" | open the system menu in the top right, press the power button, then "Switch User…" |
| Mounted | /media/tester | /run/media/tester | /run/media/tester |
| Uninstall | `sudo apt remove babawus` | `sudo apt remove babawus` | `sudo dnf remove babawus` |

## How checklist.py prepares a VM for the release test

A new run does all of this by itself before the first step, and checks each part. It stops with the reason when one isn't as it should be.

- The VM goes back to its `clean` snapshot, with the clock set, so nothing from an earlier test is left in it, such as the smoke test's polkit rule. The snapshot should be from this release's `vms/update.py`; the script warns if it is more than a week old. It checks that the desktop runs on `{{Session}}`.
- It checks that the account without administrator rights, `standard`, is there, and that Babawus isn't installed.
- It plugs in the two stick images, **stick A** (`<vm>-a.img`) and **stick B** (`<vm>-b.img`), checks that both are seen, pulls them out again, and empties them, so that each run starts with two blank sticks and no name from an earlier run.
- It makes `~/BabawusTest` afresh, holding `Letters/anna.txt` and `Letters/old/draft.txt` (small texts), `Letters/notes.tmp`, `meeting: notes.txt` (with a `:`, which Windows can't read), `aux.txt` (a name Windows keeps for a device), `Photos/big.bin` (2 GB, so that a copy takes long enough to pull out a stick), and `secret.txt`, which can't be read.
- It makes `StandardTest/note.txt` afresh in the home folder of `standard`, so that this account has a file to back up.
- It copies `{{Package}}` into `~/Downloads`.

When it says "The VM is ready", no stick is plugged in, Babawus isn't installed, and you are logged in as `tester`, with administrator rights; its password is in `vms/accounts.toml`.

## How to read a step

Each step says what to do, then **→** what should be seen. Texts in quotes are what Babawus shows in English. Run the whole list in English, except where a step says otherwise.

## Installing

- [ ] Install {{Package}}: {{Install}}. → On Mint, Captain shows "Basic Backup With Usb Storage" (it capitalises every word), and on Ubuntu, App Center shows "babawus" and "Basic backup with USB storage"; below it, three short paragraphs about Babawus. (App Center also shows "License: unknown" and a blank icon, as for every package from outside it.) It installs after asking for your password. The dependencies (`udisks2`, `exfatprogs`, `e2fsprogs`, `acl`) are already there or come with it.
- [ ] Find Babawus: {{Find}}. → An entry "Backup" with the Babawus elephant icon is there, straight away, without logging out first. Right after installing, the search may need a few seconds to find it.
- [ ] Click "Backup" to start it. → A window titled "Backup" opens. With no stick plugged in, it says "Plug in your backup stick".
- [ ] Start it again the same way ({{Find}}, and click "Backup") while it is open. → No second window: the open one comes to the front.
- [ ] In a terminal, run `ls /usr/share/babawus/languages`. → `da.toml  de.toml  en.toml`.
- [ ] Fedora only: open Software, choose "Installed", then "Backup". → The page shows the elephant, "Steen Kroeyer", the README's screenshot, "Back up files to USB media" (the menu entry's comment) above the three paragraphs about Babawus, the version, "released under the MIT license", the project website and "Report an Issue".

## Language

- [ ] Open Menu → Language. → Dansk, Deutsch and English, in that order, with English chosen.
- [ ] Choose Menu → Language → Deutsch. → Every text changes at once, for example "Steck deinen Sicherungs-Stick ein". Nothing needs a restart.
- [ ] Close Babawus and start it again. → It starts in German.
- [ ] Choose Menu → Language → Dansk. → Every text changes at once, for example "Sæt dit backup-stik i".
- [ ] Choose Menu → Language → English. → Back to English, and it stays English on the next start.
- [ ] Rest the mouse on the logo in the upper right. → After a short pause, the tooltip "Babawus never forgets". In German it is "Babawus vergisst nie", in Danish "Babawus glemmer aldrig".

## Adding a language by hand

These steps add a made-up French language file by hand, with only one text translated, as a translator would.

- [ ] Close Babawus. Open a terminal. Copy the English file and make it French: `cp /usr/share/babawus/languages/en.toml ~/fr.toml`, and in `~/fr.toml`, with a text editor, change `code = "en"` to `code = "fr"`, `name = "English"` to `name = "Français"`, and `PlugIn = "Plug in your backup stick"` to `PlugIn = "Branchez votre clé de sauvegarde"`.
- [ ] Install it: `sudo cp ~/fr.toml /usr/share/babawus/languages/`. → It asks for your password, and copies it.
- [ ] Start Babawus from the terminal with `babawus`. → The terminal shows nothing about the language files. Menu → Language lists Dansk, Deutsch, English and Français.
- [ ] With no stick plugged in, choose Français. → The window says "Branchez votre clé de sauvegarde"; the menu and every other text are still English, as in the file. Choose English again, and close Babawus.
- [ ] Break the file: `sudo sed -i '/^PlugIn/d' /usr/share/babawus/languages/fr.toml`. Start `babawus` from the terminal again. → The terminal says "Babawus: /usr/share/babawus/languages/fr.toml: not offered, because these texts are missing: PlugIn", and Français is not in the Language menu. Babawus otherwise works as before.
- [ ] Close Babawus. Leave the broken `fr.toml` where it is: "Updating" and "Uninstalling" check what happens to it. → Nothing to see.

## Formatting (Advanced)

- [ ] Start Babawus. Stick A is plugged in for you, alone. → It appears in the list, with its own round Eject button; with a grey stick, as it is blank. Select it. → No "Start backup" below it. <!-- vm: unplug B; plug A -->
- [ ] Choose Menu → Advanced. → "Turn on the advanced functions?" asks first, with "Cancel" and "Continue". Press Esc. → Advanced stays off. Choose Menu → Advanced again and press "Continue". → The title bar shows an orange "Advanced" marker, and "Prepare…" and, for a Babawus medium, "Change setup…" appear after the everyday buttons. At the start size of 700 wide they wrap onto a second line, and each line is centred.
- [ ] With stick A selected, press "Prepare…". → "Prepare a stick" names stick A in a highlighted frame at the top, with its maker, size and what is on it; there is no list of drives to choose from. "BACKUP-A" is filled in, beside "Name for the stick:" (keep this name: later steps call stick A "BACKUP-A", and stick B "BACKUP-B"), and exFAT is chosen. The warning names the stick and what will be erased. "Erase and format" is greyed out. Nothing on the page needs scrolling.
- [ ] Type a name with a space in it. → "Use 1 to 11 letters, digits and dashes, with no spaces." shows, and the button stays greyed out. Put the name back to exactly `BACKUP-A`. → The message goes away.
- [ ] Tick "I understand that everything on this stick will be erased". → "Erase and format" turns red, and can be pressed.
- [ ] Press "Erase and format". → "Formatting BACKUP-A…", with no way back and the window can't be closed. After a few seconds: "BACKUP-A is ready", with a green tick.
- [ ] Press "Back". → The start screen, with stick A selected, showing "Not set up for you" and an amber "!", and a greyed-out green "Start backup" below stick A's row, whose tooltip says why.
- [ ] Stick B is plugged in for you: the one with a grey stick and no name, below BACKUP-A. Select it and press "Prepare…". → "BACKUP-B" is filled in as its name, since BACKUP-A is taken. Keep it, choose Ext4, tick "I understand…" and press "Erase and format". → "Ext4 asks for your password while formatting." shows below Ext4. It asks for your password, takes longer (about a minute for 16 GB), then "BACKUP-B is ready". <!-- vm: plug B -->
- [ ] One Babawus per computer: with Babawus open in your account, switch to the account `standard` without logging out ({{Switch}}; its password is in `vms/accounts.toml`), and start Babawus there ({{Find}}, and click "Backup"). → No second window, but a message with Babawus's logo: "Babawus is already open for <your user name> on this computer." and "Ask them to close it, or switch to their account. #4", with an OK button. Press OK. → It closes. In a terminal, `ls -l /dev/shm/babawus.lock`. → `-rw-rw-rw-`, owned by your account. Switch back to your account `tester` the same way.
- [ ] Without administrator rights: the script has ended every desktop session, `tester`'s and `standard`'s, which closed Babawus too, and logged the desktop in as `standard`, with both sticks still plugged in. You need to log out of nothing. Start Babawus. → Both sticks show "Open for another account", with an amber "!", a grey stick, and only their Eject buttons: no "Start backup" and no buttons in the details, also with Advanced on. <!-- vm: login standard -->
- [ ] Both sticks are pulled out and plugged back in for you. → Both show "Not set up for you". <!-- vm: plug A; plug B -->
- [ ] Turn Advanced on, select stick A, and press "Prepare…". → Ext4 is greyed out, with "Only an administrator can choose Ext4, …" below it, and "I understand that everything on this stick will be erased" shows without scrolling, with both sticks plugged in.
- [ ] Format stick A with exFAT. → No password is asked for, and "BACKUP-A is ready".
- [ ] Select stick B, which your account formatted with Ext4. Press "Change setup…", "Add this computer and your account", and "Choose what to back up…", tick `StandardTest`, which holds `note.txt`, then "Done" and "Save", and "Start backup". → "All good". Note any password that was asked for, and whose.
- [ ] The script has ended `standard`'s session, which closed Babawus too, logged the desktop back in as `tester`, and pulled out both sticks and plugged them back in. Start Babawus. → Both sticks are listed. <!-- vm: login tester; plug A; plug B -->
- [ ] Turn Advanced off in the menu. → It asks nothing, and the marker and the advanced buttons go away. Close and start Babawus. → Advanced is off.
- [ ] Turn Advanced on, press "Prepare…", and turn Advanced off in the menu. → The start page, Advanced off. Turn it on again, press "Change setup…", press the + of "Older versions to keep", and turn Advanced off. → "Leave without saving?" Choose "Keep editing". → The setup is still showing with the change, and Advanced is still ticked in the menu. Turn Advanced off again and choose "Leave without saving". → The start page, Advanced off, and the setup unchanged.

## Setting up

- [ ] Turn Advanced on, select stick A and press "Change setup…". → "Setup of this stick", with "This computer (…) isn't set up on this stick yet."
- [ ] Press "Add this computer and your account". → Your backup profile shows as set up, the entry is listed with "(this computer)" and "(you)", with "Older versions to keep: 10" and "Remind after days without a backup: 7", and "Save" can be pressed.
- [ ] Press "Back". → "Leave without saving?" Choose "Keep editing".
- [ ] Press "Choose what to back up…". → A tree with "Your home folder" open. Hidden folders don't show, except those holding something chosen or left out, such as `.local`, which holds `.local/share/Trash`, left out by default.
- [ ] Tick `BabawusTest`, open it, and open `Letters` in it. → Everything in them is ticked, except `Letters/notes.tmp`, which is crossed out, with "Left out by the name pattern *.tmp". The totals count, then show the files and size, with the free space on the stick.
- [ ] Open `Letters` and untick `old`. → It is crossed out, "Left out", and the totals go down. `Letters` and `BabawusTest` now show partly ticked boxes.
- [ ] Untick `anna.txt` in `Letters`. → It is crossed out, "Left out", and the totals go down by one file. Tick it again. → Ticked again, and the totals go back up. Untick it once more, so that it stays left out.
- [ ] Press "Done", then "Save". → "Stick setup saved." The start screen shows stick A as "Ready", "No backup yet".
- [ ] A stick set up with Babawus 0.1.0, if you have one: plug it in. → "Needs attention", and "Change setup…" offers only "Start a new setup…". Its backups stay on it. (Without such a stick, pass this step with a note saying so.)
- [ ] Damage the setup by hand: open `{{Mounted}}/BACKUP-A/.babawus/babawus_config` in a text editor, change `older_versions = 10` to `11` in your backup profile, and save. Close the editor. → Nothing to see yet.
- [ ] Stick A is pulled out and plugged back in for you. → "Needs attention". "Change setup…" warns that the setup "was changed outside Babawus, or is damaged", and shows 11 in your backup profile. Set it back to 10, press the + of "Remind after days without a backup" once, and press "Save". → "Ready" again. The file now says `older_versions = 10` and `run_check_days = 8` in your profile, and its `[babawus]` table has `config_format = 3`, this version of Babawus and the time it was saved. Your profile has `exclude_files = ["BabawusTest/Letters/anna.txt"]`. <!-- vm: plug A -->

## Backing up

- [ ] Select stick A, press "Start backup". → The backup screen fills the window: "Finding the files to back up…", then "Backing up…" with counters and a bar, then "Finishing… Don't pull out the stick yet."
- [ ] Wait for the verdict. → "Some files were skipped", amber "!", with the skipped files grouped by reason ("Name has characters this stick can't store: 1 file #25" for `meeting: notes.txt`, "Name is one Windows keeps for a device, such as CON or LPT1: 1 file #64" for `aux.txt`, and "Couldn't be read: 1 file #19" for `secret.txt`), "Look up its number in Help to see what to do.", what was copied, and "Last backup: today at" the time it finished.
- [ ] Open `{{Mounted}}/BACKUP-A/.babawus/babawus_log.txt` in a text editor. → The run's start entry, with `account`, `version` and `hostname`; an `ERROR` entry for each skipped file, with the codes `NAME_INVALID_CHARS`, `NAME_RESERVED` and `UNREADABLE`; and the end entry with `verdict=SKIPPED`.
- [ ] Press "Back", then "Start backup" again. → "Some files were skipped" again, for the same three files, and it is quick, because nothing else changed.
- [ ] Press "Show history". → Both runs, newest first, each with the time, the verdict, the reason, what was copied, how many were skipped, and whose run it was.
- [ ] Right-click the older run. → Nothing happens. Turn on Advanced, and right-click it again. → A menu with "Show in the log". Choose it. → A window "Log of BACKUP-A" shows the log in a fixed-width font, one row per line, with the older run's lines highlighted and its `ERROR` lines in red. Every underscore shows, as in `NAME_INVALID_CHARS`, on shaded and highlighted lines too.
- [ ] Right-click the newer run and choose "Show in the log". → The same window comes to the front, with the newer run highlighted instead.
- [ ] Leave the log window open, press "Back" and "Start backup". → When it has finished, the log window shows the new run's lines too, and the highlight hasn't moved.
- [ ] Close Babawus. → The log window closes with it. Start Babawus again. → Advanced is off.
- [ ] Select stick A and press "What's backed up". → `BabawusTest`, then under "Left out:" the left-out folders, `BabawusTest/Letters/anna.txt`, and the name patterns.
- [ ] In the file manager or a terminal, look in `{{Mounted}}/BACKUP-A/backup`, in the folder for this computer and your account, under `BabawusTest/Letters`. → No `anna.txt`, and no `notes.tmp`.
- [ ] Check that stick A's setup has no Ext4 choice: with Advanced on, select stick A and press "Change setup…". → No "Allow names Windows can't read" anywhere, as stick A is exFAT. Press "Back".
- [ ] Select stick B and press "Change setup…". → Below the stick's details, "Allow names Windows can't read", not ticked, with "Only for an Ext4 stick that is used on Linux alone. …" below it.
- [ ] Tick "Allow names Windows can't read". Press "Add this computer and your account" if your account isn't on it yet, then "Choose what to back up…", tick `BabawusTest`, press "Done" and "Save", and back up to stick B with "Start backup". → "Some files were skipped", with only `secret.txt`, "Couldn't be read: 1 file #19": `meeting: notes.txt` and `aux.txt` are backed up there. `{{Mounted}}/BACKUP-B/.babawus/babawus_config` has `allow_any_names = true` under `[medium]`.

## Restoring

- [ ] Select stick B and press "Restore files…". → A window "Restore from BACKUP-B", headed "Restore files for" you, with "Your home folder" open, `BabawusTest` in it, "Versions" on the right with "Select a file to see its versions.", and "Put them back in the folders they came from" chosen. "Restore" is greyed out, and its tooltip says to tick first.
- [ ] Open `BabawusTest` and `Photos`, and select `big.bin`. → Its versions on the right: "Newest copy, changed" with a date and "2.1 GB", and older versions, if any, each "Replaced" with a date.
- [ ] Tick `Letters`, and untick `anna.txt` in it. → `anna.txt` is crossed out, "Left out", and `Letters`, `BabawusTest` and "Your home folder" show partly ticked boxes.
- [ ] Choose "Put them in another folder:", which shows a new folder such as `Restored from BACKUP-B` with the date and time, and press "Restore". → "1 file restored." and "Open folder". The ticks are cleared, the folders stay open, and another folder is suggested.
- [ ] Press "Open folder". → The file manager shows the folder, with `BabawusTest/Letters/old/draft.txt` in it, with its old modification date. Close the file manager and delete the folder (in a terminal: `rm -r ~/"Restored from BACKUP-B"*`).
- [ ] Tick `meeting: notes.txt`, choose "Put them back in the folders they came from", and press "Restore". → "One of the files is already there", with "Replace them", "Keep both", "Skip them" and "Cancel". Press "Keep both". → "1 file restored." `BabawusTest` now also has `meeting: notes (` with a date and time `).txt`. Delete it: `rm ~/BabawusTest/meeting:\ notes\ \(*`.
- [ ] Empty the computer's file cache first, or the 2 GB are read from it in a few seconds, too fast to press "Cancel": `sync; echo 3 | sudo tee /proc/sys/vm/drop_caches`. Then tick `big.bin`, choose "Put them in another folder:", press "Restore", and while it shows "Restoring… 0 of 1 files" and the bar, press "Cancel". → "The restore was stopped. Nothing was restored." The folder has no `big.bin` and no other file. Delete it: `rm -r ~/"Restored from BACKUP-B"*`.
- [ ] Empty the file cache again, start the same restore, and close the window while it runs. → "Stop restoring?" Choose "Stop". → The window closes. Delete the folder: `rm -r ~/"Restored from BACKUP-B"*`.
- [ ] Start Babawus if it isn't running, select stick B and press "Restore files…" again. → The whole window shows again, as the first time, not an empty frame.
- [ ] While the Restore window is open, press stick B's Eject button in the main window, and OK. → The Restore window closes.
- [ ] Stick B is plugged back in for you. → It is listed again. <!-- vm: plug B -->

## Every screen in German and Danish

Both sticks now hold backups, so every screen can be reached.

- [ ] Choose Menu → Language → Deutsch. Look through the screens once, as far as you like, and at least these two: select stick B and press "Restore files…", then close it; and turn Advanced on, select stick A, press "Change setup…" and "Choose what to back up…", where `BabawusTest/Letters/anna.txt` is left out, then "Cancel" and "Back", choosing to leave without saving if asked. → No English left, no text cut off, and wording that reads well. Note any wording to change.
- [ ] Choose Menu → Language → Dansk, and look through the same screens. → No English or German left, no text cut off, and wording that reads well. Note any wording to change.
- [ ] Choose Menu → Language → English, and turn Advanced off. → Back to English.

## Help

- [ ] Start Babawus if it isn't running, and choose Menu → Help. → A window "Help" opens, with a search field, "Search the Help", that has the focus, and sections from "What Babawus does" to "Messages". It isn't modal: the main window can still be used while it is open.
- [ ] Click the main window, and press F1. → No second Help window: the open one comes to the front.
- [ ] Type `#25` in the search field. → The entry "#25 Name has characters this stick can't store." shows, with "#25" in orange, and next to the field "1 of 1". `#2` alone doesn't find "#25".
- [ ] Clear the field, and type `stick`. → Every "stick" is yellow, ignoring upper and lower case, the first is orange, and it says "1 of" the number found.
- [ ] Press Enter, then Shift+Enter. → "2 of …", then "1 of …" again, the orange match moving with it.
- [ ] Hover over the ↓ button next to the counter. → "Next match (Enter)". Over ↑: "Previous match (Shift+Enter)". Press ↑. → It goes round to the last match. Press ↓. → Back to "1 of …".
- [ ] Type `zzqx`. → "Not found", and ↑ and ↓ are greyed out.
- [ ] Type `#14`, and with the Help open, choose Menu → Language → Dansk in the main window. → The Help window's title becomes "Hjælp", its text is Danish, and the search is kept: "#14 USB-stikket er fuldt." shows, with "2 af 2", as the entry is the second match. Choose English again. → The Help is English again, on "#14 The stick is full.".
- [ ] Close Babawus. → The Help window closes with it.

## The reminder at login

- [ ] In a terminal, run `cat ~/.local/state/babawus/last_backup`. → The time of the last backup above, to stick B, and `run_check_days = 7`, from stick B's setup: the note follows the stick backed up last.
- [ ] Run `babawus --checklastbackup`. → Nothing shows, and the command ends at once.
- [ ] Make the note 9 days old: `sed -i "s/^last_backup = .*/last_backup = \"$(date -d '9 days ago' '+%Y-%m-%d %H:%M:%S %z')\"/" ~/.local/state/babawus/last_backup`. Run `babawus --checklastbackup`. → A small window with the elephant: "Your last backup was 9 days ago.", "Do you want to back up now?", "Not now" and "Back up now". Press "Not now". → Babawus closes.
- [ ] Run `babawus --checklastbackup` again, and press "Back up now". → The normal window opens. Select stick A and press "Start backup". → When it has finished, `cat ~/.local/state/babawus/last_backup` shows today's time again, and `run_check_days = 8`, from stick A's setup.
- [ ] Start Babawus, open the menu, and look for "Remind me at login". → It isn't there. Turn on Advanced. → "Remind me at login" is in the menu, between Advanced and Help, not ticked.
- [ ] Tick it, and close Babawus. Run `ls ~/.config/autostart`. → It shows `io.github.ziggymax.Babawus-reminder.desktop`.
- [ ] Make the note 9 days old again, with the same `sed` command as above, and restart the VM with `sudo systemctl reboot`; it logs in as `tester` by itself. → The reminder shows after login. On Fedora, GNOME opens the overview first, with the reminder as a window in it: press Esc, and it is on the desktop. Press "Not now".
- [ ] Start Babawus, turn on Advanced, and untick "Remind me at login". Run `ls ~/.config/autostart`. → The entry is gone.
- [ ] **Linux Mint only:** close Babawus. Open the menu in the lower left, type "Startup Applications" and open it. Press "+", choose "Custom command", enter "Babawus reminder" as the name and `babawus --checklastbackup` as the command, and press "Add". Start Babawus and turn on Advanced. → "Remind me at login" is ticked. Untick it. → In "Startup Applications", "Babawus reminder" is still listed, switched off. Select it and press "−" to remove it. (On Ubuntu and Fedora, pass this step.)

## Cancelling and closing

- [ ] `big.bin` is changed for you, so that a backup has 2 GB to copy. Start Babawus if it isn't running, start a backup to stick A, and press "Cancel" while it says "Backing up…". → "Stop the backup?" Choose "Keep going". → It carries on. <!-- vm: touch big.bin -->
- [ ] `big.bin` is changed for you again, as the backup in the step before copied it. Start a backup to stick A, press "Cancel" while it says "Backing up…", and choose "Stop backup" at once: the copy goes on while Babawus asks, and if it finishes first, the question goes away. → It stops soon: "Backup not finished", "You stopped the backup." <!-- vm: touch big.bin -->
- [ ] Start again, and close the window while it copies. → The same question. Choose "Stop backup". → The window closes once the run has ended. Start Babawus: "Show history" shows the stopped run as "Backup not finished".

## Pulling out a stick

- [ ] `big.bin` is changed for you again. Start a backup to stick A. As soon as it says "Backing up…", pass this step: the next one pulls stick A out. → "Backing up…" with the bar moving. <!-- vm: touch big.bin -->
- [ ] Stick A is pulled out for you, in the middle of the backup. → "Backup not finished", "The stick was removed. #10", and "Run the backup again. If it happens again, look up its number in Help." Files skipped before the pull may be listed, such as `meeting: notes.txt`, but nothing that the pull caused: no "Couldn't be written". Note what was listed. <!-- vm: unplug A -->
- [ ] Stick A is plugged back in for you. Select it and start a backup. → It finishes, catching up on `big.bin`. The history shows the interrupted run as "Backup not finished", "The backup was interrupted. #11", and this one after it. <!-- vm: plug A -->

There is no step for pulling out a stick during "Finishing…": it lasted less than a third of a second, too short to hit by hand. The automated tests cover it.

## Ejecting

- [ ] After a backup that counts ("All good" or "Some files were skipped"), press "Eject BACKUP-A". → "Ejecting BACKUP-A…", then a pop-up: "You can pull out BACKUP-A now.", with OK. The stick's light goes out, and it leaves the file manager. Press OK. → The start screen, without the stick.
- [ ] Stick A is plugged back in for you. Open a terminal and `cd {{Mounted}}/BACKUP-A`. Then press stick A's Eject button in the list. → A pop-up: "BACKUP-A is still in use by a program, for example a terminal or a file being copied. Close it, or wait until it has finished, and try again. #33" Press OK. → It stays in the list. (A file manager window showing the stick doesn't keep it in use: it just closes when the stick is ejected.) <!-- vm: plug A -->
- [ ] In the terminal, leave the stick (`cd ~`), and press "Eject" again. → A pop-up: "You can pull out BACKUP-A now." Press OK. → The start screen, without stick A.
- [ ] Both sticks are plugged in for you. Select stick A, and press stick B's Eject button. → A pop-up: "You can pull out BACKUP-B now." Press OK. → Stick B has left the list, and stick A is still selected, with "Start backup" below it. <!-- vm: plug A; plug B -->

## Updating

- [ ] Close Babawus. The script builds a package one patch version newer on the host and copies it into Downloads (this takes a few minutes). Then {{Update}}. → It installs over the old one, as an update. <!-- vm: newer-package -->
- [ ] Start Babawus. → It runs, in English, and stick A and its history ("Show history") are as before.
- [ ] Run `ls /usr/share/babawus/languages`. → `da.toml  de.toml  en.toml  fr.toml`: the update kept the file added by hand.

## Uninstalling

- [ ] Close Babawus. In a terminal, run {{Uninstall}}. → It asks for your password and removes Babawus. Then {{Find}}. → No "Backup" entry.
- [ ] Run `ls /usr/share/babawus/languages`. → Only `fr.toml`, the file added by hand, is left. Remove it and its folder with `sudo rm -r /usr/share/babawus`.
- [ ] Run `ls -a {{Mounted}}/BACKUP-A`. → `.babawus` and `backup` are still there: uninstalling changes nothing on a stick.
- [ ] Run `ls ~/.config/babawus ~/.local/state/babawus`. → `settings.toml` is still in `~/.config/babawus`, and `last_backup` in `~/.local/state/babawus`: uninstalling can't reach into home folders.
