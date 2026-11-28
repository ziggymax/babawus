#!/usr/bin/env python3
"""Builds a test VM from scratch, without anyone at it (T-169, issue 192).

    vms/build.py <guest> [--replace]

1. The installer's ISO is downloaded into libvirt's images folder if it isn't there, and its
   SHA-256 is checked against the distribution's list, every time.
2. With --replace, the guest there now is put aside, not deleted: its disk is moved to
   babawus-<guest>.qcow2.before-build, and its domain's and snapshots' definitions are written
   next to it, so that it can be put back (DevEnvSetup.md, "Building a guest"). A guest with no
   snapshot at all can only be a build that didn't finish, and holds nothing to keep, so that
   one is thrown away instead. Without --replace, a guest that is there already is left alone,
   and the build stops.
3. The guest is installed by its distribution's own unattended installer, with the answers in
   its file in vms/ (Ubuntu's autoinstall, Fedora's kickstart): the installer's kernel boots
   straight from the ISO, with the answers on a small seed ISO beside it, and the guest turns off
   when it is done.
4. It is started from its disk, and set up by vms/setup.py's step, updated as vms/update.py
   updates a guest, and restarted, until tester is logged in.
5. Two empty stick images are made for it, <guest>-a.img and <guest>-b.img, 16 GB each, unless
   they are there already; the release checklist's stick A and stick B.
6. It is saved as `clean`, and its package list written as vms/update.py writes it.

It needs xorriso on the host, besides libvirt, to take the kernel out of the ISO and to make the
seed ISO (issue 192). A build takes about half an hour, most of it the installer and the
updates.
"""

import argparse
import hashlib
import re
import subprocess
import sys
import time
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path

import libvirt

sys.path.insert(0, str(Path(__file__).resolve().parent))
import driver  # noqa: E402
import setup  # noqa: E402
import update  # noqa: E402

FEDORA_ISO = ("https://download.fedoraproject.org/pub/fedora/linux/releases/45/Everything/"
              "x86_64/iso/")
# How each guest is built: its ISO, where it and its checksums come from, the installer's kernel
# and initrd in it and the command line they boot with, and the answers: the file in vms/, and
# the label of the seed ISO they are on and the name they have there, where the installer looks.
GUESTS = {
    "ubuntu-26.04": {
        "iso": "ubuntu-26.04.1-desktop-amd64.iso",
        "url": "https://releases.ubuntu.com/26.04.1/ubuntu-26.04.1-desktop-amd64.iso",
        "sums": "https://releases.ubuntu.com/26.04.1/SHA256SUMS",
        "kernel": "/casper/vmlinuz",
        "initrd": "/casper/initrd",
        # "autoinstall" keeps the installer from asking before it erases the disk; cloud-init's
        # NoCloud source finds the answers on the volume labelled CIDATA.
        "cmdline": "autoinstall ds=nocloud --- quiet splash",
        "answers": "ubuntu-26.04.autoinstall.yaml",
        "seed_label": "CIDATA",
        "seed_name": "user-data",
    },
    # The Everything netinstall ISO, since the Workstation Live ISO can't take a kickstart
    # (issue 192): Anaconda reads ks.cfg from the volume labelled OEMDRV when its installer
    # image boots, and fetches Workstation's packages from Fedora's mirrors.
    "fedora-45": {
        "iso": "Fedora-Everything-netinst-x86_64-45-1.4.iso",
        "url": FEDORA_ISO + "Fedora-Everything-netinst-x86_64-45-1.4.iso",
        "sums": FEDORA_ISO + "Fedora-Everything-45-1.4-x86_64-CHECKSUM",
        "kernel": "/images/pxeboot/vmlinuz",
        "initrd": "/images/pxeboot/initrd.img",
        "cmdline": ("inst.stage2=hd:LABEL=Fedora-E-dvd-x86_64-45 "
                    "inst.ks=hd:LABEL=OEMDRV:/ks.cfg inst.text inst.noninteractive quiet"),
        "answers": "fedora-45.ks",
        "seed_label": "OEMDRV",
        "seed_name": "ks.cfg",
    },
}
STICK_SIZE = "16G"
# The longest an installer may take before the build gives up.
INSTALL_TIMEOUT = 90 * 60
# How often the build says the installer is still busy, with a screenshot of it.
PROGRESS_EVERY = 5 * 60


def step(text):
    print(f"==> {text}", flush=True)


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as file:
        while chunk := file.read(16 * 1024 * 1024):
            digest.update(chunk)
    return digest.hexdigest()


