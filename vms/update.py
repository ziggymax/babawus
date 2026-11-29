#!/usr/bin/env python3
"""Updates test VMs before release testing, and saves each as its new clean snapshot (T-168,
issue 192).

    vms/update.py <guest> [<guest> ...]

For each guest, side by side when there are several:

1. back to `clean`, with the clock set;
2. `clean` is kept as `clean-previous`, replacing the one before, so that a bad update can be
   undone with `vms/driver.py revert <guest> clean-previous` until the release is made;
3. checked that Babawus isn't installed, as `clean` must never hold it;
4. the system upgraded: apt or dnf, and the snaps and flatpaks where there are any;
5. restarted, and waited for until `tester` is logged in again;
6. vms/setup.py's step run again, in case an update changed what it set;
7. checked again that Babawus isn't installed;
8. its package list written to babawus-<guest>-clean.packages next to its disk, with the list
   before kept as babawus-<guest>-clean-previous.packages, and a summary printed, which the
   release checklist's issue for that guest records;
9. saved as the new `clean`.

A guest is paused while a snapshot is written, which takes minutes, and an upgrade takes as long
as the mirrors do: the three guests side by side took about a quarter of an hour on 2026-11-28.
"""

import argparse
import subprocess
import sys
import threading
import time
from pathlib import Path

import libvirt

sys.path.insert(0, str(Path(__file__).resolve().parent))
import driver  # noqa: E402
import setup  # noqa: E402

# Each step of the upgrade, as a shell script run as tester. Debian's tools ask nothing with
# DEBIAN_FRONTEND, keep a configuration file the guest has changed, and wait for the lock while
# something else holds it, such as Linux Mint's Update Manager refreshing after a login.
APT = """export DEBIAN_FRONTEND=noninteractive
sudo -E apt-get -q -o DPkg::Lock::Timeout=600 update
sudo -E apt-get -q -y -o DPkg::Lock::Timeout=600 -o Dpkg::Options::=--force-confdef \\
    -o Dpkg::Options::=--force-confold full-upgrade
sudo -E apt-get -q -y -o DPkg::Lock::Timeout=600 autoremove --purge"""
DNF = "sudo dnf -q -y upgrade --refresh"
# Snaps on Ubuntu, flatpaks on Linux Mint and Fedora, which their own update tools update too.
EXTRAS = ("if command -v snap >/dev/null; then sudo snap refresh; fi; "
          "if command -v flatpak >/dev/null; then sudo flatpak update -y --noninteractive; fi")
# A mirror in the middle of a sync refuses for a few minutes, so an upgrade is tried again
# (T-133).
ATTEMPTS = 4
RETRY_AFTER = 60
# Every package in the guest, one "name<TAB>version" a line, sorted.
PACKAGES = ("if command -v dpkg-query >/dev/null; then "
            "dpkg-query -W -f='${Package}\\t${Version}\\n'; "
            "else rpm -qa --qf '%{NAME}\\t%{VERSION}-%{RELEASE}.%{ARCH}\\n'; fi | sort")
# What the summary shows, by the names the packages have on Debian and Ubuntu, or on Fedora.
SUMMARY_PACKAGES = [
    ("GTK 4", ["libgtk-4-1", "gtk4"]),
    ("GLib", ["libglib2.0-0t64", "libglib2.0-0", "glib2"]),
    ("udisks2", ["udisks2"]),
]


def run(dom, script, check=True):
    """Runs the shell script in the guest as tester, showing its output, and returns its exit
    code."""
    result = subprocess.run(driver.ssh_command(dom) + ["--", script])
    if check and result.returncode != 0:
        driver.fail(f"This failed in the guest, with exit code {result.returncode}:\n{script}")
    return result.returncode


def output(dom, script):
    result = subprocess.run(driver.ssh_command(dom) + ["--", script],
                            capture_output=True, text=True)
    if result.returncode != 0:
        driver.fail(f"This failed in the guest:\n{script}\n{result.stderr.strip()}")
    return result.stdout


def step(text):
    print(f"==> {text}", flush=True)


