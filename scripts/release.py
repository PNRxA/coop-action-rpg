#!/usr/bin/env python3
"""The game's version, and the checks and commands of a release (.github/workflows/build.yml).

  scripts/release.py version         print the version (Cargo.toml, [workspace.package])
  scripts/release.py check           fail if a place that shows or packages it disagrees
  scripts/release.py set 0.2.0       raise it everywhere; what CHANGELOG.md has under "Unreleased"
                                     becomes the section of that version
  scripts/release.py changes         print that section; a version without one is not released

In the Build workflow:
  scripts/release.py plan            what this run may publish; refuses what can't be released
  scripts/release.py packages DIR    check the Linux and Windows zips in DIR, print the notes
  scripts/release.py publish DIR     create the release with them (or add them, for a pushed tag)
  scripts/release.py packages DIR macos
  scripts/release.py publish DIR macos
                                     the same for the two macOS zips, which come later: they are
                                     added to the release that is there, and its text corrected
What is new comes from the run's own notes ($INPUT_NOTES), if it was given any, else from CHANGELOG.md.
A file that is published already is never replaced, except SHA256SUMS, which grows.

Tests: python3 scripts/test_release.py
"""
import hashlib
import json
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
CRATES = ("coop-client", "coop-protocol", "coop-server", "coop-sim")
ZIPS = {
    part: sorted(f"{kind}-{p}.zip" for kind in ("coop-action-rpg", "coop-server") for p in on)
    for part, on in {"main": ("linux-x86_64", "windows-x86_64"),
                     "macos": ("macos-universal",)}.items()
}
# The part of a release's text that changes when the macOS files are there.
MACOS_BLOCK = re.compile(r"<!-- macos -->.*?<!-- /macos -->", re.S)
MACOS_LATER = """<!-- macos -->
**macOS:** the download follows; it is built separately and usually takes an hour or two. Players \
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
    text = unreleased(new, read("CHANGELOG.md"))
    (ROOT / "CHANGELOG.md").write_text(text, encoding="utf-8")


def unreleased(new, text):
    """The text of CHANGELOG.md with what is under "Unreleased" as the section of version `new`,
    unless it has one already or there is nothing to put in it."""
    if changes(new, text) or not changes("Unreleased", text):
        return text
    return re.sub(r"^## Unreleased[ \t]*$", f"## Unreleased\n\n## {new}", text, count=1, flags=re.M)


def changes(of=None, text=None):
    """What CHANGELOG.md says about a version (this one), without its heading; "" if nothing.
    Comments are left out: they are for whoever writes it, and the macOS block has to be the only one."""
    text = read("CHANGELOG.md") if text is None else text
    text = re.sub(r"<!--.*?-->", "", text, flags=re.S)
    found = re.search(rf"^## {re.escape(of or version())}(?!\S).*\n((?:(?!## ).*\n?)*)", text, re.M)
    return found[1].strip() if found else ""


def given():
    """The notes typed in for this run, "" if none. GitHub's form has one line, so a \\n in it starts
    a new one. Without comments, as `changes`: also one that never ends, which would hide the rest."""
    text = os.environ.get("INPUT_NOTES", "").replace("\r\n", "\n").replace("\\n", "\n")
    return re.sub(r"<!--.*?(?:-->|\Z)", "", text, flags=re.S).strip()


def warn_unreleased():
    """After the version is raised, a late line may land under "Unreleased" though it ships now.
    Not moved by itself: a version set again may be one that is out already."""
    if changes("Unreleased"):
        prefix = "::warning::" if os.environ.get("GITHUB_ACTIONS") else "warning: "
        print(f"{prefix}CHANGELOG.md has lines under 'Unreleased' that the text of {version()} "
              "won't have. If they are in it, move them there.", file=sys.stderr)


def need_changes():
    if not (given() or changes()):
        fail(f"CHANGELOG.md has no section '## {version()}' that says what is new. Write it (on main) "
             "first, or give the run its own notes: they go to the top of the release page.")


def gh(*args):
    return subprocess.run(["gh", *args], check=True, stdout=subprocess.PIPE, text=True).stdout


def ask(what, path, jq):
    """Lines of an answer of GitHub's API. For what may be missing, ask for a list: it is empty
    when there is nothing, so any error is a real one and never means "no"."""
    path = f"repos/{os.environ['GITHUB_REPOSITORY']}/{path}"
    try:
        return gh("api", "--paginate", path, "--jq", jq).splitlines()
    except (subprocess.CalledProcessError, OSError) as e:
        fail(f"Could not ask GitHub for {what} ({e}). Nothing was published.")


def releases():
    """Tag -> release, the newest first; drafts only for a token that can write."""
    found = {}
    for line in ask("the releases", "releases?per_page=100",
                    ".[] | {tag_name, draft, prerelease, body, "
                    "assets: [.assets[] | {name, state, digest}]} | tojson"):
        one = json.loads(line)
        found.setdefault(one["tag_name"], one)
    return found


def refuse_existing(tag, there):
    if tag in there:
        what = "release"
    elif f"refs/tags/{tag}" in ask("the tags", f"git/matching-refs/tags/{tag}", ".[].ref"):
        what = "tag"
    else:
        return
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
        refuse_existing(tag, releases())
        publish = True
    if publish:
        need_changes()
        warn_unreleased()
    lines = f"version={v}\npublish={str(publish).lower()}\n"
    print(lines, end="")
    if out := os.environ.get("GITHUB_OUTPUT"):
        with open(out, "a", encoding="utf-8") as f:
            f.write(lines)


def notes():
    new = given() or changes() or f"(CHANGELOG.md says nothing about {version()} yet.)"
    return f"""\
