#!/usr/bin/env python3
"""Turns scripts/trial_measure.sh's runs.tsv files into Markdown tables.

    scripts/trial_report.py [--rescore] runs.tsv [more.tsv ...]

--rescore: scores and ranks recomputed under the current rules (for runs measured before a
change of the score formula or the cut-offs).

One row per trial, party size, level and teamwork: runs, clears, median and range of the
clear time, mean falls, mean bonus, ranks (G/S/B), mean score. A run that did not finish within
the time limit counts as not cleared; a run whose clients crashed is listed under "crashed".
"""
import statistics
import sys
from collections import defaultdict

NAMES = {"l": "Gloam Crossing", "p": "Twinlock Vault", "k": "Tethered Hall", "b": "Borrowed Light"}
PAR = {"l": 330.0, "p": 300.0, "k": 330.0, "b": 240.0}


def rescore(kind, party, secs, falls, bonus):
    """Score and rank under the current rules (crates/sim/src/trials.rs `Outcome::score`)."""
    par = PAR[kind] * (1.2 if party <= 1 else 1.0)
    over = max(secs - par, 0.0) / (1.5 * par)
    time = round(500.0 * min(max(1.0 - over, 0.0), 1.0))
    s = bonus * 5 + time * (40 + 60 * bonus // 100) // 100
    s = max(s - falls * 60, 0)
    rank = "Gold" if s >= 850 else "Silver" if s >= 550 else "Bronze"
    return s, rank


def clock(s):
    s = int(round(s))
    return f"{s // 60}:{s % 60:02d}"


def main(paths):
    rescoring = "--rescore" in paths
    paths = [p for p in paths if p != "--rescore"]
    rows = defaultdict(list)
    for path in paths:
        for line in open(path):
            f = line.rstrip("\n").split("\t")
            if len(f) < 14:
                continue
            kind, party, level, coord = f[0], int(f[1]), int(f[2]), f[3]
            if rescoring and f[5] == "true":
                f[10], f[9] = (str(x) for x in rescore(kind, party, float(f[6]), int(f[7] or 0), int(f[8] or 0)))
            rows[(kind, party, level, coord)].append(f)
    print("| Trial | Players | Level | Teamwork | Runs | Cleared | Clear time median (range) | Falls (mean) | Bonus (mean) | Ranks G/S/B | Score (mean) |")
    print("|---|---|---|---|---|---|---|---|---|---|---|")
    order = {"l": 0, "p": 1, "k": 2, "b": 3}
    for key in sorted(rows, key=lambda k: (order.get(k[0], 9), k[1], k[2], k[3])):
        kind, party, level, coord = key
        runs = rows[key]
        crashed = [r for r in runs if r[5] == "crash"]
        cleared = [r for r in runs if r[5] == "true"]
        times = [float(r[6]) for r in cleared]
        falls = [int(r[7] or 0) for r in runs if r[5] != "crash"]
        bonus = [int(r[8] or 0) for r in runs if r[5] != "crash"]
        ranks = [r[9] for r in cleared]
        scores = [int(r[10]) for r in cleared if r[10]]
        t = "-"
        if times:
            t = f"{clock(statistics.median(times))} ({clock(min(times))}-{clock(max(times))})"
        g, s, b = (ranks.count(x) for x in ("Gold", "Silver", "Bronze"))
        print(
            f"| {NAMES.get(kind, kind)} | {party} | {level} | {'yes' if coord == '1' else 'no'} "
            f"| {len(runs)}{f' ({len(crashed)} crashed)' if crashed else ''} | {len(cleared)} | {t} "
            f"| {statistics.mean(falls) if falls else 0:.1f} | {statistics.mean(bonus) if bonus else 0:.0f} "
            f"| {g}/{s}/{b} | {statistics.mean(scores) if scores else 0:.0f} |"
        )


if __name__ == "__main__":
    main(sys.argv[1:])
