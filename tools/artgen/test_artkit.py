"""Unit tests of the shared art code. Run by verify.py, or: python3 -m unittest tools/artgen/test_artkit.py"""
from __future__ import annotations

import os
import sys
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import artkit as K  # noqa: E402
import enemies  # noqa: E402
import raster as R  # noqa: E402
import rig  # noqa: E402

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


def failures():
    """[message] of every failing test (for verify.py)."""
    res = unittest.TestResult()
    unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__]).run(res)
    return [f"{t.id()}: {err.strip().splitlines()[-1]}" for t, err in res.failures + res.errors]


if __name__ == "__main__":
    unittest.main()
