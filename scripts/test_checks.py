#!/usr/bin/env python3
"""Unit tests of the picture checks (flash_check.py, ui_contrast.py) on made-up pictures.
Run: python3 scripts/test_checks.py"""
import os
import sys
import unittest

import numpy as np
from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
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


if __name__ == "__main__":
    unittest.main()
