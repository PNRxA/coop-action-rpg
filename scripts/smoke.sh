#!/usr/bin/env bash
# Headless end-to-end smoke test:
#   1. solo session with a scripted bot (extension loads, classes register, game loop runs)
#   2. RPG layer self-test: loot pickup, level-up, every menu screen, equip/unequip/use/drop/
#      destroy/sort, wardrobe, chest, death penalty, save+reload, character select
#   3. relay server + two bot clients in one world (drop-in, state relay, leave, authority
#      migration, shared XP, live equipment changes, menus never pause co-op)
#   4. shared combat: two fighting bots on the same enemies — both logs must agree on every
#      hit (HP) and kill; one bot is dropped to 0 HP so the downed/revive flow runs
#   5. authority leaves mid-fight with three fighting bots: the new authority replays un-acked
#      hits, kill numbers stay unique and gap-free on every client
#
# Usage: GODOT=/path/to/godot ./scripts/smoke.sh
set -euo pipefail

GODOT="${GODOT:-godot}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PORT="${SMOKE_PORT:-7790}"
LOGS="$(mktemp -d)"
trap 'kill "${SERVER_PID:-}" 2>/dev/null || true' EXIT

cd "$ROOT"
cargo build -p coop-client -p coop-server

echo "== import"
"$GODOT" --headless --path godot --import >"$LOGS/import.log" 2>&1 || true

fail() { echo "FAIL: $*"; echo "logs in $LOGS"; exit 1; }
no_errors() { ! grep -E "ERROR|panicked|SCRIPT ERROR" "$1"; }

# Kill lines "[combat] kill e=E n=N by=#P max=M auth=#A" → "E N" pairs; fails on duplicates
# or gaps in any entity's kill numbering (lost/duplicated kills).
kills_consistent() {
  grep -o "\[combat\] kill e=[0-9]* n=[0-9]*" "$1" | sed 's/.*e=\([0-9]*\) n=\([0-9]*\)/\1 \2/' |
    awk '{ if (($1 in last) && $2 != last[$1] + 1) { print "kill numbering broken: e=" $1 " " last[$1] " -> " $2; bad=1 } last[$1]=$2 } END { exit bad }'
}

echo "== solo"
"$GODOT" --headless --path godot --quit-after 1500 -- --solo --bot --fight --profile=smoke-solo >"$LOGS/solo.log" 2>&1
grep -q "Session started (solo)" "$LOGS/solo.log" || fail "solo session did not start"
grep -q "\[audio\] self-test ok" "$LOGS/solo.log" || fail "audio self-test (events/streams/buses)"
grep -q "\[combat\] kill e=" "$LOGS/solo.log" || fail "solo fight bot killed nothing"
grep -q "player_attack_swing=" "$LOGS/solo.log" || fail "no swing sounds requested"
no_errors "$LOGS/solo.log" || fail "errors in solo run"

echo "== creator"
"$GODOT" --headless --path godot --quit-after 30 -- --customise --bot --profile=smoke-cc >"$LOGS/creator.log" 2>&1
grep -q "creator self-test ok" "$LOGS/creator.log" || fail "creator self-test"

echo "== rpg"
"$GODOT" --headless --path godot --quit-after 20000 -- --solo --rpg-selftest --profile=smoke-rpg >"$LOGS/rpg.log" 2>&1
grep -q "rpg self-test ok" "$LOGS/rpg.log" || fail "rpg self-test"
no_errors "$LOGS/rpg.log" || fail "errors in rpg run"

echo "== multiplayer"
./target/debug/coop-server --bind 127.0.0.1 --port "$PORT" >"$LOGS/server.log" 2>&1 &
SERVER_PID=$!
sleep 1
URL="ws://127.0.0.1:$PORT"
"$GODOT" --headless --path godot --quit-after 900 -- --connect="$URL" --world=smoke --name=Alpha --bot --rpg-selftest --profile=smoke-a >"$LOGS/a.log" 2>&1 &
A=$!
sleep 2
"$GODOT" --headless --path godot --quit-after 1800 -- --connect="$URL" --world=smoke --name=Bravo --bot --profile=smoke-b >"$LOGS/b.log" 2>&1 &
B=$!
wait "$A" "$B"

grep -q "present=\[Alpha" "$LOGS/b.log" || fail "Bravo's snapshot did not contain Alpha"
grep -q "player joined: Bravo" "$LOGS/a.log" || fail "Alpha did not see Bravo join"
grep -q "remotes=\[Bravo@" "$LOGS/a.log" || fail "Alpha never saw Bravo's position"
grep -q "player left: Alpha" "$LOGS/b.log" || fail "Bravo did not see Alpha leave"
grep -q "authority -> #" "$LOGS/b.log" || fail "authority did not migrate to Bravo"
grep -q "online self-test ok" "$LOGS/a.log" || fail "Alpha's online RPG self-test"
grep -q "appearance changed: Alpha" "$LOGS/b.log" || fail "Bravo did not see Alpha's new gear"
grep -q "XP from a kill" "$LOGS/b.log" || fail "kill XP was not shared with Bravo"
no_errors "$LOGS/a.log" && no_errors "$LOGS/b.log" || fail "errors in client logs"

