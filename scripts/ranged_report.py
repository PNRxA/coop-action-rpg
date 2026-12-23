#!/usr/bin/env python3
"""Reads the logs of scripts/ranged_measure.sh.

  ranged_report.py header                          the TSV's column names
  ranged_report.py row PLACE LEVEL WEAPON SEED LOG  one run as a TSV line
  ranged_report.py table RUNS.TSV                   Markdown tables, runs of a kind averaged
"""

import re
import statistics
import sys
from collections import defaultdict

COLS = (
    "place level weapon seed result secs downs hurts kills kpm ttk shots hit_pct shield_pct dist"
    " boss_tries boss_secs boss_left_pct boss_dps staggers gave_up errors"
    # What balance_model::PLAY assumes: distances flown, shares of shots loosed in the air (and in
    # the air or out of a dash), seconds between dashes, share of the fight standing still, share
    # of hits after a bounce, Fantail arrows that hit per Fantail.
    " d25 d50 d75 air fleet dash_every still skipped fan_lands"
    # The boss's lost HP per second over every try (until it last lost any); of that by weapon hits, by abilities and by
    # statuses; weapon hits per second and the share of swings or shots that hit (all runs).
    " dps_all by_weapon by_ability by_status hits_s swing_hit"
    # Per kill, first hit to last breath: all harm done to it over all that time (a zone's DPS).
    " foe_dps"
    # Focuses: specials poured, shares of the fight in the gold / gone out / with something lit,
    # gutters per minute, casts that land per cast (a wisp's: strikes per second it is out),
    # shares of the focus's own damage done by the special and by lights (echoes, smoulders).
    " poured bright dark lit gutters_min lands by_special by_lights"
).split()


def num(pattern, text, default=0.0):
    m = re.search(pattern, text)
    return float(m.group(1)) if m else default


def read(path):
    with open(path, errors="replace") as f:
        lines = f.read().splitlines()
    # Only the status lines (every 2 s) carry a time: the lines between are spread evenly.
    marks = [
        (i, float(m.group(1)))
        for i, l in enumerate(lines)
        if (m := re.match(r"\[combat-status\] t=([\d.]+)", l))
    ]
    times, k = [], 0
    for i in range(len(lines)):
        while k + 1 < len(marks) and marks[k + 1][0] <= i:
            k += 1
        if not marks:
            times.append(0.0)
        elif i < marks[k][0] or k + 1 == len(marks):
            times.append(marks[k][1])
        else:
            (a, ta), (b, tb) = marks[k], marks[k + 1]
            times.append(ta + (tb - ta) * (i - a) / (b - a))
    return list(zip(times, lines))


def damage_by_kind(lines, foe):
    """What our hits on `foe` (None: on anyone) were: kind -> [damage, hits]. An ability's or a
    status's own line stands next to the hit's; the rest is the weapon."""
    out = {k: [0, 0] for k in ("weapon", "ability", "dot")}
    who = rf"e={foe or r'(?:\d+)'} "
    for i, l in enumerate(lines):
        if not (m := re.match(rf"\[combat\] hit {who}by=#0:\d+ dmg=(\d+)", l)):
            continue
        # The nearest line that tells of a hit this hard: the one before it, mostly.
        dmg, after = f"dmg={m.group(1)}", "".join(lines[i + 1 : i + 2])
        k = "weapon"
        if after.startswith("[magic] light of"):
            k = "ability"  # (What strikes a light out does more than the ability's line says.)
        else:
            for n in [*reversed(lines[max(i - 4, 0) : i]), after]:
                if n.startswith("[effect] dot") and n.endswith(dmg):
                    k = "dot"
                elif n.startswith("[ability] hit") and dmg in n.split():
                    k = "ability"
                elif not (n.startswith("[magic] hit") and n.endswith(dmg)):
                    continue
                break
        out[k][0] += int(m.group(1))
        out[k][1] += 1
    return out