## What's new

{new}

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


def check_notices(path, z):
    """Every package has the licence texts of what is in it (scripts/third_party.py), and the .app,
    which people move elsewhere, has them inside as well."""
    game = path.name.startswith("coop-action-rpg-")
    texts = [n for n in z.namelist() if n.split("/")[-1] == "THIRD_PARTY.txt"]
    if game and "macos" in path.name and not (
            any(".app/Contents/Resources/" in n for n in texts) and "THIRD_PARTY.txt" in texts):
        fail(f"{path.name} needs a THIRD_PARTY.txt in the .app and one beside it")
    if not texts:
        fail(f"{path.name} has no THIRD_PARTY.txt")
    for name in texts:
        text = z.read(name).decode("utf-8")
        for part in ["RUST CRATES", "RUST STANDARD LIBRARY"] + ["GODOT ENGINE"] * game:
            if part not in text:
                fail(f"{name} in {path.name} says nothing about: {part}")


def packages(folder, part="main"):
    """The zips of `part` below `folder`, no more and no fewer, with this version in the .app, and
    the licence texts."""
    v = version()
    # (is_file: an artifact is downloaded into a folder that is named like the zip in it.)
    found = sorted((p for p in Path(folder).rglob("*.zip") if p.is_file()), key=lambda p: p.name)
    if [p.name for p in found] != ZIPS[part]:
        fail(f"expected {', '.join(ZIPS[part])}, got {', '.join(p.name for p in found) or 'nothing'}")
    for path in found:
        with zipfile.ZipFile(path) as z:
            if broken := z.testzip():
                fail(f"{path.name} is damaged at {broken}")
            check_notices(path, z)
            if path.name == "coop-action-rpg-macos-universal.zip":
                name = next((n for n in z.namelist() if n.endswith(".app/Contents/Info.plist")), "")
                if not name:
                    fail(f"{path.name} has no Info.plist")
                plist = plistlib.loads(z.read(name))
                for key in ("CFBundleShortVersionString", "CFBundleVersion"):
                    if plist.get(key) != v:
                        fail(f"the .app says {key} {plist.get(key)}, not {v}")
    return [str(p) for p in found]


def with_file(name, text, *args):
    """Runs gh with a file of that name and content as its last argument."""
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp, name)
        path.write_text(text, encoding="utf-8")
        print(gh(*args, str(path)))


def sums(files, published=()):
    """SHA256SUMS for local files and for zips that are published (GitHub knows their hash)."""
    of = {}
    for a in published:
        if a["name"].endswith(".zip"):
            if not (a["digest"] or "").startswith("sha256:"):
                fail(f"GitHub gives no SHA-256 for the published {a['name']}. Added nothing.")
            of[a["name"]] = a["digest"].removeprefix("sha256:")
    for f in files:
        of[Path(f).name] = hashlib.sha256(Path(f).read_bytes()).hexdigest()
    return "".join(f"{digest}  {name}\n" for name, digest in sorted(of.items()))