def fetch_iso(spec):
    """Downloads the ISO unless it is there, and checks its SHA-256 against the distribution's
    list either way."""
    iso = driver.IMAGES / spec["iso"]
    if not iso.exists():
        step(f"Downloading {spec['url']}")
        partial = iso.with_suffix(".iso.part")
        subprocess.run(["curl", "-fL", "--retry", "3", "-o", str(partial), spec["url"]],
                       check=True)
        partial.rename(iso)
    step(f"Checking {iso.name} against {spec['sums']}")
    with urllib.request.urlopen(spec["sums"], timeout=60) as response:
        sums = response.read().decode()
    # Ubuntu's list has "<sum> *<file>", Fedora's "SHA256 (<file>) = <sum>".
    wanted = None
    for line in sums.splitlines():
        match = (re.fullmatch(r"([0-9a-f]{64}) \*?(\S+)", line.strip())
                 or re.fullmatch(r"SHA256 \((\S+)\) = ([0-9a-f]{64})", line.strip()))
        if match:
            first, second = match.groups()
            name, digest = (second, first) if len(first) == 64 else (first, second)
            if name == iso.name:
                wanted = digest
    if wanted is None:
        driver.fail(f"{spec['sums']} has no sum for {iso.name}")
    if sha256(iso) != wanted:
        driver.fail(f"{iso} doesn't match its SHA-256; delete it, and build again")
    return iso


def put_aside(conn, guest):
    """Moves the guest that is there now aside, with what it takes to put it back."""
    try:
        dom = conn.lookupByName(f"babawus-{guest}")
    except libvirt.libvirtError:
        return
    disk = driver.IMAGES / f"babawus-{guest}.qcow2"
    kept = disk.with_name(disk.name + ".before-build")
    if kept.exists():
        driver.fail(f"{kept} is there from an earlier build; put it back or delete it first "
                    f"(DevEnvSetup.md, \"Building a guest\")")
    step(f"Putting the guest there now aside, as {kept.name}")
    if dom.isActive():
        dom.destroy()
    (driver.IMAGES / f"babawus-{guest}.before-build.xml").write_text(
        dom.XMLDesc(libvirt.VIR_DOMAIN_XML_INACTIVE))
    for snapshot in dom.listAllSnapshots():
        (driver.IMAGES / f"babawus-{guest}.before-build.snapshot-{snapshot.getName()}.xml"
         ).write_text(snapshot.getXMLDesc())
    disk.rename(kept)
    dom.undefineFlags(libvirt.VIR_DOMAIN_UNDEFINE_SNAPSHOTS_METADATA)


def discard_unfinished(dom, guest):
    """Throws away a guest whose build didn't finish: it has no snapshot, so nothing on it was
    ever kept."""
    step("Throwing away the build that didn't finish")
    if dom.isActive():
        dom.destroy()
    dom.undefine()
    (driver.IMAGES / f"babawus-{guest}.qcow2").unlink(missing_ok=True)


