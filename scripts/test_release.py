#!/usr/bin/env python3
"""Tests for release.py, with a stand-in for gh: nothing here talks to GitHub."""
import io
import json
import os
import plistlib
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
         "crates/protocol/src/lib.rs")
# Answers from the file $FAKE_GH, and notes down every call.
FAKE_GH = f"""#!{sys.executable}
import json, os, sys
state = json.load(open(os.environ["FAKE_GH"]))
with open(os.environ["FAKE_GH"] + ".calls", "a") as f:
    f.write(json.dumps(sys.argv[1:]) + "\\n")
if "--notes-file" in sys.argv:
    text = open(sys.argv[sys.argv.index("--notes-file") + 1]).read()
    open(os.environ["FAKE_GH"] + ".notes", "w").write(text)
if "/commits/" in " ".join(sys.argv):
    print(state.get("tagged", "abc123"))
    sys.exit()
kind = "tags" if "matching-refs" in " ".join(sys.argv) else "releases"
if sys.argv[1] == "api":
    if state.get("broken") == kind:
        sys.exit("HTTP 502: Bad Gateway")
    print("\\n".join(state.get(kind, [])))
elif sys.argv[2] == "view":
    print(state["body"])
elif state.get("broken") == sys.argv[2]:
    sys.exit("HTTP 403: Resource not accessible by integration")
"""


