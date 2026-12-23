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
kind = "tags" if "matching-refs" in " ".join(sys.argv) else "releases"
if sys.argv[1] == "api":
    if state.get("broken") == kind:
        sys.exit("HTTP 502: Bad Gateway")
    print("\\n".join(state.get(kind, [])))
elif state.get("broken") == "create":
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

    def zips(self, app_version="1.2.3"):
        out = self.dir / "zips"
        shutil.rmtree(out, ignore_errors=True)
        for name in release.ZIPS:
            (out / name).mkdir(parents=True)  # as download-artifact lays them out
            data = io.BytesIO()
            plistlib.dump({"CFBundleShortVersionString": app_version,
                           "CFBundleVersion": app_version}, data)
            with zipfile.ZipFile(out / name / name, "w") as z:
                z.writestr("game.app/Contents/Info.plist", data.getvalue())
        return out

    def test_packages(self):
        self.assertIn("protocol v", self.ok("packages", str(self.zips())))
        self.refused("the .app says", "packages", str(self.zips("1.0")))
        out = self.zips()
        shutil.rmtree(out / "coop-server-macos-universal.zip")
        self.refused("expected", "publish", str(out), **self.BUTTON)

    def test_publish(self):
        out = str(self.zips())
        self.lookups("publish", out)
        self.ok("publish", out, **self.BUTTON)
        create = self.calls[-1]
        self.assertEqual(create[:3], ["release", "create", "v1.2.3"])
        self.assertEqual(create[create.index("--target") + 1], "abc123")
        self.assertEqual([Path(a).name for a in create if a.endswith(".zip")], release.ZIPS)
        r = self.run_it("publish", out, state={"broken": "create"}, **self.BUTTON)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("gh failed", r.stderr)

    def test_publish_for_a_tag(self):
        out = str(self.zips())
        self.ok("publish", out, **self.TAG)
        self.assertIn("--verify-tag", self.calls[-1])
        self.assertNotIn("--target", self.calls[-1])
        self.ok("publish", out, state={"releases": ["v1.2.3"]}, **self.TAG)
        self.assertEqual(self.calls[-1][:2], ["release", "upload"])
        self.refused("Could not ask GitHub", "publish", out, state={"broken": "releases"},
                     **self.TAG)


if __name__ == "__main__":
    unittest.main()
