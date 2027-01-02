#!/usr/bin/env bash
# How a fight feels at a distance, measured on the players' own screens (`--feel-log`, docs/SIMULATION.md).
#
#   scripts/feel.sh dodge|hits|downs|dust [options]
#
#   dodge   a crowd of foes, a boss and shooters round two players who only stand there: from the first frame
#           of a warning to the first on which its strike or shot can hurt
#   hits    two players fight: from a blow to what the foe shows of it
#   downs   PLAYERS on one foe after another: foes down by a player's own count that got up again
#   dust    the Rafter Walk: one of each two comes and goes at a wakelamp, the other stands on its dust (once
#           the far one this, once that): how far apart their screens are, and whether anybody falls through a
#           ledge they see
#
# Options: --net="LATENCY JITTER LOSS" (ms and % each way, as the `netsim` command takes them; the second
# player has it, in `downs` everybody), --secs=N, --players=N, --out=DIR, --port=N, --no-build, --check (fails
# if a number is over its threshold).
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; cd "$ROOT" || exit 1
WHAT="${1:-}"; shift || true
NET=0; SECS=120; PLAYERS=2; OUT=""; PORT=$((30000 + RANDOM % 20000)); BUILD=1; CHECK=()
for a in "$@"; do
  case "$a" in
    --net=*) NET="${a#*=}" ;; --secs=*) SECS="${a#*=}" ;; --players=*) PLAYERS="${a#*=}" ;;
    --out=*) OUT="${a#*=}" ;; --port=*) PORT="${a#*=}" ;; --no-build) BUILD=0 ;; --check) CHECK=(--check) ;;
    *) echo "unknown option $a"; exit 2 ;;
  esac
done
case "$WHAT" in dodge | hits | downs | dust) ;; *) sed -n '2,20p' "$0"; exit 2 ;; esac
GODOT="${GODOT:-godot}"
[ "$BUILD" = 0 ] || cargo build -p coop-client -p coop-server || exit 1
[ -n "$OUT" ] || OUT="$(mktemp -d "${TMPDIR:-/tmp}/feel.XXXXXX")"
mkdir -p "$OUT"; OUT="$(cd "$OUT" && pwd)"
rm -f "$OUT"/*.log
ZONE=rootwound; [ "$WHAT" != dust ] || ZONE=rafter_walk
PIDS=()
trap 'for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null; done' EXIT

# shellcheck disable=SC2086
NO_COLOR=1 RUST_LOG=info,zone=debug target/debug/coop-server --bind 127.0.0.1 --port "$PORT" --no-store \
  ${FEEL_SERVER---allow-dev "--sim-flags=--rare=off --elite-seed=0 --world-event=vigil@hub:100000:60"} >"$OUT/server.log" 2>&1 &
PIDS+=($!)
for _ in $(seq 50); do (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null && break; sleep 0.1; done

play() { # name netsim console flags...
  local n="$1" net="$2" does="$3"; shift 3
  XDG_DATA_HOME="$OUT/x-$n" XDG_CONFIG_HOME="$OUT/x-$n" XDG_CACHE_HOME="$OUT/x-$n" "$GODOT" --headless --path godot -- \
    --connect="ws://127.0.0.1:$PORT" --world=feel --zone="$ZONE" --invulnerable --name="$n" --profile="$n" --feel-log \
    --no-access-step --rare=off --elite-seed=0 --world-event=vigil@hub:100000:60 \
    --console="waitfor welcome; netsim $net; $does" "$@" >"$OUT/$n.log" 2>&1 &
  PIDS+=($!)
  for _ in $(seq 150); do grep -q "zone welcome" "$OUT/$n.log" && return; sleep 0.2; done
  echo "$n did not get in"; exit 1
}
load() { cut -d' ' -f1-2 /proc/loadavg; }
echo "machine: load $(load) before" | tee "$OUT/load.txt"
AT="goto 300 368"
case "$WHAT" in
  dodge)
    play Near 0 "$AT; waitfor friend 60; wait 1; spawn shellgrub 3; spawn stonehorn 2; spawn anvilback 2; spawn bloomspitter 3; spawn cinderpot 2; spawn colossus 3"
    play Far "$NET" "$AT"
    ;;
  hits)
    MORE="$AT; waitfor friend 60; wait 1"
    for _ in $(seq 100); do MORE+="; spawn shellgrub 2; wait 3; spawn stonehorn 1; wait 4"; done
    play Near 0 "$MORE" --bot --fight --stay --hit-mul=2
    play Far "$NET" "$AT" --bot --fight --stay --beside=Near --hit-mul=2
    ;;
  dust)
    comes() { local l="kill; freeze on"; for _ in $(seq 100); do l+="; goto $1; wait 4; goto 72 480; wait 11"; done; echo "$l"; }
    stands() { local l="wait 1"; for _ in $(seq 1500); do l+="; goto $1; wait 1"; done; echo "$l"; }
    play NearLamp 0 "$(comes "1240 480")"
    play FarDust "$NET" "$(stands "1304 479")"
    play FarLamp "$NET" "$(comes "1720 480")"
    play NearDust 0 "$(stands "1544 479")"
    ;;
  downs)
    # (All of them on a few at a time, so that most have several strike them; one kind blocks, elites have
    # shields, spitters stand off. The next few come when these are down, or soon after: a crowd nobody meets
    # in the game would tell nothing.)
    NEXT="wait 1; waitfor clear 3"
    FOES="spawn shellgrub 2; spawn anvilback 1; $NEXT; spawn shellgrub 1 elite; spawn bloomspitter 1; $NEXT"
    # (And those that make a count wrong: a healer, one that dives under the floor, one that ties others.)
    FOES+="; spawn shellgrub 2; spawn brinechoir 1; $NEXT; spawn slagworm 1; spawn shellgrub 1; spawn splicer 1; $NEXT"
    ALL="kill; wait 1; $AT; waitfor friend 60; wait $((PLAYERS * 2))"
    for _ in $(seq 200); do ALL+="; $FOES"; done
    play P1 "$NET" "$ALL" --bot --fight --stay --hit-mul="${MUL:-5}"
    for i in $(seq 2 "$PLAYERS"); do play "P$i" "$NET" "wait 1" --beside=P1 --bot --fight --stay --hit-mul="${MUL:-5}"; done
    ;;
esac
sleep "$SECS"
echo "machine: load $(load) after" | tee -a "$OUT/load.txt"
for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null; done
wait 2>/dev/null
PIDS=()
python3 scripts/feel_report.py "$WHAT" "$OUT" "${CHECK[@]}"
