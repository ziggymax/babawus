# Babawus's development, test and release set-up

This document explains how Babawus is built, tested and released on every distribution it supports, and how the parts fit together. [DevEnvSetup.md](DevEnvSetup.md) has the steps for setting up each machine; this document says what each one is for and why.


## The parts

| Part | What it is for | Where |
| --- | --- | --- |
| The host | Writing code, building, unit tests, the containers, and running the VMs | Ubuntu 26.04 with GNOME on Wayland |
| The containers | Building Babawus and running its unit tests on each distribution, and building and installing its packages | podman on the host, and the same scripts in CI |
| CI | The same as the containers, plus the tests on real file systems, on every pull request | GitHub Actions |
| The VMs | Installing the package as a user would, sticks, the desktop, and testing by hand before a release | KVM under libvirt on the host |
| The driver | Doing the same things to every VM: snapshots, screenshots, clicks and keys, commands, sticks | `vms/driver.py` on the host |

Babawus is built and unit-tested in one place, the containers, and the finished package is then tried in clean VMs. A VM never gets a build tree, only the package, so that a missing dependency or file shows up as a failure there.

## The host

The host is a computer that matters, so it has no passwordless `sudo` and no polkit rule for udisks2. Claude builds, runs the tests and the containers, and will drive the VMs, without a password. The user does the few steps that need `sudo` or hands.

The tests on real file systems format loop devices through udisks2, which needs those rights, so they don't run on the host: they run in CI and on the VMs. In a VM they need a polkit rule for udisks2, as CI has, which the smoke test installs.

## The containers

Each supported distribution has a container image, built from `containers/apt.Containerfile` or `containers/dnf.Containerfile`. `containers/common.sh` lists the distributions and their pinned images:

| Distribution | Image | Package |
| --- | --- | --- |
| Ubuntu 24.04 (and Linux Mint 22, which is built on it) | `ubuntu:24.04` | `.deb` |
| Ubuntu 26.04 | `ubuntu:26.04` | `.deb` |
| Fedora 45 | `fedora:45` | `.rpm` |

- `containers/check.sh` runs clippy and the unit tests in each container.
- `containers/package.sh` builds the packages and installs each one, with all its dependencies, in a clean image of every distribution it is for, as a user would. It checks that `ldd` finds every library `/usr/bin/babawus` needs, and that the language files and `THIRD-PARTY-LICENSES` are installed.

Each container keeps its build output and downloaded crates in `target/containers/<name>/`, so a second run is quick. The tools the packages are built with, `cargo-deb` and `cargo-about`, are kept there too, rather than in the images.

Containers have no desktop and no USB, so they can't try the window or a stick. That is what the VMs are for.

## CI

CI runs on every pull request and every push to main, with the same scripts as the host:

- **check:** fmt, clippy, the Windows build of `babawus-core` and `babawus-windows`, and all tests, including those on real file systems, directly on an Ubuntu 24.04 runner, where a polkit rule lets the runner use udisks2.
- **check (ubuntu-26.04, fedora-45):** `containers/check.sh` for each of these. The Fedora job also builds the `.rpm` and installs it in a clean Fedora.
- **package (deb):** builds the `.deb` in the Ubuntu 24.04 container and installs it on Ubuntu 24.04 and 26.04.
- **packages:** keeps the `.deb` and the `.rpm` that the jobs above built, with a `SHA256SUMS` file, as the run's artifact `packages`. A pull request keeps only its newest: the job deletes the packages of its older runs, and its two hand-offs, so that a pull request's packages can be tried on a VM without old ones piling up. Main keeps the packages of every commit until GitHub drops them, after 90 days, so that a commit's packages can be tested on the VMs for as long as that takes. `vms/fetch-packages.sh [commit]` downloads them and checks the sums.
The Ubuntu containers set apt up with `containers/apt-setup.sh`: a short timeout and retries, and in CI the runner's own mirror (`UBUNTU_MIRROR`) in place of Ubuntu's, which on a slow day took a job past its 30 minutes.

## Packages

- **One `.deb`** serves Linux Mint and both Ubuntus. It is built on Ubuntu 24.04, the oldest of them, so that it works on the newer ones too. Debian is no longer supported.
- **One `.rpm`** serves Fedora, with Fedora's package names for its dependencies.
- Both install Babawus's MIT licence and `THIRD-PARTY-LICENSES`, the licences of the crates it is built from, made with `cargo-about`.
- An interim version such as 1.2.0-alpha.1 is numbered `1.2.0~alpha.1` in both, so that it sorts before 1.2.0.

For a release, GitHub builds both packages, the smoke test and the tests by hand run on those very files, and the same files are attached to the GitHub release, with their `SHA256SUMS`.

## The VMs

