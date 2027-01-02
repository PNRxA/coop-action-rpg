#!/usr/bin/env bash
# Measures the Lantern Trials with the human-like player bot (`--pilot`, logic/pilot): every
# trial at the given party sizes and character levels, N runs each, real damage and real
# key events. One TSV line per run on stdout (and in $OUT/runs.tsv):
#
#   kind party level coord seed cleared secs falls bonus rank score downs hits potions
#
#   scripts/trial_measure.sh                         # l,p,k x 1,2,4 players x 5,20,40 x 5 runs
#   KINDS=l PARTIES=1 LEVELS=20 RUNS=2 scripts/trial_measure.sh
#   COORD=0 PARTIES=2,4 scripts/trial_measure.sh      # parties that don't coordinate
#
# Env: GODOT, OUT (log dir, default a temp dir), JOBS (parallel runs, default 2), SKILL
# (competent | good | novice), GEAR (default mixed: typical gear, each piece with an affix of
# its own, by seed; GEAR=alike: all four with the same one, which the level decides: only to compare with tables
# measured so; forged | best: a full set of the level's best forged tier), LIMIT (seconds a run may last, default 1200), SERVER (relay
# binary). Solo runs use --fixed-fps 60 (as fast as the CPU allows; Borrowed Light's in real time, for its foes'
# beat is the wall clock's); parties run in real time
# against their own relay server. scripts/trial_report.py turns runs.tsv into tables.
set -uo pipefail
ROOT="${TRIALS_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$ROOT" || exit 1
GODOT="${GODOT:-godot}"
KINDS="${KINDS:-l,p,k}"
PARTIES="${PARTIES:-1,2,4}"
LEVELS="${LEVELS:-5,20,40}"
RUNS="${RUNS:-5}"
COORD="${COORD:-1}"
SKILL="${SKILL:-competent}"
GEAR="${GEAR:-mixed}"
case "$GEAR" in mixed | alike | forged | best) ;; *) echo "unknown gear $GEAR" >&2; exit 2 ;; esac
LIMIT="${LIMIT:-1200}"
JOBS="${JOBS:-2}"
OUT="${OUT:-$(mktemp -d "${TMPDIR:-/tmp}/trials.XXXXXX")}"
mkdir -p "$OUT"
SERVER="${SERVER:-}"
for c in target/debug/coop-server target/release/coop-server; do
  [ -z "$SERVER" ] && [ -x "$c" ] && SERVER="$ROOT/$c"
done
PORT_BASE="${PORT_BASE:-$((30000 + RANDOM % 20000))}"
"$GODOT" --headless --path godot --import >/dev/null 2>&1 || true

# One run: kind party level seed -> appends a TSV line.
one() {
  local K="$1" N="$2" LV="$3" SEED="$4"
  local TAG="$K-$N-$LV-c$COORD-s$SEED"
  local D="$OUT/$TAG"
  rm -rf "$D"; mkdir -p "$D"
  export XDG_DATA_HOME="$D/xdg/data" XDG_CONFIG_HOME="$D/xdg/config" XDG_CACHE_HOME="$D/xdg/cache"
  # The run id: kind, a run number from the seed, the level, no modifiers.
  local RUN
  RUN="trial-$K-$(printf '%x' $(( (SEED * 7919 + LV * 31 + N) % 65000 + 16 )))-$(printf '%x' "$LV")-0"
  local P=(--pilot="$SKILL" --pilot-level="$LV" --pilot-quit --pilot-limit="$LIMIT" --pilot-wait="$N")
  [ "$GEAR" = alike ] || P+=(--pilot-gear="$GEAR")
  [ "$COORD" = 0 ] && P+=(--pilot-solo-minded)
  if [ "$N" = 1 ]; then
    # (The quarterjacks of Borrowed Light strike on the wall clock's beat: at the CPU's pace they hardly ever would.)
    local PACE=(--fixed-fps 60) MOST=$((LIMIT / 3 + 300))
    [ "$K" = b ] && PACE=() MOST=$((LIMIT + 120))
    timeout "$MOST" "$GODOT" --headless "${PACE[@]}" --path godot --quit-after 400000 -- \
      --solo --zone="$RUN" "${P[@]}" --pilot-seed="$SEED" --seed="$SEED" --profile=m >"$D/c0.log" 2>&1
  else
    local PORT=$((PORT_BASE + SEED * 10 + N + LV))
    "$SERVER" --bind 127.0.0.1 --port "$PORT" --no-store >"$D/server.log" 2>&1 &
    local SPID=$!
    for _ in $(seq 50); do (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null && break; sleep 0.1; done
    local pids=()
    for i in $(seq 0 $((N - 1))); do
      timeout $((LIMIT + 300)) "$GODOT" --headless --path godot -- --connect="ws://127.0.0.1:$PORT" \
        --world="m$SEED" --name="P$i" --zone="$RUN" "${P[@]}" --pilot-seed=$((SEED * 10 + i)) \
        --profile="m$i" >"$D/c$i.log" 2>&1 &
      pids+=($!)
      sleep 1
    done
    for p in "${pids[@]}"; do wait "$p"; done
    kill "$SPID" 2>/dev/null; wait "$SPID" 2>/dev/null
  fi
  local L="$D/c0.log"
  local over res
  over=$(grep -a "\[pilot\] trial over" "$L" | tail -1)
  res=$(grep -a "\[trial\] result" "$L" | tail -1)
  val() { echo "$1" | grep -o "$2=[^ ]*" | head -1 | cut -d= -f2; }
  local downs=0 hits=0 pots=0
  for f in "$D"/c*.log; do
    local o
    o=$(grep -a "\[pilot\] trial over" "$f" | tail -1)
    downs=$((downs + $(val "$o" downs || echo 0)))
    hits=$((hits + $(val "$o" hits || echo 0)))
    pots=$((pots + $(val "$o" potions || echo 0)))
  done
  local cleared secs
  cleared=$(val "$over" cleared); secs=$(val "$over" time)
  [ -z "$cleared" ] && cleared=crash
  printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n" "$K" "$N" "$LV" "$COORD" "$SEED" \
    "$cleared" "${secs:-0}" "$(val "$over" falls)" "$(val "$over" bonus)" "$(val "$res" rank)" \
    "$(val "$res" score)" "$downs" "$hits" "$pots" | tee -a "$OUT/runs.tsv"
  # Keep the logs small: drop the user data.
  rm -rf "$D/xdg"
}

jobs_running() { jobs -rp | wc -l; }
IFS=, read -ra KS <<<"$KINDS"
IFS=, read -ra NS <<<"$PARTIES"
IFS=, read -ra LS <<<"$LEVELS"
for N in "${NS[@]}"; do
  for LV in "${LS[@]}"; do
    for K in "${KS[@]}"; do
      for S in $(seq 1 "$RUNS"); do
        while [ "$(jobs_running)" -ge "$JOBS" ]; do sleep 1; done
        one "$K" "$N" "$LV" "$S" &
        sleep 2
      done
    done
  done
done
wait
echo "runs: $OUT/runs.tsv (gear: $GEAR, pilot: $SKILL)"
