#!/usr/bin/env python3
"""What the game told a new player, minute by minute, from the log of a `--pilot-story` run.

  scripts/first_hour_report.py LOG                    the timeline and the counts per minute
  scripts/first_hour_report.py LOG --check            also fails (exit 1) on what docs/FIRST_HOUR.md
      rules out: more than --tips tips or --notices notices in any 60 s, the same notice twice within
      2 s, two HUD pieces over each other, a tip or objective with a key name nobody would know.

Notices are what asks to be read while playing: tips, banners, level-ups, the big centred line and game
messages. Loot and reward lines in the feed, zone names and the tracker are listed, not counted.
"""
import argparse
import re
import sys

COUNTED = ("tip", "banner", "toast", "boss", "msg")
LINE = re.compile(r"^\[notice\] ([\d.]+) (\w+) \| (.*)$")
UI = re.compile(r"^\[story-ui\] ([\d.]+) (.*)$")
# An action id or an unfilled placeholder instead of a key ("[move_up]", "{jump}", "[]").
BAD_KEY = re.compile(r"\{\w*\}|\[[a-z]+(?:_[a-z0-9]+)+\]|\[(?:jump|attack|dash|aim|interact|inspect|"
                     r"ping|emote|party|inventory|menu|mend|chat)\]|\[\s*\]")


def busiest(times, span=60.0):
    """(most events in any window of `span` seconds, where that window starts)."""
    best, at, lo = 0, 0.0, 0
    for hi, t in enumerate(times):
        while t - times[lo] >= span:
            lo += 1
        if hi - lo + 1 > best:
            best, at = hi - lo + 1, times[lo]
    return best, at


def problems(notices, overlaps, tips, most):
    out = []
    for kinds, cap, name in ((("tip",), tips, "tips"), (COUNTED, most, "notices")):
        n, at = busiest([t for t, k, _ in notices if k in kinds])
        if n > cap:
            said = [f"{t:.0f} {k}: {x[:60]}" for t, k, x in notices if k in kinds and at <= t < at + 60]
            out.append(f"{n} {name} in the minute from {at:.0f} s (at most {cap}): " + "; ".join(said))
    last = {}
    for t, k, x in notices:
        if k in COUNTED and x in last and t - last[x] < 2.0:
            out.append(f"said twice at {t:.0f} s: {x}")
        last[x] = t
        if k in COUNTED + ("tracker",) and (m := BAD_KEY.search(x)):
            out.append(f"no such key '{m.group(0)}' at {t:.0f} s: {x}")
    out += [f"on top of each other at {t} s: {x}" for t, x in overlaps]
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("log")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--tips", type=int, default=2)
    ap.add_argument("--notices", type=int, default=10)
    a = ap.parse_args()
    notices, overlaps = [], []
    for line in open(a.log, encoding="utf-8", errors="replace"):
        line = line.rstrip("\n")
        if m := LINE.match(line):
            notices.append((float(m.group(1)), m.group(2), m.group(3)))
        elif m := UI.match(line):
            overlaps.append((m.group(1), m.group(2)))
    if not notices:
        sys.exit("no [notice] lines: run with --pilot-story or --notice-log")
    if not a.check:
        for minute in range(int(notices[-1][0] // 60) + 1):
            here = [n for n in notices if n[0] // 60 == minute]
            n = sum(k in COUNTED for _, k, _ in here)
            print(f"minute {minute}: {n} notices, {sum(k == 'tip' for _, k, _ in here)} tips")
            for t, k, x in here:
                if k != "tracker":
                    print(f"  {t:6.1f} {k:7} {x}")
    times = [t for t, k, _ in notices if k in COUNTED]
    tip_times = [t for t, k, _ in notices if k == "tip"]
    print(f"most in any minute: {busiest(times)[0]} notices, {busiest(tip_times)[0]} tips; "
          f"{len(tip_times)} tips and {len(times)} notices in {notices[-1][0] / 60:.1f} min")
    if a.check:
        bad = problems(notices, overlaps, a.tips, a.notices)
        print("\n".join(bad))
        sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
