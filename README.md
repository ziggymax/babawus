# Babawus

![Babawus logo](assets/BabawusLogo-NoText-plain.svg)

**BA**sic **BA**ckup **W**ith **U**sb **S**torage

## Contents

- [General concept](#general-concept)
- [Getting your files back](#getting-your-files-back)
- [A reminder at login](#a-reminder-at-login)
- [Adding a language](#adding-a-language)
- [Built-in help](#built-in-help)
- [Choice of file system](#choice-of-file-system)
- [Supported platforms](#supported-platforms)
- [Installing and uninstalling](#installing-and-uninstalling)
- [For developers](#for-developers)
- [Document map](#document-map)
- [The motivation behind Babawus](#the-motivation-behind-babawus)
- [Use of AI](#use-of-ai---aissing-acing-it)
- [Licence](#licence)

Babawus is an application designed to make it easy to maintain backups of important files on detachable USB media (USB sticks). Think of it as the backup solution you might set up for your Gramps. Once it has been set up, all Gramps has to do is (and the order of the first two steps does not matter, should Gramps get confused):

1. Insert their USB stick
2. Start Babawus (just put a link to Babawus on their desktop, or in their dock)
3. Click a button
4. Remove the stick when Babawus says the backup is done.

That's it. The green elephant logo? Because it's cute and elephants never forget.

![The Babawus main window](assets/screenshot-main.png)

For the thinking behind Babawus, who it is for and why it works the way it does, see [Concept.md](projectmgt/Concept.md); for how it came about, see [The motivation behind Babawus](#the-motivation-behind-babawus).

## General concept

All configuration and data are stored on the stick. The aim is ease of use, not complete data security so saved files are not encrypted (yet - may come in a later release). So keep the backup USB media safe somewhere (good advice in any case). But Babawus does protect against:

- **Hardware loss**: a dead disk, or a computer that is stolen, broken or destroyed.
- **Accidental deletion** of files.
- **Accidentally overwritten files**: a document saved over or emptied by mistake. The previous version is kept on the medium.
- **Corrupted files**: a damaged file is backed up as a new version, and the previous, good version is kept.

Ransomware is partly covered: encrypted files are backed up as new versions, but the older, good versions survive, as long as the medium was not plugged in during the attack.

**The stick belongs to Babawus.** Setting up a stick for Babawus erases everything on it, so you can't set aside part of a stick that you already use for something else. You can put other files on it afterwards, but Babawus doesn't promise to leave them untouched, so use the stick for backups only.

Once a stick is set up, Babawus never deletes the backup of a file because you deleted the file on the computer. The only backups it ever removes are the oldest versions beyond the number you have chosen to keep (10 by default, 1 to 99). Formatting the stick again erases everything, backups included.

Babawus makes sure that your files have really reached the stick, and aren't still waiting in the computer's memory, by writing them in small chunks and flushing each one (`fsync`). On the stick we measured, this cost nothing noticeable for large files, but made copying many small files up to 3.4 times slower. [Concept.md](projectmgt/Concept.md#writing-straight-through-to-the-medium) has the reasons and the figures.

Each stick keeps a log of every backup made to it, so you can see what happened if something went wrong. It is kept below 1 MB, enough for several thousand entries, by removing the oldest runs; the last run of each account is always kept. Babawus has a built-in log viewer, and the log is plain text, so it can also be read in any text editor. [UserGuide.md](UserGuide.md) explains where to find it.

The simple day-to-day backup operations are by design very easy to carry out. The more tricky setup stuff that involves things like formatting USB sticks and tuning settings is kept under Advanced in the menu, behind a "You are entering a dangerous area, are you sure you want to do that?" warning.

## Getting your files back

Choose "Restore files…" for the stick, tick the files and folders you want back, and pick an older version of a file if you need one. You don't even need Babawus for it: the files on the stick are ordinary files in ordinary folders, so you can copy them back with any file manager, on any computer that can read the stick.

## A reminder at login

Babawus can remind a user at login when their last backup is too long ago, and offer to start one. Tick "Remind me at login" in the menu, under Advanced, and at each login Babawus checks whether the last backup is more days ago than configured (7 by default). If not, Babawus quietly closes, but if too many days have passed since the last backup, Babawus asks the user whether a backup should be run. It works on every desktop; [UserGuide.md](UserGuide.md) explains it.

## Adding a language

Babawus comes in English, German and Danish. Other languages can be added as language files, without a new build: [AddingALanguage.md](AddingALanguage.md) explains how.

## Built-in help

There is a built-in help system that provides general info and specifics on all error messages.

## Choice of file system

Babawus allows you to create USB backup media in two different file systems:

- **exFAT** Read- and writeable on almost any platform. Good for cross-platform usage.
- **Ext4** For Linux use only. Stands up better to a medium pulled out during a run (or other mishaps), and stores any name Linux allows. Ubuntu and Fedora don't open an Ext4 stick by themselves when it is plugged in: press "Open" in Babawus, or open it in the file manager.

## Supported platforms

From Babawus 1.2.0, these Linux distributions are supported, each with the desktop it comes with:

| Distribution | Desktop | Package |
| --- | --- | --- |
| Linux Mint 22.x | Cinnamon | `.deb` |
| Ubuntu 24.04 LTS and 26.04 LTS | GNOME | `.deb` |
| Fedora 45 | GNOME | `.rpm` |

Windows is planned; macOS is not.

**How the packages are tested.**

- **Every change** is built, and its automated tests run, on each of these distributions, in GitHub's CI. The tests that format and fill real USB file systems run on Ubuntu 24.04, the base of Linux Mint 22. The `.deb` is installed in clean Ubuntu 24.04 and 26.04, and the `.rpm` in a clean Fedora 45, to check that everything it needs comes with it.
- **Every release** is tested on the very `.deb` and `.rpm` that are released, which GitHub builds. They are installed as a user would in a virtual machine for each distribution, Linux Mint 22.3 (Cinnamon, X11), Ubuntu 26.04 and Fedora 45 (both GNOME, Wayland), and tried there: first by an automated smoke test, which also runs the tests on real file systems, then by hand, on USB sticks. Ubuntu 24.04 has no machine of its own: Linux Mint 22 is built on its packages, so Mint's tests cover them.

Each release's notes say which distributions its files were tested on. [TestSetup.md](TestSetup.md) describes the set-up.

## Installing and uninstalling

Download the package for your distribution from the release on GitHub, and install it:

- **Linux Mint:** double-click the `.deb`, and choose "Install Package".
- **Ubuntu:** double-click the `.deb`. App Center opens, warning that the package comes from outside it; choose "Install".
- **Fedora:** in a terminal, in the folder with the package, run `sudo dnf install ./babawus-<version>-1.x86_64.rpm`. (Fedora's Software can't install a package file that was downloaded.)

Install a newer version the same way, except on Ubuntu, whose App Center only shows "Installed" for a package that is installed already: there, in a terminal, in the folder with the package, run `sudo apt install ./babawus_<version>-1_amd64.deb`. A newer version replaces the old one, and keeps the chosen language and everything on the sticks. Then start Babawus as [UserGuide.md](UserGuide.md) says: it is called "Backup" in the desktop's menus.

To uninstall Babawus, run `sudo apt remove babawus` on Linux Mint and Ubuntu, or `sudo dnf remove babawus` on Fedora. Your backups on the sticks are not touched. A few small files stay behind on the computer; [UserGuide.md](UserGuide.md) lists them and how to remove them.

## For developers

[DevEnvSetup.md](DevEnvSetup.md) explains how to build, test and package Babawus, and how to set up the development environment. [TestSetup.md](TestSetup.md) explains how Babawus is built and tested on every distribution: the containers, CI, the VMs and how they are driven. [ReleaseChecklist.md](projectmgt/ReleaseChecklist.md) says how a release is made and tested.

## Document map

Every document in the project, and who it is for, sorted by who it is for.

| Document | For | What it holds |
| --- | --- | --- |
| [README.md](README.md) | Everyone | This page: what Babawus is, what it protects against, how it came about, and where to read on |
| [Concept.md](projectmgt/Concept.md) | Everyone | What Babawus is and why: its purpose and limits, who it is for, and its everyday and advanced functions |
| [LICENSE](LICENSE) | Everyone | Babawus's licence, MIT |
| [UserGuide.md](UserGuide.md) | Users | The practical details: starting Babawus on each desktop, setting up the reminder at login, how the files are kept on the stick, where to find a stick's log, and what is left behind after uninstalling |
| [AddingALanguage.md](AddingALanguage.md) | Translators | How to write a language file for a new language and put it in place, without a new build |
| [DevEnvSetup.md](DevEnvSetup.md) | Developers | The steps for setting up the host and the test VMs, the commands for building and testing, and what was learned along the way |
| [TestSetup.md](TestSetup.md) | Developers | How Babawus is built and tested on every distribution: the containers, CI, the packages, the VMs, the driver and the smoke test, and why |
| [Requirements.md](projectmgt/Requirements.md) | Developers | The authoritative description of how Babawus behaves, with the glossary, the user stories and the technical requirements |
| [CLAUDE.md](CLAUDE.md) | Developers | How work on Babawus is done with Claude: where things are written, a task step by step, pull requests and the test VMs |
| [ReleaseChecklist.md](projectmgt/ReleaseChecklist.md) | Developers | How a release is made: the commands at its top, and the release test on each test VM, which `vms/checklist.py` runs |
| [Now.md](projectmgt/Now.md) | Developers | Where Babawus stands: the next release, its tasks and the open issues |
| [Roadmap.md](projectmgt/Roadmap.md) | Developers | Later releases and ideas, highest priority first |
| [history/](projectmgt/history/) | Developers | Per release, the tasks done and the issues resolved for it, with their decisions |

How the work is done with Claude is written down in [CLAUDE.md](CLAUDE.md), and the decisions, issues and per-release history are in [projectmgt/](projectmgt/).

## The motivation behind Babawus

In late 2026 I helped a relative with moving their laptop from Windows 10 to Linux Mint. The reason was that Microsoft insisted on wanting to replace Windows 10 with Windows 11 while at the same time saying that the laptop (an otherwise very nice and large HP ZBook with plenty of RAM, a large SSD disk and good graphics) was unfit for Windows 11 (probably its CPU or TPM). The transition from Windows 10 to Linux Mint worked very well for my relative, but during the migration process it became clear that some sort of systematic backup setup was needed. My relative kept a lot of important files on a very dispersed set of SD cards, USB sticks, micro SD cards, etc. The laptop had plenty of room on the SSD, so step 1 was to copy all these loose media into folders on the laptop and use the laptop to aggregate files henceforth. Step 2 would then be to have a *very simple* (my relative is not computer savvy in any way or form) way of doing periodic backups of the laptop SSD. Some kind of cloud backup was not viable for various reasons. So something along the lines of plugging in a USB stick and clicking a single button seemed the way to go.

Well, I thought, a single simple shell script could easily be used for copying some fixed set of folders and files to an attached USB stick - I can cook up a script and test it thoroughly in a few hours. But some sort of intelligent differential/incremental backup would be needed to back up only new or changed files to avoid (re-)copying several GB every time, which added a bit of complexity. Well, a good little Python program could certainly do that, so okay, perhaps it would take a couple of days for a backup solution. On top of that I became a little ambitious and decided that changed files should not simply be overwritten, it would be better to keep a history of older versions. Hhhmmm... my quick and dirty (but tested) solution had grown to several days at that stage. Of course I then looked around for some existing application but couldn't find any that seemed to have juuuust the right combo of simplicity and features. So I ended up deciding to have a go at rolling my own solution.

Right, then, what language to write such an application in? Next to coming up with a clever acronymic name for the project, the choice of programming language was the hardest initial decision. I have written tons of C and C++ and quite a bit of Java and C#, so it could be any of these. I have also dabbled a bit in Rust and on a whim I decided I would write this project in Rust to try the language out on a real little project and use an AI to help speed the whole process up.

So my estimate for this project went up from a day or two to write a smallish script to "unknown number of days". In hindsight that turned out to be several weeks, even with help from Claude.

## Use of AI - aissing ("acing") it?

If you look around in the project you can immediately see that this project has been made with AI assistance. But as a person who has been programming and fiddling about with computers for 50 years, and making a living from it for 40+ years, I don't think it is fair to say this project is an example of "vibe coding". This project was not created on a Tuesday morning by asking Claude to "make me a simple application for doing backup on usb sticks". It took me around 3 full weeks with 5-6 hours spent per day to reach the first useful version from an initial concept description. Without using Claude it would probably have taken 5-6 times longer (i.e. 15–18 weeks), mostly to do research, improving my Rust and getting up to speed on the Rust universe at large.

We need a better term for skilled software engineers using AI to create exactly what they want. AISSE (**AI** **S**upported **S**oftware **E**ngineering)? Pronounced "ace"? Can be used as both a noun and a verb - "yeah, I aisse'd a small web application last weekend". Or "we used aisse to create a better solution for the blah-blah".

In any case, for this project all major and most minor design decisions are mine — reviewed and discussed with valuable input from Claude but still mine. Claude has written all the Rust code, I have looked at the code in selected places, but to be honest my Rust skills have not been improved much by this project.

## Licence

Babawus is under the MIT licence; see [LICENSE](LICENSE).
