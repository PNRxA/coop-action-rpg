#!/usr/bin/env bash
# Measures the fights with the named mini-bosses (docs/MINIBOSSES.md) with the human-like player bot
# (`--pilot-mini`): the typical character of the zone's level goes to its place, wakes it with a blow
# and fights it, with real damage and real key events. One line per run on stdout (and in
# $OUT/runs.tsv), made by scripts/mini_report.py from the run's log:
#
#   mini zone level weapon party seed won secs bouts falls best_left_pct woken_at end_secs
#
#   scripts/mini_measure.sh                                  # all of them, solo, a blade, 3 seeds
#   MINIS=tollbar,clapper RUNS=5 scripts/mini_measure.sh
#   MINIS=tollbar WEAPON=bow scripts/mini_measure.sh
#   MINIS=tollbar PLAYERS=2,4 JOBS=1 scripts/mini_measure.sh
#   scripts/mini_report.py --table "$OUT/runs.tsv"           # a table of the runs
#
# Env: GODOT, OUT (log dir, default a temp dir), JOBS (parallel runs, default 2), SECS (game seconds
# per run, the walk there included, default 300), RUNS / SEED0 (seeds SEED0..SEED0+RUNS-1), WEAPON (the
# players' weapons in turn: `melee`, the simplest of a class (bow, hammer...) or an item name as the
# game writes it, "short blade" too; default melee), GEAR (default mixed: typical gear, each piece with an affix of
# its own, by seed; GEAR=alike: all four with the same one, which the level decides: only to compare with tables
# measured so; forged | best: a full set of the level's best forged tier), SKILL (competent | good | novice), LEVEL (instead of the
# zone's, 50 at most), NEAR=1 (set down beside it instead of walking there: only the fight), DEBUG=1, SERVER (relay binary). Solo runs use --fixed-fps 60 (as fast as the CPU
# allows; Sluicejaw's and Half-Past's in real time, for the wall clock's sake); parties run in real time against their own relay.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 1
GODOT="${GODOT:-godot}"
PLAYERS="${PLAYERS:-1}"
RUNS="${RUNS:-3}"
SEED0="${SEED0:-1}"
SECS="${SECS:-300}"
SKILL="${SKILL:-competent}"
GEAR="${GEAR:-mixed}"
case "$GEAR" in mixed | alike | forged | best) ;; *) echo "unknown gear $GEAR" >&2; exit 2 ;; esac
WEAPON="${WEAPON:-melee}"
JOBS="${JOBS:-2}"
OUT="${OUT:-$(mktemp -d "${TMPDIR:-/tmp}/minis.XXXXXX")}"
mkdir -p "$OUT"
SERVER="${SERVER:-}"
for c in target/debug/coop-server target/release/coop-server; do
  [ -z "$SERVER" ] && [ -x "$c" ] && SERVER="$ROOT/$c"
done
PORT_BASE="${PORT_BASE:-$((30000 + RANDOM % 20000))}"
"$GODOT" --headless --path godot --import >/dev/null 2>&1 || true

# "key zone level" of every mini-boss, by level (the character's: 50 at most).
PLACES="$(python3 scripts/mini_report.py --places)"
MINIS="${MINIS:-$(cut -d' ' -f1 <<<"$PLACES" | paste -sd,)}"

place() { # key -> "zone level"
  local l
  l="$(awk -v k="$1" '$1 == k { print $2, $3 }' <<<"$PLACES")"
  [ -n "$l" ] || { echo "no mini-boss $1 in any zone" >&2; return 1; }
  echo "$l"
}

# The players' --weapon flags in turn ("melee" and "short blade": the typical character's own).
weapon_flag() {
  case "$1" in
    melee | "short blade" | short_blade) ;;
    *) echo "--weapon=$1" ;;
  esac
}

# One run: key party seed port.
one() {
  local K="$1" N="$2" SEED="$3" PORT="$4"
  local ZONE LV
  read -r ZONE LV <<<"$(place "$K")"
  LV="${LEVEL:-$LV}"
  local D="$OUT/$K-${WEAPON//[, ]/_}-$N-s$SEED"
  rm -rf "$D"; mkdir -p "$D"
  # (The tide and Half-Past's swing go by the wall clock: at the CPU's pace it would be mostly high water, and
  # Half-Past would hang all but still.)
  local PACE=(--fixed-fps 60)
  case "$K" in sluicejaw | halfpast) PACE=() ;; esac
  local P=(--pilot="$SKILL" --pilot-level="$LV" --pilot-mini="$SECS")
  [ "$GEAR" = alike ] || P+=(--pilot-gear="$GEAR")
  [ -n "${NEAR:-}" ] && P+=(--pilot-mini-near)
  [ -n "${DEBUG:-}" ] && P+=(--pilot-debug)
  local WS i W; local -a M
  IFS=, read -ra WS <<<"$WEAPON"
  if [ "$N" = 1 ]; then
    W="$(weapon_flag "${WS[0]}")"
    [ -n "$W" ] && P+=("$W")
    XDG_DATA_HOME="$D/xdg/data" XDG_CONFIG_HOME="$D/xdg/config" XDG_CACHE_HOME="$D/xdg/cache" \
      timeout $((SECS * 2 + 300)) "$GODOT" --headless "${PACE[@]}" --path godot -- \
      --solo --zone="$ZONE" "${P[@]}" --pilot-seed="$SEED" --seed="$SEED" --profile=m >"$D/c0.log" 2>&1
  else
    "$SERVER" --bind 127.0.0.1 --port "$PORT" >"$D/server.log" 2>&1 &
    local SPID=$!
    for _ in $(seq 50); do (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null && break; sleep 0.1; done
    local pids=()
    for i in $(seq 0 $((N - 1))); do
      M=()
      W="$(weapon_flag "${WS[$((i % ${#WS[@]}))]}")"
      [ -n "$W" ] && M=("$W")
      XDG_DATA_HOME="$D/x$i/data" XDG_CONFIG_HOME="$D/x$i/config" XDG_CACHE_HOME="$D/x$i/cache" \
        timeout $((SECS + 180)) "$GODOT" --headless --path godot -- \
        --connect="ws://127.0.0.1:$PORT" --world="m$SEED" --name="P$i" --zone="$ZONE" "${P[@]}" "${M[@]}" \
        --pilot-seed=$((SEED * 10 + i)) --profile="m$i" >"$D/c$i.log" 2>&1 &
      pids+=($!)
    done
    for i in "${pids[@]}"; do wait "$i"; done
    kill "$SPID" 2>/dev/null; wait "$SPID" 2>/dev/null
  fi
  python3 scripts/mini_report.py "$K" "$ZONE" "$LV" "${WEAPON// /_}" "$N" "$SEED" "$D"/c*.log | tee -a "$OUT/runs.tsv"
  rm -rf "$D"/xdg "$D"/x[0-9]*
}

jobs_running() { jobs -rp | wc -l; }
IFS=, read -ra KS <<<"$MINIS"
IFS=, read -ra NS <<<"$PLAYERS"
for K in "${KS[@]}"; do place "$K" >/dev/null || exit 2; done
port="$PORT_BASE"
for N in "${NS[@]}"; do
  for K in "${KS[@]}"; do
    for S in $(seq "$SEED0" $((SEED0 + RUNS - 1))); do
      while [ "$(jobs_running)" -ge "$JOBS" ]; do sleep 1; done
      port=$((port + 1))
      one "$K" "$N" "$S" "$port" &
      sleep 0.5
    done
  done
done
wait
echo "runs: $OUT/runs.tsv (gear: $GEAR, pilot: $SKILL)"