def add_files(there, files):
    """Adds what the release lacks. A published zip stays as it is, also when a repeated run built
    it anew: who has it, or its checksum, must not find another one under the same name."""
    tag, repo = there["tag_name"], os.environ["GITHUB_REPOSITORY"]
    # (An upload that broke off is not "uploaded"; --clobber clears it away.)
    done = [a for a in there["assets"] if a["state"] == "uploaded"]
    names = {a["name"] for a in done}
    missing = [f for f in files if Path(f).name not in names]
    # The checksums first, so that no zip is ever there without its line.
    if missing or "SHA256SUMS" not in names:
        with_file("SHA256SUMS", sums(missing, done),
                  "release", "upload", tag, "--repo", repo, "--clobber")
    if missing:
        gh("release", "upload", tag, *missing, "--repo", repo, "--clobber")


def set_macos_text(there, block):
    """Puts `block` into the text of a release; at its end if it has none (made by hand). The
    promise that the files follow never replaces what is there: a repeated run may find them."""
    old = there["body"] or ""
    if MACOS_BLOCK.search(old):
        if block == MACOS_LATER:
            return
        new = MACOS_BLOCK.sub(lambda _: block, old, count=1)
    else:
        new = f"{old.rstrip()}\n\n{block}\n".lstrip()
    # GitHub's default for an edit is not clear, so say what is so already.
    latest = not there["draft"] and not there["prerelease"] and ask(
        "the latest release", "releases/latest", ".tag_name") == [there["tag_name"]]
    with_file("notes.md", new, "release", "edit", there["tag_name"], "--repo",
              os.environ["GITHUB_REPOSITORY"], f"--latest={str(latest).lower()}", "--notes-file")


def publish_macos(folder):
    files, tag, there = packages(folder, "macos"), f"v{version()}", releases()
    if tag not in there:
        fail(f"There is no release {tag} to add the macOS files to.")
    # A late or repeated run: the release could have been deleted and made anew since.
    built = os.environ["GITHUB_SHA"]
    tagged = "".join(ask("the tag's commit", f"commits/tags/{tag}", ".sha"))
    if tagged != built:
        fail(f"{tag} is at {tagged}, but these files are built from {built}. Added nothing.")
    add_files(there[tag], files)
    set_macos_text(there[tag], MACOS_HERE)


def is_newest(there):
    """No higher version is published (a run may be repeated after the next release)."""
    ours = [int(n) for n in version().split(".")]
    return not any(
        VALID.fullmatch(tag[1:]) and [int(n) for n in tag[1:].split(".")] > ours
        for tag, one in there.items()
        if tag.startswith("v") and not one["draft"] and not one["prerelease"])


def publish(folder):
    need_changes()
    files, tag, there = packages(folder), f"v{version()}", releases()
    if by_tag():
        if tag in there:  # made by hand: keep its text, add the files
            add_files(there[tag], files)
            set_macos_text(there[tag], MACOS_LATER)
            return
        where = ["--verify-tag"]
    else:
        # Again: the build took a while. With a tag that exists, gh would ignore --target.
        refuse_existing(tag, there)
        where = ["--target", os.environ["GITHUB_SHA"]]
    with tempfile.TemporaryDirectory() as tmp:
        text, checksums = Path(tmp, "notes.md"), Path(tmp, "SHA256SUMS")
        text.write_text(notes(), encoding="utf-8")
        checksums.write_text(sums(files), encoding="utf-8")
        # With files, gh makes a draft, uploads, then publishes: nobody sees it without them.
        print(gh("release", "create", tag, str(checksums), *files, *where,
                 "--repo", os.environ["GITHUB_REPOSITORY"], "--title", tag,
                 f"--latest={str(is_newest(there)).lower()}",
                 "--notes-file", str(text), "--generate-notes"))


def main(args):
    match args:
        case ["version"]:
            print(version())
        case ["check"]:
            print(f"version {check()} everywhere")
        case ["set", new]:
            set_version(new)
            print(f"version {check()} everywhere")
            warn_unreleased()
        case ["changes"]:
            need_changes()
            print(given() or changes())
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
