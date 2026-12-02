#!/usr/bin/env python3
"""Checks and publishes Babawus's releases, from releases.toml (T-188, issue 196).

A release is a pull request that adds an entry to the top of releases.toml: the version, the date,
the commit whose packages were tested, and the release message. CI checks it on the pull request,
and once it is on main, publishes it: it downloads that commit's packages from CI, checks them
against their SHA256SUMS, tags the commit, and makes the GitHub release with the message and the
three files as they are. Nothing is built again, so the released files are the tested ones.

    ./release.py check [<version>]    runs every check on the entry, the newest by default, and
                                      that each distribution's checklist issue has passed
    ./release.py check --ci           the same, without the checklist issues (CI, on every run)
    ./release.py publish              publishes the newest entry, if it isn't yet (CI, on main)

It needs git and an authenticated gh. See "A release, step by step" in TestSetup.md.
"""

import argparse
import datetime
import json
import os
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent
RELEASES = "releases.toml"
CHECKLIST = ROOT / "projectmgt" / "ReleaseChecklist.md"
# The parts every release message has (TestSetup.md, "The release message"; issue 174).
MESSAGE_PARTS = ("## Supported platforms", "## How these files were tested",
                 "## Checking the download")
# The name of the workflow in .github/workflows/ci.yml, whose runs keep the packages.
CI_WORKFLOW = "CI"
# Below this, the packages may be gone before the release is merged: GitHub keeps them 90 days.
DAYS_LEFT_WARNING = 7


class Problem(Exception):
    """Something that stops the release, said in a line."""


def git(*args, check=True):
    result = subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True, text=True)
    if check and result.returncode != 0:
        raise Problem(f"git {' '.join(args)}: {result.stderr.strip()}")
    return result


def gh(*args):
    result = subprocess.run(["gh", *args], cwd=ROOT, capture_output=True, text=True)
    if result.returncode != 0:
        raise Problem(f"gh {' '.join(args[:2])}: {result.stderr.strip()}")
    return result.stdout


def gh_json(*args):
    return json.loads(gh(*args) or "null")


def repository():
    return os.environ.get("GITHUB_REPOSITORY") or \
        gh("repo", "view", "--json", "nameWithOwner", "-q", ".nameWithOwner").strip()


def version_key(version):
    return tuple(int(part) for part in version.split("."))


# The file of releases

def read_entries(text):
    """The entries, newest first, each checked for its fields. Raises Problem."""
    try:
        data = tomllib.loads(text)
    except tomllib.TOMLDecodeError as error:
        raise Problem(f"{RELEASES} can't be read: {error}")
    unknown = set(data) - {"release"}
    if unknown:
        raise Problem(f"{RELEASES} has {', '.join(sorted(unknown))}, where only [[release]] "
                      "tables belong")
    entries = data.get("release", [])
    for number, entry in enumerate(entries, 1):
        where = f"{RELEASES}, entry {number}"
        fields = {"version": str, "date": datetime.date, "commit": str, "message": str}
        missing = [name for name in fields if name not in entry]
        extra = [name for name in entry if name not in fields]
        if missing or extra:
            raise Problem(f"{where}: " + "; ".join(
                ([f"lacks {', '.join(missing)}"] if missing else [])
                + ([f"has {', '.join(extra)}, which it shouldn't"] if extra else [])))
        for name, kind in fields.items():
            if type(entry[name]) is not kind:
                raise Problem(f"{where}: {name} should be a "
                              + ("date such as 2026-12-10, without quotes"
                                 if kind is datetime.date else "string"))
        if not re.fullmatch(r"\d+\.\d+\.\d+", entry["version"]):
            raise Problem(f"{where}: {entry['version']!r} isn't a version such as 1.2.1")
        if not re.fullmatch(r"[0-9a-f]{40}", entry["commit"]):
            raise Problem(f"{where}: the commit should be written out in full, 40 hex digits")
        entry["message"] = entry["message"].strip() + "\n"
    return entries


def pick(entries, version):
    if not entries:
        raise Problem(f"{RELEASES} has no releases yet")
    if version is None:
        return 0
    for index, entry in enumerate(entries):
        if entry["version"] == version:
            return index
    raise Problem(f"{RELEASES} has no release {version}")


# The checks. Each returns a list of lines: problems, and warnings that start with "Note:".

def check_order(entries, index):
    entry, out = entries[index], []
    if index != 0:
        out.append(f"{entry['version']} isn't the newest entry, at the top of {RELEASES}")
    if index + 1 < len(entries):
        previous = entries[index + 1]
        if version_key(entry["version"]) <= version_key(previous["version"]):
            out.append(f"the version, {entry['version']}, isn't newer than the previous "
                       f"entry's, {previous['version']}")
        if entry["date"] <= previous["date"]:
            out.append(f"the date, {entry['date']}, isn't later than the previous entry's, "
                       f"{previous['date']}")
    today = datetime.date.today()
    if entry["date"] > today:
        out.append(f"the date, {entry['date']}, is later than today, {today}")
    return out


