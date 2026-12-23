#!/usr/bin/env python3
"""The game's version, and the checks and commands of a release (.github/workflows/build.yml).

  scripts/release.py version         print the version (Cargo.toml, [workspace.package])
  scripts/release.py check           fail if a place that shows or packages it disagrees
  scripts/release.py set 0.2.0       raise it everywhere

In the Build workflow:
  scripts/release.py plan            what this run may publish; refuses what can't be released
  scripts/release.py packages DIR    check the Linux and Windows zips in DIR, print the notes
  scripts/release.py publish DIR     create the release with them (or add them, for a pushed tag)
  scripts/release.py packages DIR macos
  scripts/release.py publish DIR macos
                                     the same for the two macOS zips, which come later: they are
                                     added to the release that is there, and its text corrected

Tests: python3 scripts/test_release.py
"""
import os
import plistlib
import re
import subprocess
import sys
import tempfile
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(os.environ.get("RELEASE_ROOT") or Path(__file__).resolve().parent.parent)
CRATES = ("coop-client", "coop-protocol", "coop-server")
ZIPS = {
    part: sorted(f"{kind}-{p}.zip" for kind in ("coop-action-rpg", "coop-server") for p in on)
    for part, on in {"main": ("linux-x86_64", "windows-x86_64"),
                     "macos": ("macos-universal",)}.items()
}
# The part of a release's text that changes when the macOS files are there.
MACOS_BLOCK = re.compile(r"<!-- macos -->.*?<!-- /macos -->", re.S)
MACOS_LATER = """<!-- macos -->
**macOS:** the download follows; it is built separately and usually here within the hour. Players \
on different protocol versions cannot play together, so until then Mac players may have to wait, \
or everyone stays on the old version for now.
<!-- /macos -->"""
MACOS_HERE = """<!-- macos -->
**macOS:** both files are here.
<!-- /macos -->"""
# macOS and Windows want plain numbers in a program's version, so no "-rc.1".
VALID = re.compile(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)")


def fail(message):
    prefix = "::error::" if os.environ.get("GITHUB_ACTIONS") else "error: "
    sys.exit(prefix + message)


def read(path):
    return (ROOT / path).read_text(encoding="utf-8")


def version():
    v = str(tomllib.loads(read("Cargo.toml"))["workspace"]["package"].get("version"))
    if not VALID.fullmatch(v):
        fail(f"'{v}' in Cargo.toml is not a valid version: it has to look like 1.2.3.")
    return v


def protocol():
    return re.search(r"PROTOCOL_VERSION: u16 = (\d+)", read("crates/protocol/src/lib.rs"))[1]


def check():
    """One version everywhere. The game's title screen and the server take theirs from Cargo.toml
    when they are compiled; Godot puts project.godot's into the .app and the .exe."""
    v, wrong = version(), []
    for crate in CRATES:
        path = f"crates/{crate.removeprefix('coop-')}/Cargo.toml"
        if tomllib.loads(read(path))["package"].get("version") != {"workspace": True}:
            wrong.append(f"{path} needs version.workspace = true")
    locked = {p["name"]: p["version"] for p in tomllib.loads(read("Cargo.lock"))["package"]}
    for crate in CRATES:
        if locked.get(crate) != v:
            wrong.append(f"Cargo.lock has {crate} {locked.get(crate)}")
    godot = re.search(r'^config/version="(.*)"', read("godot/project.godot"), re.M)
    if not godot or godot[1] != v:
        wrong.append(f"godot/project.godot has config/version {godot and godot[1]}")
    presets = read("godot/export_presets.cfg")
    for key, value in re.findall(
        r'^application/((?:file_|product_|short_)?version)="(.*)"', presets, re.M
    ):
        if value:
            wrong.append(f"godot/export_presets.cfg has its own {key}: leave it empty")
    if wrong:
        fail(f"Cargo.toml has version {v}, but " + "; ".join(wrong)
             + f". 'scripts/release.py set {v}' sets Cargo.lock and project.godot.")
    return v