def forget_host_key(guest):
    """Forgets the SSH host key of whatever guest had this one's port, since the new one makes
    a key of its own, which SSH would refuse (DevEnvSetup.md, "The guests' SSH host keys")."""
    port = ET.fromstring(driver.template_xml(guest)).find(".//{*}ssh").get("port")
    if driver.KNOWN_HOSTS.exists():
        subprocess.run(["ssh-keygen", "-q", "-R", f"[127.0.0.1]:{port}",
                        "-f", str(driver.KNOWN_HOSTS)],
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def password_hash(password):
    """The password as a SHA-512 crypt hash, as /etc/shadow holds it, made by openssl, which
    reads it on standard input, never from a command line."""
    result = subprocess.run(["openssl", "passwd", "-6", "-stdin"], input=password + "\n",
                            capture_output=True, text=True, check=True)
    return result.stdout.strip()


def seed_iso(guest, spec, work):
    """Makes the seed ISO that hands the installer its answers, from the guest's answers file in
    vms/, and returns its path."""
    user = driver.first_administrator()
    details = driver.account(user)
    keys = sorted(Path.home().glob(".ssh/id_*.pub"))
    if not keys:
        driver.fail("No SSH key in ~/.ssh on the host, for the guest to accept")
    answers = (driver.HERE / spec["answers"]).read_text()
    for name, value in {
        "@USER@": user,
        "@NAME@": details["name"],
        "@HOSTNAME@": "babawus-" + guest.replace(".", ""),
        "@PASSWORD_HASH@": password_hash(details["password"]),
        # A YAML list for autoinstall; a kickstart has one sshkey line per key.
        "@SSH_KEYS@": "\n".join(f"      - \"{key.read_text().strip()}\"" for key in keys),
        "@SSH_KEY_LINES@": "\n".join(f"sshkey --username={user} \"{key.read_text().strip()}\""
                                     for key in keys),
    }.items():
        answers = answers.replace(name, value)
    seed = work / "seed"
    seed.mkdir(parents=True, exist_ok=True)
    for old in seed.iterdir():
        old.unlink()
    (seed / spec["seed_name"]).write_text(answers)
    if spec["seed_label"] == "CIDATA":
        (seed / "meta-data").write_text(f"instance-id: babawus-{guest}-{int(time.time())}\n")
    iso = work / "seed.iso"
    iso.unlink(missing_ok=True)
    subprocess.run(["xorriso", "-as", "mkisofs", "-quiet", "-V", spec["seed_label"], "-J", "-r",
                    "-o", str(iso), str(seed)], check=True,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return iso


def extract(iso, path, to):
    to.unlink(missing_ok=True)
    subprocess.run(["xorriso", "-osirrox", "on", "-indev", str(iso), "-extract", path, str(to)],
                   check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def install_xml(guest, spec, work, iso, seed):
    """The guest's XML for installing: its template, booting the installer's kernel straight
    from the ISO with the command line that starts the unattended install, the ISO in its drive,
    and the seed ISO in a second drive."""
    root = ET.fromstring(driver.template_xml(guest))
    for disk in root.iter("disk"):
        if disk.get("device") == "cdrom":
            disk.find("source").set("file", str(iso))
    os_element = root.find("os")
    for tag, text in (("kernel", work / "kernel"), ("initrd", work / "initrd"),
                      ("cmdline", spec["cmdline"])):
        ET.SubElement(os_element, tag).text = str(text)
    devices = root.find("devices")
    disk = ET.SubElement(devices, "disk", type="file", device="cdrom")
    ET.SubElement(disk, "driver", name="qemu", type="raw")
    ET.SubElement(disk, "source", file=str(seed))
    ET.SubElement(disk, "target", dev="sdb", bus="sata")
    ET.SubElement(disk, "readonly")
    return ET.tostring(root, encoding="unicode")


def install(conn, guest, spec, iso):
    work = driver.IMAGES / f"build-{guest}"
    work.mkdir(parents=True, exist_ok=True)
    step("Taking the installer's kernel out of the ISO, and making the seed ISO")
    extract(iso, spec["kernel"], work / "kernel")
    extract(iso, spec["initrd"], work / "initrd")
    seed = seed_iso(guest, spec, work)
    dom = driver.define(conn, guest, install_xml(guest, spec, work, iso, seed))
    step(f"Installing; watch it with: virt-manager --connect {driver.URI} "
         f"--show-domain-console babawus-{guest}")
    dom.create()
    started = time.monotonic()
    shown = started
    while dom.isActive():
        time.sleep(10)
        now = time.monotonic()
        if now - started > INSTALL_TIMEOUT:
            driver.fail(f"The installer didn't finish within {INSTALL_TIMEOUT // 60} minutes; "
                        f"see {work}/progress.png")
        if now - shown >= PROGRESS_EVERY:
            shown = now
            try:
                driver.screendump(dom, work / "progress.png")
            except SystemExit:
                pass
            print(f"Still installing, after {int(now - started) // 60} minutes "
                  f"(screen: {work}/progress.png)", flush=True)
    print(f"Installed, in {int(time.monotonic() - started) // 60} minutes", flush=True)
    # From now on it starts from its disk, as the template says, with no disc in its drive.
    dom = driver.define(conn, guest)
    driver.eject(dom)
    return dom


def sticks(guest):
    for slot in "ab":
        path = driver.IMAGES / f"{guest}-{slot}.img"
        if not path.exists():
            subprocess.run(["qemu-img", "create", "-q", "-f", "raw", str(path), STICK_SIZE],
                           check=True)
            print(f"Made {path.name} ({STICK_SIZE})")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("guest", choices=sorted(GUESTS))
    parser.add_argument("--replace", action="store_true",
                        help="put the guest there now aside, and build it anew")
    args = parser.parse_args()
    guest, spec = args.guest, GUESTS[args.guest]
    conn = driver.connect()
    try:
        existing = conn.lookupByName(f"babawus-{guest}")
    except libvirt.libvirtError:
        existing = None
    if existing is not None and not args.replace:
        driver.fail(f"babawus-{guest} is there already; build with --replace to put it aside")
    iso = fetch_iso(spec)
    if existing is not None and not existing.listAllSnapshots():
        discard_unfinished(existing, guest)
    else:
        put_aside(conn, guest)
    forget_host_key(guest)
    dom = install(conn, guest, spec, iso)
    step("Starting it from its disk")
    dom.create()
    driver.forward_ssh(dom)
    driver.wait_for_ssh(dom, timeout=600)
    step("Setting it up")
    setup.setup(dom)
    update.check_no_babawus(dom)
    step("Updating")
    update.upgrade(dom)
    step("Restarting")
    update.restart(dom)
    setup.setup(dom)
    packages = update.output(dom, update.PACKAGES)
    lines = update.summary(dom, packages)
    print(f"Package list: {update.write_packages(guest, lines, packages)}")
    sticks(guest)
    step("Saving as clean (some minutes)")
    driver.save_snapshot(dom, "clean")
    step("Done")
    for line in lines:
        print(f"    {line}")


if __name__ == "__main__":
    libvirt.registerErrorHandler(lambda _context, _error: None, None)
    main()
