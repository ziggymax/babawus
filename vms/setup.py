#!/usr/bin/env python3
"""Sets up a test VM the same way on every guest, once its system is installed (T-167, issue 192).

    vms/setup.py <guest>

It runs over SSH as the guest's SSH user, who needs sudo without a password, and can be run
again at any time: each step only changes what isn't as it should be.

1. The accounts are exactly those in vms/accounts.toml: each is made if it is missing, gets its
   test password, and is in the administrators' group (sudo, or wheel on Fedora) or not, as the
   file says. An administrator's sudo asks for no password. Any other account a person could log
   in to is removed, with its home folder.
2. Every account gets the host's SSH key, the one the guest's SSH user has.
3. No account is shown a welcome or first-login tour (GNOME's initial setup, and Ubuntu's welcome
   to a new release, Linux Mint's welcome screen and its Update Manager's, GNOME's tour).
4. For every account, the screen doesn't blank, lock or sleep, so that screenshots stay
   readable and the driver isn't locked out, and the file manager doesn't open a window for every
   stick, which can keep a stick busy (DevEnvSetup.md, "Discoveries"). These are the system's
   defaults, through dconf, which GNOME and Cinnamon both read.
5. The first administrator is logged in automatically.

It doesn't restart the desktop, take a snapshot, or update the system.
"""

import argparse
import shlex
import subprocess
import sys
from pathlib import Path

import libvirt

sys.path.insert(0, str(Path(__file__).resolve().parent))
import driver  # noqa: E402

# The system's defaults for every account, as a dconf keyfile. A key that a desktop doesn't
# have is ignored, so one file serves GNOME and Cinnamon.
DCONF_DEFAULTS = """\
# Made by vms/setup.py for Babawus's test VMs (T-167): the screen never blanks, locks or sleeps,
# the file manager doesn't open a window for every stick, and neither GNOME's tour nor Linux
# Mint's Update Manager shows a welcome.
[org/gnome/desktop/session]
idle-delay=uint32 0

[org/gnome/desktop/screensaver]
lock-enabled=false

[org/gnome/settings-daemon/plugins/power]
sleep-inactive-ac-type='nothing'

[org/gnome/desktop/media-handling]
automount-open=false

[org/gnome/shell]
welcome-dialog-last-shown-version='999'

[org/cinnamon/desktop/session]
idle-delay=uint32 0

[org/cinnamon/desktop/screensaver]
lock-enabled=false

[org/cinnamon/settings-daemon/plugins/power]
sleep-display-ac=0

[org/cinnamon/desktop/media-handling]
automount-open=false

[com/linuxmint/updates]
show-welcome-page=false
"""
DCONF_FILE = "/etc/dconf/db/local.d/00-babawus-tests"
DCONF_PROFILE = "/etc/dconf/profile/user"


class Guest:
    def __init__(self, dom):
        self.dom = dom

    def run(self, script, stdin=None):
        """Runs a shell script in the guest as its SSH user, and returns its output. `stdin` is
        how a password reaches the guest, so that it never shows in a command line."""
        result = subprocess.run(driver.ssh_command(self.dom) + ["--", script],
                                input=stdin or "", capture_output=True, text=True)
        if result.returncode != 0:
            # The script never holds a password, so it can be shown.
            driver.fail(f"This failed in the guest:\n{script}\n{result.stderr.strip()}")
        return result.stdout


