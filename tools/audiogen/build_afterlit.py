#!/usr/bin/env python3
"""Builds the sounds of the afterlit bosses' own moves (docs/REMATCHES.md) from raw takes and lists them in the SFX manifest.

Usage: build_afterlit.py [NAME ...]     e.g.  build_afterlit.py false_foghorn   (default: all)

Replaces process.sh for these files. A boss's attack sound starts with its wind-up, so the blows lie as far into the file as
they do in the move (`windup` and `fires` in enemies.json; at the pace of its second phase, the others are within 0.07 s).

Needs ffmpeg and numpy.
"""
import os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from build_fathom import main  # noqa: E402
from build_minis import cut, mix, ramp, raw, ship, speed, swing  # noqa: E402

BUILD = {
    # It draws breath (the same horn, slower and going up), then long, short, long.
    "false_foghorn": lambda: (lambda h: mix((ramp(speed(h, 0.45, 0.8), -24, -6)[:int(0.8 * 44100)], 0, -6), (cut(h, 0, 0.46, 0.1), 0.92, 0),
                                            (cut(h, 0, 0.24, 0.06), 1.46, -1), (h, 1.78, 0)))(raw("false_foghorn")),
    # The masonry creaks as it leans back; lamp and all come down.
    "false_landfall": lambda: swing(ship("enemies/lodehulk_lift"), raw("false_landfall"), 1.0),
}

if __name__ == "__main__":
    main(sys.argv[1:], BUILD, {"false_foghorn": -14.0, "false_landfall": -14.0})
