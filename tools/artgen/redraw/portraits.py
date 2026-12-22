"""npcs/portraits.png: one row per person (neutral, talking). Every person's module draws its own
cells with `portrait(talk)`; panel, light and face parts come from people_kit.py."""
from __future__ import annotations

import importlib

import numpy as np

from redraw.people_kit import PORTRAIT_ROWS

R = 48


def portraits():
    out = np.zeros((len(PORTRAIT_ROWS) * R, 2 * R, 4), dtype=np.uint8)
    for row, name in enumerate(PORTRAIT_ROWS):
        person = importlib.import_module(f"redraw.{name}")
        for k in (0, 1):
            out[row * R:(row + 1) * R, k * R:(k + 1) * R] = person.portrait(k == 1).rgba
    return out


FILES = {"npcs/portraits.png": portraits}
