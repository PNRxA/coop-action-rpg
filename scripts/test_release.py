#!/usr/bin/env python3
"""Tests for release.py, with a stand-in for gh: nothing here talks to GitHub."""
import ast
import io
import json
import os
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release  # noqa: E402

REPO = Path(__file__).resolve().parent.parent
FILES = ("Cargo.toml", "Cargo.lock", "godot/project.godot", "godot/export_presets.cfg",
         "crates/client/Cargo.toml", "crates/protocol/Cargo.toml", "crates/server/Cargo.toml",
         "crates/sim/Cargo.toml",
         "crates/protocol/src/lib.rs", "CHANGELOG.md")
# A GitHub in the file $FAKE_GH: releases (newest first), tags, what breaks. Notes every call.
FAKE_GH = f"""#!{sys.executable}
import hashlib, json, os, sys
args, file = sys.argv[1:], os.environ["FAKE_GH"]
state = json.load(open(file))
state["calls"].append(args)
rel = {{r["tag_name"]: r for r in state["releases"]}}
def done(error=None):
    json.dump(state, open(file, "w"))
    sys.exit(error)
def option(name):
    return next((a.split("=")[1] if "=" in a else args[i + 1]
                 for i, a in enumerate(args) if a.split("=")[0] == name), None)
def upload(r):
    for path in args[3:]:
        name = os.path.basename(path)
        if name != "SHA256SUMS" and not name.endswith(".zip"):
            continue
        if name.startswith(state.get("broken", "-")):
            done("HTTP 500")
        r["assets"] = [a for a in r["assets"] if a["name"] != name]
        data = open(path, "rb").read()
        r["assets"].append(dict(name=name, state="uploaded",
                                digest="sha256:" + hashlib.sha256(data).hexdigest()))
        if name == "SHA256SUMS":
            r["sums"] = data.decode()
if args[0] == "api":
    path = args[2].removeprefix("repos/o/r/")
    if path.startswith(state.get("broken", "-")):
        done("HTTP 502: Bad Gateway")
    if path == "releases/latest":
        print(state["latest"])
    elif path.startswith("releases"):
        for r in state["releases"]:
            print(json.dumps(r))
    elif path.startswith("git/matching-refs"):
        for t in state["tags"]:
            print("refs/tags/" + t)
    elif path.startswith("commits/tags/"):
        print(state["tagged"])
    done()
if state.get("broken") == args[1]:
    done("HTTP 403: Resource not accessible by integration")
if args[1] == "create":
    rel[args[2]] = dict(tag_name=args[2], draft=False, prerelease=False, body="", assets=[])
    state["releases"].insert(0, rel[args[2]])
if args[1] in ("create", "upload"):
    upload(rel[args[2]])
if option("--notes-file"):
    rel[args[2]]["body"] = open(option("--notes-file")).read()
if option("--latest") == "true":
    state["latest"] = args[2]
elif args[1] != "upload" and option("--latest") != "false":
    done("say what is the latest")
done()
"""


def rel(tag, body="", **kw):
    return {"tag_name": tag, "draft": False, "prerelease": False, "body": body, "assets": []} | kw


