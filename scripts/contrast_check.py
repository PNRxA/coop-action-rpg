#!/usr/bin/env python3
"""Does the air between the lamps hide anything? Reads the pictures of `--contrast-shots` (docs/DEVELOPMENT.md).

    scripts/contrast_check.py DIR [--csv=out.csv] [--worst=25] [--kinds=foe,shot] [--air=full] [--zones]

To take the pictures (all zones and trial rooms; needs a display):

    xvfb-run -a -s "-screen 0 1280x720x24" godot --rendering-driver opengl3 --path godot \\
        --resolution 640x360 --fixed-fps 60 -- --solo --invulnerable --rare=off --elite-seed=0 --contrast-shots=DIR

Of every view there are six pictures: air full, reduced and off, each with the foes, shots, spikes... and without.
A pixel belongs to a subject where shown and hidden differ (a way out has no picture of its own: there it
is the hole against the rock around it). Its contrast is how far its colour is from the mean colour of
the picture without it, behind it and 10 px around:

    distance = sqrt(dL^2 + (dC/2)^2)     L and C: lightness and colour of CIE Lab

Colour counts half, for eyes find small, moving things by light and dark first. Of all the subject's
pixels, and of those within 2 px of its edge, the best third is averaged, and the two are averaged: one
sees a thing by its best part (a pale face over a dark coat), but also by its outline. This is done as
ordinary eyes see it and as with the three kinds of colour blindness (Machado 2009, full strength).

What is allowed. A subject passes if, for each kind of eye, with the air on
- it has 0.90 of the contrast it has without: a tenth less is not noticed on things that far apart (0.80 for
  what one looks for at leisure and that neither hurts nor carries nor bars the way: signs, pots, people); or
- the loss is under 2.0, about the smallest difference one can see at all; or
- it still has 32: on the dark ground of this game that is what 3:1 is, which WCAG 1.4.11 asks of anything
  one has to make out (from L 15 to L 47, from L 25 to L 55). More is plain to see either way.
And no more than half of it may be hidden by something in front (what is hidden has no contrast).

A foe that hides must not be given away: of its views there is one more picture with full air, for which it was taken
out of the zone altogether. It must be the same as the one where only its drawing is missing, and the air must have
been told the same (`told`: it matters only later, when grass bends round it).

`difference` is how bold the look is: how far the pictures without subjects are from those without air, in plain Lab
(about 2 is the least one sees), all together and in lightness and colour alone. Fights are not in it.
Exit code 1 if any fails, 2 if there is nothing to measure.

The CSV also says where a loss comes from: `self`, the contrast left if only the subject had changed;
`behind`, if only what is behind it had; `covered`, the share of its pixels that something in front hides.
"""
import csv
import json
import os
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from PIL import Image

KEEP, UNSEEN, PLAIN = 0.90, 2.0, 32.0
WALL = 1.3      # Lab: a secret wall may differ from the rock beside it by this much more than without air
KEEP_CALM = 0.80
CALM = {"breakable", "node", "npc", "shrine", "sign", "station", "waypoint"}
COVERED = 0.5   # as much of a subject may be hidden by something in front
COLOUR = 0.5    # what a step of colour counts against one of lightness
AROUND = 10     # px: the ground a subject is seen against
EDGE = 2        # px
BEST = 1 / 3    # the share of its pixels it is seen by
DIFFERS = 5     # of 255: more than this between shown and hidden is the subject
SAME = 1        # of 255: rounding, not a difference
LEAST = 6       # pixels; fewer are none

# Machado, Oliveira, Fernandes 2009, full strength (linear RGB).
EYES = {
    "normal": np.eye(3),
    "protan": np.array([[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]]),
    "deutan": np.array([[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]]),
    "tritan": np.array([[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]]),
}
XYZ = np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]]) / np.array([[0.95047], [1.0], [1.08883]])
LINEAR = np.array([c / 12.92 if c <= .04045 else ((c + .055) / 1.055) ** 2.4 for c in np.arange(256) / 255])


def lab(rgb, eye="normal"):
    """CIE Lab of 0-255 sRGB as that eye sees it, colour already weighed."""
    x = np.clip(LINEAR[rgb] @ EYES[eye].T, 0, 1) @ XYZ.T
    f = np.where(x > 0.008856, np.cbrt(x), 7.787 * x + 16 / 116)
    return np.stack([116 * f[..., 1] - 16, COLOUR * 500 * (f[..., 0] - f[..., 1]), COLOUR * 200 * (f[..., 1] - f[..., 2])], -1)


