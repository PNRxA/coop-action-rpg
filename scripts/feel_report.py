#!/usr/bin/env python3
"""The numbers of scripts/feel.sh: feel_report.py dodge|hits|downs DIR [--check]"""
import collections
import glob
import os
import re
import sys

# No strike before the wind-up is over, but for the frame it is seen in (s).
FRAME = 0.017
# A blow of ours shows on the foe within this (ms), at any distance.
FELT_MS = 50
# Foes down by our count alone that get up again, of a thousand kills.
WRONG_PER_1000 = 5
# (A check needs so many.)
ENOUGH = 30

BOSSES = {"colossus"}


def pct(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(p * len(v)))]


def row(name, v, unit):
    line = f"  {name:<34} n={len(v):<4} min={min(v):.3f} p5={pct(v, .05):.3f} median={pct(v, .5):.3f} p95={pct(v, .95):.3f}"
    print(line if unit == "s" else line.replace(".000", ""), unit)


def logs(d):
    for f in sorted(glob.glob(os.path.join(d, "*.log"))):
        name = os.path.basename(f)[:-4]
        if name != "server":
            yield name, open(f, errors="replace").read()


def dodge(d):
    """The time over (or short of) the wind-up, and the time itself."""
    bad = []
    pat = r"\[feel\] dodge (\w+) e=\d+ k=(\S+) (.+?) secs=([\d.]+) set=([\d.]+)"
    for who, text in logs(d):
        cases = collections.defaultdict(list)
        for what, kind, attack, secs, was_set in re.findall(pat, text):
            case = "shots" if what == "shot" else "boss" if kind in BOSSES else "melee"
            cases[case].append((float(secs), float(was_set), kind, attack))
        print(who)
        for case, v in sorted(cases.items()):
            over = [s - w for s, w, _, _ in v]
            row(f"{case}: time to dodge", [s for s, *_ in v], "s")
            row(f"{case}: beyond the wind-up", over, "s")
            short = sum(o < -FRAME for o in over)
            print(f"  {'':<34} too early: {short} of {len(v)}")
            if short or len(v) < ENOUGH:
                bad.append(f"{who}, {case}: {short} of {len(v)} too early")
            worst = min(v, key=lambda x: x[0] - x[1])
            if short:
                print(f"  {'':<34} the worst: {worst[2]} {worst[3]} {worst[0]:.3f} of {worst[1]:.3f}")
    return bad


def hits(d):
    bad = []
    pat = r"\[feel\] hit e=\d+ flash=(\S+) push=(\S+) bar=(\S+) down=(\S+)"
    for who, text in logs(d):
        found = re.findall(pat, text)
        print(f"{who}: {len(found)} hits")
        for i, what in enumerate(("flash", "push", "bar", "down")):
            v = [float(x[i]) for x in found if x[i] != "-"]
            if v:
                row(what, v, "ms")
            if what in ("flash", "bar", "down") and v and pct(v, 0.5) > FELT_MS:
                bad.append(f"{who}: {what} after {pct(v, .5):.0f} ms")
    return bad


def downs(d):
    bad, kills, wrong, downs_, secs = [], 0, 0, 0, []
    server = open(os.path.join(d, "server.log"), errors="replace").read()
    said = set(re.findall(r"\[combat\] kill (e=\d+ n=\d+)", server))
    for who, text in logs(d):
        seen = re.findall(r"\[combat\] kill (e=\d+ n=\d+)", text)
        paid = len(re.findall(r"XP from a kill", text))
        gone = re.findall(r"\[feel\] wrong down e=\d+ n=\d+ of \d+ after ([\d.]+) s", text)
        count = re.findall(r"\[feel\] down e=", text)
        kills, wrong, downs_ = kills + len(seen), wrong + len(gone), downs_ + len(count)
        secs += [float(x) for x in gone]
        print(f"{who}: {len(seen)} kills seen, paid {paid} times, {len(count)} down by its own count, {len(gone)} wrongly")
        if paid > len(seen) or not set(seen) <= said or len(set(seen)) < len(seen):
            bad.append(f"{who} was paid for what the server never said")
    print(f"{len(said)} kills; {downs_} downs ahead, {wrong} wrong: {1000 * wrong / max(1, kills):.1f} per 1000 kills seen")
    if secs:
        row("wrongly down", secs, "s")
    if kills < ENOUGH or 1000 * wrong / kills > WRONG_PER_1000:
        bad.append(f"{wrong} wrong downs in {kills} kills")
    return bad


def main():
    what, d = sys.argv[1:3]
    load = os.path.join(d, "load.txt")
    if os.path.exists(load):
        print(open(load).read().strip())
    bad = {"dodge": dodge, "hits": hits, "downs": downs}[what](d)
    for b in bad:
        print("NOT GOOD:", b)
    if "--check" in sys.argv:
        sys.exit(bool(bad))


main()
