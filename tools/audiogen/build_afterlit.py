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
from build_minis import cut, drive, mix, ramp, raw, ship, speed, swing  # noqa: E402

BUILD = {
    # It draws breath (the same horn, slower and going up), then long, short, long.
    "false_foghorn": lambda: (lambda h: mix((ramp(speed(h, 0.45, 0.8), -24, -6)[:int(0.8 * 44100)], 0, -6), (cut(h, 0, 0.46, 0.1), 0.92, 0),
                                            (cut(h, 0, 0.24, 0.06), 1.46, -1), (h, 1.78, 0)))(raw("false_foghorn")),
    # The masonry creaks as it leans back; lamp and all come down.
    "false_landfall": lambda: swing(ship("enemies/lodehulk_lift"), raw("false_landfall"), 1.0),
    # The chain creaks as the pan is drawn in; out it goes, and comes home with a clang.
    "poise_lend": lambda: mix((ramp(cut(ship("enemies/poise_pan"), 0, 0.68, 0.05), 0, 8), 0.15, -2), (ship("enemies/ballast_roll"), 0.9, 2), (ship("enemies/fathom_winch_home"), 1.14, -6),
                              (ship("enemies/ballast_roll")[::-1], 1.0, -3), (ship("enemies/poise_level"), 1.86, -2)),
    # Ratchet, whoosh up; a breath of nothing; down.
    "poise_settle": lambda: mix((cut(ship("enemies/poise_tip"), 0.3, 1.25, 0.05), 0, 0), (ship("enemies/fathom_winch_home"), 0.92, -4), (ship("enemies/poise_swing")[int(0.35 * 44100):], 1.45, -6),
                                (drive(ship("enemies/lodehulk_press"), 6), 1.8, 0), (speed(ship("enemies/ballast_clang"), 0.7), 1.8, -5), (ship("enemies/poise_level"), 2.18, -12)),
}

if __name__ == "__main__":
    main(sys.argv[1:], BUILD, dict.fromkeys(BUILD, -14.0), "build_afterlit.py")