def box_sum(a, r):
    """Sum over the square of `r` px around every pixel."""
    p = np.pad(a.astype(np.float64), [(r + 1, r), (r + 1, r)] + [(0, 0)] * (a.ndim - 2))
    s = p.cumsum(0).cumsum(1)
    n = 2 * r + 1
    return s[n:, n:] - s[:-n, n:] - s[n:, :-n] + s[:-n, :-n]


def grown(mask, r):
    return box_sum(mask, r) > 0.5


def edge_of(mask):
    """Its pixels near one that is not its own (the picture's end is no edge)."""
    return mask & grown(~mask, EDGE)


def distances(front, ground, use):
    """How far each pixel of `front` is from the mean of `ground` around it, where `use` says."""
    n = np.maximum(box_sum(use, AROUND), 1)
    mean = box_sum(ground * use[..., None], AROUND) / n[..., None]
    return np.sqrt(((front - mean) ** 2).sum(-1))


def best(d):
    if d.size == 0:
        return 0.0
    n = max(1, int(round(d.size * BEST)))
    return float(np.partition(d, d.size - n)[d.size - n:].mean())


def contrast(front, ground, mask, gone=None, hole=False):
    """`front`, `ground`: Lab with and without the subject. `gone`: where something in front hides it.
    `hole`: seen against what is around it only."""
    d = distances(front, ground, ~mask if hole else np.ones(mask.shape, bool))
    if gone is not None:
        d[gone] = 0
    return (best(d[mask]) + best(d[edge_of(mask)])) / 2


def differs(a, b):
    return np.abs(a.astype(np.int16) - b.astype(np.int16)).max(-1) > DIFFERS


def owners(subjects, shape, room=3):
    """Which subject a pixel belongs to: of the boxes it lies in, the smallest one's."""
    own = np.full(shape, -1, np.int32)
    for i in sorted(range(len(subjects)), key=lambda i: -subjects[i]["box"][2] * subjects[i]["box"][3]):
        x, y, w, h = map(int, subjects[i]["box"])
        r = 0 if subjects[i]["kind"] == "exit" else room
        own[max(y - r, 0):y + h + r, max(x - r, 0):x + w + r] = i
    return own


def measure(pics, subjects):
    """A row for each subject of a view. `pics`: {("off"|"full", "shown"|"hidden"): 0-255 RGB}; `full` is the
    air that is compared with none."""
    own = owners(subjects, pics["off", "shown"].shape[:2])
    seen = {air: differs(pics[air, "shown"], pics[air, "hidden"]) for air in ("off", "full")}
    rows = []
    for i, s in enumerate(subjects):
        hole = s["kind"] == "exit"
        mask = own == i
        if not hole:
            mask &= seen["off"] | seen["full"]
        row = {k: s[k] for k in ("kind", "name", "cell", "box")} | {"pixels": int(mask.sum())}
        rows.append(row)
        if row["pixels"] < LEAST:
            continue
        ys, xs = np.nonzero(mask)
        pad = AROUND + EDGE + 1
        cut = np.s_[max(ys.min() - pad, 0):ys.max() + pad + 1, max(xs.min() - pad, 0):xs.max() + pad + 1]
        m = mask[cut]
        row["covered"] = 0.0 if hole else float((seen["off"] & ~seen["full"])[mask].sum() / max(seen["off"][mask].sum(), 1))
        gone = {a: None if hole else (m & ~v[cut]) for a, v in seen.items()}
        for eye in EYES:
            c = {k: lab(p[cut], eye) for k, p in pics.items()}
            if hole:
                # (Who stands in it is not the way out.)
                c |= {(a, "shown"): c[a, "hidden"] for a in ("off", "full")}
            row[eye] = tuple(contrast(c[a, "shown"], c[a, "hidden"], m, gone[a], hole) for a in ("off", "full"))
            if eye == "normal":
                off = max(row[eye][0], 1e-6)
                row["self"] = contrast(c["full", "shown"], c["off", "hidden"], m, gone["full"], hole) / off
                row["behind"] = contrast(c["off", "shown"], c["full", "hidden"], m, gone["off"], hole) / off
    return rows


def ratio(pair):
    return pair[1] / max(pair[0], 1e-6)


def allowed(pair, kind="foe"):
    off, full = pair
    return full >= (KEEP_CALM if kind in CALM else KEEP) * off or off - full < UNSEEN or full >= PLAIN


