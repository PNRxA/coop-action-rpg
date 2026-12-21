#!/usr/bin/env bash
# Headless end-to-end smoke test:
#   1. solo session with a scripted bot (extension loads, classes register, game loop runs)
#   2. RPG layer self-test: loot pickup, level-up, every menu screen, equip/unequip/use/drop/
#      destroy/sort, wardrobe, chest, death penalty, save+reload, character select
#   2b. economy self-test: merchant buy/sell/buy-back/cosmetics, forge craft/upgrade/reroll/
#      salvage, stash shared by two characters, bounty accept/complete, compendium milestones +
#      titles, save/reload of character (v3) and account
#   3. zones: a route bot walks hub -> rootwound -> hub (two zone transitions)
#   4. relay server + two bot clients (drop-in, state relay, leave, authority migration, shared
#      XP, live equipment changes, menus never pause co-op); Alpha walks from the hub into the
#      Rootwound Terrace (a new relay world), Bravo follows with "travel to ally" (party
#      presence), and they must see each other there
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

echo "== solo"
"$GODOT" --headless --path godot --quit-after 600 -- --solo --bot --profile=smoke-solo >"$LOGS/solo.log" 2>&1
grep -q "Session started (solo)" "$LOGS/solo.log" || fail "solo session did not start"
no_errors "$LOGS/solo.log" || fail "errors in solo run"

echo "== creator"
"$GODOT" --headless --path godot --quit-after 30 -- --customise --bot --profile=smoke-cc >"$LOGS/creator.log" 2>&1
grep -q "creator self-test ok" "$LOGS/creator.log" || fail "creator self-test"

echo "== rpg"
"$GODOT" --headless --path godot --quit-after 20000 -- --solo --rpg-selftest --zone=hub --profile=smoke-rpg >"$LOGS/rpg.log" 2>&1
grep -q "rpg self-test ok" "$LOGS/rpg.log" || fail "rpg self-test"
no_errors "$LOGS/rpg.log" || fail "errors in rpg run"

echo "== economy"
"$GODOT" --headless --path godot --quit-after 20000 -- --solo --econ-selftest --zone=hub --profile=smoke-econ >"$LOGS/econ.log" 2>&1
grep -q "economy self-test ok" "$LOGS/econ.log" || fail "economy self-test"
no_errors "$LOGS/econ.log" || fail "errors in economy run"

echo "== zones"
"$GODOT" --headless --path godot --quit-after 4000 -- --solo --bot --zone=hub --route=2,1 --profile=smoke-zones >"$LOGS/zones.log" 2>&1
grep -q "entered rootwound from hub" "$LOGS/zones.log" || fail "bot did not walk into rootwound"
grep -q "entered hub from rootwound" "$LOGS/zones.log" || fail "bot did not walk back to the hub"
no_errors "$LOGS/zones.log" || fail "errors in zones run"

echo "== multiplayer"
./target/debug/coop-server --bind 127.0.0.1 --port "$PORT" >"$LOGS/server.log" 2>&1 &
SERVER_PID=$!
sleep 1
URL="ws://127.0.0.1:$PORT"
"$GODOT" --headless --path godot --quit-after 2600 -- --connect="$URL" --world=smoke --name=Alpha --bot --rpg-selftest --zone=hub --route=2 --profile=smoke-a >"$LOGS/a.log" 2>&1 &
A=$!
sleep 2
"$GODOT" --headless --path godot --quit-after 3800 -- --connect="$URL" --world=smoke --name=Bravo --bot --zone=hub --route= --travel-to-ally --profile=smoke-b >"$LOGS/b.log" 2>&1 &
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
grep -q "in=rootwound relay='smoke__rootwound' remotes=\[Bravo" "$LOGS/a.log" || fail "Alpha did not see Bravo in rootwound"
grep -q "in=rootwound relay='smoke__rootwound' remotes=\[Alpha" "$LOGS/b.log" || fail "Bravo did not see Alpha in rootwound"
grep -q "\[party\] Alpha is in rootwound" "$LOGS/b.log" || fail "party presence: Bravo never learned Alpha's zone"
grep -q "bot picks shrine option 'Travel to Alpha (Rootwound Terrace)'" "$LOGS/b.log" || fail "travel to ally"
no_errors "$LOGS/a.log" && no_errors "$LOGS/b.log" || fail "errors in client logs"

echo "OK (logs in $LOGS)"
