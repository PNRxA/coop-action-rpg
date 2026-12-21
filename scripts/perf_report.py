#!/usr/bin/env python3
"""Summarises scripts/perf.sh runs: medians (and min-max spread) over the runs of each scene,
and optionally checks them against a budget file.

    perf_report.py OUT_DIR [--budgets=FILE] [--json=FILE] scene...

Budget lines: `<scene> <metric> <= <value>` (or `>=`), metric = dotted path into the summary
JSON (e.g. `sys_ms.tick.avg`, `allocs_per_frame.p50`, `events_ms.compose.max`, `nodes_max`).
A scene `*` applies to every scene that has the metric. `#` starts a comment.
"""

import glob
import json
import os
import statistics
import sys

ROWS = [
    ("frame avg", "frame_ms.avg", "ms"),
    ("frame p95", "frame_ms.p95", "ms"),
    ("frame p99", "frame_ms.p99", "ms"),
    ("frame worst", "frame_ms.max", "ms"),
    ("tick avg", "sys_ms.tick.avg", "ms"),
    ("tick p99", "sys_ms.tick.p99", "ms"),
    ("tick worst", "sys_ms.tick.max", "ms"),
    ("net", "sys_ms.net.avg", "ms"),
    ("player", "sys_ms.player.avg", "ms"),
    ("zone", "sys_ms.zone.avg", "ms"),
    ("lighting", "sys_ms.lighting.avg", "ms"),
    ("enemies", "sys_ms.enemies.avg", "ms"),
    ("encounter", "sys_ms.encounter.avg", "ms"),
    ("kit", "sys_ms.kit.avg", "ms"),
    ("remotes", "sys_ms.remotes.avg", "ms"),
    ("post", "sys_ms.post.avg", "ms"),
    ("coop", "sys_ms.coop.avg", "ms"),
    ("hud", "sys_ms.hud.avg", "ms"),
    ("quests", "sys_ms.quests.avg", "ms"),
    ("prof", "sys_ms.prof.avg", "ms"),
    ("compose (n)", "events_ms.compose.n", ""),
    ("compose max", "events_ms.compose.max", "ms"),
    ("zone load p50", "events_ms.zone_load.p50", "ms"),
    ("zone load max", "events_ms.zone_load.max", "ms"),
    ("save p50", "events_ms.save.p50", "ms"),
    ("save max", "events_ms.save.max", "ms"),
    ("allocs/frame p50", "allocs_per_frame.p50", ""),
    ("allocs/frame avg", "allocs_per_frame.avg", ""),
    ("alloc KB/frame", "alloc_kb_per_frame.avg", "KB"),
    ("draw calls avg", "draw_calls.avg", ""),
    ("draw calls max", "draw_calls.max", ""),
    ("nodes max", "nodes_max", ""),
    ("orphans", "orphans", ""),
    ("lights max", "lights_max", ""),
    ("remotes", "remotes_max", ""),
    ("enemies", "enemies_max", ""),
    ("texture MB", "texture_mb", "MB"),
    ("RSS MB", "rss_mb", "MB"),
    ("net in KB/s", "net_in_kbs", ""),
    ("startup ms", "startup_ms", "ms"),
]


def get(d, path):
    for k in path.split("."):
        if not isinstance(d, dict) or k not in d:
            return None
        d = d[k]
    return d


def load(out, scene):
    runs = {}
    for f in sorted(glob.glob(os.path.join(out, scene, "run*", "summary*.json"))):
        tag = os.path.basename(f)[len("summary"):-len(".json")]
        try:
            runs.setdefault(scene + tag, []).append(json.load(open(f)))
        except (OSError, ValueError):
            pass
    return runs


def fmt(v):
    if v is None:
        return "-"
    if abs(v) >= 100 or float(v).is_integer():
        return f"{v:.0f}"
    if abs(v) >= 10:
        return f"{v:.1f}"
    return f"{v:.2f}"


def main():
    args = sys.argv[1:]
    out = args[0]
    budgets = None
    json_out = None
    scenes = []
    for a in args[1:]:
        if a.startswith("--budgets="):
            budgets = a.split("=", 1)[1]
        elif a.startswith("--json="):
            json_out = a.split("=", 1)[1]
        else:
            scenes.append(a)
    medians = {}
    for s in scenes:
        for name, runs in load(out, s).items():
            m = {}
            for _, path, _ in ROWS:
                vals = [get(r, path) for r in runs]
                vals = [v for v in vals if isinstance(v, (int, float))]
                if vals:
                    m[path] = (statistics.median(vals), min(vals), max(vals), len(vals))
            medians[name] = m
    names = list(medians)
    if not names:
        print("no results")
        return 1
    # Table: one column per scene, median [min-max].
    w = 16
    print("metric".ljust(18) + "".join(n[:w].rjust(w + 2) for n in names))
    for label, path, _ in ROWS:
        cells = []
        for n in names:
            v = medians[n].get(path)
            if v is None:
                cells.append("-")
            elif v[3] > 1 and v[2] - v[1] > 0:
                cells.append(f"{fmt(v[0])} [{fmt(v[1])}-{fmt(v[2])}]")
            else:
                cells.append(fmt(v[0]))
        if all(c == "-" for c in cells):
            continue
        print(label.ljust(18) + "".join(c[: w + 1].rjust(w + 2) for c in cells))
    if json_out:
        with open(json_out, "w") as f:
            json.dump({n: {p: v[0] for p, v in m.items()} for n, m in medians.items()}, f, indent=1)
    rc = 0
    if budgets:
        checked = 0
        for line in open(budgets):
            line = line.split("#", 1)[0].strip()
            if not line:
                continue
            scene, metric, op, limit = line.split()
            limit = float(limit)
            for n in names:
                if scene not in ("*", n):
                    continue
                # Budgets may name any summary field, not only the table's rows.
                runs = load(out, n.split("-p8")[0]).get(n, [])
                vals = [get(r, metric) for r in runs]
                vals = [v for v in vals if isinstance(v, (int, float))]
                if not vals:
                    if scene != "*":
                        print(f"BUDGET {n} {metric}: no value")
                        rc = 1
                    continue
                v = statistics.median(vals)
                ok = v <= limit if op == "<=" else v >= limit
                checked += 1
                if not ok:
                    print(f"BUDGET FAIL {n} {metric} = {fmt(v)} (budget {op} {fmt(limit)})")
                    rc = 1
        print(f"budgets: {checked} checked, {'FAILED' if rc else 'all within budget'}")
    return rc


if __name__ == "__main__":
    sys.exit(main())