def judge(row):
    """Adds the colour-blind eye that loses most and whether the subject passes."""
    if "normal" in row:
        # (First whoever must not lose that much, then by how much.)
        row["blind"] = min(list(EYES)[1:], key=lambda e: (allowed(row[e], row["kind"]), ratio(row[e])))
        row["ok"] = row["covered"] <= COVERED and all(allowed(row[e], row["kind"]) for e in EYES)
    return row


def wall_shows(off, on, pairs):
    """How much further a secret wall is from the rock beside it with the air on (Lab, the mean of the pairs
    of 16 px cells wholly in the picture), or None."""
    h, w = off.shape[:2]
    inside = [p for p in pairs if all(0 <= x and x + 16 <= w and 0 <= y and y + 16 <= h for x, y in p)]
    if not inside:
        return None
    def apart(pic):
        cell = [[lab(pic[int(y):int(y) + 16, int(x):int(x) + 16]).mean((0, 1)) for x, y in p] for p in inside]
        d = np.mean([a - b for a, b in cell], 0)
        return float(np.linalg.norm(d))
    return apart(on) - apart(off)


def given_away(there, gone, told):
    """Why a foe that hides is given away by the air, or None. `there`, `gone`: 0-255 RGB, itself undrawn."""
    n = int((np.abs(there.astype(np.int16) - gone.astype(np.int16)).max(-1) > SAME).sum())
    return f"{n} pixels of its surroundings differ" if n else "the air is told of it" if told else None


def difference(off, on):
    """Mean distance of two pictures in Lab: (all, lightness, colour). Every other pixel each way will do."""
    d = (lab(on[::2, ::2]) - lab(off[::2, ::2])) / [1, COLOUR, COLOUR]
    return (float(np.linalg.norm(d, axis=-1).mean()), float(np.abs(d[..., 0]).mean()),
            float(np.linalg.norm(d[..., 1:], axis=-1).mean()))


def differences(done, airs):
    """The table of them, by region."""
    names = sorted({v["biome"] for v in done})
    for air in airs:
        print(f"difference, air {air} against off (Lab: all, lightness, colour)")
        for b in names + ["all"]:
            some = [v["difference"][air] for v in done if v["difference"] and b in (v["biome"], "all")]
            if some:
                print("  %-8s %5.1f %5.1f %5.1f" % (b, *np.mean(some, 0)))


def view_rows(job):
    folder, view, airs = job
    pics = {(a, s): np.asarray(Image.open(os.path.join(folder, f"{view['files']}_{a}_{s}.png")).convert("RGB"))
            for a in ("off", *airs) for s in ("shown", "hidden")}
    out, faults, bold = [], [], {}
    fight = view.get("fight")
    for air in airs:
        two = {(n, s): pics[a, s] for n, a in (("off", "off"), ("full", air)) for s in ("shown", "hidden")}
        more = {"air": air, "zone": view["zone"], "biome": view["biome"], "file": view["files"],
                "fight": f"{view['zone']} phase {fight}" if fight else ""}
        out += [judge(r | more) for r in measure(two, view["subjects"])]
        if not fight:
            bold[air] = difference(pics["off", "hidden"], pics[air, "hidden"])
        shows = wall_shows(pics["off", "hidden"], pics[air, "hidden"], view.get("walls", []))
        if shows is not None and shows > WALL:
            faults.append(f"{view['zone']}: a secret wall shows by {shows:.1f} with the air {air} ({view['files']}_{air}_hidden.png)")
    hiding = view.get("hiding", [])
    if hiding and "full" in airs:
        gone = np.asarray(Image.open(os.path.join(folder, f"{view['files']}_full_gone.png")).convert("RGB"))
        why = given_away(pics["full", "hidden"], gone, view.get("told", True))
        if why:
            who = ", ".join(f"{h['name']} at {h['cell'][0]},{h['cell'][1]}" for h in hiding)
            faults.append(f"{view['zone']}: a hiding foe is given away ({who}): {why} ({view['files']}_full_gone.png)")
    return {"rows": out, "faults": faults, "difference": bold, "biome": view["biome"], "hiding": [h["name"] for h in hiding]}


def lost(row):
    """For sorting: the worst first, those that fail before those that don't."""
    return (row["ok"], min(ratio(row[e]) for e in EYES))