def setup_accounts(guest, accounts):
    admin_group = guest.run("getent group sudo >/dev/null && echo sudo || echo wheel").strip()
    for user, details in accounts.items():
        q = shlex.quote(user)
        guest.run(f"id -u {q} >/dev/null 2>&1 || "
                  f"sudo useradd -m -s /bin/bash -c {shlex.quote(details['name'])} {q}")
        # The password goes in on standard input, never on a command line.
        guest.run("sudo chpasswd", stdin=f"{user}:{details['password']}\n")
        if details["administrator"]:
            guest.run(f"sudo usermod -aG {admin_group} {q} && "
                      f"echo '{user} ALL=(ALL) NOPASSWD:ALL' "
                      f"| sudo tee /etc/sudoers.d/{q} >/dev/null && "
                      f"sudo chmod 440 /etc/sudoers.d/{q} && sudo visudo -cq")
        else:
            guest.run(f"for group in sudo wheel adm; do "
                      f"id -nG {q} | tr ' ' '\\n' | grep -qx \"$group\" "
                      f"&& sudo gpasswd -d {q} \"$group\" >/dev/null; done; "
                      f"sudo rm -f /etc/sudoers.d/{q}")
        print(f"Account {user}: {'administrator' if details['administrator'] else 'standard'}")
    # Any other account a person could log in to: a user ID from 1000 up, below the range
    # systemd keeps for itself.
    others = guest.run("getent passwd | awk -F: '$3 >= 1000 && $3 < 60000 {print $1}'").split()
    for user in others:
        if user not in accounts:
            q = shlex.quote(user)
            guest.run(f"sudo loginctl terminate-user {q} 2>/dev/null; "
                      f"sudo pkill -KILL -u {q} 2>/dev/null; sudo userdel -r {q} 2>/dev/null; "
                      f"! id -u {q} >/dev/null 2>&1")
            print(f"Removed the account {user}, which isn't in {driver.ACCOUNTS_FILE.name}")


def setup_ssh_and_first_login(guest, accounts):
    """The host's key for every account, and the markers that tell each desktop the first-login
    welcome has been seen."""
    _port, ssh_user = driver.ssh_settings(guest.dom)
    key_file = f"~{ssh_user}/.ssh/authorized_keys"
    for user in accounts:
        q = shlex.quote(user)
        home = f"$(getent passwd {q} | cut -d: -f6)"
        guest.run(
            f"home={home}; "
            f"sudo install -d -m 700 -o {q} -g $(id -gn {q}) \"$home/.ssh\" \"$home/.config\" "
            f"\"$home/.linuxmint\" \"$home/.linuxmint/mintwelcome\"; "
            f"sudo install -m 600 -o {q} -g $(id -gn {q}) {key_file} \"$home/.ssh/authorized_keys\" "
            f"2>/dev/null || [ {q} = {shlex.quote(ssh_user)} ]; "
            f"echo yes | sudo tee \"$home/.config/gnome-initial-setup-done\" >/dev/null; "
            # Ubuntu also shows its welcome to an account that hasn't seen this release's.
            f"sudo install -d -o {q} -g $(id -gn {q}) \"$home/.config/gnome-initial-setup\"; "
            f"sudo -u {q} touch \"$home/.config/gnome-initial-setup/upgrade-$(. /etc/os-release; "
            f"echo $VERSION_ID)-done\"; "
            f"sudo touch \"$home/.linuxmint/mintwelcome/norun.flag\"; "
            f"sudo chown {q}:$(id -gn {q}) \"$home/.config/gnome-initial-setup-done\" "
            f"\"$home/.linuxmint/mintwelcome/norun.flag\"; "
            f"command -v restorecon >/dev/null && sudo restorecon -R \"$home/.ssh\"; true")
        print(f"Account {user}: SSH key, no first-login welcome")


def setup_desktop_defaults(guest):
    guest.run(f"sudo install -d /etc/dconf/db/local.d /etc/dconf/profile && "
              f"sudo tee {DCONF_FILE} >/dev/null", stdin=DCONF_DEFAULTS)
    # Debian, Ubuntu and Linux Mint have no profile, so dconf reads only each user's own
    # settings until one names the local database; Fedora's names it already.
    guest.run(f"grep -qx 'system-db:local' {DCONF_PROFILE} 2>/dev/null || "
              f"printf 'user-db:user\\nsystem-db:local\\n' | sudo tee {DCONF_PROFILE} >/dev/null; "
              f"sudo dconf update")
    print("Desktop defaults: no blanking, locking or sleeping; no window for every stick")


def setup(dom):
    """Runs every step on the guest."""
    driver.require_running(dom)
    guest = Guest(dom)
    accounts = driver.accounts()
    setup_accounts(guest, accounts)
    setup_ssh_and_first_login(guest, accounts)
    setup_desktop_defaults(guest)
    first = driver.first_administrator()
    driver.set_autologin(dom, first)
    print(f"Logged in automatically: {first}, from the display manager's next start")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("guest", help="such as ubuntu-26.04, for vms/ubuntu-26.04.xml")
    args = parser.parse_args()
    setup(driver.domain(driver.connect(), args.guest))


if __name__ == "__main__":
    libvirt.registerErrorHandler(lambda _context, _error: None, None)
    main()
