# Babawus development environment setup

This guide explains how to set up the computers Babawus is developed and tested on, and records what was learned on them. Since 1.2.0 (issue 169), Babawus is developed on **the host**, a computer with Ubuntu and GNOME on Wayland that also runs the VMs. **The test VMs**, one per distribution, run on the host under libvirt and are for sticks, the desktop and the release checklist; Ubuntu 26.04 and Linux Mint 22.3 were made on 2026-11-25 (T-126, T-127). [TestSetup.md](TestSetup.md) explains what each part of the set-up is for and how they fit together; this guide has the steps. The host is described as it is on 2026-11-19. Until 2026-11-25 the test machine was a Linux Mint VM in VirtualBox; what was learned on it is under "Discoveries".

The steps are split between **You** (things that need `sudo` on the host, a password, an account or a physical USB stick) and **Claude** (everything that can be done from a session without a password).

## Building and testing

Babawus is a Cargo workspace: `crates/babawus-core` holds all logic and no UI code, and `crates/babawus` is the thin GTK 4 UI on top. See [Requirements.md](projectmgt/Requirements.md) for what it must do. [Tasks-Open.md](projectmgt/Tasks-Open.md) lists all outstanding work, so add anything that is left for later there.

To build, install Rust, `cargo-deb`, `cargo-about` and `libgtk-4-dev`, then use the commands below. The rest of this guide explains how to set up the host and rebuild the test VM.

| Task | Command |
| --- | --- |
| Run the application | `cargo run -p babawus` |
| Run the unit tests | `cargo test` |
| Also run the tests on real file systems (needs passwordless `sudo`, so only in a test VM and in CI) | `cargo test -- --include-ignored` |
| List the USB media as Babawus sees them, and follow changes | `cargo run -p babawus-core --example media -- --follow` |
| List the drives Babawus may format, or format one (this erases it) | `cargo run -p babawus-core --example format` |
| List the USB media, or eject one | `cargo run -p babawus-core --example eject` |
| Add this computer and account to a mounted Babawus medium, with what to back up, without the configuration editor | `cargo run -p babawus-core --example add_account -- <medium root> Documents` |
| The manual checklist to run on real sticks before each release | [ReleaseChecklist.md](projectmgt/ReleaseChecklist.md) |
| Check formatting and lints | `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` |
| Run clippy and the unit tests on every supported distribution, in podman containers (`--list` names them; give names to run only those) | `containers/check.sh` |
| Build the `.deb` package, with the licences of the crates it is built from in `THIRD-PARTY-LICENSES` | `containers/licences.sh && cargo deb -p babawus` |
| Build the `.deb` in the Ubuntu 24.04 container and the `.rpm` in the Fedora one, and check that each installs in clean images of the distributions it is for (give `deb` or `rpm` to build only that one) | `containers/package.sh` |
| Download the `.deb`, the `.rpm` and their `SHA256SUMS` that CI built for main's newest commit, or the commit given, and check the sums; the folder is printed last | `vms/fetch-packages.sh [commit]` |
| Try the packages on every test VM, without Claude: install, a stick, and the tests on real file systems | `vms/smoke.py [--packages <folder>] [guest ...]` |

## The host

| Item | Value |
| --- | --- |
| Name | `bigdog`, which also runs the Claude desktop app and the test VMs |
| Operating system | Ubuntu 26.04.1 LTS, GNOME on Wayland |
| CPUs and memory | 32 CPUs, 62 GB |
| GTK | 4.22.4, newer than on Mint, so the `gtk4` crate's `v4_14` feature still sets what Babawus may use |
| Containers | podman 5.7.0, rootless |
| Claude access | Sessions run directly on the host |

The host is a computer that matters, so it has no passwordless `sudo` and no polkit rule for udisks2 (issue 169). On the host, Claude builds, runs `cargo test`, clippy and the containers. `containers/check.sh` builds an image for each distribution, from `containers/apt.Containerfile` or `dnf.Containerfile`, and keeps each one's build output in `target/containers/`; CI runs the same script, one distribution per job. `containers/package.sh` builds the `.deb` with `cargo-deb` in the Ubuntu 24.04 container and installs it with apt in clean images of Ubuntu 24.04 and 26.04, and builds the `.rpm` with `cargo-generate-rpm` in the Fedora container and installs it with dnf in a clean Fedora image. It puts the licences of the crates into each package as `THIRD-PARTY-LICENSES`, made by `containers/licences.sh` with `cargo-about`, checks each install with `ldd`, and leaves the packages in `target/containers/packages/`. CI does the same, the `.deb` in a job of its own and the `.rpm` in its Fedora job. Both scripts take the distributions from `containers/common.sh`. The tests on real file systems need both, so they run in CI and, when needed, in a test VM over SSH. Claude can't click or take screenshots on the host's own Wayland desktop, so you try the window on the host yourself; Claude drives the window in the test VMs with `vms/driver.py`, which works on Wayland there.