def table(rows, key):
    print(f"| {key} | n | off | on | median | worst | median cb | worst cb | fail |\n|" + "---|" * 9)
    for k in sorted({r[key] for r in rows}) + ["all"]:
        some = [r for r in rows if k in (r[key], "all")]
        n, c = [ratio(r["normal"]) for r in some], [ratio(r[r["blind"]]) for r in some]
        off, full = (np.median([r["normal"][i] for r in some]) for i in (0, 1))
        print(f"| {k} | {len(some)} | {off:.0f} | {full:.0f} | {np.median(n):.2f} | {min(n):.2f} | "
              f"{np.median(c):.2f} | {min(c):.2f} | {sum(not r['ok'] for r in some)} |")
    print()


def worst(rows):
    print("| | zone | kind | cell | off | on | ratio | cb off | cb on | ratio | self | behind | covered | picture |\n|" + "---|" * 14)
    for r in rows:
        b = r[r["blind"]]
        print(f"| {'' if r['ok'] else 'FAIL'} | {r['zone']} | {r['kind']} {r['name']} | {r['cell'][0]},{r['cell'][1]} | "
              f"{r['normal'][0]:.0f} | {r['normal'][1]:.0f} | {ratio(r['normal']):.2f} | {b[0]:.0f} | {b[1]:.0f} {r['blind']} | "
              f"{ratio(b):.2f} | {r['self']:.2f} | {r['behind']:.2f} | {r['covered']:.0%} | {r['file']}_{r['air']}_shown.png |")


def main(argv):
    opts = dict(a[2:].split("=", 1) for a in argv if a.startswith("--") and "=" in a)
    dirs = [a for a in argv if not a.startswith("--")]
    if len(dirs) != 1 or "--help" in argv:
        print(__doc__)
        return 2
    with open(os.path.join(dirs[0], "contrast.json")) as f:
        views = json.load(f)["views"]
    airs = opts.get("air", "full,reduced").split(",")
    with ProcessPoolExecutor() as pool:
        done = list(pool.map(view_rows, [(dirs[0], v, airs) for v in views], chunksize=4))
    rows, faults = [r for v in done for r in v["rows"]], [f for v in done for f in v["faults"]]
    if "kinds" in opts:
        rows = [r for r in rows if r["kind"] in opts["kinds"].split(",")]
    none = [r for r in rows if "ok" not in r]
    rows = sorted((r for r in rows if "ok" in r), key=lost)
    if not rows:
        print("contrast: nothing to measure")
        return 2
    if "csv" in opts:
        with open(opts["csv"], "w", newline="") as f:
            w = csv.writer(f)
            w.writerow(["ok", "air", "zone", "biome", "kind", "name", "cell", "file", "box", "pixels", "covered", "self", "behind"]
                       + [f"{e}_{a}" for e in EYES for a in ("off", "full")])
            for r in rows:
                w.writerow([int(r["ok"]), r["air"], r["zone"], r["biome"], r["kind"], r["name"], "%d %d" % tuple(r["cell"]), r["file"],
                            "%d %d %d %d" % tuple(r["box"]), r["pixels"]] + [f"{r[k]:.3f}" for k in ("covered", "self", "behind")]
                           + [f"{v:.1f}" for e in EYES for v in r[e]])
    print(f"{len(rows) // len(airs)} subjects in {len(views)} views (cb: the kind of colour blindness that loses most)")
    for air in airs:
        some = [r for r in rows if r["air"] == air]
        print(f"\n== air {air} ==\n")
        table(some, "kind")
        table(some, "biome")
        if any(r["fight"] for r in some):
            table([r for r in some if r["fight"]], "fight")
        if "--zones" in argv:
            table(some, "zone")
        worst(some[:int(opts.get("worst", 25))])
    if none:
        print(f"\nnot seen in any picture ({len(none) // len(airs)}): "
              + ", ".join(sorted({f"{r['zone']} {r['kind']} {r['name']} {r['cell'][0]},{r['cell'][1]}" for r in none})))
    print()
    differences(done, airs)
    hid = [h for v in done for h in v["hiding"]]
    print("\nhiding foes looked at: " + (", ".join(f"{hid.count(k)} {k}" for k in sorted(set(hid))) or "none"))
    for f in faults:
        print(f)
    bad = sum(not r["ok"] for r in rows) + len(faults)
    print(f"\ncontrast: {bad} of {len(rows)} subjects are harder to see than allowed, or walls and hiding foes easier" if bad else "\ncontrast: ok")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
