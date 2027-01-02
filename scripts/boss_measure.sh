#!/usr/bin/env bash
# Measures the boss fights with the human-like player bot (`--pilot`, logic/pilot): the typical
# character of the arena's level, real damage and real key events. One line per run on stdout
# (and in $OUT/runs.tsv), made by scripts/boss_report.py from the run's log:
#
#   boss party seed won attempts win_secs best_left_pct downs end_secs
#
#   scripts/boss_measure.sh                              # all six bosses, solo, 5 seeds
#   BOSSES=soughmother PARTIES=1 RUNS=2 scripts/boss_measure.sh
#   BOSSES=soughmother PARTIES=2,4 RUNS=3 JOBS=1 scripts/boss_measure.sh
#   MIX=melee,bow PARTIES=2 scripts/boss_measure.sh      # a blade and an archer
#   scripts/boss_report.py --table "$OUT/runs.tsv"       # the table of docs/GAMEPLAY.md
#
# A solo run with the same seed plays out the same, blow for blow, however busy the machine is. Say with every table which
# gear it was measured in.
#
# Env: GODOT, OUT (log dir, default a temp dir), JOBS (parallel runs, default 2), SECS (game
# seconds per run, default 900), RUNS / SEED0 (seeds SEED0..SEED0+RUNS-1), SKILL (competent |
# good | novice), GEAR (default mixed: typical gear, each piece with an affix of its own, by seed;
# GEAR=alike: all four with the same one, which the arena's level decides: 4 x Attack at the Colossus, 4 x Move Speed at the
# other five. Only to compare with tables measured so), GEAR=forged (a full set of the level's best forged tier; GEAR=best: Epic and +10, WEAR too), MIX (the players' weapons in turn: melee or any
# --weapon value; default all melee; one OUT per mix), WEAR=1703,1715 (named gear on top of it, made at the arena's level), DUSK=1-3 (a darker world; the character is of level 60 at least), LIT=1 (the afterlit ones, docs/REMATCHES.md), DEBUG=1 (pilot decisions in the log), SERVER (relay binary),
# REALTIME=1 (solo runs at the pace of the clock: a fixed-fps run is some 25 times as fast, and what goes by the wall clock all but stands still in it; none of the arenas has such a thing),
# SETTINGS=<settings.json> (the first player's settings, e.g. the assist options). Solo runs use
# --fixed-fps 60 (as fast as the CPU allows: one job a core); parties run in real time against their own relay
# server, a tenth of a core for each player: leave a third of the machine idle.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 1
GODOT="${GODOT:-godot}"
BOSSES="${BOSSES:-colossus,kilnwraith,soughmother,falselight,counterpoise,caretaker}"
PARTIES="${PARTIES:-1}"
RUNS="${RUNS:-5}"
SEED0="${SEED0:-1}"
SECS="${SECS:-900}"
GEAR="${GEAR:-mixed}"
SKILL="${SKILL:-competent}"
JOBS="${JOBS:-2}"
OUT="${OUT:-$(mktemp -d "${TMPDIR:-/tmp}/bosses.XXXXXX")}"
mkdir -p "$OUT"
SERVER="${SERVER:-}"
for c in target/debug/coop-server target/release/coop-server; do
  [ -z "$SERVER" ] && [ -x "$c" ] && SERVER="$ROOT/$c"
done
case "$GEAR" in mixed | alike | forged | best) ;; *) echo "unknown gear $GEAR" >&2; exit 2 ;; esac
PORT_BASE="${PORT_BASE:-$((30000 + RANDOM % 20000))}"
APP="$(sed -n 's/^config\/name="\(.*\)"/\1/p' godot/project.godot)"
"$GODOT" --headless --path godot --import >/dev/null 2>&1 || true

arena() { # boss -> "zone level" (the character's level: the skill cap above 50)
  case "$1" in
    colossus) echo "shardcrown_arena 30" ;;
    kilnwraith) echo "wraith_arena 42" ;;
    soughmother) echo "sough_arena 50" ;;
    falselight) echo "false_harbour ${FALSELIGHT_LEVEL:-58}" ;;
    counterpoise) echo "great_balance ${COUNTERPOISE_LEVEL:-66}" ;;
    caretaker) echo "last_shutter ${CARETAKER_LEVEL:-74}" ;;
    *) echo "unknown boss $1" >&2; exit 2 ;;
  esac
}