def set_version(new):
    if not VALID.fullmatch(new):
        fail(f"'{new}' is not a valid version: it has to look like 1.2.3.")
    crates = "|".join(CRATES)
    for path, pattern in (
        ("Cargo.toml", r'(^\[workspace\.package\]\nversion = ")[^"]*'),
        ("Cargo.lock", rf'(^name = "(?:{crates})"\nversion = ")[^"]*'),
        ("godot/project.godot", r'(^config/version=")[^"]*'),
    ):
        text, n = re.subn(pattern, rf"\g<1>{new}", read(path), flags=re.M)
        if not n:
            fail(f"found no version to set in {path}")
        (ROOT / path).write_text(text, encoding="utf-8")


def gh(*args):
    return subprocess.run(["gh", *args], check=True, stdout=subprocess.PIPE, text=True).stdout


def exists(what, tag):
    """Is there this release / tag? Asks for lists: they are empty when there is nothing, so any
    error is a real one and never means "no"."""
    repo = os.environ["GITHUB_REPOSITORY"]
    path, field, name = {
        "release": ("releases?per_page=100", ".[].tag_name", tag),
        "tag": (f"git/matching-refs/tags/{tag}", ".[].ref", f"refs/tags/{tag}"),
    }[what]
    try:
        return name in gh("api", "--paginate", f"repos/{repo}/{path}", "--jq", field).splitlines()
    except (subprocess.CalledProcessError, OSError) as e:
        fail(f"Could not ask GitHub whether the {what} {tag} exists ({e}). Nothing was published.")


def refuse_existing(tag):
    for what in ("release", "tag"):
        if exists(what, tag):
            fail(f"There is a {what} {tag} already (it may be a draft). Raise the version, or "
                 f"delete the {what} if it is a leftover.")


def by_tag():
    return os.environ["GITHUB_EVENT_NAME"] == "push" and os.environ["GITHUB_REF"].startswith(
        "refs/tags/")


def plan():
    v = check()
    tag, ref, publish = f"v{v}", os.environ["GITHUB_REF"], False
    if by_tag():
        if ref != f"refs/tags/{tag}":
            fail(f"This is {ref}, but Cargo.toml has version {v}: the tag has to be {tag}.")
        publish = True
    elif os.environ["GITHUB_EVENT_NAME"] == "workflow_dispatch" and (
            os.environ.get("INPUT_PUBLISH") == "true"):
        if ref != "refs/heads/main":
            fail(f"Releases are made from main, not from {ref}.")
        # Drafts are invisible to this job's read-only token; publish() looks again and sees them.
        refuse_existing(tag)
        publish = True
    lines = f"version={v}\npublish={str(publish).lower()}\n"
    print(lines, end="")
    if out := os.environ.get("GITHUB_OUTPUT"):
        with open(out, "a", encoding="utf-8") as f:
            f.write(lines)


def notes():
    return f"""\
## Which file

| | The game | The server (only for whoever hosts) |
| --- | --- | --- |
| Windows | `coop-action-rpg-windows-x86_64.zip` | `coop-server-windows-x86_64.zip` |
| macOS | `coop-action-rpg-macos-universal.zip` | `coop-server-macos-universal.zip` |
| Linux | `coop-action-rpg-linux-x86_64.zip` | `coop-server-linux-x86_64.zip` |

Unzip it and start the game. Nothing is signed, so Windows and macOS ask first: \
[how to open it](https://github.com/PNRxA/coop-action-rpg/blob/v{version()}/docs/PLAYING.md). \
Your characters stay when you update.

{MACOS_LATER}

**Playing together:** this release speaks protocol v{protocol()}. If your current version shows \
another protocol number (title screen, bottom right), every player and the server have to update \
together: different protocol versions cannot play together.
"""