def check_message(entry, issues=()):
    out = []
    lines = entry["message"].splitlines()
    for part in MESSAGE_PARTS:
        if part not in lines:
            out.append(f"the message has no \"{part}\" (TestSetup.md, \"The release message\")")
    for issue in issues:
        number = issue["number"]
        if not re.search(rf"(#{number}|/issues/{number})\b", entry["message"]):
            out.append(f"the message doesn't link the checklist issue #{number}")
    return out


def allowed_to_change(path):
    """Files that may change after the tested commit: none of them goes into the packages."""
    return path == RELEASES or path.startswith("projectmgt/") \
        or ("/" not in path and path.endswith(".md"))


def check_commit(entry):
    commit, out = entry["commit"], []
    if git("cat-file", "-e", f"{commit}^{{commit}}", check=False).returncode != 0:
        return [f"the commit {commit} isn't in this repository; is it pushed, and fetched?"]
    if git("merge-base", "--is-ancestor", commit, "HEAD", check=False).returncode != 0:
        out.append(f"the commit {commit[:12]} isn't in this branch's history")
    cargo = tomllib.loads(git("show", f"{commit}:Cargo.toml").stdout)
    built = cargo.get("workspace", {}).get("package", {}).get("version")
    if built != entry["version"]:
        out.append(f"Cargo.toml at {commit[:12]} has the version {built}, not "
                   f"{entry['version']}")
    changed = git("diff", "--name-only", commit, "HEAD").stdout.split()
    others = [path for path in changed if not allowed_to_change(path)]
    if others:
        out.append(f"since {commit[:12]}, files have changed that only a new tested commit may "
                   f"change: {', '.join(others)}")
    return out


def find_packages(entry):
    """The CI run with the commit's packages, and the artifact. Raises Problem."""
    repo, commit = repository(), entry["commit"]
    runs = gh_json("api", f"repos/{repo}/actions/runs?head_sha={commit}&status=success"
                   "&per_page=100")["workflow_runs"]
    runs = sorted((run for run in runs if run["name"] == CI_WORKFLOW),
                  key=lambda run: run["id"], reverse=True)
    if not runs:
        raise Problem(f"no successful CI run for {commit[:12]}")
    for run in runs:
        artifacts = gh_json("api", f"repos/{repo}/actions/runs/{run['id']}/artifacts"
                            "?name=packages")["artifacts"]
        for artifact in artifacts:
            if not artifact["expired"]:
                return run, artifact
    raise Problem(f"the packages of {commit[:12]} are gone: GitHub keeps CI's files for 90 "
                  "days, or a newer run replaced them; a new tested commit is needed")


def check_packages(entry):
    try:
        run, artifact = find_packages(entry)
    except Problem as problem:
        return [str(problem)]
    expires = datetime.datetime.fromisoformat(artifact["expires_at"].replace("Z", "+00:00"))
    left = expires - datetime.datetime.now(datetime.timezone.utc)
    note = f"the packages are in CI run {run['html_url']}, kept until {expires:%Y-%m-%d}"
    if left < datetime.timedelta(days=DAYS_LEFT_WARNING):
        return [f"Note: {note}, so release soon"]
    return [f"Ok: {note}"]


def distributions():
    """The distributions of ReleaseChecklist.md's table, from its header row."""
    for line in CHECKLIST.read_text().splitlines():
        if line.startswith("| |"):
            return [cell.strip() for cell in line.strip("|").split("|")[1:]]
    raise Problem("ReleaseChecklist.md has no table of distributions")


def checklist_problems(issue, commit):
    out = []
    if issue["state"] != "CLOSED":
        out.append("it isn't closed")
    if commit not in issue["body"]:
        out.append(f"it doesn't name the commit {commit[:12]}")
    above = issue["body"].split("\n## Afterwards", 1)[0]
    open_boxes = re.findall(r"^\s*- \[ \] (.*)$", above, re.MULTILINE)
    if open_boxes:
        out.append(f"{len(open_boxes)} boxes above \"Afterwards\" aren't ticked, the first: "
                   f"{open_boxes[0][:60]}")
    return out