### 1. Install packages (You)

Ubuntu's desktop install already has most of what is needed. Install what is missing:

```bash
sudo apt-get install -y build-essential pkg-config libgtk-4-dev exfatprogs e2fsprogs acl udisks2 podman git gh
```

### 2. Sign in to GitHub (You)

Run `gh auth login` and sign in as `ziggymax`. Choose GitHub.com, HTTPS and "Login with a web browser". Open the address it shows, enter the code, and approve the request: a request that isn't approved ends with `access_denied`. `gh` then signs Git in too, and keeps its token in the keyring. The token's scopes include `repo` and `workflow`: without `workflow`, GitHub rejects pushes that change `.github/workflows/`. `gh auth status` shows who is signed in.

### 3. Install Rust, cargo-deb and cargo-about (Claude)

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
```

```bash
"$HOME/.cargo/bin/cargo" install --locked cargo-deb
```

```bash
"$HOME/.cargo/bin/cargo" install --locked --features cli cargo-about
```

### 4. Verify the setup (Claude)

Configure Git and clone the repository:

```bash
git config --global user.name 'Steen K'
```

```bash
git config --global user.email 'steen@kroeyer.net'
```

```bash
gh repo clone ziggymax/babawus ~/Projects/babawus
```

Then run these from `~/Projects/babawus`. All of them should succeed:

```bash
cargo fmt --check
```

```bash
cargo clippy --all-targets --locked -- -D warnings
```

```bash
cargo test --locked
```

```bash
containers/licences.sh && cargo deb -p babawus
```

```bash
podman run --rm docker.io/library/ubuntu:24.04 cat /etc/os-release
```

A `.deb` built on the host depends on the host's newer libraries, so it is for trying out only. The `.deb` that is released is built on Ubuntu 24.04 (issue 169), with `containers/package.sh deb`. Finally, run `cargo run -p babawus` and check that the window opens.

## The test VMs

Each test VM is a guest in libvirt's user session on the host, defined by its file in `vms/` and driven by `vms/driver.py` (TestSetup.md, "The VMs" and "The driver"). `vms/driver.py --help` lists the commands, and `vms/driver.py list` shows the guests.

| Name for the driver (file in `vms/`) | Operating system and desktop | SSH on the host | VNC on the host |
| --- | --- | --- | --- |
| `ubuntu-26.04` | Ubuntu 26.04.1 LTS, GNOME on Wayland | `127.0.0.1:2601` | `127.0.0.1:5961` |
| `mint-22.3` | Linux Mint 22.3, Cinnamon on X11 | `127.0.0.1:2602` | `127.0.0.1:5962` |
| `fedora-45` | Fedora 45 Workstation, GNOME on Wayland | `127.0.0.1:2605` | `127.0.0.1:5965` |

Linux Mint was installed by hand on 2026-11-25, and Ubuntu and Fedora were built by `vms/build.py` on 2026-11-28 (see "Building a guest"); all are kept up to date with `vms/update.py` (see "Updating a guest" below); what each holds is listed in `babawus-<name>-clean.packages` next to its disk. All have 4 CPUs, 4 GB of memory and a 25 GB disk (`~/.local/share/libvirt/images/babawus-<name>.qcow2`), BIOS, and a 1280×800 screen. Each has the two accounts in `vms/accounts.toml`, with its test password: `tester`, an administrator with `sudo` that asks for no password, logged in automatically, and `standard`, without administrator rights. Both have the host's SSH key, and the keyboard layout is US. The screen never blanks, locks or sleeps, and a stick that is plugged in is mounted without a file manager window opening. Their `clean` snapshot is running, logged in as `tester`, with nothing open. To watch one:

```bash
virt-manager --connect qemu:///session --show-domain-console babawus-<name>
```

### How the guests work

This is what the driver does underneath, so that a guest can be reasoned about, and mended by hand, without reading `vms/driver.py` (T-166).

**Where things are.** Each guest is a libvirt domain, `babawus-<name>`, in the user session (`qemu:///session`), so it runs as the user, with no more rights than any other program of theirs. Its disk, `~/.local/share/libvirt/images/babawus-<name>.qcow2`, holds the installed system and its snapshots; the installers' ISOs and the stick images are in the same folder. `vms/<name>.xml` describes the guest, and `vms/driver.py define <name>` gives it to libvirt.

