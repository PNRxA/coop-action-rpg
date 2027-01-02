#!/usr/bin/env bash
# Measures the ranged weapons and the focuses against melee with the human-like player bot
# (`--pilot`, logic/pilot; with `--weapon` it plays logic/pilot/archer.rs or mage.rs): ordinary zones, every boss, the
# trials, solo, real damage and real key events, as the typical character of the place's level.
# One TSV line per run on stdout and in $OUT/runs.tsv (columns: scripts/ranged_report.py, which
# also turns the file into tables: scripts/ranged_report.py table $OUT/runs.tsv).
#
#   scripts/ranged_measure.sh                             # zones and bosses x every weapon x 1 run
#   PLACES=bosses WEAPONS=bow RUNS=5 scripts/ranged_measure.sh
#   PLACES=glimmer_hall:26,wraith_arena:42 WEAPONS=melee,sling scripts/ranged_measure.sh
#   PLACES=trials scripts/ranged_measure.sh
#   PLACES=bosses WEAPONS=melee,magic scripts/ranged_measure.sh
#
# WEAPONS: melee (the short blade), any class key, `ranged` and `magic` (their three families).
# Env: GODOT, OUT (log dir, default a temp dir; its runs.tsv is appended to), JOBS (parallel
# runs, default 2), SKILL (competent | good | novice), GEAR (default mixed: typical gear, each piece with an affix of
# its own, by seed; GEAR=alike: all four with the same one, which the level decides: only to compare with tables
# measured so; forged | best: a full set of the level's best forged tier), FIRST (first seed, default 1), SECS
# (game seconds in an ordinary zone, default 300), BOSS_SECS (in an arena, default 900), LIMIT (a
# trial's, default 1200), RESPAWN (ordinary foes come back after so many seconds, default 20: a
# zone gives a steady supply), EXTRA (more launch flags). Runs are faster than real time, so what goes by the wall
# clock (platforms, gusts, turning hollows) all but stands still in them: REALTIME=1 plays at the game's own pace.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 1
GODOT="${GODOT:-godot}"
ZONES="rootwound:5,glimmer_hall:26,slag_galleries:34,chime_spires:46"
# (The Ferrymaster walks the Pearl Cellar among ordinary foes.)
BOSSES="shardcrown_arena:30,wraith_arena:42,sough_arena:50,false_harbour:58,great_balance:66,last_shutter:74,pearl_cellar:55"
TRIALS="trial-l:20,trial-p:20,trial-k:20"
PLACES="${PLACES:-zones,bosses}"
WEAPONS="${WEAPONS:-melee,bow,arbalest,sling}"
RUNS="${RUNS:-1}"
FIRST="${FIRST:-1}"
SECS="${SECS:-300}"
BOSS_SECS="${BOSS_SECS:-900}"
LIMIT="${LIMIT:-1200}"
RESPAWN="${RESPAWN:-20}"
SKILL="${SKILL:-competent}"
GEAR="${GEAR:-mixed}"
case "$GEAR" in mixed | alike | forged | best) ;; *) echo "unknown gear $GEAR" >&2; exit 2 ;; esac
JOBS="${JOBS:-2}"
OUT="${OUT:-$(mktemp -d "${TMPDIR:-/tmp}/ranged.XXXXXX")}"
mkdir -p "$OUT"
"$GODOT" --headless --path godot --import >/dev/null 2>&1 || true
[ -s "$OUT/runs.tsv" ] || python3 scripts/ranged_report.py header >"$OUT/runs.tsv"

# One run: place level weapon seed -> appends a TSV line.
one() {
  local Z="$1" LV="$2" W="$3" SEED="$4" ZONE="$1"
  local TAG="$Z-$LV-$W-s$SEED"
  local D="$OUT/xdg-$TAG" L="$OUT/$TAG.log"
  rm -rf "$D"; mkdir -p "$D"
  export XDG_DATA_HOME="$D/data" XDG_CONFIG_HOME="$D/config" XDG_CACHE_HOME="$D/cache"
  # (World events follow the wall clock: pinned to the hub, out of the way.)
  local P=(--pilot="$SKILL" --pilot-level="$LV" --pilot-seed="$SEED" --world-event=vigil@hub:100000:60 --pilot-debug)
  [ "$GEAR" = alike ] || P+=(--pilot-gear="$GEAR")
  [ "$W" = melee ] || P+=(--weapon="$W")
  case "$Z" in
    trial-*)
      ZONE="$Z-$(printf '%x' $(( (SEED * 7919 + LV * 31 + 1) % 65000 + 16 )))-$(printf '%x' "$LV")-0"
      P+=(--pilot-quit --pilot-limit="$LIMIT" --pilot-wait=1) ;;
    # An arena's own minions keep their pace.
    *_arena | false_harbour | great_balance | last_shutter) P+=(--pilot-sweep="$BOSS_SECS") ;;
    # (The Ferrymaster stays down once it is beaten.)
    pearl_cellar) P+=(--pilot-sweep="$SECS" --respawn=600) ;;
    *) P+=(--pilot-sweep="$SECS" --respawn="$RESPAWN") ;;
  esac
  local PACE=(--fixed-fps 60)
  [ -n "${REALTIME:-}" ] && PACE=()
  # shellcheck disable=SC2086
  timeout 1800 "$GODOT" --headless "${PACE[@]}" --path godot --quit-after 400000 -- \
    --solo --zone="$ZONE" "${P[@]}" --elite-seed=0 --seed="$SEED" ${EXTRA:-} --profile=m >"$L" 2>&1
  python3 scripts/ranged_report.py row "$Z" "$LV" "$W" "$SEED" "$L" | tee -a "$OUT/runs.tsv"
  rm -rf "$D"
}

WEAPONS="${WEAPONS/ranged/bow,arbalest,sling}"
WEAPONS="${WEAPONS/magic/wisplamp,spindle,censer}"
PLACES=",$PLACES,"
PLACES="${PLACES/,zones,/,$ZONES,}"
PLACES="${PLACES/,bosses,/,$BOSSES,}"
PLACES="${PLACES/,trials,/,$TRIALS,}"
IFS=, read -ra PS <<<"${PLACES#,}"
IFS=, read -ra WS <<<"$WEAPONS"
for S in $(seq "$FIRST" $((FIRST + RUNS - 1))); do
  for P in "${PS[@]}"; do
    [ -n "$P" ] || continue
    for W in "${WS[@]}"; do
      while [ "$(jobs -rp | wc -l)" -ge "$JOBS" ]; do wait -n; done
      one "${P%%:*}" "${P##*:}" "$W" "$S" &
    done
  done
done
wait
echo "runs: $OUT/runs.tsv (gear: $GEAR, pilot: $SKILL)"
