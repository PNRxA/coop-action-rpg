#!/usr/bin/env python3
"""Reads the logs of a mini-boss run (scripts/mini_measure.sh).

mini_report.py MINI ZONE LEVEL WEAPON PARTY SEED LOG...   one tab-separated line for the run:
    mini zone level weapon party seed won secs bouts falls best_left_pct woken_at end_secs
mini_report.py --table runs.tsv    a markdown table of the runs, per mini-boss, weapon and party
mini_report.py --hurts LOG...      what hurt the pilot, as boss_report.py does
mini_report.py --places            "key zone level" of every mini-boss in the level files, by level

A bout runs from the blow that wakes it to its fall, or to its going back to sleep once nobody is
left near it. secs: the bout it fell in. falls: of all players. best_left_pct: the least HP it had
left in a lost bout (0 after a win).
"""

import collections
import json
import pathlib
import re
import sys

import boss_report

ROOT = pathlib.Path(__file__).resolve().parent.parent
# Two are ordinary spawners of a secret room made for them.
HOSTS = {"ferrymaster", "assayer"}
LINE = re.compile(r"\[mini\] (engaged|reset|unfinished|beaten) (.*)")


def places():
    data = json.loads((ROOT / "crates/client/data/balance.json").read_text())
    out = []
    for f in sorted((ROOT / "godot/levels").glob("*.zone")):
        text = f.read_text()
        placed = re.findall(r"^place -?\d+ -?\d+ miniboss (\S+)", text, re.M)
        hosts = re.findall(r"^legend \S enemy (\S+)", text, re.M)
        level = data["zone_levels"].get(f.stem, 1)
        for key in placed + [h for h in hosts if h in HOSTS]:
            out.append((level, key, f.stem))
    for level, key, zone in sorted(out):
        # (No character is above the skill cap.)
        print(key, zone, min(level, 50))


def bouts(lines):
    """[(what became of it, secs, % left)], and when it was first woken."""
    out, woken = [], None
    for line in lines:
        if not (m := LINE.search(line)):
            continue
        f = dict(p.split("=", 1) for p in m[2].split())
        if m[1] == "engaged":
            woken = float(f["at"]) if woken is None else woken
        elif m[1] == "beaten":
            out.append(("won", float(f["secs"]), 0))
        else:
            out.append((m[1], float(f["secs"]), int(f["left"])))
    return out, woken


def run(a):
    mini, zone, level, weapon, party, seed, *logs = a
    texts = [boss_report.read(p) for p in logs]
    # Every client sees the same fight: the one that saw most of it counts.
    seen = max((bouts(t) for t in texts), key=lambda b: len(b[0]))
    fights, woken = seen
    won = next((f for f in fights if f[0] == "won"), None)
    falls = end = 0
    for t in texts:
        over = [x for x in t if x.startswith("[pilot] sweep over")]
        downs = [re.search(r"\[pilot\] down \((\d+) so far\)", x) for x in t]
        falls += max((int(d[1]) for d in downs if d), default=0)
        if over:
            end = max(end, float(re.search(r"secs=(\d+)", over[-1])[1]))
    # (The Ferrymaster and the Assayer never sleep: no waking to time them from, but their fall is told.)
    if not fights and any(x.startswith(f"[mini] beat {mini} ") for t in texts for x in t):
        fights, woken = [("won", float(end), 0)], 0
        won = fights[0]
    left = 0 if won else min((f[2] for f in fights), default=100)
    print(mini, zone, level, weapon, party, seed, "yes" if won else "no",
          f"{won[1]:.0f}" if won else "0", len(fights), falls, left,
          "-" if woken is None else f"{woken:.0f}", f"{end:.0f}", sep="\t")


def table(path):
    runs = collections.OrderedDict()
    for line in boss_report.read(path):
        f = line.split("\t")
        runs.setdefault((f[0], f[2], f[3], int(f[4])), []).append(f)
    print("| Mini-boss | Level | Weapon | Players | Won | Winning fight | Bouts to the win | Falls a run | Lost bouts: least HP left |")
    print("| --- | --- | --- | --- | --- | --- | --- | --- | --- |")
    for (mini, level, weapon, party), rs in runs.items():
        won = [f for f in rs if f[6] == "yes"]
        secs = sorted(float(f[7]) for f in won)
        clock = boss_report.clock
        span = f"{clock(secs[len(secs) // 2])} ({clock(secs[0])}-{clock(secs[-1])})" if secs else "-"
        tries = ", ".join(f[8] if f[6] == "yes" else "-" for f in rs)
        falls = sum(int(f[9]) for f in rs) / len(rs)
        left = ", ".join(f"{f[10]} %" for f in rs if f[6] != "yes") or "-"
        never = sum(1 for f in rs if f[11] == "-")
        note = f" ({never} never got there)" if never else ""
        print(f"| {mini} | {level} | {weapon} | {party} | {len(won)} of {len(rs)}{note} | {span} "
              f"| {tries} | {falls:.1f} | {left} |")


def main():
    a = sys.argv[1:]
    if a[:1] == ["--table"]:
        return table(a[1])
    if a[:1] == ["--hurts"]:
        return boss_report.hurts(a[1:])
    if a[:1] == ["--places"]:
        return places()
    return run(a)


if __name__ == "__main__":
    try:
        main()
    except BrokenPipeError:
        pass