def row(place, level, weapon, seed, path):
    log = read(path)
    text = "\n".join(l for _, l in log)
    over = next((l for _, l in reversed(log) if "sweep over:" in l or "trial over:" in l), "")
    r = dict.fromkeys(COLS, "-")
    r.update(place=place, level=level, weapon=weapon, seed=seed)
    secs = num(r"(?:secs|time)=([\d.]+)", over)
    kills = len(re.findall(r"^\[combat\] kill e=", text, re.M))
    if not over:
        r["result"] = "crash"
    elif "trial over" in over:
        r["result"] = "cleared" if "cleared=true" in over else "gave_up"
    elif "boss_down=true" in over:
        r["result"] = "won"
    else:
        r["result"] = "swept" if " left=0 " in over else "time"
    r["secs"] = f"{secs:.0f}"
    r["downs"] = f"{num(r' downs=(\d+)', over):.0f}"
    r["hurts"] = len(re.findall(r"^\[combat\] hurt by ", text, re.M))
    r["kills"] = kills
    if secs:
        r["kpm"] = f"{kills * 60 / secs:.1f}"
    # First hit to kill, per foe.
    first, took, harm, done = {}, [], defaultdict(int), 0
    for t, l in log:
        if m := re.match(r"\[combat\] hit e=(\d+) by=#0:\d+ dmg=(\d+)", l):
            first.setdefault(m.group(1), t)
            harm[m.group(1)] += int(m.group(2))
        elif (m := re.match(r"\[combat\] kill e=(\d+) ", l)) and m.group(1) in first:
            took.append(t - first.pop(m.group(1)))
            done += harm.pop(m.group(1))
    if took:
        r["foe_dps"] = f"{done / max(sum(took), 1.0):.0f}"
        r["ttk"] = f"{statistics.median(took):.1f}"
    loosed = len(re.findall(r"^\[ranged\] loosed", text, re.M))
    if loosed:
        ends = re.findall(r"^\[ranged\] ended .*how=([a-z]+)", text, re.M)
        hits = re.findall(r"^\[ranged\] hit e=\d+ seq=(\d+) dist=(\d+)(.*)", text, re.M)
        hits = [h for h in hits if "shard" not in h[2]]
        r["shots"] = loosed
        r["hit_pct"] = f"{100 * len({h[0] for h in hits}) / loosed:.0f}"
        r["shield_pct"] = f"{100 * ends.count('shield') / loosed:.0f}"
        if hits:
            r["dist"] = f"{statistics.mean(int(h[1]) for h in hits):.0f}"
            d = sorted(int(h[1]) for h in hits)
            for c, q in (("d25", 0.25), ("d50", 0.5), ("d75", 0.75)):
                r[c] = d[int(q * (len(d) - 1))]
            r["skipped"] = f"{sum('bounces=0' not in h[2] for h in hits) / len(hits):.2f}"
        fans = len(re.findall(r"^\[ranged\] loosed .*Bow.* full", text, re.M)) / 3
        if fans:
            r["fan_lands"] = f"{sum(' full' in h[2] for h in hits) / fans:.1f}"
        told = next((l for _, l in reversed(log) if l.startswith("[pilot] ranged:")), "")
        for c, k in (("air", "airborne"), ("fleet",) * 2, ("dash_every",) * 2, ("still",) * 2):
            if m := re.search(rf" {k}=([\d.]+)", told):
                r[c] = m.group(1)
        r["gave_up"] = f"{num(r'pilot. ranged:.* gave_up=(\d+)', text):.0f}"
    told = next((l for _, l in reversed(log) if l.startswith("[pilot] magic:")), "")
    if told:
        said = dict(re.findall(r" ([a-z_]+)=([\d.]+)", told))
        for c, k in (
            ("shots", "casts"),
            ("air", "airborne"),
            ("poured", "specials"),
            *((k, k) for k in ("dash_every", "still", "bright", "dark", "lit", "gutters_min", "gave_up")),
        ):
            r[c] = said.get(k, "-")
        did, landed = defaultdict(int), 0
        for what, dmg in re.findall(r"^\[magic\] hit e=\d+ (\w+) dmg=(\d+)", text, re.M):
            did[what] += int(dmg)
            landed += what in ("wisp", "needle", "coal")
        whole = max(sum(did.values()), 1)
        r["by_special"] = f"{did['special'] / whole:.2f}"
        r["by_lights"] = f"{(did['echo'] + did['smoulder']) / whole:.2f}"
        per = float(said["casts"])
        if weapon == "wisplamp":
            per = float(said["fight_secs"]) * float(said["lit"])
        r["lands"] = f"{landed / max(per, 1):.2f}"
    # A boss (or the Ferrymaster): every try from its first lost HP to its fall or its reset.
    boss = None
    if m := re.search(r"^\[boss\] (?:fight state|intro \d) ?.*?e=(\d+)", text, re.M):
        boss = m.group(1)
    elif m := re.search(r"(\d+):ferrymaster@", text):
        boss = m.group(1)
    if boss:
        tries, cur = [], None
        for t, l in log:
            if l.startswith("[combat-status]") and (
                m := re.search(rf"[\[ ]e{boss}:(-?\d+)/(\d+):", l)
            ):
                hp, top = int(m.group(1)), int(m.group(2))
                # (A status line can miss the full bar between two tries: the next one is on.)
                if cur and hp > cur["hp"] + top * 0.2:
                    tries.append(cur | {"end": t})
                    cur = None
                if cur and (hp == top or hp <= 0):
                    tries.append(cur | {"end": t, "hp": min(cur["hp"], hp) if hp <= 0 else cur["hp"]})
                    cur = None
                elif 0 < hp < top:
                    cur = cur or {"from": t, "top": top}
                    if hp < cur.get("hp", top):  # (After our fall it stands there unhurt.)
                        cur["fought"] = t
                    cur["hp"], cur["end"] = hp, t
            elif cur and re.match(rf"\[combat\] kill e={boss} ", l):
                tries.append(cur | {"end": t, "hp": 0})
                cur = None
        if cur:
            tries.append(cur)
        if tries:
            last = tries[-1]
            took = max(last["end"] - last["from"], 1.0)
            r["boss_tries"] = len(tries)
            r["boss_secs"] = f"{took:.0f}"
            r["boss_left_pct"] = f"{min(100 * t['hp'] / t['top'] for t in tries):.0f}"
            r["boss_dps"] = f"{(last['top'] - last['hp']) / took:.0f}"
            span = sum((t["end"] if t["hp"] <= 0 else t["fought"]) - t["from"] for t in tries)
            span = max(span, 1.0)
            lost = sum(t["top"] - t["hp"] for t in tries)
            r["dps_all"] = f"{lost / span:.0f}"
            kinds = damage_by_kind([l for _, l in log], boss)
            whole = max(sum(d for d, _ in kinds.values()), 1)
            for c, k in (("by_weapon", "weapon"), ("by_ability", "ability"), ("by_status", "dot")):
                r[c] = f"{lost / span * kinds[k][0] / whole:.0f}"
            r["hits_s"] = f"{kinds['weapon'][1] / span:.2f}"
        r["staggers"] = len(re.findall(rf"^\[boss\] stagger \d+ e={boss} ", text, re.M))
    if swings := num(r" swings=(\d+)", over):
        n = sum(damage_by_kind([l for _, l in log], None)["weapon"][1:])
        r["swing_hit"] = f"{n / swings:.2f}"
    r["errors"] = len(re.findall(r"ERROR|panicked", text))
    return "\t".join(str(r[c]) for c in COLS)


def table(path):
    with open(path) as f:
        rows = [dict(zip(COLS, l.rstrip("\n").split("\t"))) for l in f if not l.startswith("place\t")]
    groups = defaultdict(list)
    for r in rows:
        groups[r["place"], r["level"], r["weapon"]].append(r)
    show = [c for c in COLS if c not in ("place", "level", "weapon", "seed", "result")]
    print("| place (level) | weapon | runs | won | " + " | ".join(show) + " |")
    print("|" + "---|" * (len(show) + 4))
    for (place, level, weapon), g in groups.items():
        cells = []
        for c in show:
            v = [float(r[c]) for r in g if r[c] != "-"]
            mean = statistics.mean(v) if v else None
            cells.append("-" if mean is None else f"{mean:.0f}" if mean >= 20 else f"{mean:.1f}")
        won = sum(r["result"] in ("won", "cleared") for r in g)
        print(f"| {place} ({level}) | {weapon} | {len(g)} | {won} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["header"]:
        print("\t".join(COLS))
    elif a[:1] == ["row"] and len(a) == 6:
        print(row(*a[1:]))
    elif a[:1] == ["table"] and len(a) == 2:
        table(a[1])
    else:
        sys.exit(__doc__)