**The `clean` snapshot.** A snapshot is internal: it lives inside the guest's own qcow2 file, and holds both the disk and the memory of the running guest. `clean` was taken with the desktop logged in as `tester` and nothing open, so going back to it returns straight to that desktop, without a boot or a login. It holds the updated system, SSH, the settings above, and no Babawus. `vms/driver.py list` shows each guest's snapshots, and `virsh -c qemu:///session snapshot-info babawus-<name> clean` shows when one was taken. A guest has BIOS rather than UEFI firmware because libvirt can't take an internal snapshot of a guest with UEFI.

**Resetting a guest.** `vms/driver.py revert <name> clean` throws away everything done since the snapshot: an installed package, files, settings, a stick that was plugged in. The guest runs on at once from the snapshot's moment, and the driver forwards SSH to it again, since QEMU forgets the forward. Two things come back from the snapshot as they were then:

- **The clock** stands at the time the snapshot was taken, until the guest sets it. `apt` refuses package lists that seem to come from the future, so set it first: `vms/driver.py run <name> sudo date -s @$(date +%s)`. The smoke test does this after every revert.
- **A stick that was plugged in** is gone, because the snapshot had none. Plug it in again after a revert.

`vms/driver.py snapshot <name> clean` replaces `clean` with the guest as it is now, which is how a guest is saved after it has been updated. It takes about five minutes, since the guest's 4 GB of memory is written into the disk file, and the guest stands still meanwhile.

**Emulated sticks.** A stick image is a raw file on the host, the stick's bytes and nothing more. `vms/driver.py stick <file> 2G` makes an empty one, sparse, so that it only takes room on the host as it fills; a bare file name means a file in the images folder. `vms/driver.py plug <name> <file>` hot-plugs it into the guest's USB 3 controller as a removable USB disk, so the guest sees a USB stick arrive exactly as when one is put in a port: udisks2 reports it as a removable USB drive, the desktop mounts it (at `/media/tester/<label>` on Linux Mint, `/run/media/tester/<label>` on Ubuntu 26.04 and Fedora), and Babawus lists it. There are three slots, `--slot a`, `b` and `c` (`a` if none is given), each a libvirt device named `ua-stick-<slot>`, so that up to three sticks can be in at once, and each can be pulled out by its slot. `vms/driver.py unplug <name> --slot a` pulls it out without ejecting it first, as a user pulling it out of the port would. A slot that is in use can't take another stick until it is unplugged or the guest is reverted.

An image keeps what the guest wrote to it, so the same image gives the same stick next time. Copy one before a test that changes it, so that the original stays as it was: `cp --sparse=always <image> <copy>`. Don't plug the same image into two guests at once, and don't mount it on the host while a guest has it: both sides would write to it at once, and the file system on it would be damaged.

**Updating a guest.** `vms/update.py <name> [<name> …]` brings guests up to date before release testing, side by side (T-168): back to `clean`, with the clock set; `clean` kept as `clean-previous`; the system upgraded (apt or dnf, and the snaps or flatpaks); restarted until `tester` is logged in again; `vms/setup.py`'s step again; and saved as the new `clean`. It stops if Babawus is installed, before or after, since `clean` must never hold it. It writes the guest's package list to `babawus-<name>-clean.packages` in the images folder, keeping the one before as `babawus-<name>-clean-previous.packages`, and prints a summary to paste into that guest's release checklist issue: the release, the kernel, GTK 4, GLib and udisks2. With two snapshots, and the upgrade, it takes about a quarter of an hour, for the three guests side by side as for one; the guests are paused while a snapshot is written. If an update breaks something, `vms/driver.py revert <name> clean-previous` returns to the guest before it, and `vms/driver.py snapshot <name> clean` makes that the `clean` again.

**Accounts.** `vms/accounts.toml` lists the accounts every guest has, with their test passwords, and `vms/setup.py` makes a guest have exactly those (issue 192). Commands go over SSH as `tester` unless `--as standard` is given to `run`, `launch` or `copy`, and no password is needed for either. `vms/driver.py login <name> standard` logs the desktop in as `standard`: it changes the display manager's automatic login (GDM's `custom.conf`, LightDM's `lightdm.conf`) and restarts it, so the session on the screen ends without asking and nothing is typed at a login screen; `login <name> tester` goes back. Where a guest asks for a password, such as for Ext4 or `standard`'s `sudo`, `vms/driver.py password <name> <account>` types it from the file. Claude never runs that one, nor types a password itself; the user does, or a script the user starts (CLAUDE.md).