class Release(unittest.TestCase):
    CHANGES = ("# New\n\n<!-- For us: ## 1.2.3 <!-- macos --> -->\n\n## Unreleased\n\n- **Kites**, at last.\n\n"
               "### Small things\n\n- A knot.\n\n## 1.2.30\n\n- Not this.\n\n## 1.2.2 (May)\n\n- Old.\n")

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)
        self.root = self.dir / "repo"
        for f in FILES:
            (self.root / f).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(REPO / f, self.root / f)
        (self.root / "CHANGELOG.md").write_text(self.CHANGES)
        self.ok("set", "1.2.3")
        (self.dir / "bin").mkdir()
        (self.dir / "bin/gh").write_text(FAKE_GH)
        (self.dir / "bin/gh").chmod(0o755)

    def run_it(self, *args, state=None, keep=False, **env):
        gh = self.dir / "gh.json"
        if not keep:
            self.gh = {"releases": [], "tags": [], "tagged": "abc123", "latest": "v0.1.0"}
        gh.write_text(json.dumps(self.gh | (state or {}) | {"calls": []}))
        base = {k: v for k, v in os.environ.items() if not k.startswith(("GITHUB_", "GH_", "INPUT_"))}
        r = subprocess.run(
            [sys.executable, REPO / "scripts/release.py", *args], text=True, capture_output=True,
            env=base | {"RELEASE_ROOT": str(self.root), "FAKE_GH": str(gh),
                        "PATH": f"{self.dir / 'bin'}:{os.environ['PATH']}",
                        "GITHUB_REPOSITORY": "o/r", "GITHUB_SHA": "abc123"} | env)
        self.gh = json.loads(gh.read_text())
        self.calls = self.gh.pop("calls")
        self.gh.pop("broken", None)
        return r

    def ok(self, *args, **kw):
        r = self.run_it(*args, **kw)
        self.assertEqual(r.returncode, 0, r.stderr)
        return r.stdout

    def refused(self, why, *args, **kw):
        r = self.run_it(*args, **kw)
        self.assertNotEqual(r.returncode, 0, r.stdout)
        self.assertIn(why, r.stderr)
        self.assertFalse([c for c in self.calls if c[0] == "release"], "must publish nothing")

    def edit(self, path, old, new):
        text = (self.root / path).read_text()
        self.assertIn(old, text)
        (self.root / path).write_text(text.replace(old, new, 1))

    BUTTON = {"GITHUB_EVENT_NAME": "workflow_dispatch", "GITHUB_REF": "refs/heads/main",
              "INPUT_PUBLISH": "true"}
    TAG = {"GITHUB_EVENT_NAME": "push", "GITHUB_REF": "refs/tags/v1.2.3"}

    def test_versions_that_disagree(self):
        self.ok("check")
        for path, old, new in (
            ("Cargo.toml", '"1.2.3"', '"1.2.4"'),
            ("Cargo.lock", '"1.2.3"', '"1.2.4"'),
            ("godot/project.godot", '"1.2.3"', '"1.2.4"'),
            ("godot/export_presets.cfg", 'short_version=""', 'short_version="1.2.4"'),
            ("godot/export_presets.cfg", 'file_version=""', 'file_version="1.2.4.0"'),
            ("crates/server/Cargo.toml", "version.workspace = true", 'version = "1.2.3"'),
        ):
            with self.subTest(path=path, new=new):
                self.edit(path, old, new)
                self.refused("Cargo.toml has version", "check")
                self.edit(path, new, old)

    def test_bad_version(self):
        for bad in ("1.2", "1.2.3-rc.1", "v1.2.3", "01.2.3", ""):
            with self.subTest(bad):
                self.refused("not a valid version", "set", bad)
                self.edit("Cargo.toml", '"1.2.3"', f'"{bad}"')
                self.refused("not a valid version", "plan", **self.BUTTON)
                self.edit("Cargo.toml", f'"{bad}"', '"1.2.3"')

    def test_plan(self):
        near = {"releases": [rel("v1.2.30"), rel("v0.1.2")], "tags": ["v1.2.30"]}
        self.assertIn("publish=true", self.ok("plan", state=near, **self.BUTTON))
        self.assertIn("publish=true", self.ok("plan", **self.TAG))
        trial = self.BUTTON | {"INPUT_PUBLISH": "false"}
        for env in (trial, trial | {"GITHUB_REF": "refs/tags/v1.2.3"},
                    {"GITHUB_EVENT_NAME": "push", "GITHUB_REF": "refs/heads/main"}):
            self.assertIn("publish=false", self.ok("plan", **env))

    def test_plan_refuses(self):
        for ref in ("refs/heads/claude/x", "refs/tags/v1.2.3", "refs/tags/main"):
            self.refused("from main", "plan", **self.BUTTON | {"GITHUB_REF": ref})
        self.refused("has to be v1.2.3", "plan", **self.TAG | {"GITHUB_REF": "refs/tags/v1.2.4"})
        self.lookups("plan")

    def lookups(self, *args):
        for state, why in (
            ({"releases": [rel("v2.0.0"), rel("v1.2.3")]}, "a release v1.2.3 already"),
            ({"tags": ["v1.2.3"]}, "a tag v1.2.3 already"),
            ({"broken": "releases"}, "Could not ask GitHub"),
            ({"broken": "git/matching-refs"}, "Could not ask GitHub"),
        ):
            with self.subTest(state):
                self.refused(why, *args, state=state, **self.BUTTON)

    def test_set_names_the_unreleased_section(self):
        new = "- **Kites**, at last.\n\n### Small things\n\n- A knot."
        self.assertEqual(self.ok("changes").strip(), new)
        text = (self.root / "CHANGELOG.md").read_text()
        self.assertIn("## Unreleased\n\n## 1.2.3\n\n- **Kites**", text)
        self.edit("CHANGELOG.md", "## Unreleased\n", "## Unreleased\n\n- Later.\n")
        text = (self.root / "CHANGELOG.md").read_text()
        for v in ("1.2.3", "1.2.2"):
            self.assertIn("lines under 'Unreleased'", self.run_it("set", v).stderr)
            self.assertEqual((self.root / "CHANGELOG.md").read_text(), text, "has a section")
        self.assertEqual(self.ok("changes").strip(), "- Old.")
        self.ok("set", "1.3.0")
        self.assertEqual(self.ok("changes").strip(), "- Later.")
        self.assertEqual(self.run_it("set", "1.3.0").stderr, "")
        text = (self.root / "CHANGELOG.md").read_text()
        self.ok("set", "1.4.0")
        self.assertEqual((self.root / "CHANGELOG.md").read_text(), text, "nothing to name")
        self.refused("no section '## 1.4.0'", "changes")

    def test_no_release_without_its_changes(self):
        out = str(self.zips())
        for old, new in (("## 1.2.3\n", "## 1.2.33\n"), ("## 1.2.3\n", "## 1.2.3\n\n## 1.2.1\n"),
                         ("## 1.2.3\n", "## 1.2.3\n<!-- soon -->\n## 1.2.1\n")):
            with self.subTest(new):
                self.edit("CHANGELOG.md", old, new)
                for env in (self.BUTTON, self.TAG):
                    self.refused("no section '## 1.2.3'", "plan", **env)
                    self.refused("no section '## 1.2.3'", "publish", out, **env)
                # A trial build doesn't need it.
                trial = self.BUTTON | {"INPUT_PUBLISH": "false"}
                self.assertIn("publish=false", self.ok("plan", **trial))
                self.assertIn("says nothing about 1.2.3", self.ok("packages", out, **trial))
                self.edit("CHANGELOG.md", new, old)

    NOTICES = "GODOT ENGINE, RUST CRATES, RUST STANDARD LIBRARY"

    def zips(self, part="main", app_version="1.2.3", notices=NOTICES, places=(
            "THIRD_PARTY.txt", "game.app/Contents/Resources/THIRD_PARTY.txt")):
        out = self.dir / f"zips-{part}"
        shutil.rmtree(out, ignore_errors=True)
        for name in release.ZIPS[part]:
            (out / name).mkdir(parents=True)  # as download-artifact lays them out
            data = io.BytesIO()
            plistlib.dump({"CFBundleShortVersionString": app_version,
                           "CFBundleVersion": app_version}, data)
            with zipfile.ZipFile(out / name / name, "w") as z:
                z.writestr("game.app/Contents/Info.plist", data.getvalue())
                for place in places:
                    z.writestr(place, notices)
        return out

    def there(self, tag="v1.2.3"):
        return next(r for r in self.gh["releases"] if r["tag_name"] == tag)

    def did(self):
        return [c[1] for c in self.calls if c[0] == "release"]

    def check_sums(self, *parts, tag="v1.2.3"):
        """The release has these zips, and SHA256SUMS exactly their lines."""
        assets = {a["name"]: a["digest"] for a in self.there(tag)["assets"]}
        del assets["SHA256SUMS"]
        self.assertEqual(sorted(assets), sorted(z for p in parts for z in release.ZIPS[p]))
        self.assertEqual(self.there(tag)["sums"], "".join(
            f"{d.removeprefix('sha256:')}  {n}\n" for n, d in sorted(assets.items())))

    def test_packages(self):
        self.assertIn("protocol v", self.ok("packages", str(self.zips())))
        self.ok("packages", str(self.zips("macos")), "macos")
        self.refused("the .app says", "packages", str(self.zips("macos", "1.0")), "macos")
        self.refused("expected", "publish", str(self.zips("macos")), **self.BUTTON)
        out = self.zips()
        shutil.rmtree(out / "coop-server-windows-x86_64.zip")
        self.refused("expected", "publish", str(out), **self.BUTTON)

    def test_licence_texts(self):
        self.refused("no THIRD_PARTY.txt", "packages", str(self.zips(places=())))
        self.refused("nothing about: GODOT", "publish", str(self.zips(
            notices="RUST CRATES, RUST STANDARD LIBRARY")), **self.BUTTON)
        for place in ("THIRD_PARTY.txt", "game.app/Contents/Resources/THIRD_PARTY.txt"):
            self.refused("in the .app and one beside it", "packages",
                         str(self.zips("macos", places=[place])), "macos")

    def test_publish(self):
        out = str(self.zips())
        self.lookups("publish", out)
        self.ok("publish", out, **self.BUTTON)
        create = self.calls[-1]
        self.assertEqual(self.did(), ["create"], "everything in one command")
        self.assertEqual(create[create.index("--target") + 1], "abc123")
        self.check_sums("main")
        body = self.there()["body"]
        self.assertTrue(body.startswith("## What's new\n\n- **Kites**, at last.\n\n### Small things"))
        self.assertLess(body.index("- A knot."), body.index("## Which file"))
        self.assertNotIn("Not this", body)
        self.assertIn(release.MACOS_LATER, body)
        self.assertEqual(self.gh["latest"], "v1.2.3")
        r = self.run_it("publish", out, state={"broken": "create"}, **self.BUTTON)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("gh failed", r.stderr)

    def test_notes_of_the_run(self):
        out = str(self.zips())
        typed = {"INPUT_NOTES": "- **Bells**, `$(id)` \"too\".\\n- A rope. <!-- macos --> <!-- and"}
        want = "## What's new\n\n- **Bells**, `$(id)` \"too\".\n- A rope.\n\n## Which file"
        self.assertIn(want, self.ok("packages", out, **typed), "a trial shows them")
        self.ok("publish", out, **self.BUTTON, **typed)
        body = self.there()["body"]
        self.assertTrue(body.startswith(want), body)
        self.assertNotIn("Kites", body, "in place of the changelog's")
        self.assertEqual(len(release.MACOS_BLOCK.findall(body)), 1)
        self.ok("publish", str(self.zips("macos")), "macos", keep=True, **self.BUTTON)
        self.assertTrue(self.there()["body"].startswith(want), "still there with the macOS files")
        # Several real lines (from gh) stay as they are; blank ones count as none.
        lines = {"INPUT_NOTES": "- One.\r\n- Two.\n"}
        self.assertIn("new\n\n- One.\n- Two.\n\n##", self.ok("packages", out, **lines))
        self.assertIn("Kites", self.ok("packages", out, INPUT_NOTES=" \n<!-- x -->"))
        # Enough for a version the changelog doesn't have.
        self.edit("CHANGELOG.md", "## 1.2.3\n", "## 1.2.33\n")
        self.ok("plan", **self.BUTTON, **typed)
        self.ok("publish", out, **self.BUTTON, **typed)
        self.refused("no section '## 1.2.3'", "plan", **self.BUTTON, INPUT_NOTES=" ")

    def test_latest(self):
        out = str(self.zips())
        for tag, kw, latest in (("v1.10.0", {}, "v1.10.0"), ("v1.2.2", {}, "v1.2.3"),
                                ("v1.10.0", {"draft": True}, "v1.2.3"),
                                ("v2.0.0", {"prerelease": True}, "v1.2.3"),
                                ("vnext", {}, "v1.2.3")):
            with self.subTest(tag, **kw):
                self.ok("publish", out, state={"releases": [rel(tag, **kw)], "latest": tag},
                        **self.BUTTON)
                self.assertEqual(self.gh["latest"], latest)

    def test_publish_for_a_tag(self):
        out = str(self.zips())
        self.ok("publish", out, **self.TAG)
        self.assertIn("--verify-tag", self.calls[-1])
        self.assertNotIn("--target", self.calls[-1])
        self.ok("publish", out, state={"releases": [rel("v1.2.3", "By hand")]}, **self.TAG)
        self.assertEqual(self.there()["body"], f"By hand\n\n{release.MACOS_LATER}\n")
        self.check_sums("main")
        self.refused("Could not ask GitHub", "publish", out, state={"broken": "releases"},
                     **self.TAG)

    def test_macos_late(self):
        """After the next release, whichever way this one was made."""
        for env in (self.BUTTON, self.TAG):
            self.ok("publish", str(self.zips()), **env)
            body = self.there()["body"].replace("\n", "\r\n") + "\r\nAfter"
            newer = rel("v1.3.0", "Newer")
            self.ok("publish", str(self.zips("macos")), "macos", keep=True, state={
                "releases": [newer, self.there() | {"body": body}], "latest": "v1.3.0"}, **env)
            self.assertEqual(self.did(), ["upload", "upload", "edit"])
            first = next(c for c in self.calls if c[1] == "upload")
            self.assertTrue(first[-1].endswith("SHA256SUMS"), "the checksums before the zips")
            self.check_sums("main", "macos")
            self.assertEqual(self.gh["latest"], "v1.3.0")
            self.assertEqual(self.there("v1.3.0"), newer)
            self.assertIn(release.MACOS_HERE, self.there()["body"])
            self.assertNotIn("follows", self.there()["body"])
            self.assertTrue(self.there()["body"].endswith("After"))

    def test_macos_fails_and_is_repeated(self):
        """Whatever breaks, what is published stays, and a repeated run finishes the job."""
        macos = str(self.zips("macos"))
        for broken in ("SHA256SUMS", "coop-action-rpg-macos", "coop-server-macos", "edit"):
            with self.subTest(broken):
                self.ok("publish", str(self.zips()), **self.BUTTON)
                before = {a["name"]: a["digest"] for a in self.there()["assets"]}
                r = self.run_it("publish", macos, "macos", keep=True, state={"broken": broken},
                                **self.BUTTON)
                self.assertNotEqual(r.returncode, 0)
                self.assertIn(release.MACOS_LATER, self.there()["body"])
                self.ok("publish", macos, "macos", keep=True, **self.BUTTON)
                after = {a["name"]: a["digest"] for a in self.there()["assets"]}
                for name in release.ZIPS["main"]:
                    self.assertEqual(before[name], after[name])
                self.check_sums("main", "macos")
                self.assertIn(release.MACOS_HERE, self.there()["body"])
                self.assertEqual(self.gh["latest"], "v1.2.3")

    def test_published_files_are_never_replaced(self):
        for part, args in (("main", []), ("macos", ["macos"])):
            self.ok("publish", str(self.zips()), **self.TAG)
            self.ok("publish", str(self.zips("macos")), "macos", keep=True, **self.TAG)
            before = self.there()
            out = self.zips(part)
            with zipfile.ZipFile(next(p for p in out.rglob("*.zip") if p.is_file()), "a") as z:
                z.writestr("new", "built anew")
            self.ok("publish", str(out), *args, keep=True, **self.TAG)
            self.assertNotIn("upload", self.did())
            self.assertEqual(self.there(), before)

    def test_macos_refuses(self):
        out = str(self.zips("macos"))
        there = {"releases": [rel("v1.2.3")]}
        for why, state in (
            ("There is no release v1.2.3", {}),
            ("Could not ask GitHub", {"broken": "releases"}),
            ("Could not ask GitHub", there | {"broken": "commits"}),
            ("Added nothing", there | {"tagged": "def456"}),
        ):
            self.refused(why, "publish", out, "macos", state=state, **self.BUTTON)
        self.refused("the .app says", "publish", str(self.zips("macos", "1.0")), "macos",
                     state=there, **self.BUTTON)


