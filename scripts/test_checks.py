#!/usr/bin/env python3
"""Unit tests of the picture checks (flash_check.py, ui_contrast.py, contrast_check.py) on made-up pictures.
Run: python3 scripts/test_checks.py"""
import os
import sys
import unittest

import numpy as np
from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import contrast_check as cc  # noqa: E402
import flash_check as fc  # noqa: E402
import ui_contrast as uc  # noqa: E402

FPS = 30


def film(hz, secs=3, share=0.2, low=20, high=230, colour=None):
    """A dark picture in which a box of `share` of the view's width and height blinks `hz` times a second."""
    w, h = int(fc.W * share), int(fc.H * share)
    for i in range(int(secs * FPS)):
        im = np.full((fc.H, fc.W, 3), low, np.uint8)
        if hz and (i * hz * 2 // FPS) % 2:
            im[10:10 + h, 10:10 + w] = colour or (high, high, high)
        yield im


def worst(frames, kind="general", area=fc.AREA):
    return fc.worst_second(fc.changes(fc.analyse(frames, FPS)[kind], area), FPS)[0]


class Flashes(unittest.TestCase):
    def test_a_still_picture_has_none(self):
        self.assertEqual(worst(film(0)), 0)

    def test_the_rate_is_counted(self):
        for hz in (1, 2, 3, 5):
            self.assertAlmostEqual(worst(film(hz)), hz, delta=0.5, msg=f"{hz} Hz")

    def test_small_and_faint_ones_do_not_count(self):
        self.assertEqual(worst(film(5, share=0.1)), 0)
        self.assertEqual(worst(film(5, high=60)), 0)

    def test_red_is_counted_by_itself(self):
        self.assertGreaterEqual(worst(film(4, colour=(255, 0, 0)), "red"), 3.5)
        self.assertEqual(worst(film(4), "red"), 0)

    def test_too_many_fail(self):
        shares = fc.analyse(film(6), FPS)
        self.assertFalse(fc.report("made up", shares, FPS, 3))
        self.assertTrue(fc.report("made up", fc.analyse(film(2), FPS), FPS, 3))


def page(colour, back=(8, 8, 13), size=18):
    """A 1280x720 picture with a line of smooth text."""
    im = Image.new("RGB", (1280, 720), back)
    ImageDraw.Draw(im).text((100, 100), "The Lantern Colossus winds up", fill=colour,
                            font=ImageFont.load_default(size))
    return np.asarray(im).astype(np.int16)


class Contrast(unittest.TestCase):
    def test_a_screen_that_ignores_high_contrast_is_found(self):
        self.assertIsNotNone(uc.ignores_contrast(page(uc.COLOURS["text"])))
        self.assertIsNotNone(uc.ignores_contrast(page(uc.COLOURS["dim"])))
        self.assertIsNone(uc.ignores_contrast(page(uc.COLOURS["hc_text"])))

    def test_a_patch_of_the_same_colour_in_a_picture_is_no_text(self):
        im = page(uc.COLOURS["hc_text"])
        im[300:360, 300:400] = uc.COLOURS["text"]
        self.assertIsNone(uc.ignores_contrast(im))

    def test_smooth_text_is_measured_against_its_background_not_its_edges(self):
        back = (38, 27, 46)
        want = uc.ratio(float(uc.lum(np.array(uc.COLOURS["text"]))), float(uc.lum(np.array(back))))
        got = uc.measure_image(page(uc.COLOURS["text"], back), smooth=True)["text"][0]
        self.assertAlmostEqual(got, want, delta=0.2)


def scene(ground, body, box=(40, 30, 12, 16)):
    """A flat ground and the same with a flat body in it (0-255 RGB)."""
    hidden = np.full((90, 120, 3), ground, np.uint8)
    shown = hidden.copy()
    x, y, w, h = box
    shown[y:y + h, x:x + w] = body
    return {"shown": shown, "hidden": hidden}


def looks(off, full, kind="foe", box=(40, 30, 12, 16)):
    pics = {(a, k): v for a, p in (("off", off), ("full", full)) for k, v in p.items()}
    return cc.judge(cc.measure(pics, [{"kind": kind, "name": "", "cell": [0, 0], "box": list(box)}])[0])


class Air(unittest.TestCase):
    GROUND, BODY = (40, 38, 52), (120, 100, 90)

    def test_lab(self):
        for rgb, want in (((255, 255, 255), (100, 0, 0)), ((0, 0, 0), (0, 0, 0)), ((255, 0, 0), (53.2, 80.1, 67.2))):
            got = cc.lab(np.array(rgb)) / [1, cc.COLOUR, cc.COLOUR]
            np.testing.assert_allclose(got, want, atol=0.3, err_msg=str(rgb))

    def test_the_plain_limit_is_three_to_one_on_dark_ground(self):
        lum = lambda v: cc.LINEAR[v]
        for dark in (20, 38, 60):
            light = next(v for v in range(256) if (lum(v) + .05) / (lum(dark) + .05) >= 3)
            step = cc.lab(np.array([light] * 3))[0] - cc.lab(np.array([dark] * 3))[0]
            self.assertAlmostEqual(step, cc.PLAIN, delta=4)

    def test_the_same_twice_passes(self):
        p = scene(self.GROUND, self.BODY)
        r = looks(p, p)
        self.assertTrue(r["ok"])
        self.assertEqual(r["pixels"], 12 * 16)
        self.assertAlmostEqual(cc.ratio(r["normal"]), 1)

    def test_mist_behind_and_shade_over_it_are_told_apart(self):
        off = scene(self.GROUND, self.BODY)
        mist = looks(off, scene((80, 78, 88), self.BODY))
        self.assertFalse(mist["ok"])
        self.assertLess(mist["behind"], 0.75)
        self.assertAlmostEqual(mist["self"], 1, delta=0.01)
        shade = looks(off, scene(self.GROUND, (70, 60, 60)))
        self.assertFalse(shade["ok"])
        self.assertLess(shade["self"], 0.75)

    def test_a_hiding_foe_given_away_is_found(self):
        there = np.full((90, 160, 3), 40, np.uint8)
        self.assertIsNone(cc.given_away(there, there.copy(), False))
        self.assertIn("told", cc.given_away(there, there.copy(), True))
        gone = there.copy()
        gone[20:30, 20:30] += 3
        self.assertIn("100 pixels", cc.given_away(there, gone, False))

    def test_the_difference_is_plain_lab(self):
        off, on = np.full((90, 160, 3), 0, np.uint8), np.full((90, 160, 3), 255, np.uint8)
        np.testing.assert_allclose(cc.difference(off, on), (100, 100, 0), atol=0.3)
        red = np.full((90, 160, 3), (255, 0, 0), np.uint8)
        np.testing.assert_allclose(cc.difference(off, red), (117.3, 53.2, 104.6), atol=0.5)

    def test_a_secret_wall_that_stays_bright_is_found(self):
        off = np.full((90, 160, 3), (22, 21, 47), np.uint8)
        on = np.full((90, 160, 3), (16, 15, 43), np.uint8)
        pairs = [[[32, 32], [48, 32]], [[32, 32], [32, 48]]]
        self.assertAlmostEqual(cc.wall_shows(off, on, pairs), 0)
        on[32:48, 32:48] = off[0, 0]
        self.assertGreater(cc.wall_shows(off, on, pairs), cc.WALL)
        self.assertIsNone(cc.wall_shows(off, on, [[[-8, 0], [8, 0]]]))

    def test_what_is_covered_counts_as_lost(self):
        off = scene(self.GROUND, self.BODY)
        full = {k: v.copy() for k, v in off.items()}
        for v in full.values():
            v[30:40, 40:52] = 10
        r = looks(off, full)
        self.assertAlmostEqual(r["covered"], 10 / 16, delta=0.01)
        self.assertFalse(r["ok"])

    def test_plain_things_and_tiny_losses_may_lose(self):
        self.assertTrue(looks(scene((20, 20, 20), (255, 255, 255)), scene((20, 20, 20), (180, 180, 180)))["ok"])
        self.assertTrue(cc.allowed((5.0, 3.5)))
        self.assertFalse(cc.allowed((30.0, 25.0)))
        self.assertTrue(cc.allowed((30.0, 25.0), "sign"))
        self.assertFalse(cc.allowed((30.0, 23.0), "sign"))

    def test_red_on_green_is_lost_on_the_colour_blind_only(self):
        # (Both air pictures the same but for the hue of the ground.)
        r = looks(scene((60, 60, 60), (150, 90, 60)), scene((62, 82, 30), (150, 90, 60)))
        worst = min(cc.ratio(r[e]) for e in ("protan", "deutan"))
        self.assertLess(worst, cc.ratio(r["normal"]) - 0.2)

    def test_a_way_out_is_measured_against_the_rock_around_it(self):
        p = scene((90, 85, 95), (12, 12, 20))
        r = looks({"shown": p["shown"], "hidden": p["shown"]}, {"shown": p["shown"], "hidden": p["shown"]}, "exit")
        self.assertGreater(r["normal"][0], 25)

    def test_a_pixel_in_two_boxes_is_the_smaller_ones(self):
        own = cc.owners([{"kind": "boss", "box": [0, 0, 80, 80]}, {"kind": "chest", "box": [20, 20, 16, 16]}], (90, 120))
        self.assertEqual((own[5, 5], own[25, 25], own[89, 100]), (0, 1, -1))


if __name__ == "__main__":
    unittest.main()
