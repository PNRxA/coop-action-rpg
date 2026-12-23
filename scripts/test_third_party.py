#!/usr/bin/env python3
"""Tests for third_party.py, with made-up crates: no cargo, no Godot."""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import third_party as tp  # noqa: E402

MIT = "Copyright (c) Ada\nPermission is hereby granted, free\nof charge, to any person ... " \
      "The above copyright notice and ..."


class ThirdParty(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)

    def crate(self, licence, files=(), name="thing", **more):
        folder = self.dir / name
        folder.mkdir()
        for file, text in dict(files).items():
            (folder / file).parent.mkdir(exist_ok=True)
            (folder / file).write_text(text)
        return {"id": name, "name": name, "version": "1.0.0", "license": licence,
                "manifest_path": str(folder / "Cargo.toml"),
                "source": "registry+https://github.com/rust-lang/crates.io-index"} | more

    def refused(self, why, *args, **kw):
        with self.assertRaisesRegex(tp.Wrong, why):
            tp.texts_of(self.crate(*args, **kw))

    def test_expressions(self):
        for text, yes in (("MIT", 1), ("GPL-3.0", 0), ("GPL-3.0 OR MIT", 1), ("GPL-3.0/MIT", 1),
                          ("GPL-3.0 AND MIT", 0), ("(GPL-3.0 OR MIT) AND ISC", 1),
                          ("ISC AND (GPL-3.0 OR X)", 0), ("X OR ISC AND MIT", 1),
                          ("MIT AND X OR ISC", 1),
                          ("Apache-2.0 WITH LLVM-exception", 1), ("Apache-2.0 WITH X", 0)):
            with self.subTest(text):
                self.assertEqual(tp.met(text, lambda one: one in tp.ALLOWED), bool(yes))
        for text in ("", "MIT OR", "(MIT", "MIT ISC", "MIT)", "OR MIT"):
            with self.subTest(text), self.assertRaises(tp.Wrong):
                tp.met(text, lambda _: True)

    def test_refused(self):
        self.refused("doesn't say", None, name="a")
        self.refused("not allowed", "GPL-3.0-only", {"LICENSE": MIT}, name="b")
        self.refused("no file", "MIT", name="c")
        self.refused("no file", "MIT", {"LICENSE": "See the top of the repository."}, name="d")
        self.refused("no file", "MIT AND ISC", {"LICENSE": MIT}, name="e")
        self.refused("no file", "MIT", {"license.rs": MIT}, name="f")

    def test_texts(self):
        for n, (licence, files) in enumerate((
                ("MIT OR GPL-3.0", {"LICENSE-MIT": MIT}), ("MIT", {"LICENCE.md": MIT}),
                ("MIT", {"third_party/COPYING": MIT}), ("MIT", {"LICENSES/MIT.txt": MIT}))):
            self.assertEqual(tp.texts_of(self.crate(licence, files, f"ok{n}")), [MIT])
        named = self.crate("MIT", {"legal/words.txt": MIT}, "named", license_file="legal/words.txt")
        self.assertEqual(tp.texts_of(named), [MIT])
        # Without a file: the standard text, or the one kept from the repository.
        for licence in tp.STANDARD:
            [text] = tp.texts_of(self.crate(licence, name=licence))
            self.assertTrue(tp.is_text_of(licence, text))
        for n, repository in enumerate(tp.FROM_REPOSITORY):
            [text] = tp.texts_of(self.crate("MIT", name=f"r{n}", repository=repository))
            self.assertIn("Copyright", text)

    def test_kept_files_are_used(self):
        self.assertEqual({p.name for p in tp.TEXTS.iterdir()},
                         {f"{one}.txt" for one in tp.STANDARD} | set(tp.FROM_REPOSITORY.values()))

    def test_what_is_shipped(self):
        def needs(pkg, *kinds):
            return {"pkg": pkg, "dep_kinds": [{"kind": k} for k in kinds]}
        own = {"source": None}
        crates = [self.crate("MIT", {"LICENSE": MIT}, n, **(own if n in ("game", "ours") else {}))
                  for n in ("game", "ours", "lib", "deep", "tests", "builds")]
        metadata = {"packages": crates, "resolve": {"nodes": [
            {"id": "game", "deps": [needs("ours", None), needs("tests", "dev"),
                                    needs("builds", "build")]},
            {"id": "ours", "deps": [needs("lib", None, "dev")]},
            {"id": "lib", "deps": [needs("deep", None)]}, {"id": "deep", "deps": []},
            {"id": "tests", "deps": []}, {"id": "builds", "deps": []}]}}
        got = tp.shipped(metadata, "game")
        self.assertEqual({c["name"] for c in got}, {"lib", "deep"})
        text = tp.crates_part(sorted(got, key=lambda c: c["name"]))
        self.assertIn("https://crates.io/crates/deep/1.0.0", text)
        self.assertIn("TEXT 1: deep, lib", text)
        self.assertEqual(text.count("hereby granted"), 1)
        with self.assertRaisesRegex(tp.Wrong, "(?s)bad.*worse"):  # all of them at once
            tp.crates_part([self.crate("GPL-3.0", name="bad"), self.crate("MIT", name="worse")])


if __name__ == "__main__":
    unittest.main()