def packages(folder, part="main"):
    """The zips of `part` below `folder`, no more and no fewer, with this version in the .app."""
    v = version()
    # (is_file: an artifact is downloaded into a folder that is named like the zip in it.)
    found = sorted((p for p in Path(folder).rglob("*.zip") if p.is_file()), key=lambda p: p.name)
    if [p.name for p in found] != ZIPS[part]:
        fail(f"expected {', '.join(ZIPS[part])}, got {', '.join(p.name for p in found) or 'nothing'}")
    for path in found:
        with zipfile.ZipFile(path) as z:
            if broken := z.testzip():
                fail(f"{path.name} is damaged at {broken}")
            if path.name == "coop-action-rpg-macos-universal.zip":
                name = next((n for n in z.namelist() if n.endswith(".app/Contents/Info.plist")), "")
                if not name:
                    fail(f"{path.name} has no Info.plist")
                plist = plistlib.loads(z.read(name))
                for key in ("CFBundleShortVersionString", "CFBundleVersion"):
                    if plist.get(key) != v:
                        fail(f"the .app says {key} {plist.get(key)}, not {v}")
    return [str(p) for p in found]


def set_macos_text(tag, block):
    """Puts `block` into the text of a release; at its end if it has none (made by hand). The
    promise that the files follow never replaces what is there: a repeated run may find them."""
    repo = os.environ["GITHUB_REPOSITORY"]
    old = gh("release", "view", tag, "--repo", repo, "--json", "body", "--jq", ".body")
    if MACOS_BLOCK.search(old):
        if block == MACOS_LATER:
            return
        new = MACOS_BLOCK.sub(lambda _: block, old, count=1)
    else:
        new = f"{old.rstrip()}\n\n{block}\n".lstrip()
    with_notes(new, "release", "edit", tag, "--repo", repo)


def with_notes(text, *args):
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp, "notes.md")
        path.write_text(text, encoding="utf-8")
        print(gh(*args, "--notes-file", str(path)))


def publish_macos(folder):
    files, tag, repo = packages(folder, "macos"), f"v{version()}", os.environ["GITHUB_REPOSITORY"]
    if not exists("release", tag):
        fail(f"There is no release {tag} to add the macOS files to.")
    # A late or repeated run: the release could have been deleted and made anew since.
    built, tagged = os.environ["GITHUB_SHA"], gh(
        "api", f"repos/{repo}/commits/tags/{tag}", "--jq", ".sha").strip()
    if tagged != built:
        fail(f"{tag} is at {tagged}, but these files are built from {built}. Added nothing.")
    # Neither command changes which release is the latest.
    gh("release", "upload", tag, *files, "--clobber", "--repo", repo)
    set_macos_text(tag, MACOS_HERE)


def publish(folder):
    files, tag, repo = packages(folder), f"v{version()}", os.environ["GITHUB_REPOSITORY"]
    if by_tag():
        if exists("release", tag):  # made by hand: keep its text, add the files
            gh("release", "upload", tag, *files, "--clobber", "--repo", repo)
            set_macos_text(tag, MACOS_LATER)
            return
        where = ["--verify-tag"]
    else:
        # Again: the build took a while. With a tag that exists, gh would ignore --target.
        refuse_existing(tag)
        where = ["--target", os.environ["GITHUB_SHA"]]
    # With files, gh makes a draft, uploads, then publishes: nobody sees it without them.
    with_notes(notes(), "release", "create", tag, *files, *where, "--repo", repo, "--title", tag,
               "--generate-notes")


def main(args):
    match args:
        case ["version"]:
            print(version())
        case ["check"]:
            print(f"version {check()} everywhere")
        case ["set", new]:
            set_version(new)
            print(f"version {check()} everywhere")
        case ["plan"]:
            plan()
        case ["packages", folder]:
            print(*packages(folder), "", notes(), sep="\n")
        case ["packages", folder, "macos"]:
            print(*packages(folder, "macos"), sep="\n")
        case ["publish", folder, *part] if part in ([], ["macos"]):
            try:
                publish_macos(folder) if part else publish(folder)
            except subprocess.CalledProcessError as e:
                fail(f"gh failed ({e.returncode}), see above. Look at the Releases page before you "
                     "try again; docs/DEVELOPMENT.md, 'Releasing', has the known reasons.")
        case _:
            sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