class Release(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)
        self.root = self.dir / "repo"
        for f in FILES:
            (self.root / f).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(REPO / f, self.root / f)
        self.ok("set", "1.2.3")
        (self.dir / "bin").mkdir()
        (self.dir / "bin/gh").write_text(FAKE_GH)
        (self.dir / "bin/gh").chmod(0o755)

    def run_it(self, *args, state=None, **env):
        gh = self.dir / "gh.json"
        gh.write_text(json.dumps(state or {}))
        Path(f"{gh}.calls").write_text("")
        base = {k: v for k, v in os.environ.items() if not k.startswith(("GITHUB_", "GH_"))}
        r = subprocess.run(
            [sys.executable, REPO / "scripts/release.py", *args], text=True, capture_output=True,
            env=base | {"RELEASE_ROOT": str(self.root), "FAKE_GH": str(gh),
                        "PATH": f"{self.dir / 'bin'}:{os.environ['PATH']}",
                        "GITHUB_REPOSITORY": "o/r", "GITHUB_SHA": "abc123"} | env)
        self.calls = [json.loads(c) for c in Path(f"{gh}.calls").read_text().splitlines()]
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
        near = {"releases": ["v1.2.30", "v0.1.2"], "tags": ["refs/tags/v1.2.30"]}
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
            ({"releases": ["v2.0.0", "v1.2.3"]}, "a release v1.2.3 already"),
            ({"tags": ["refs/tags/v1.2.3"]}, "a tag v1.2.3 already"),
            ({"broken": "releases"}, "Could not ask GitHub"),
            ({"broken": "tags"}, "Could not ask GitHub"),
        ):
            with self.subTest(state):
                self.refused(why, *args, state=state, **self.BUTTON)

    def zips(self, part="main", app_version="1.2.3"):
        out = self.dir / f"zips-{part}"
        shutil.rmtree(out, ignore_errors=True)
        for name in release.ZIPS[part]:
            (out / name).mkdir(parents=True)  # as download-artifact lays them out
            data = io.BytesIO()
            plistlib.dump({"CFBundleShortVersionString": app_version,
                           "CFBundleVersion": app_version}, data)
            with zipfile.ZipFile(out / name / name, "w") as z:
                z.writestr("game.app/Contents/Info.plist", data.getvalue())
        return out

    def notes(self):
        return (self.dir / "gh.json.notes").read_text()

    def did(self):
        return [c[1] for c in self.calls if c[0] == "release"]

    def test_packages(self):
        self.assertIn("protocol v", self.ok("packages", str(self.zips())))
        self.ok("packages", str(self.zips("macos")), "macos")
        self.refused("the .app says", "packages", str(self.zips("macos", "1.0")), "macos")
        self.refused("expected", "publish", str(self.zips("macos")), **self.BUTTON)
        out = self.zips()
        shutil.rmtree(out / "coop-server-windows-x86_64.zip")
        self.refused("expected", "publish", str(out), **self.BUTTON)

    def test_publish(self):
        out = str(self.zips())
        self.lookups("publish", out)
        self.ok("publish", out, **self.BUTTON)
        create = self.calls[-1]
        self.assertEqual(create[:3], ["release", "create", "v1.2.3"])
        self.assertEqual(create[create.index("--target") + 1], "abc123")
        self.assertEqual([Path(a).name for a in create if a.endswith(".zip")],
                         release.ZIPS["main"])
        self.assertIn(release.MACOS_LATER, self.notes())
        r = self.run_it("publish", out, state={"broken": "create"}, **self.BUTTON)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("gh failed", r.stderr)

    def test_publish_for_a_tag(self):
        out = str(self.zips())
        self.ok("publish", out, **self.TAG)
        self.assertIn("--verify-tag", self.calls[-1])
        self.assertNotIn("--target", self.calls[-1])
        self.ok("publish", out, state={"releases": ["v1.2.3"], "body": "By hand"}, **self.TAG)
        self.assertEqual(self.did(), ["upload", "view", "edit"])
        self.assertEqual(self.notes(), f"By hand\n\n{release.MACOS_LATER}\n")
        self.ok("publish", out, state={"releases": ["v1.2.3"], "body": release.MACOS_HERE},
                **self.TAG)
        self.assertEqual(self.did(), ["upload", "view"], "macOS is there: keep saying so")
        self.refused("Could not ask GitHub", "publish", out, state={"broken": "releases"},
                     **self.TAG)

    def test_macos_later(self):
        """Also when a newer release is out by then, and when it is done twice."""
        out = str(self.zips("macos"))
        for env in (self.BUTTON, self.TAG):
            body = f"Before\r\n\r\n{release.MACOS_LATER}\r\n\r\nAfter".replace("\n", "\r\n")
            for _ in range(2):
                self.ok("publish", out, "macos",
                        state={"releases": ["v1.3.0", "v1.2.3"], "body": body}, **env)
                self.assertEqual(self.did(), ["upload", "view", "edit"])
                for call in self.calls:
                    self.assertFalse([a for a in call if a.startswith(("--latest", "--target"))])
                    if call[0] == "release":
                        self.assertEqual(call[2], "v1.2.3")
                upload = next(c for c in self.calls if c[1] == "upload")
                self.assertEqual([Path(a).name for a in upload if a.endswith(".zip")],
                                 release.ZIPS["macos"])
                body = self.notes()
                self.assertIn(release.MACOS_HERE, body)
                self.assertNotIn("follows", body)
                self.assertTrue(body.startswith("Before") and "After" in body)

    def test_macos_refuses(self):
        out = str(self.zips("macos"))
        there = {"releases": ["v1.2.3"], "body": ""}
        for why, state in (
            ("There is no release v1.2.3", {}),
            ("Could not ask GitHub", {"broken": "releases"}),
            ("Added nothing", there | {"tagged": "def456"}),
        ):
            self.refused(why, "publish", out, "macos", state=state, **self.BUTTON)
        self.refused("the .app says", "publish", str(self.zips("macos", "1.0")), "macos",
                     state=there, **self.BUTTON)
        # The upload fails: the text must go on saying that the files are to come.
        r = self.run_it("publish", str(self.zips("macos")), "macos",
                        state=there | {"broken": "upload"}, **self.BUTTON)
        self.assertNotEqual(r.returncode, 0)
        self.assertEqual(self.did(), ["upload"])


if __name__ == "__main__":
    unittest.main()