There are three VMs, each with the desktop its distribution ships: Linux Mint 22 with Cinnamon on X11, Ubuntu 26.04 and Fedora 45, both with GNOME on Wayland. Two VMs are enough for the `.deb`. Mint is built on Ubuntu 24.04's own archive, so it tries the `.deb` on 24.04's exact libraries, and Ubuntu 26.04 on the newest ones; that the package installs on clean Ubuntu 24.04 and 26.04 is checked in the containers on every pull request.

**libvirt in the user session.** The VMs run under KVM, managed by libvirt in the user's own session (`qemu:///session`), not the system one. Nothing about them runs as root, and the user needs no membership of the `libvirt` group, which is close to root on a computer that matters. The user is in the `kvm` group, which is all KVM needs. The user session has two limits:

- **The network is QEMU's own** (slirp), which reaches the internet through the host. The driver forwards a port on the host, `127.0.0.1` only, to each guest's SSH when it starts the guest. libvirt forwards ports itself only for passt, its newer network for the user session, but passt can't be used there on Ubuntu 26.04: its AppArmor profile lets neither libvirt nor the user stop it, so it outlives its guest and keeps the port, and the guest got no address from it.
- **Passing a real stick through** needs the user to have access to its USB device on the host, which root owns. `vms/70-babawus-usb-storage.rules`, installed on the host once, gives the user logged in at the computer access to every USB storage device.

**Each guest is defined** by its file in `vms/`, such as `vms/ubuntu-26.04.xml`, which `vms/driver.py define` turns into a libvirt guest with an empty 25 GB disk. The disks, the installers' ISOs and the stick images are kept in `~/.local/share/libvirt/images/`. A guest uses BIOS rather than UEFI, because libvirt can't take an internal snapshot of a guest with UEFI firmware, and an internal snapshot of the running guest lets a revert return straight to a desktop that is logged in. **Each guest has** the same settings, so that the driver needs nothing per guest but its name and the commands it runs:

- the accounts in `vms/accounts.toml`, `tester` (administrator) and `standard`, with known test passwords, made by `vms/setup.py`, and automatic login for `tester`, so that the desktop is there after a revert;
- OpenSSH, with the host's key;
- VNC graphics, listening only on the host, so that the user can watch and type in virt-manager, at a fixed resolution of 1280×800, so that screenshots can be compared between runs;
- a USB tablet as pointer, so that clicks land on exact coordinates;
- a USB 3 (`qemu-xhci`) controller, for plugging in sticks;
- a snapshot named `clean`, taken once the guest is set up.

The guests are installed by hand, from the step-by-step guide "Making a guest by hand" in DevEnvSetup.md, and then set up by `vms/setup.py` and updated by `vms/update.py`. Building them from scripts was tried and given up.

## The driver

Every VM is driven the same way, from the host, by `vms/driver.py`, through two channels:

| Channel | Used for |
| --- | --- |
| libvirt | Starting and stopping, reverting to the `clean` snapshot, taking screenshots, moving the pointer, clicking, typing and pressing keys, and plugging in and unplugging sticks |
| SSH | Running commands, copying the package in, and reading results |

Screenshots, clicks and keys go to QEMU through libvirt (its `screendump`, `input-send-event` and `send-key`), below the guest, so they work the same on Cinnamon and on GNOME on Wayland, where a program inside the guest can't take screenshots of other windows or move the mouse. This was proved by installing Ubuntu 26.04 through the driver. Adding a distribution then means adding a VM, not changing the driver. The driver uses only Python's standard library and the distribution's `python3-libvirt`; `vms/driver.py --help` lists its commands.

Typing is for a US keyboard layout, which every guest is installed with. The guest draws a moment behind: a screenshot taken right after typing may show only part of the text, so wait a second first.

Claude uses the driver to drive the window in every guest, and the smoke test uses it without Claude.

**Starting Babawus from SSH.** A command run over SSH is not part of the desktop session, so a window started from it wouldn't appear. `vms/driver.py launch` starts it through `systemd-run --user`, in the user's own systemd, which the desktop has given its `WAYLAND_DISPLAY` and `DISPLAY`, so the window appears on the desktop.

## Sticks

- **Emulated sticks** are image files on the host, formatted there or left blank for Babawus to format, which the driver plugs into a guest as a USB disk. The guest sees a real USB stick arrive and leave, and the same image gives the same result every time. udisks2 in the guest reports them as removable USB sticks, as it does a real one. They are used for the smoke test and for most testing by hand.
- **Real sticks** are passed through from the host for the steps that are about hardware, such as speed or pulling a stick out during a backup. The driver finds a stick by its serial number (`vms/driver.py sticks` lists them), so that two identical sticks are told apart wherever they are plugged in. While a VM has it, the stick disappears from the host, and only one VM can have it at a time.