echo "== shared combat"
"$GODOT" --headless --path godot --quit-after 4500 -- --connect="$URL" --world=fight --name=Alpha --bot --fight --profile=fight-a >"$LOGS/fa.log" 2>&1 &
A=$!
sleep 1
"$GODOT" --headless --path godot --quit-after 5000 -- --connect="$URL" --world=fight --name=Bravo --bot --fight --down-after=14 --profile=fight-b >"$LOGS/fb.log" 2>&1 &
B=$!
wait "$A" "$B"
AID=$(grep -o "welcome: id=[0-9]*" "$LOGS/fa.log" | head -1 | cut -d= -f2)
BID=$(grep -o "welcome: id=[0-9]*" "$LOGS/fb.log" | head -1 | cut -d= -f2)
grep -q "authority scaled enemies for 2 players" "$LOGS/fb.log" || fail "Bravo never got the 2-player enemy scaling"
# While both were present (max HP scaled for 2 players = 38), every hit/kill the authority
# resolved must appear identically in Bravo's log, and vice versa.
pick() { grep -o "\[combat\] $2 e=.*auth=#$AID" "$1" | grep -E "/38 |max=38 " | sort -u; }
pick "$LOGS/fa.log" hit >"$LOGS/fa.hits"; pick "$LOGS/fb.log" hit >"$LOGS/fb.hits"
pick "$LOGS/fa.log" kill >"$LOGS/fa.kills"; pick "$LOGS/fb.log" kill >"$LOGS/fb.kills"
echo "   hits: A=$(wc -l <"$LOGS/fa.hits") B=$(wc -l <"$LOGS/fb.hits")  kills: A=$(wc -l <"$LOGS/fa.kills") B=$(wc -l <"$LOGS/fb.kills")"
[ "$(wc -l <"$LOGS/fb.hits")" -ge 3 ] || fail "too few shared hits to compare"
[ "$(wc -l <"$LOGS/fb.kills")" -ge 1 ] || fail "no shared kill to compare"
[ -z "$(comm -13 "$LOGS/fa.hits" "$LOGS/fb.hits")" ] || fail "Bravo saw hits the authority never resolved"
[ -z "$(comm -13 "$LOGS/fa.kills" "$LOGS/fb.kills")" ] || fail "Bravo saw kills the authority never made"
# The authority may resolve a last hit/kill as it quits; allow at most one unseen line.
[ "$(comm -23 "$LOGS/fa.hits" "$LOGS/fb.hits" | wc -l)" -le 1 ] || fail "Bravo missed hits (HP disagrees)"
[ "$(comm -23 "$LOGS/fa.kills" "$LOGS/fb.kills" | wc -l)" -le 1 ] || fail "Bravo missed kills"
grep -q "\[combat\] hit e=[0-9]* by=#$BID:" "$LOGS/fa.log" || fail "authority never applied a hit from Bravo"
grep -q "\[combat\] downed" "$LOGS/fb.log" || fail "Bravo never went down"
grep -q "revived by #$AID" "$LOGS/fb.log" || fail "Alpha never revived Bravo"
kills_consistent "$LOGS/fa.log" && kills_consistent "$LOGS/fb.log" || fail "kill numbering"
no_errors "$LOGS/fa.log" && no_errors "$LOGS/fb.log" || fail "errors in combat logs"

echo "== authority leaves mid-fight"
"$GODOT" --headless --path godot --quit-after 2500 -- --connect="$URL" --world=mig --name=Alpha --bot --fight --profile=mig-a >"$LOGS/ma.log" 2>&1 &
A=$!
sleep 1
"$GODOT" --headless --path godot --quit-after 5000 -- --connect="$URL" --world=mig --name=Bravo --bot --fight --profile=mig-b >"$LOGS/mb.log" 2>&1 &
B=$!
"$GODOT" --headless --path godot --quit-after 5000 -- --connect="$URL" --world=mig --name=Charlie --bot --fight --profile=mig-c >"$LOGS/mc.log" 2>&1 &
C=$!
wait "$A" "$B" "$C"
BID=$(grep -o "welcome: id=[0-9]*" "$LOGS/mb.log" | head -1 | cut -d= -f2)
grep -q "authority scaled enemies for 3 players" "$LOGS/mc.log" || fail "no 3-player scaling"
grep -q "took over authority: replaying" "$LOGS/mb.log" || fail "Bravo did not take over"
grep -q "authority scaled enemies for 2 players" "$LOGS/mc.log" || fail "no re-scaling after the authority left"
grep -q "\[combat\] kill e=.*auth=#$BID" "$LOGS/mc.log" || fail "no kill under the new authority"
grep -o "\[combat\] kill e=.*auth=#$BID" "$LOGS/mb.log" | sort -u >"$LOGS/mb.kills"
grep -o "\[combat\] kill e=.*auth=#$BID" "$LOGS/mc.log" | sort -u >"$LOGS/mc.kills"
[ -z "$(comm -13 "$LOGS/mb.kills" "$LOGS/mc.kills")" ] || fail "Charlie saw kills the new authority never made"
for l in ma mb mc; do
  kills_consistent "$LOGS/$l.log" || fail "kill numbering in $l"
  no_errors "$LOGS/$l.log" || fail "errors in $l"
done

echo "OK (logs in $LOGS)"