# One run: boss party seed port.
one() {
  local B="$1" N="$2" SEED="$3" PORT="$4"
  local ZONE LV
  read -r ZONE LV <<<"$(arena "$B")"
  # (A dark world is for whoever is through with the story.)
  [ -n "${DUSK:-}" ] && [ "$LV" -lt 60 ] && LV=60
  local D="$OUT/$B-$N-s$SEED"
  rm -rf "$D"; mkdir -p "$D"
  local P=(--pilot="$SKILL" --pilot-level="$LV" --pilot-sweep="$SECS")
  [ "$GEAR" = alike ] || P+=(--pilot-gear="$GEAR")
  [ -n "${WEAR:-}" ] && P+=(--wear="$WEAR:$LV")
  [ -n "${DUSK:-}" ] && P+=(--dusk="$DUSK")
  [ -n "${LIT:-}" ] && P+=(--afterlit)
  [ -n "${DEBUG:-}" ] && P+=(--pilot-debug)
  if [ -n "${SETTINGS:-}" ]; then
    local X="$D/xdg"; local PROFILE=m
    [ "$N" = 1 ] || { X="$D/x0"; PROFILE=m0; }
    mkdir -p "$X/data/godot/app_userdata/$APP"
    cp "$SETTINGS" "$X/data/godot/app_userdata/$APP/settings_$PROFILE.json"
  fi
  local MS; local -a M
  IFS=, read -ra MS <<<"${MIX:-melee}"
  if [ "$N" = 1 ]; then
    local PACE=(--fixed-fps 60)
    if [ -n "${REALTIME:-}" ]; then
      PACE=()
      local U="$D/xdg/data/godot/app_userdata/$APP"
      mkdir -p "$U"
      [ -e "$U/settings_m.json" ] || echo '{"video":{"frame_cap":60}}' >"$U/settings_m.json"
    fi
    [ "${MS[0]}" = melee ] || P+=(--weapon="${MS[0]}")
    XDG_DATA_HOME="$D/xdg/data" XDG_CONFIG_HOME="$D/xdg/config" XDG_CACHE_HOME="$D/xdg/cache" \
      timeout $((SECS * 2 + 300)) "$GODOT" --headless "${PACE[@]}" --path godot -- \
      --solo --zone="$ZONE" "${P[@]}" --pilot-seed="$SEED" --seed="$SEED" --profile=m >"$D/c0.log" 2>&1
  else
    "$SERVER" --bind 127.0.0.1 --port "$PORT" --no-store --sim-flags="${LIT:+--afterlit}" >"$D/server.log" 2>&1 &
    local SPID=$!
    for _ in $(seq 50); do (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null && break; sleep 0.1; done
    local pids=() i
    for i in $(seq 0 $((N - 1))); do
      M=()
      # (Without a frame cap a headless client takes a whole core, with it a tenth of one.)
      local U="$D/x$i/data/godot/app_userdata/$APP"
      mkdir -p "$U"
      [ -e "$U/settings_m$i.json" ] || echo '{"video":{"frame_cap":60}}' >"$U/settings_m$i.json"
      [ "${MS[$((i % ${#MS[@]}))]}" = melee ] || M=(--weapon="${MS[$((i % ${#MS[@]}))]}")
      XDG_DATA_HOME="$D/x$i/data" XDG_CONFIG_HOME="$D/x$i/config" XDG_CACHE_HOME="$D/x$i/cache" \
        timeout $((SECS + 180)) "$GODOT" --headless --path godot -- \
        --connect="ws://127.0.0.1:$PORT" --world="b$SEED" --name="P$i" --zone="$ZONE" "${P[@]}" "${M[@]}" \
        --pilot-seed=$((SEED * 10 + i)) --profile="m$i" >"$D/c$i.log" 2>&1 &
      pids+=($!)
    done
    for i in "${pids[@]}"; do wait "$i"; done
    kill "$SPID" 2>/dev/null; wait "$SPID" 2>/dev/null
  fi
  python3 scripts/boss_report.py "$B" "$N" "$SEED" "$D"/c*.log | tee -a "$OUT/runs.tsv"
  rm -rf "$D"/xdg "$D"/x[0-9]*
}

jobs_running() { jobs -rp | wc -l; }
IFS=, read -ra BS <<<"$BOSSES"
IFS=, read -ra NS <<<"$PARTIES"
port="$PORT_BASE"
for N in "${NS[@]}"; do
  for B in "${BS[@]}"; do
    arena "$B" >/dev/null || exit 2
    for S in $(seq "$SEED0" $((SEED0 + RUNS - 1))); do
      while [ "$(jobs_running)" -ge "$JOBS" ]; do sleep 1; done
      port=$((port + 1))
      one "$B" "$N" "$S" "$port" &
      sleep 1
    done
  done
done
wait
echo "runs: $OUT/runs.tsv (gear: $GEAR, pilot: $SKILL)"