def check_checklists(entry):
    """The passed checklist issues, and the lines to report."""
    passed, out = [], []
    for name in distributions():
        title = f"Release {entry['version']} checklist on {name}"
        found = gh_json("issue", "list", "--state", "all", "--search", f'"{title}" in:title',
                        "--limit", "50", "--json", "number,title,state,body,url")
        found = [issue for issue in found if issue["title"] == title]
        if not found:
            out.append(f"no issue \"{title}\"")
            continue
        why = {issue["number"]: checklist_problems(issue, entry["commit"]) for issue in found}
        good = [issue for issue in found if not why[issue["number"]]]
        if good:
            passed.append(good[0])
            out.append(f"Ok: #{good[0]['number']}, \"{title}\", passed")
        else:
            out += [f"#{number}, \"{title}\": {'; '.join(lines)}"
                    for number, lines in why.items()]
    return passed, out


def released(version):
    """The commit the tag v<version> is on, or None."""
    result = git("ls-remote", "--tags", "origin", f"refs/tags/v{version}^{{}}",
                 f"refs/tags/v{version}")
    found = dict(reversed(line.split("\t")) for line in result.stdout.splitlines())
    return found.get(f"refs/tags/v{version}^{{}}") or found.get(f"refs/tags/v{version}")


def check(entries, index, local):
    """Runs every check and prints them. True if nothing stops the release."""
    entry = entries[index]
    lines = check_order(entries, index) + check_commit(entry) + check_packages(entry)
    issues = []
    if local:
        issues, found = check_checklists(entry)
        lines += found
    lines += check_message(entry, issues)
    problems = [line for line in lines if not line.startswith(("Ok:", "Note:"))]
    print(f"Release {entry['version']}, of {entry['date']}, on {entry['commit']}:")
    for line in lines:
        print(f"  {line}" if line.startswith(("Ok:", "Note:")) else f"  Problem: {line}")
    if not local:
        print("  The checklist issues are checked by ./release.py check, run by hand.")
    print("Ready to release." if not problems else f"{len(problems)} problems.")
    return not problems


# Publishing

def download(entry, folder):
    run, _ = find_packages(entry)
    gh("run", "download", str(run["id"]), "--name", "packages", "--dir", str(folder))
    version = entry["version"]
    expected = {"SHA256SUMS", f"babawus_{version}-1_amd64.deb", f"babawus-{version}-1.x86_64.rpm"}
    found = {path.name for path in folder.iterdir()}
    if found != expected:
        raise Problem(f"CI run {run['id']}'s packages are {', '.join(sorted(found))}, not "
                      f"{', '.join(sorted(expected))}")
    sums = subprocess.run(["sha256sum", "--check", "--strict", "SHA256SUMS"], cwd=folder,
                          capture_output=True, text=True)
    print(sums.stdout.rstrip())
    if sums.returncode != 0:
        raise Problem(f"the packages don't match their SHA256SUMS: {sums.stderr.strip()}")
    return run, [folder / name for name in sorted(expected)]


def publish(entries):
    entry = entries[0]
    version, commit = entry["version"], entry["commit"]
    tagged = released(version)
    if tagged == commit:
        print(f"{version} is released already, on {commit[:12]}.")
        return True
    if tagged:
        raise Problem(f"the tag v{version} is on {tagged[:12]}, not on {commit[:12]}")
    if not check(entries, 0, local=False):
        return False
    with tempfile.TemporaryDirectory() as temporary:
        folder = Path(temporary) / "packages"
        folder.mkdir()
        run, files = download(entry, folder)
        notes = Path(temporary) / "notes.md"
        notes.write_text(entry["message"])
        print(f"Releasing {version} on {commit}, with the packages of CI run {run['id']}.")
        gh("release", "create", f"v{version}", "--target", commit, "--title",
           f"Babawus {version}", "--notes-file", str(notes), "--latest", *map(str, files))
    if released(version) != commit:
        raise Problem(f"the release was made, but the tag v{version} isn't on {commit[:12]}")
    print(f"Released: https://github.com/{repository()}/releases/tag/v{version}")
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)
    checking = commands.add_parser("check", help="check an entry without publishing it")
    checking.add_argument("version", nargs="?", help="the entry's version; the newest if left out")
    checking.add_argument("--ci", action="store_true",
                          help="leave out the checklist issues, as CI does")
    commands.add_parser("publish", help="publish the newest entry (CI, on main)")
    args = parser.parse_args()
    try:
        entries = read_entries((ROOT / RELEASES).read_text())
        if not entries and getattr(args, "version", None) is None:
            print(f"{RELEASES} has no releases yet; nothing to check.")
            ok = True
        elif args.command == "publish":
            ok = publish(entries)
        else:
            index = pick(entries, args.version)
            version = entries[index]["version"]
            if index == 0 and args.version is None and released(version):
                print(f"{version}, the newest entry, is released already; nothing to check.")
                ok = True
            else:
                ok = check(entries, index, local=not args.ci)
    except Problem as problem:
        print(f"Problem: {problem}", file=sys.stderr)
        ok = False
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