## Testing

| Test | Runs where | Run by | When |
| --- | --- | --- | --- |
| Unit tests, clippy | The host, each container, CI | Claude, CI | Every change |
| Tests on real file systems | CI, the VMs | CI, Claude over SSH | Every pull request, and when needed |
| Packages install and find their libraries | Clean container images, CI | `containers/package.sh` | Every pull request |
| Smoke test | Every VM | `vms/smoke.py`, without Claude | Before each release |
| Testing by hand: the release checklist | Each distribution's VM | The user, with `vms/checklist.py` | Before each release |

**The smoke test**, `vms/smoke.py`, tries the packages on every guest, one after another, without Claude. For each guest it:

1. reverts it to `clean`, and sets its clock, which stood still in the snapshot;
2. installs the package as a user would (`apt-get install ./babawus….deb` or `dnf install ./babawus….rpm`), after reading apt's package lists again, up to four times a minute apart, since a mirror in the middle of a sync refuses them for a while;
3. starts Babawus with `--debug=sticks`, plugs in an emulated exFAT stick labelled `SMOKE`, checks that Babawus lists it, saves a screenshot, pulls the stick out, and checks that Babawus no longer lists it;
4. installs the tools that the tests on real file systems use, and a polkit rule that lets `tester` use udisks2 from SSH, outside the desktop session;
5. runs the tests on real file systems, built in that distribution's container by `containers/build-tests.sh` (Mint's in Ubuntu 24.04's).

The tools and the rule come only after Babawus has been tried, so that they can't hide a dependency missing from a package, and the `clean` snapshot has neither, so that testing by hand runs with no rights a user wouldn't have. It takes the packages from `target/containers/packages/`, where `containers/package.sh` leaves them, or from the folder given with `--packages`. Each guest is left running as the test left it, and its log and screenshot go to `target/smoke/`. The three guests take about 3 minutes.

**`--debug`** lets a test ask Babawus what it sees, rather than compare screenshots, which differ between desktops. `babawus --debug=sticks` prints a line to standard error each time the start screen reads the list of sticks, such as `Babawus debug sticks: listed "SMOKE"`. More topics can be added to the same option, as a comma-separated list; an unknown topic is reported and ignored. It is for testing, so the Help and the README don't mention it.

**Testing by hand** happens in each distribution's VM, on the same packages as the smoke test, by the steps of [ReleaseChecklist.md](projectmgt/ReleaseChecklist.md). `vms/checklist.py <vm> <version> --packages <folder>` takes you through them one at a time, does what a step needs outside the window, and writes the answers to `target/checklist/<version>/<vm>.md`. The driver does what is needed outside the window: `vms/driver.py revert <guest> clean` returns the VM to a clean desktop (with its clock set by `vms/driver.py run <guest> sudo date -s @$(date +%s)`), `vms/driver.py copy` copies the package in, and `vms/driver.py plug` and `unplug` put in and pull out the stick images `<guest>-a.img` and `<guest>-b.img` in the images folder, called stick A and stick B. A stick can also be pulled out at a given moment, such as during a backup, from another terminal. Passwords are typed by the user, or by `vms/driver.py password`.

There is no automated test suite for the window: the logic behind each screen is tested in `babawus-core`, and testing by hand covers the window itself. A suite that drove the window through AT-SPI was tried and given up, since each desktop needed workarounds of its own.

## Making a release

1. Raise the version in `Cargo.toml` (`[workspace.package]`) and for each `babawus` crate in `Cargo.lock`, bring the README's "Supported platforms" up to date, and merge it to main. Its commit is the tested commit.
2. Download its packages: `vms/fetch-packages.sh`, which prints the folder, `target/github-packages/<commit>/`.
3. Update every VM and save it as its new `clean`: `vms/update.py mint-22.3 ubuntu-26.04 fedora-45`.
4. Run the smoke test on those packages: `vms/smoke.py --packages target/github-packages/<commit>`, then run the release checklist on each VM: `vms/checklist.py <vm> <version> --packages target/github-packages/<commit>`.
5. Tag the tested commit and make the GitHub release with the same three files, built once and never again: `gh release create v<version> --target <commit> --title "Babawus <version>" --notes-file <notes> target/github-packages/<commit>/*`. The notes say what is new, which distributions are supported, how the files were tested, and that `sha256sum --check SHA256SUMS` checks the download.

## Not part of the set-up

- **macOS** is not planned.
- **Windows** will get a VM in the same set-up, driven the same way, once its UI toolkit is chosen; that choice is still open.
- **Building the guests from scripts** and **a test suite for the window** were tried and given up. Accessible names for the widgets, for screen readers, are for a later version.