**Real sticks.** For hardware steps, such as speed or pulling out a stick during a backup, a real stick is passed through from the host. `vms/driver.py sticks` lists the USB sticks on the host by serial number, `vms/driver.py pass <name> <serial>` hands that stick's USB device to the guest, and `vms/driver.py unpass <name>` gives it back. While the guest has it, the host doesn't see it. Only one real stick, and one guest, at a time. It needs the udev rule below, since QEMU runs as the user and must open the stick's USB device.

### Building a guest

`vms/build.py <guest>` builds a guest from scratch with no one at it (T-169, T-170, issue 192); so far for `ubuntu-26.04` and `fedora-45`. It needs `xorriso` on the host besides libvirt (`sudo apt install xorriso`, You, once). It:

1. downloads the installer's ISO into the images folder, unless it is there, and checks its SHA-256 against the distribution's list every time;
2. with `--replace`, puts the guest that is there aside (below); without it, a guest that is there stops the build;
3. installs it with the distribution's own unattended installer: the installer's kernel boots straight from the ISO, and reads its answers, with the first administrator's password hash, the host name and the host's SSH key filled in, from a small seed ISO in a second drive; the guest turns itself off when it is done, and is defined again from its template, booting from its disk:
   - **Ubuntu** boots the Desktop ISO with `autoinstall` on the command line, so that it doesn't ask before erasing the disk, and reads `vms/ubuntu-26.04.autoinstall.yaml` as cloud-init's user-data from a seed labelled `CIDATA`;
   - **Fedora** boots the Everything netinstall ISO, since the Workstation Live ISO can't take a kickstart, with `inst.ks`, `inst.text` and `inst.noninteractive`, and reads `vms/fedora-45.ks` as `ks.cfg` from a seed labelled `OEMDRV`; Workstation's packages, `@^workstation-product-environment`, come from Fedora's mirrors with the updates;
4. sets it up with `vms/setup.py`'s step, updates it as `vms/update.py` does, and restarts it until `tester` is logged in;
5. makes two empty 16 GB stick images for it, `<guest>-a.img` and `<guest>-b.img`, unless they are there, the release checklist's stick A and stick B;
6. writes its package list and saves it as `clean`.

Its working files, the kernel, initrd and seed ISO, and a screenshot every five minutes while the installer runs, are in `build-<guest>/` in the images folder. To watch, open the guest in virt-manager.

**Putting a replaced guest back.** `--replace` deletes nothing, except a guest with no snapshot at all, which can only be a build that didn't finish: the old disk becomes `babawus-<guest>.qcow2.before-build`, and its definitions `babawus-<guest>.before-build.xml` and `babawus-<guest>.before-build.snapshot-<name>.xml`, all in the images folder. A build refuses to start while these are there. Once the new guest is trusted, delete them. To go back to the old guest instead, in the images folder:

```bash
virsh -c qemu:///session destroy babawus-<guest>; virsh -c qemu:///session undefine babawus-<guest> --snapshots-metadata
```

```bash
mv babawus-<guest>.qcow2.before-build babawus-<guest>.qcow2 && virsh -c qemu:///session define babawus-<guest>.before-build.xml
```

```bash
for f in babawus-<guest>.before-build.snapshot-*.xml; do virsh -c qemu:///session snapshot-create babawus-<guest> "$f" --redefine; done
```

Redefine `clean-previous` before `clean`, so that `clean` is the current snapshot.

### Making a guest by hand

All three guests were first made this way (T-126, T-127, T-124), and Linux Mint still is until it can be built (T-171). Each guest gets the next SSH and VNC ports in its file in `vms/`; ports 2603, 2604, 5963 and 5964 belonged to the Ubuntu 24.04 and Debian 13 guests, which T-133 removed.

1. **Install libvirt (You, once).** On Ubuntu 26.04 the host already had libvirt, QEMU and `python3-libvirt`; otherwise install `qemu-system-x86 libvirt-daemon-system virt-manager python3-libvirt`. Nothing more is needed for the user session, apart from membership of the `kvm` group.
2. **Download the installer (Claude).** The ISO goes into `~/.local/share/libvirt/images/`, checked against the distribution's SHA-256 list.
3. **Define and start the guest (Claude).** `vms/driver.py define ubuntu-26.04`, then `vms/driver.py start ubuntu-26.04`. The guest boots the installer from the ISO, since its disk is empty.
4. **Install (Claude, and You for the password).** Claude clicks and types through the installer with the driver: English, US keyboard, no extra codecs or proprietary software, erase the (virtual) disk, no encryption or LVM, name "Tester", user `tester`, logging in automatically. For the password, you type `tester`'s from `vms/accounts.toml` in virt-manager, or run `vms/driver.py password <name> tester` while the field has the focus. Restart, `vms/driver.py eject <name>`, and press Enter when asked to remove the medium. Claude goes through the welcome screens: on Ubuntu it skips Ubuntu Pro and leaves location and reports off; on Mint it unticks "Show this dialog at startup". On Mint the installer takes about ten seconds to appear after its icon is double-clicked. Where the distributions differ:

   - **Fedora 45** asks for the language in its own language: search the list for "English (United States)". Set the host name with "edit" on the review page. Fedora makes the user at the first boot, in GNOME's setup: location services off, Copenhagen, no third-party repositories, then "Tester" and `tester`'s password, typed as above. Its SSH server is installed but off, and GNOME's setup logs in only that once, so Claude starts `sshd` instead of installing it, and turns on automatic login (step 5).
   - **Eject the ISO only once the guest asks to remove the medium, or has booted from its disk.** Ejecting it while Fedora's live system was still running made its restart hang, and the guest had to be turned off. The disk comes first in the boot order, so a guest that restarts with the ISO still in boots its installed system anyway.