def check_no_babawus(dom):
    installed = output(dom, "dpkg-query -W babawus 2>/dev/null || rpm -q babawus 2>/dev/null "
                            "|| true").strip()
    if installed and "not installed" not in installed:
        driver.fail(f"Babawus is installed ({installed}), which clean must never hold; "
                    f"remove it, or revert to a snapshot without it")


def upgrade(dom):
    has_apt = output(dom, "command -v apt-get || true").strip()
    script = (APT if has_apt else DNF) + "\n" + EXTRAS
    for attempt in range(1, ATTEMPTS + 1):
        if run(dom, script, check=False) == 0:
            return
        if attempt < ATTEMPTS:
            print(f"The upgrade failed; trying again in {RETRY_AFTER} s", flush=True)
            time.sleep(RETRY_AFTER)
    driver.fail(f"The upgrade failed {ATTEMPTS} times")


def restart(dom):
    run(dom, "sudo systemctl reboot", check=False)
    # Until it is gone, the guest still answers on SSH.
    time.sleep(20)
    driver.wait_for_ssh(dom, timeout=600)
    driver.wait_for_login(dom, driver.first_administrator())


def summary(dom, packages):
    versions = dict(line.split("\t", 1) for line in packages.splitlines() if "\t" in line)
    release = output(dom, ". /etc/os-release; echo \"$PRETTY_NAME\"").strip()
    kernel = output(dom, "uname -r").strip()
    lines = [f"Release: {release}", f"Kernel: {kernel}"]
    for label, names in SUMMARY_PACKAGES:
        found = next((f"{versions[name]} ({name})" for name in names if name in versions),
                     "not installed")
        lines.append(f"{label}: {found}")
    lines.append(f"Updated: {time.strftime('%Y-%m-%d')}")
    return lines


def write_packages(name, lines, packages):
    current = driver.IMAGES / f"babawus-{name}-clean.packages"
    previous = driver.IMAGES / f"babawus-{name}-clean-previous.packages"
    if current.exists():
        current.replace(previous)
    current.write_text("".join(f"# {line}\n" for line in lines) + packages)
    return current


def update(name):
    conn = driver.connect()
    dom = driver.domain(conn, name)
    driver.require_running(dom)
    step("Back to clean")
    driver.revert_to(dom, "clean")
    driver.wait_for_ssh(dom)
    run(dom, f"sudo date -s @{int(time.time())} >/dev/null")
    step("Keeping clean as clean-previous (about five minutes)")
    driver.save_snapshot(dom, "clean-previous")
    check_no_babawus(dom)
    step("Upgrading")
    upgrade(dom)
    step("Restarting")
    restart(dom)
    step("Setting up again")
    setup.setup(dom)
    check_no_babawus(dom)
    packages = output(dom, PACKAGES)
    lines = summary(dom, packages)
    path = write_packages(name, lines, packages)
    print(f"Package list: {path}")
    step("Saving as clean (about five minutes)")
    driver.save_snapshot(dom, "clean")
    step("Done")
    for line in lines:
        print(f"    {line}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("guests", nargs="+", metavar="guest",
                        help="such as ubuntu-26.04, for vms/ubuntu-26.04.xml")
    args = parser.parse_args()
    if len(args.guests) == 1:
        update(args.guests[0])
        return
    # Several guests run side by side, each in a process of its own, its lines marked with its
    # name.
    processes = [(name, subprocess.Popen([sys.executable, __file__, name],
                                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                         text=True, bufsize=1))
                 for name in args.guests]

    def relay(name, process):
        for line in process.stdout:
            print(f"{name}: {line}", end="", flush=True)

    threads = [threading.Thread(target=relay, args=pair) for pair in processes]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    failed = [name for name, process in processes if process.wait() != 0]
    if failed:
        driver.fail(f"Not updated: {', '.join(failed)}")
    print(f"Updated: {', '.join(args.guests)}")


if __name__ == "__main__":
    libvirt.registerErrorHandler(lambda _context, _error: None, None)
    main()
