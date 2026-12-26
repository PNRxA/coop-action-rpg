#!/usr/bin/env bash
# Does any weather hide anything? Takes the pictures of `--contrast-shots` in every zone, in each weather (clear
# too) `godot/data/weather.json` can give it, at full strength, and has `scripts/contrast_check.py` judge them
# (docs/DEVELOPMENT.md). Exit code 1 if anything fails.
#
#   scripts/contrast_weather.sh [DIR]         # JOBS=2 runs at a time, KINDS="rain mist": only these,
#                                           # MOMENT=57: at another moment of its drift
#   ALL=1 scripts/contrast_weather.sh         # each kind in every zone that may have weather
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${1:-$(mktemp -d "${TMPDIR:-/tmp}/contrast-weather.XXXXXX")}"
mkdir -p "$OUT"
PART="${PART:-10}"    # zones to a run

list() {
  python3 - "$ROOT" "$PART" "${ALL:-}" "${KINDS:-}" <<'PY'
import glob, json, re, sys
root, part, every, only = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4].split()
t = json.load(open(root + "/godot/data/weather.json"))
foes = json.load(open(root + "/godot/data/enemies.json"))["kinds"]
boss = "|".join(k["key"] for k in foes if k.get("ai", {}).get("boss"))
at = {}
for f in sorted(glob.glob(root + "/godot/levels/*.zone")):
    z = open(f).read()
    zone, biome = (re.search(rf"^{k} (\S+)", z, re.M).group(1) for k in ("zone", "biome"))
    if re.search(rf"^(legend|place) .*enemy ({boss})\b", z, re.M):
        continue        # (always calm)
    mix = t["zones"].get(zone) or t["biomes"].get(biome) or t["default"]
    for k in ["clear", *t["kinds"]]:
        if (every or mix.get(k)) and (not only or k in only):
            at.setdefault(k, []).append(zone)
for k, zones in at.items():
    for i in range(0, len(zones), part):
        print(f"{k}-{i // part}", k, ",".join(zones[i:i + part]))
PY
}

one() { # name kind zones
  local d="$OUT/$1"
  mkdir -p "$d/x"
  XDG_DATA_HOME="$d/x" XDG_CONFIG_HOME="$d/x" XDG_CACHE_HOME="$d/x" \
    xvfb-run -a -s "-screen 0 1280x720x24" "${GODOT:-godot}" --rendering-driver opengl3 --audio-driver Dummy --path "$ROOT/godot" \
    --resolution 640x360 --fixed-fps 60 -- --solo --invulnerable --rare=off --elite-seed=0 --no-access-step \
    --contrast-shots="$d/p" --contrast-zones="$3" --weather="$2" --air-time="${MOMENT:-20}" >"$d/log" 2>&1
  if ! grep -q "\[contrast\] done" "$d/log" || grep -qE "\[atmosphere\]|SHADER ERROR" "$d/log"; then
    echo "$1: the pictures were not all taken, or a complaint ($d/log)"
    return 1
  fi
  python3 "$ROOT/scripts/contrast_check.py" "$d/p" --worst=25 --csv="$d/table.csv" >"$d/check" 2>&1
  local rc=$?
  echo "$1: $([ $rc = 0 ] && echo passed || echo FAILED), $(tail -1 "$d/check")"
  [ -n "${KEEP:-}" ] || rm -rf "$d/p"
  return $rc
}
export -f one
export OUT ROOT KEEP="${KEEP:-}"
list | xargs -P "${JOBS:-2}" -L1 bash -c 'one "$@" || exit 1' _
rc=$?
echo "== $OUT"
[ $rc = 0 ]