5. **SSH and sudo (Claude, and You for the password).** In a terminal in the guest (on GNOME, Fedora doesn't open one with Ctrl+Alt+T, so Claude finds it in the overview's search), Claude puts the host's public key into `~/.ssh/authorized_keys` and runs `sudo apt-get install -y openssh-server`, or on Fedora `restorecon -R ~/.ssh && sudo systemctl enable --now sshd`, and you type `tester`'s password, or run `vms/driver.py password <name> tester --enter`. Then Claude runs, in the same terminal, while `sudo` still remembers the password:

```bash
echo 'tester ALL=(ALL) NOPASSWD:ALL' | sudo tee /etc/sudoers.d/tester && sudo chmod 440 /etc/sudoers.d/tester && sudo visudo -c
```

   `vms/setup.py`, in step 6, needs this `sudo` without a password, and turns on Fedora's automatic login, which its installer doesn't.

6. **Updates and settings (Claude).** Over SSH: `sudo apt-get update && sudo apt-get -y full-upgrade`, or on Fedora `sudo dnf -y upgrade`, and reboot. Then `vms/setup.py <name>`, the step all guests share (T-167): it makes the accounts in `vms/accounts.toml`, gives them the host's SSH key, keeps their first login free of welcome screens, sets the desktop's defaults for every account (the screen never blanks, locks or sleeps, so that screenshots stay readable and the driver isn't locked out; the file manager opens no window for every stick, which can keep a stick busy, see "Discoveries"), and logs `tester` in automatically. It can be run again at any time.

7. **Snapshot (Claude).** With the desktop logged in and nothing open: `vms/driver.py snapshot <name> clean`.

### Real sticks (You, once)

Passing a real stick through needs the udev rule in `vms/`, installed on the host:

```bash
sudo install -m 644 vms/70-babawus-usb-storage.rules /etc/udev/rules.d/
```

```bash
sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=usb
```

Then `vms/driver.py sticks` lists the sticks on the host, `vms/driver.py pass <name> <serial>` passes one through, and `vms/driver.py unpass <name>` gives it back. The test sticks A and B are both Kingston DataTraveler 3.0; A is serial `08606E694BE4E320B7282A6C`.

### The guests' SSH host keys

The driver keeps the guests' SSH host keys in a file of its own, `~/.local/share/libvirt/babawus-known_hosts`, apart from `~/.ssh/known_hosts`. A guest's key is added the first time the driver reaches it, by its address on the host, such as `[127.0.0.1]:2601`. After that, a different key at that address is refused, as a guard against talking to the wrong machine. So the file needs a change whenever a guest's key changes or its port is freed:

- **A guest is installed again** on its port: remove the old key before the driver first reaches the new guest. `vms/build.py` does this itself.
- **A guest is removed**, or its port moves: remove its key, so that a later guest on that port isn't refused.

To remove the key of the guest on port 2603, for example:

```bash
ssh-keygen -R '[127.0.0.1]:2603' -f ~/.local/share/libvirt/babawus-known_hosts
```

`ssh-keygen` keeps the file as it was in `babawus-known_hosts.old`, which can be deleted. The entries are hashed, so `ssh-keygen -F '[127.0.0.1]:2603' -f ~/.local/share/libvirt/babawus-known_hosts` is the way to see whether a port has one.

### Removing a guest

As the Ubuntu 24.04 and Debian 13 guests were removed (T-133), with your yes, since it can't be undone:

1. Turn it off and remove it from libvirt, with its snapshots: `vms/driver.py destroy <name>`, then `virsh -c qemu:///session undefine babawus-<name> --snapshots-metadata`. The `clean` snapshot is inside the disk, so it goes with it.
2. Delete its disk, `~/.local/share/libvirt/images/babawus-<name>.qcow2`, and its installer ISO if nothing else uses it.
3. Remove its SSH host key, as above.
4. Delete its file in `vms/`, take it out of `GUESTS` in `vms/smoke.py`, and update the table above and TestSetup.md.

### What was learned

- **passt doesn't work in the user session on Ubuntu 26.04.** Its AppArmor profile lets neither libvirt nor the user signal it, so it outlived its guest and kept port 2601 until `sudo kill`, and the guest got no DHCP answer from it. The guests use QEMU's own network, and the driver forwards SSH itself (issue 170).
- **BIOS, not UEFI**, because libvirt can't take an internal snapshot of a guest with UEFI firmware.
- **The guest draws a moment behind** what the driver sends: take a screenshot a second after typing.
- **A notification can cover the top of the screen**, such as "Connection failed" or "Updates Available", over a window's buttons; close it with its × first.

## Discoveries

Most of these were found on the Linux Mint VM in VirtualBox that was the test machine until 2026-11-25, as user `steen`; they hold for Mint and its sticks, wherever it runs.

### Cinnamon and loop devices

- **Automounting:** an image that already held a file system was mounted under `/media/steen/` as soon as `udisksctl loop-setup` attached it. Scripts that mount it themselves then fail with `AlreadyMounted`.
- **What works:** attaching a blank image with `sudo losetup`, then formatting and mounting it. This doesn't trigger the automount, and it is what the test helper does. Re-attaching an image that already has a file system this way hasn't been tested.
- **Open windows:** the desktop treats anything mounted below the home folder as a user's volume. With `org.cinnamon.desktop.media-handling automount-open` on, a mount below `target/` opened a file manager window, which sometimes kept the mount busy so that `umount` failed and the loop device stayed behind. This happened at random, also in passing runs. So the test helper mounts in the system's temporary folder, and unmounts with `--lazy`. After that change, 26 runs opened no windows and left nothing behind.
- **Detaching:** after `udisksctl unmount`, a loop device set up through udisks2 can detach by itself. A following `udisksctl loop-delete` then fails with `No such device or address`, which is harmless.
- **Leaks:** if a script stops before detaching, the loop device stays attached even after its image is deleted. `losetup -a` shows these with `(deleted)`.

### File systems

- **Ext4 ACLs:** `/etc/mke2fs.conf` sets `default_mntopts = acl,user_xattr`, and a new file system reports `acl` as a default mount option. A format through udisks2 on a real stick confirmed this, so the `tune2fs -o acl` step and its `pkexec` fallback aren't needed on Mint 22.
- **Ownership comes first:** `setfacl` on the root folder of a new Ext4 file system fails with `Operation not permitted` while root owns it, and works after a change of owner. This matches the order in Requirements.md, where `take-ownership` comes first.
- **Full media:** tiny images really do fill up, and writes fail with `StorageFull` on both exFAT and Ext4.
- **exFAT names:** a trailing dot is silently dropped, and a trailing space is kept. Only control characters below `0x20` are refused.
- **exFAT case:** comparing names uses a table stored on the medium, not Unicode. Of 1,052 related pairs tested, 275 did not count as the same (for example `ı` and `I`), and 27 Greek pairs count as the same although simple upper-casing keeps them apart. `tests/exfat_case.rs` reads the table that `mkfs.exfat` writes, and checks all 65,536 characters.
- **exFAT dates:** exFAT silently moves times before 1980 to 1980-01-01 00:00:00 UTC (315532800), and times after 2107 to 2107-12-31 23:59:59 UTC (4354819199). Only tests on real exFAT showed this.

### Formatting through udisks2

These results come from the Kingston stick, using the `Format` and `CreatePartition` D-Bus methods.

- **`mkfs` options:** the `mkfs-args` option of `Format` passes arguments on to `mkfs.ext4`. With `-m 0` and the initialisation options, the file system had 0 reserved blocks, and all 116 block groups were marked `ITABLE_ZEROED`. Without them, it had 189,222 reserved blocks and no zeroed groups.
- **Background initialisation:** no `ext4lazyinit` thread appeared in the controlled check, right after mounting or 20 seconds later. One thread was counted in an earlier, less controlled run, and that wasn't explained.
- **Ownership:** `take-ownership` leaves the root folder owned by the user with mode `0700`. The user can then set `0777` and the default ACL without root.
- **Format times:** Ext4 took 50–62 seconds with the options and 29 seconds without, and exFAT took 0.3 seconds.
- **D-Bus timeout:** GIO's default call timeout is 25 seconds, which is shorter than every Ext4 format here, so Babawus sets a long timeout on the call.
- **Partition types:** `0x83` for Ext4 and `0x07` for exFAT on the MBR were checked on the stick, and both GPT types on loop devices by the integration tests.
- **No automount after formatting:** Cinnamon didn't mount the stick after a format, so Babawus has to mount it itself.
- **Finding block groups:** when counting groups in `dumpe2fs` output, match `^Group [0-9]`. A plain `^Group ` also matches the "Group descriptor size" line.

### Formatting in Babawus

Babawus's own formatting, through udisks2, on the 16 GB Kingston stick:

- **Times:** Ext4 took 57.7 seconds and exFAT 3.0 seconds, including unmounting, partitioning, mounting and creating the configuration.
- **Ext4 result:** the root folder, `.babawus` and `backup` were owned by the user with mode `0777`, the default ACL was set, there were no reserved blocks, and every block group was initialised. No `ext4lazyinit` thread was running afterwards.
- **The old file system came back:** when an old partition started where the new one did, the new one showed the old file system, and Cinnamon mounted it while udisks2 was wiping it. Babawus now wipes the old partitions first (see issue 61).
- **Loop devices detach themselves:** when udisks2 mounts a loop device for the user who set it up, it sets the device to detach itself once unmounted. Reformatting one in a test then fails, because unmounting it removes the device. The test turns that off again with the `SetAutoclear` method.
- **Setting up loop devices at once:** two `udisksctl loop-setup` calls at the same time can pick the same free device, and one fails with "Device or resource busy". The test helper sets them up one at a time.
- **Ejecting:** unmounting and powering off the stick took 0.2 seconds. udisks2 sent it `SYNCHRONIZE CACHE` and `START STOP UNIT`, and removed it from the USB bus, so it left the VM. It came back once it was attached again from the host. With a file open on the stick, unmounting failed with udisks2's `DeviceBusy` error.
- **Permissions in CI:** polkit lets the user of the active desktop session use udisks2. GitHub's runner has no such session, so CI adds a polkit rule for its own user.

### Speed on a real stick

Measured once on the 16 GB Kingston stick, copying through `.babawus/tmp/` and renaming, as Babawus does. Directories weren't synced, so a real run may be a little slower.

| Test | Ext4 | exFAT |
| --- | --- | --- |
| 4 KiB files, `fsync` per file | 59 files/s | 67 files/s |
| 4 KiB files, one sync at the end | 78 files/s | 228 files/s |
| 64 KiB files, `fsync` per file | 31 files/s | 54 files/s |
| 64 KiB files, one sync at the end | 38 files/s | 125 files/s |
| One 512 MiB file | 16.6 MiB/s | 21.8 MiB/s |

Two further results show that writes mostly reach memory first, not the stick:

- **Large files:** on exFAT, all 512 MiB were "written" in 0.6 seconds, and `fsync` then took 20.1 seconds.
- **After `fsync`:** on Ext4, a final sync still took 8.6 seconds after 1000 files had each had their own `fsync`. On exFAT it took no time.

Flushing in chunks costs nothing measurable. Copying 256 MiB to exFAT, twice for the smaller sizes:

| Chunk size | Speed | Longest wait for the counter |
| --- | --- | --- |
| 1 MiB | 20–22 MiB/s | 0.9 seconds |
| 4 MiB | 22 MiB/s | 1.4 seconds |
| 16 MiB | 22 MiB/s | 1.6 seconds |
| 64 MiB | 21 MiB/s | 3.5 seconds |
| 256 MiB, so no chunks | 22 MiB/s | 11.9 seconds |

### USB sticks

- **Detecting removable devices:** udisks2 reports the stick as `Removable: true` but `MediaRemovable: false`, because the stick and its medium are one unit. To decide what to offer for formatting, Babawus must use `Removable`, together with `ConnectionBus: usb`.
- **Other udisks2 properties:** the stick also reports `HintSystem: false`, `Ejectable: true` and `CanPowerOff: true`, so eject and power off should be possible.
- **Automounting:** Cinnamon mounts a passed-through stick under `/media/steen/` as usual, also when the VM boots with the stick attached.
- **Read-only mounts:** udisks2's `ReadOnly` is about the device, so a stick mounted with `-o ro` still reports `false`. Babawus checks the mount itself with `statvfs`.
- **Change signals:** a single unmount or mount reached Babawus as up to seven separate D-Bus messages, spread over more than one pass of the main loop. Gathering them for 100 ms turned each change into one update.
- **Loop devices:** udisks2 reports a loop device's file system, label and mount points like any other, with `/` as its drive. So the integration tests can check what udisks2 reports, but a loop device never counts as a USB medium.
- **Device names change:** after a reboot with the stick attached, the stick was `/dev/sda` and the system disk `/dev/sdb`, the reverse of before. Never use a device name from an earlier session: look the stick up by model first, for example with `lsblk -o NAME,TRAN,MODEL`. A model check is what stopped a test script here from using the wrong device.

### Build and packaging

- **GTK:** Mint 22.3 has GTK 4.14.5, so the `gtk4` crate uses the `v4_14` feature. Don't raise it above the supported platform.
- **Build times:** about 45 seconds for a first debug build and about a minute for a release build.
- **Disk use:** `target/` grows to several GB (7.2 GB on 2026-11-15). `cargo clean` gives the space back.
- **Packaging:** `cargo deb` must be given `-p babawus`, because the project is a workspace, and `containers/licences.sh` must run first, or `THIRD-PARTY-LICENSES` is missing.
- **Test images:** these go in the system's temporary folder, as `babawus-medium-*`, so that the desktop ignores them (see "Cinnamon and loop devices").

### System quirks

- **Restarting Cinnamon over SSH:** `cinnamon --replace`, run from an SSH session, leaves Cinnamon running in that session. Afterwards, popovers didn't show on the first try, new windows opened behind others, and Captain's "Install Package" did nothing. Logging out and in again put it right. Restart Cinnamon at the computer instead, or log out.
- **GUI runs over SSH have no session bus:** a second start then can't find the first, so it shows "Babawus is already open" instead of raising the window. To test that, run both inside `dbus-run-session`.
- **Package flags:** after the original setup, `build-essential`, `g++` and `g++-x86-64-linux-gnu` were installed but marked for removal (`ri` in `dpkg -l`). The cause wasn't found. If it happens again, run `printf 'build-essential install\ng++ install\ng++-x86-64-linux-gnu install\n' | sudo dpkg --set-selections`.
- **Held-back updates:** `apt` may hold back a package with `(phased 40%)` in `apt-cache policy`. Ubuntu is rolling it out gradually, and it arrives by itself later.
- **Guest Additions:** the Guest Additions packages aren't installed. The kernel's own `vboxguest` module is loaded, and nothing so far has needed more.
- **Slow package mirror in CI:** Ubuntu's mirror once delivered at 24 kB/s, which took a run from one minute to nearly thirteen. CI now caches the downloaded packages and uses a short `apt` timeout. `apt-get update` still needs the mirror.
- **Graphics warnings:** the app prints `libEGL warning: DRI3 error` on this VM, and its window still works. This is probably because the VM has no accelerated graphics, but that hasn't been confirmed.
- **Polkit:** the VM has a rule, `/etc/polkit-1/rules.d/49-babawus-dev.rules`, that lets `steen` use every udisks2 action without a password, so that tests and Claude's sessions over SSH can format and unmount. That, not SSH, is why formatting the real stick never asked for a password here, Ext4 included. Without the rule, Mint asks the desktop user for nothing on exFAT, and asks for an administrator's password on Ext4 and for unmounting another account's stick (T-024, issues 108 to 110). To see what an ordinary computer would ask, move the rule away for a moment, ask `pkcheck --action-id <action> --process <pid>` about a Babawus started from the desktop menu (one started over SSH belongs to the SSH session), and put the rule back. The rule:

  ```js
  // Development VM only: let the dev account use udisks2 from SSH sessions.
  polkit.addRule(function(action, subject) {
      if (action.id.indexOf("org.freedesktop.udisks2.") == 0 && subject.user == "steen") {
          return polkit.Result.YES;
      }
  });
  ```
- **A second account:** `testuser`, a Standard account made in Users and Groups, for testing without administrator rights. A mount stays after its account logs out, under `/media/<that account>/`, which no other account can open, so pull the stick out and plug it back in after changing accounts.

## Security notes

These settings are fine for a disposable test VM, and wrong for a computer that matters:

- `tester` can run anything as root without a password, and so can anything the driver runs in the guest.
- The accounts' passwords are in `vms/accounts.toml`, in a public repository, so that scripts can log in and answer a password prompt. Never use them anywhere else.
- SSH still accepts passwords. It listens only on the host's `127.0.0.1`, through QEMU's forward; set `PasswordAuthentication no` if a guest ever becomes reachable from outside the host.
- The guests hold no GitHub token or other secret; keep it that way.

## Not kept in the repository

If the host is lost, these are gone unless they are backed up:

- Claude's memory, in `~/.claude/projects/` on the host. This guide covers everything that matters from it.
- The test VMs, in `~/.local/share/libvirt/images/`. They can be made again as above.
- Work that hasn't been pushed to GitHub.