class Changelog(unittest.TestCase):
    def test_ours_can_be_released(self):
        text = (REPO / "CHANGELOG.md").read_text(encoding="utf-8")
        heads = re.findall(r"^## (.*)$", text, re.M)
        self.assertEqual(heads[0], "Unreleased")
        for head in heads[1:]:
            self.assertTrue(release.VALID.fullmatch(head), head)
            self.assertTrue(release.changes(head), f"{head} is empty")
            self.assertNotIn("\n  ", release.changes(head), f"{head}: GitHub would break the line there")
        self.assertEqual(len(heads), len(set(heads)))
        for link in re.findall(r"\]\(([^)]*)\)", text):
            self.assertTrue(link.startswith("https://"), f"{link} leads nowhere on a release page")


class OnlineServer(unittest.TestCase):
    """The Lilypad server of packaged games (docs/HOST_ONLINE.md)."""

    def test_its_address_stands_in_one_line_only(self):
        """Anywhere else it would get into tests, examples or builds made at home."""
        build = ".github/workflows/build.yml"
        lines = [line for line in (REPO / build).read_text().splitlines()
                 if "vars.LILYPAD_SERVER ||" in line]
        self.assertEqual(len(lines), 1)
        host, port, key = re.search(
            r"\|\| '([a-z0-9.-]+):(\d+)/([a-z2-7]{52})' \}\}$", lines[0]).groups()
        for secret in (host, key):
            r = subprocess.run(["git", "grep", "--untracked", "-IiF", "-e", secret], cwd=REPO,
                               text=True, capture_output=True)
            self.assertEqual(r.stderr, "")
            self.assertEqual(r.stdout.splitlines(), [f"{build}:{lines[0]}"])

    def test_no_stage_of_the_smoke_tests_can_ask_it(self):
        smoke = (REPO / "scripts/smoke.sh").read_text()
        off = smoke.index("\nexport LILYPAD_SERVER=off\n")
        self.assertLess(smoke.index("cargo build -p coop-client"), off)
        self.assertLess(off, smoke.index("\nstage_solo() {"))

    def test_no_test_of_the_server_can_ask_it(self):
        """Built with its feature `lilypad`, the server asks whatever the shell has."""
        for file in sorted((REPO / "crates/server/tests").glob("*.rs")):
            for start in file.read_text().split("CARGO_BIN_EXE_coop-server")[1:]:
                self.assertIn("LILYPAD_SERVER", start.split(".spawn()")[0], file.name)


class Scripts(unittest.TestCase):
    def test_nothing_newer_than_a_macs_own_python(self):
        """3.9: there `Path.write_text` can't be told the line ends."""
        for file in sorted((REPO / "scripts").glob("*.py")):
            for node in ast.walk(ast.parse(file.read_text())):
                if isinstance(node, ast.Call) and getattr(node.func, "attr", "") == "write_text":
                    self.assertNotIn("newline", [k.arg for k in node.keywords], file.name)


if __name__ == "__main__":
    unittest.main()
