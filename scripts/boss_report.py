#!/usr/bin/env python3
"""Reads the logs of a boss run (scripts/boss_measure.sh).

boss_report.py BOSS PARTY SEED LOG...   one tab-separated line for the run:
    boss party seed won attempts win_secs best_left_pct downs end_secs
boss_report.py --hurts LOG...           what hurt the pilot: attack / cause, blows, damage
boss_report.py --table runs.tsv         a markdown table of the runs, per boss and party

An attempt runs from the boss's intro to its reset (everyone fell) or its defeat. Times are
game time, read from the [combat-status] lines (every 2 s), so they are right to about 2 s.
best_left_pct: the least HP the boss had left at the end of a lost attempt (0 after a win).
"""

import collections
import re
import statistics
import sys

STATUS = re.compile(r"\[combat-status\] t=([\d.]+)")


def read(path):
    with open(path, errors="replace") as f:
        return f.read().splitlines()


def attempts(lines):
    """[(start, end, outcome, % left)] of the fights in one client's log."""
    out, t, start, left = [], 0.0, None, 100.0
    boss = None
    for line in lines:
        if m := STATUS.search(line):
            t = float(m[1])
            if start is not None and boss:
                h = re.search(rf"\be{boss}:(-?\d+)/(\d+):", line)
                if h and int(h[1]) > 0:
                    left = 100.0 * int(h[1]) / int(h[2])
        elif m := re.search(r"\[boss\] intro 1 e=(\d+)", line):
            if start is None:
                boss, start, left = m[1], t, 100.0
        elif "[boss] reset" in line and start is not None:
            out.append((start, t, "lost", left))
            start = None
        # (A pilot may quit before the victory reaches it.)
        elif start is not None and (
            "[boss] victory over" in line or f"[combat] kill e={boss} " in line
        ):
            out.append((start, t, "won", 0.0))
            start = None
    if start is not None and t - start > 20.0:
        out.append((start, t, "unfinished", left))
    return out, t


def hurts(paths):
    n = collections.Counter()
    dmg = collections.Counter()
    for p in paths:
        kinds, doing = {}, {}
        for line in read(p):
            if m := re.search(r"\[pose\] e=(\d+) k=(\S+) \S+ (\S+?):", line):
                kinds[m[1]], doing[m[1]] = m[2], m[3]
            elif m := re.search(r"\[combat\] hurt by (\S+) dmg=(\d+) .*cause=(\S*)", line):
                e = m[1].removeprefix("e=")
                key = f"{kinds.get(e, m[1])} {m[3]}"
                if m[3].startswith("touch"):
                    key += f" ({doing.get(e, '?')})"
                n[key] += 1
                dmg[key] += int(m[2])
    for k, d in dmg.most_common():
        print(f"{d:>7} dmg {n[k]:>4} blows  {k}")


def clock(s):
    s = round(float(s))
    return f"{s // 60}:{s % 60:02d}"


def table(path):
    runs = collections.OrderedDict()
    for line in read(path):
        f = line.split("\t")
        runs.setdefault((f[0], int(f[1])), []).append(f)
    print("| Boss | Players | Runs | Won | Attempts to the win (per run) | Attempts a win | Winning fight | Median |")
    print("|---|---|---|---|---|---|---|---|")
    for (boss, party), rs in runs.items():
        rs.sort(key=lambda f: int(f[2]))
        won = [f for f in rs if f[3] == "yes"]
        tries = ", ".join(
            f[4] if f[3] == "yes" else f"- ({f[4]} attempts, best {f[6]} % left)" for f in rs
        )
        secs = sorted(float(f[5]) for f in won)
        span = f"{clock(secs[0])}-{clock(secs[-1])}" if secs else "-"
        # (All attempts of all runs over the wins: a run cut off without a win counts as well.)
        each = f"{sum(int(f[4]) for f in rs) / len(won):.1f}" if won else "-"
        mid = clock(statistics.median(secs)) if secs else "-"
        print(f"| {boss} | {party} | {len(rs)} | {len(won)} | {tries} | {each} | {span} | {mid} |")


def main():
    a = sys.argv[1:]
    if a[:1] == ["--table"]:
        return table(a[1])
    if a[:1] == ["--hurts"]:
        return hurts(a[1:])
    boss, party, seed, *logs = a
    # Every client sees the same fights: the one that saw most of them counts.
    # The log that saw the most fights; of equals, one that saw the win. (Who strikes the last blow sees
    # the boss fall at once, and its pilot may quit before the zone's word on it arrives.)
    fights, end = max(
        (attempts(read(p)) for p in logs),
        key=lambda r: (len(r[0]), any(f[2] == "won" for f in r[0]), r[1]),
    )
    won = next((f for f in fights if f[2] == "won"), None)
    tries = fights.index(won) + 1 if won else len(fights)
    best = 0.0 if won else min((f[3] for f in fights), default=100.0)
    downs = sum(
        1 for p in logs for x in read(p) if x in ("[combat] downed", "[combat] died")
    )
    secs = won[1] - won[0] if won else 0.0
    print(boss, party, seed, "yes" if won else "no", tries, f"{secs:.0f}", f"{best:.0f}",
          downs, f"{end:.0f}", sep="\t")


if __name__ == "__main__":
    try:
        main()
    except BrokenPipeError:
        pass
