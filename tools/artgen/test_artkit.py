"""Unit tests of the shared art code. Run by verify.py, or: python3 -m unittest tools/artgen/test_artkit.py"""
from __future__ import annotations

import os
import sys
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import artkit as K  # noqa: E402
import enemies  # noqa: E402
import glow  # noqa: E402
import raster as R  # noqa: E402
import rig  # noqa: E402
import scene  # noqa: E402

INK, AMBER, CREAM, BONE = K.INK, K.EMBER[4], K.EMBER[5], K.BONE[4]


class GlowOverlay(unittest.TestCase):
    def overlay(self, paint):
        s = K.Spr(16)
        paint(s)
        return s.rgba, enemies.glow_overlay(s.rgba)

    def test_the_white_heart_of_a_lantern_glows(self):
        def lamp(s):
            s.put(s.ell(8, 8, 6, 6), INK)
            s.put(s.ell(8, 8, 5, 5), AMBER)
            s.put(s.ell(8, 8, 3, 3), CREAM)
            s.put(s.ell(8, 8, 1.2, 1.2), K.hx("ffffff"))
        img, g = self.overlay(lamp)
        lit = R.ellipse(16, 16, 8, 8, 5, 5)
        self.assertTrue((g[lit] == img[lit]).all())
        self.assertFalse(g[~lit].any())

    def test_bone_and_teeth_do_not_glow(self):
        def tusk(s):
            s.put(s.rect(2, 2, 12, 12), K.HIDE[2])
            s.put(s.rect(4, 5, 9, 7), BONE)
            s.put(s.px((10, 5)), AMBER)          # an eye right beside it
        _, g = self.overlay(tusk)
        self.assertEqual(int((g[..., 3] > 0).sum()), 1)


class CutGlowMaps(unittest.TestCase):
    ENTRY = {"cell": [12, 10], "columns": 3, "animations": {"idle": {"row": 0, "col": 0, "frames": 2}, "walk": {"row": 0, "col": 2, "frames": 3}}}

    def sheet(self):
        """Six cells: two eyes, the same eyes elsewhere, nothing, a full cell, one pixel in a corner, unused."""
        s = np.zeros((20, 36, 4), np.uint8)
        for x, y in ((3, 2), (14, 5)):
            s[y:y + 2, x:x + 2] = AMBER
            s[y, x + 4] = CREAM
        s[10:20, 0:12] = AMBER
        s[19, 23] = CREAM
        return s

    def test_what_is_cut_comes_back_as_it_was(self):
        s = self.sheet()
        stored, cut = glow.cut(s, self.ENTRY)
        self.assertTrue((glow.put_back(stored, {**self.ENTRY, "cut": cut}) == s).all())

    def test_the_same_picture_is_kept_once_and_nothing_touches(self):
        stored, cut = glow.cut(self.sheet(), self.ENTRY)
        pieces = [tuple(map(int, p.split(","))) for p in cut.split(";")]
        self.assertEqual(len(pieces), 6)
        self.assertEqual(pieces[0][:4], pieces[1][:4])
        self.assertEqual((pieces[0][4:], pieces[1][4:]), ((3, 2), (2, 5)))
        self.assertEqual((pieces[2], pieces[5]), (glow.NOTHING, glow.NOTHING))
        self.assertFalse(stored[0, 0].any())
        lit = np.zeros(stored.shape[:2], int)
        for x, y, w, h in {p[:4] for p in pieces if p != glow.NOTHING}:
            lit[y - 1:y + h + 1, x - 1:x + w + 1] += 1          # (each with its pixel of air)
            lit[y:y + h, x:x + w] += 10
        self.assertTrue((lit[stored[..., 3] > 0] == 11).all())


class Kit(unittest.TestCase):
    def test_ramps_run_dark_to_light(self):
        for name in ("STONE SLATE MOSS EARTH LEATHER HIDE FLESH BONE STEEL GOLD EMBER CRIMSON TEAL NAVY "
                     "VIOLET GREY").split():
            v = [299 * r + 587 * g + 114 * b for r, g, b, _ in getattr(K, name)]
            self.assertEqual(len(v), 6, name)
            self.assertEqual(v, sorted(v), name)

    def test_solid_has_no_single_pixels(self):
        s = K.Spr(32)
        s.solid(s.blob([(6, 8), (20, 4), (27, 16), (18, 27), (5, 22)]), K.STONE)
        self.assertEqual(K.strays(s.rgba[1:-1, 1:-1]), 0)

    def test_sheet_for_checks_the_layout(self):
        entry = {"cell": [16, 16], "columns": 2, "animations": {"a": {"row": 0, "frames": 2}, "b": {"row": 1, "frames": 1}}}
        f = K.Spr(16)
        f.put(f.rect(0, 0, 15, 15), INK)
        self.assertEqual(K.sheet_for(entry, {"a": [f, f], "b": [f]}).shape, (32, 32, 4))
        with self.assertRaises(AssertionError):
            K.sheet_for(entry, {"a": [f], "b": [f]})

    def test_dither_covers_its_share(self):
        self.assertEqual(int(K.dither(np.full((16, 16), 0.5)).sum()), 128)

    def test_lag(self):
        self.assertEqual(K.lag([1, 2, 3, 4]), [4, 1, 2, 3])
        self.assertEqual(K.lag([1, 2, 3, 4], loop=False), [1, 1, 2, 3])


class Poses(unittest.TestCase):
    def test_the_table_fits_the_rig(self):
        self.assertEqual(len(list(rig.all_frames())), sum(a[1] for a in rig.ANIMS))

    def test_heads_sit_on_whole_pixels(self):
        for _, _, name, i, sk in rig.all_frames():
            self.assertEqual([round(v % 1, 4) for v in sk.head], [0.5, 0.5], f"{name} {i}")


class Scenes(unittest.TestCase):
    """A still of a zone with a far layer of its own, and of one without."""

    def test_a_zone_becomes_a_picture(self):
        for zone in ("mossgate_walk", "clock_case"):
            img = scene.scene(zone, (0, 4), size=(160, 96))
            self.assertEqual(img.size, (160, 96))
            self.assertGreater(len(img.getcolors(160 * 96)), 8, zone)


def failures():
    """[message] of every failing test (for verify.py)."""
    res = unittest.TestResult()
    unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__]).run(res)
    return [f"{t.id()}: {err.strip().splitlines()[-1]}" for t, err in res.failures + res.errors]


if __name__ == "__main__":
    unittest.main()
