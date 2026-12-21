#!/usr/bin/env bash
# Headless end-to-end smoke test:
#   1. solo fight bot in a tiled zone (extension loads, audio self-test, combat + kills)
#   2. character creator; RPG layer self-test; economy self-test (merchant buy/sell/buy-back/
#      cosmetics, forge craft/upgrade/reroll/salvage, stash shared by two characters, bounties,
#      compendium milestones + titles, save/reload of the character (current save version) + account)
#   3. zone travel (route bot walks hub -> rootwound -> hub)
#   4. two clients in one world: drop-in, state relay, in-place zone changes (SetZone), party
#      roster, travel to ally, authority migration, shared XP, live equipment changes
#   5. shared combat in a non-hub zone: two fighting bots agree on every hit (HP) and kill; one
#      is dropped to 0 HP and revived by the other
#   6. three bots fighting; the authority quits mid-fight: replay, unique gap-free kill numbers
#   7. three bots fighting; the authority walks into another zone mid-fight: the zone's
#      authority hands over inside the world, kills stay consistent
#   8. shared gate: one client pulls the lever, the other's gate opens, a late joiner gets the
#      zone's prop state in its ZoneWelcome
#   9. enemy roster: a solo bot fights each enemy kind (kills registered, no errors), and a
#      solo bot beats the Lantern Colossus (intro, every phase, victory, defeated flag)
#  10. boss fight in co-op: two bots fight the boss, a late joiner arrives mid-fight (gets the
#      current phase/HP and the sealed arena gate), the authority quits mid-fight (hand-over),
#      the fight runs to the end with every phase change seen identically by everyone
#  11. abilities (solo): a bot casts its ability bar at enemies (hits, statuses on enemies,
#      kills), releases charged heavies (class special) and channels Hearthmend after a hit
#  12. abilities (co-op): one player's party buff and shell are seen by the other, a party
#      heal lands on the hurt ally (victim-authoritative) and both see it
#  13. front end: title -> new character -> solo -> pause (Esc) -> settings (rebinding with a
#      conflict, reset, saved settings) -> return to title -> delete the character (confirmed)
#  14. social: two clients exchange emotes and chat lines (bubbles), profiles (title/gear) and
#      inspect each other
#  15. world round 2: every exit of every zone walked through (each lands in a real zone);
#      each act-3 kind solo; the Kilnwraith solo and in co-op (late joiner, hand-over);
#      waypoints (light, fast-travel, persisted unlocks); zone memory across leave/re-enter with
#      two clients (the dead stay dead for the next authority; a rest brings them back)
#
#  16. skills (solo): running/jumping/fighting train the right skills, a kill's XP lands in the
#      weapon skill, a skill levels up, a bought Stride node raises run speed
#  17. skills: a version-4 save (one level + attributes) loads converted into skills
#  18. skills (co-op): shared kill XP lands in each player's own weapon skill, each sees the
#      other's combat / total level
#  19. professions (solo): a bot mines, forages, fishes and scrounges the hub's nodes (their
#      skills gain XP), cooks, brews and smelts (batch + a perfect focus hit), eats a meal,
#      coats its weapon, reads a recipe note, throws a bomb
#  20. professions (co-op): two players harvest the same node (each their own copy) and see each
#      other gather; a camp-fire feast cooked by one feeds both
#  21. professions: a pre-professions v5 save loads with the new skills at 1 and its relic slots
#  22. quests: a bot plays the opening quests through dialogue; the main chain is fast-forwarded
#      to its end (real travel and dialogue); two clients: a shared kill objective advances for
#      both, a hand-in only for the one who hands in
#
# Since the skills rebalance enemies have 3x the HP and the bosses ~13x: the --hit-mul values of
# the fight stages were scaled by the same factors to keep their fight lengths.
# Regular enemies stay dead for minutes now (zone memory); fight stages that need repeated
# kills pass --respawn=<secs> (test hook).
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
# Kill lines "[combat] kill e=E n=N by=#P max=M auth=#A" -> fails on duplicated or skipped kill
# numbers for any entity (lost/duplicated kills).
kills_consistent() {
  { grep -o "\[combat\] kill e=[0-9]* n=[0-9]*" "$1" || true; } | sed 's/.*e=\([0-9]*\) n=\([0-9]*\)/\1 \2/' |
    awk '{ if (($1 in last) && $2 != last[$1] + 1) { print "kill numbering broken: e=" $1 " " last[$1] " -> " $2; bad=1 } last[$1]=$2 } END { exit bad }'
}
wid() { grep -o "welcome: id=[0-9]*" "$1" | head -1 | cut -d= -f2; }

echo "== solo"
"$GODOT" --headless --path godot --quit-after 1800 -- --solo --bot --fight --zone=rootwound --respawn=12 --hit-mul=3 --profile=smoke-solo >"$LOGS/solo.log" 2>&1
grep -q "Session started (solo)" "$LOGS/solo.log" || fail "solo session did not start"
grep -q "\[audio\] self-test ok" "$LOGS/solo.log" || fail "audio self-test (events/streams/buses)"
grep -q "\[combat\] kill e=" "$LOGS/solo.log" || fail "solo fight bot killed nothing"
grep -q "player_attack_swing=" "$LOGS/solo.log" || fail "no swing sounds requested"
no_errors "$LOGS/solo.log" || fail "errors in solo run"

echo "== creator"
"$GODOT" --headless --path godot --quit-after 30 -- --customise --bot --profile=smoke-cc >"$LOGS/creator.log" 2>&1
grep -q "creator self-test ok" "$LOGS/creator.log" || fail "creator self-test"

echo "== front end (menu flow)"
# Driven by the same handlers as the buttons, plus the real input map for Esc; the test quits
# by itself when done (--quit-after is only a safety net for slow machines).
"$GODOT" --headless --path godot --quit-after 12000 -- --frontend-test --profile=smoke-fe >"$LOGS/frontend.log" 2>&1
grep -q "frontend self-test ok" "$LOGS/frontend.log" || { grep "fe-test" "$LOGS/frontend.log" | tail -20; fail "front-end flow"; }
no_errors "$LOGS/frontend.log" || fail "errors in the front-end run"

echo "== rpg"
"$GODOT" --headless --path godot --quit-after 20000 -- --solo --rpg-selftest --zone=hub --profile=smoke-rpg >"$LOGS/rpg.log" 2>&1
grep -q "rpg self-test ok" "$LOGS/rpg.log" || fail "rpg self-test"
no_errors "$LOGS/rpg.log" || fail "errors in rpg run"

echo "== economy"
"$GODOT" --headless --path godot --quit-after 20000 -- --solo --econ-selftest --zone=hub --profile=smoke-econ >"$LOGS/econ.log" 2>&1
grep -q "economy self-test ok" "$LOGS/econ.log" || fail "economy self-test"
no_errors "$LOGS/econ.log" || fail "errors in economy run"

echo "== abilities (solo)"
"$GODOT" --headless --path godot --quit-after 3600 -- --solo --bot --fight --kit-bot --learn-all --kindle-full --bar=cinder_bolt,rootquake,spore_veil --relics=venom_gland --zone=rootwound --hurt-self=6 --respawn=12 --hit-mul=3 --profile=smoke-kit >"$LOGS/kit.log" 2>&1
grep -q "\[ability\] kit: bar=\[Cinder Bolt, Rootquake, Spore Veil\]" "$LOGS/kit.log" || fail "ability bar not set up"
grep -q "\[ability\] cast " "$LOGS/kit.log" || fail "no ability was cast"
grep -q "\[ability\] hit e=" "$LOGS/kit.log" || fail "no ability hit an enemy"
grep -qE "\[effect\] e=[0-9]+ \+(burn|stagger|poison)" "$LOGS/kit.log" || fail "no status landed on an enemy"
grep -q "\[combat\] kill e=" "$LOGS/kit.log" || fail "ability bot killed nothing"
grep -q "\[kindle\] mend complete" "$LOGS/kit.log" || fail "Hearthmend never completed"
grep -q "\[ability\] special " "$LOGS/kit.log" || fail "no charged heavy special"
no_errors "$LOGS/kit.log" || fail "errors in the ability run"
echo "   casts: $(grep -c "\[ability\] cast " "$LOGS/kit.log")  ability hits: $(grep -c "\[ability\] hit e=" "$LOGS/kit.log")  statuses: $(grep -cE "\[effect\] e=[0-9]+ \+" "$LOGS/kit.log")"

echo "== skills (solo)"
# A fight bot runs, jumps and fights: the right skills gain XP (running -> stride, jumps/dashes
# -> vaulting, hits/kills -> the wielded short blade's skill, damage taken -> barkhide), a kill's
# XP is split, a skill levels up, and the skill bot buys a Stride node that changes run speed.
"$GODOT" --headless --path godot --quit-after 3600 -- --solo --bot --fight --zone=mossgate_walk --hit-mul=3 --respawn=12 --skill-bot --skill-xp=stride:470 --profile=smoke-skills >"$LOGS/skills.log" 2>&1
grep -q "\[skills\] data: 24 skills" "$LOGS/skills.log" || fail "skills data not loaded"
for k in stride vaulting thornblade; do
  [ "$(grep -cE "\[skills\] xp .*$k\+[0-9]+" "$LOGS/skills.log")" -ge 2 ] || fail "no $k XP in play"
done
grep -qE "\[skills\] kill xp=[0-9]+ lvl=[0-9]+ \(own\) -> .*thornblade\+" "$LOGS/skills.log" || fail "kill XP did not go to the weapon skill"
grep -qE "\[skills\] level up thornblade 1 -> [0-9]+" "$LOGS/skills.log" || fail "weapon skill never levelled up"
BOUGHT=$(grep -oE "\[skills\] bought stride/light_feet rank 1: speed [0-9.]+ -> [0-9.]+" "$LOGS/skills.log" | head -1)
[ -n "$BOUGHT" ] || fail "skill bot did not buy the first Stride node"
echo "$BOUGHT" | awk '{ if (!($(NF) > $(NF-2))) exit 1 }' || fail "Stride node did not raise run speed ($BOUGHT)"
grep -qE "\[skills\] avatar speed_mul now 1\.0[1-9]" "$LOGS/skills.log" || fail "faster run speed not applied to the avatar"
no_errors "$LOGS/skills.log" || fail "errors in the skills run"
echo "   $(grep -c "\[skills\] kill xp=" "$LOGS/skills.log") kill splits, $(grep -c "\[skills\] level up" "$LOGS/skills.log") level-ups, $(grep -c "\[skills\] bought" "$LOGS/skills.log") nodes bought"

echo "== skills: old save migration"
# A version-4 save (one level 22, Might/Vigor/Agility spent, a hammer) loads as skills.
UD="${XDG_DATA_HOME:-$HOME/.local/share}/godot/app_userdata/coop-action-rpg"
rm -rf "$UD/characters_smoke-mig" "$UD/characters_smoke-mig.account.json"
mkdir -p "$UD/characters_smoke-mig"
cat >"$UD/characters_smoke-mig/old-hero.json" <<'JSON'
{"version": 4, "character": {"name": "Old Hero", "level": 22, "xp": 3000,
 "attributes": {"might": 30, "vigor": 24, "agility": 9}, "points": 0, "coins": 77,
 "equipment": {"Weapon": {"def": 103, "ilvl": 20}},
 "kit": {"learned": ["cinder_bolt", "moonhook"], "bar": ["moonhook", null, null]}}}
JSON
"$GODOT" --headless --path godot --quit-after 600 -- --solo --zone=hub --profile=smoke-mig >"$LOGS/migrate.log" 2>&1
grep -qE "\[save\] migrated v4 save 'Old Hero': combat (2[2-9]|3[0-9]) total [0-9]+ unspent [0-9]+ wall_jump=true double_jump=true skills=\[stonebreak 27" "$LOGS/migrate.log" || fail "v4 save not migrated fairly"
grep -q "Session started (solo) as Old Hero" "$LOGS/migrate.log" || fail "migrated character did not play"
no_errors "$LOGS/migrate.log" || fail "errors loading a migrated save"
grep -q '"version": 5' "$UD/characters_smoke-mig/old-hero.json" || fail "migrated save was not written back as v5"

echo "== professions: a pre-professions save"
# A v5 save from before the professions (18 skills, Total 109, no `prof` field): the six new
# skills start at 1 (Total 115) and the relic slots stay at 2 (unshifted thresholds would give 3).
rm -rf "$UD/characters_smoke-v5" "$UD/characters_smoke-v5.account.json"
mkdir -p "$UD/characters_smoke-v5"
cat >"$UD/characters_smoke-v5/smith.json" <<'JSON'
{"version": 5, "character": {"name": "Smith", "coins": 55,
 "skills": {"xp": {"thornblade": 844890, "barkhide": 445790, "stride": 208890, "anvilwork": 208890}, "trees": {}},
 "equipment": {"Weapon": {"def": 101}}}}
JSON
"$GODOT" --headless --path godot --quit-after 300 -- --solo --zone=hub --profile=smoke-v5 >"$LOGS/v5.log" 2>&1
grep -qE "\[prof\] professions: delving 1 foraging 1 angling 1 scrounging 1 hearthcraft 1 stillwork 1 total 115 relic_slots=2" "$LOGS/v5.log" || fail "pre-professions save: new skills / relic slots"
grep -q "Session started (solo) as Smith" "$LOGS/v5.log" || fail "pre-professions character did not play"
no_errors "$LOGS/v5.log" || fail "errors loading a pre-professions save"
grep -q '"prof"' "$UD/characters_smoke-v5/smith.json" || fail "the professions state was not saved"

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
grep -q "in=rootwound world='smoke' remotes=\[Bravo" "$LOGS/a.log" || fail "Alpha did not see Bravo in rootwound"
grep -q "in=rootwound world='smoke' remotes=\[Alpha" "$LOGS/b.log" || fail "Bravo did not see Alpha in rootwound"
grep -q "player left the zone: Alpha#[0-9]* -> Rootwound" "$LOGS/b.log" || fail "Bravo did not see Alpha change zone in place"
[ "$(grep -c "connecting to" "$LOGS/a.log")" -eq 1 ] || fail "zone changes must not reconnect"
grep -q "\[party\] Alpha is in rootwound" "$LOGS/b.log" || fail "party presence: Bravo never learned Alpha's zone"
grep -q "bot picks shrine option 'Travel to Alpha (Rootwound Terrace)'" "$LOGS/b.log" || fail "travel to ally"
grep -q "\[zone\] joined ally #" "$LOGS/b.log" || fail "travel to ally did not land next to Alpha"
no_errors "$LOGS/a.log" && no_errors "$LOGS/b.log" || fail "errors in client logs"

echo "== social (emotes, chat bubbles, profiles, inspect)"
"$GODOT" --headless --path godot --quit-after 3000 -- --connect="$URL" --world=social --name=Alpha --bot --zone=hub --route= --social-test --profile=social-a >"$LOGS/sa.log" 2>&1 &
A=$!
sleep 1
"$GODOT" --headless --path godot --quit-after 3000 -- --connect="$URL" --world=social --name=Bravo --bot --zone=hub --route= --social-test --profile=social-b >"$LOGS/sb.log" 2>&1 &
B=$!
wait "$A" "$B"
for pair in "sa Bravo" "sb Alpha"; do
  set -- $pair
  grep -q "\[social\] emote from $2: " "$LOGS/$1.log" || fail "$1 never saw an emote from $2"
  grep -q "\[social\] chat bubble $2: hi! $2 here" "$LOGS/$1.log" || fail "$1 never saw $2's chat bubble"
  grep -q "\[social\] profile $2: Lv[0-9]* title='Newcomer' gear=[0-9]" "$LOGS/$1.log" || fail "$1 never got $2's profile (title)"
  grep -q "\[social\] inspect $2 combat=[0-9]* gear=" "$LOGS/$1.log" || fail "$1 could not inspect $2"
  grep -q "\[social\] self-test ok" "$LOGS/$1.log" || fail "social self-test in $1"
  no_errors "$LOGS/$1.log" || fail "errors in $1"
done

echo "== shared combat (rootwound)"
# Alpha is invulnerable so it is always up to revive Bravo (rootwound's stonehorn knocks
# bots into the thorn pit); hits on players are covered by Bravo and the kind stages.
"$GODOT" --headless --path godot --quit-after 4500 -- --connect="$URL" --world=fight --zone=rootwound --name=Alpha --bot --fight --hit-mul=9 --invulnerable --respawn=6 --profile=fight-a >"$LOGS/fa.log" 2>&1 &
A=$!
sleep 1
"$GODOT" --headless --path godot --quit-after 5000 -- --connect="$URL" --world=fight --zone=rootwound --name=Bravo --bot --fight --hit-mul=9 --down-after=14 --respawn=6 --profile=fight-b >"$LOGS/fb.log" 2>&1 &
B=$!
wait "$A" "$B"
AID=$(wid "$LOGS/fa.log"); BID=$(wid "$LOGS/fb.log")
grep -q "authority scaled enemies for 2 players" "$LOGS/fb.log" || fail "Bravo never got the 2-player enemy scaling"
# While both were present (max HPs scaled for 2 players: the values Bravo ever saw), every
# hit/kill the authority resolved must appear identically in Bravo's log, and vice versa.
# Rootwound is a mixed group (crawlers, a stonehorn, spitters, a moth).
MAXES=$(grep -oE "\[combat\] (hit|kill) e=.*auth=#$AID" "$LOGS/fb.log" | grep -oE "(/|max=)[0-9]+ " | grep -oE "[0-9]+" | sort -u | paste -sd'|')
pick() { grep -o "\[combat\] $2 e=.*auth=#$AID" "$1" | grep -E "(/|max=)($MAXES) " | sort -u; }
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

echo "== authority quits mid-fight"
# Rootwound is a level-5 mixed group: level-1 test bots hit harder (--hit-mul) and, where only
# the authority hand-over is under test, take no damage (bots get knocked into the thorn pit).
"$GODOT" --headless --path godot --quit-after 2500 -- --connect="$URL" --world=mig --zone=rootwound --name=Alpha --bot --fight --hit-mul=9 --invulnerable --respawn=12 --profile=mig-a >"$LOGS/ma.log" 2>&1 &
A=$!
sleep 1
"$GODOT" --headless --path godot --quit-after 5000 -- --connect="$URL" --world=mig --zone=rootwound --name=Bravo --bot --fight --hit-mul=9 --invulnerable --respawn=12 --profile=mig-b >"$LOGS/mb.log" 2>&1 &
B=$!
sleep 1  # Bravo must be older than Charlie (it inherits the zone)
"$GODOT" --headless --path godot --quit-after 5000 -- --connect="$URL" --world=mig --zone=rootwound --name=Charlie --bot --fight --hit-mul=9 --invulnerable --respawn=12 --profile=mig-c >"$LOGS/mc.log" 2>&1 &
C=$!
wait "$A" "$B" "$C"
BID=$(wid "$LOGS/mb.log")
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

echo "== authority changes zone mid-fight"
"$GODOT" --headless --path godot --quit-after 4500 -- --connect="$URL" --world=hop --zone=rootwound --name=Alpha --bot --fight --hit-mul=9 --invulnerable --zone-hop-after=12 --respawn=12 --profile=hop-a >"$LOGS/ha.log" 2>&1 &
A=$!
sleep 1
"$GODOT" --headless --path godot --quit-after 4500 -- --connect="$URL" --world=hop --zone=rootwound --name=Bravo --bot --fight --hit-mul=9 --invulnerable --respawn=12 --profile=hop-b >"$LOGS/hb.log" 2>&1 &
B=$!
sleep 1  # Bravo must be older than Charlie (it inherits the zone)
"$GODOT" --headless --path godot --quit-after 4500 -- --connect="$URL" --world=hop --zone=rootwound --name=Charlie --bot --fight --hit-mul=9 --invulnerable --respawn=12 --profile=hop-c >"$LOGS/hc.log" 2>&1 &
C=$!
wait "$A" "$B" "$C"
AID=$(wid "$LOGS/ha.log"); BID=$(wid "$LOGS/hb.log")
grep -q "test hook: leaving rootwound for hub mid-fight" "$LOGS/ha.log" || fail "Alpha never left mid-fight"
grep -q "entered hub from rootwound" "$LOGS/ha.log" || fail "Alpha did not arrive in the hub"
grep -q "zone welcome: zone=hub authority=$AID" "$LOGS/ha.log" || fail "Alpha should simulate the empty hub"
grep -q "player left the zone: Alpha#$AID -> " "$LOGS/hb.log" || fail "Bravo did not see Alpha change zone"
grep -q "took over authority: replaying" "$LOGS/hb.log" || fail "Bravo did not take over the zone"
grep -q "\[combat\] kill e=.*auth=#$BID" "$LOGS/hc.log" || fail "no kill under the zone's new authority"
grep -q "authority scaled enemies for 2 players" "$LOGS/hc.log" || fail "no re-scaling after the authority moved on"
grep -q "\[party\] Alpha is in hub" "$LOGS/hc.log" || fail "party roster did not follow Alpha"
grep -o "\[combat\] kill e=.*auth=#$BID" "$LOGS/hb.log" | sort -u >"$LOGS/hb.kills"
grep -o "\[combat\] kill e=.*auth=#$BID" "$LOGS/hc.log" | sort -u >"$LOGS/hc.kills"
[ -z "$(comm -13 "$LOGS/hb.kills" "$LOGS/hc.kills")" ] || fail "Charlie saw kills the zone's authority never made"
for l in ha hb hc; do
  kills_consistent "$LOGS/$l.log" || fail "kill numbering in $l"
  no_errors "$LOGS/$l.log" || fail "errors in $l"
done

echo "== skills (co-op)"
# Alpha is trained to combat level 9; both fight in mossgate_walk. Bravo must see Alpha's
# combat level, and kill XP must land in each player's own weapon skill (also for kills the
# other one made while they were fighting nearby: assist / shared).
"$GODOT" --headless --path godot --quit-after 3600 -- --connect="$URL" --world=skills --zone=mossgate_walk --name=Alpha --bot --fight --hit-mul=6 --invulnerable --respawn=8 --skill-xp=thornblade:6000,barkhide:6000,emberlore:6000 --profile=skills-a >"$LOGS/ska.log" 2>&1 &
A=$!
sleep 1
"$GODOT" --headless --path godot --quit-after 3600 -- --connect="$URL" --world=skills --zone=mossgate_walk --name=Bravo --bot --fight --hit-mul=6 --invulnerable --respawn=8 --profile=skills-b >"$LOGS/skb.log" 2>&1 &
B=$!
wait "$A" "$B"
ACOMBAT=$(grep -oE "\[skills\] session: combat [0-9]+" "$LOGS/ska.log" | head -1 | grep -oE "[0-9]+$")
[ "${ACOMBAT:-1}" -ge 5 ] || fail "Alpha's test skills did not raise combat level ($ACOMBAT)"
grep -qE "\[skills\] ally Alpha combat $ACOMBAT total [0-9]+" "$LOGS/skb.log" || fail "Bravo did not see Alpha's combat level $ACOMBAT"
grep -qE "\[skills\] ally Bravo combat 1 total 24" "$LOGS/ska.log" || fail "Alpha did not see Bravo's combat/total level"
grep -qE "\[skills\] kill xp=[0-9]+ lvl=[0-9]+ \((assist|shared)\) -> .*thornblade\+" "$LOGS/skb.log" || fail "no shared kill XP in Bravo's weapon skill"
grep -qE "\[skills\] kill xp=" "$LOGS/ska.log" || fail "Alpha got no kill XP"
no_errors "$LOGS/ska.log" && no_errors "$LOGS/skb.log" || fail "errors in the co-op skills run"
echo "   Alpha combat $ACOMBAT; Bravo kill splits: own $(grep -c "(own) ->" "$LOGS/skb.log"), assist $(grep -c "(assist) ->" "$LOGS/skb.log"), shared $(grep -c "(shared) ->" "$LOGS/skb.log")"

echo "== professions (solo: mine, forage, fish, scrounge; cook, brew, smelt; eat, coat, learn, throw)"
# Fixed frame step: the self-test waits on game-time timers, so without it the frame budget
# depends on how fast the machine renders headless frames.
"$GODOT" --headless --fixed-fps 60 --path godot --quit-after 2400 -- --solo --zone=hub --prof-test --skill-xp=foraging:7000 --profile=smoke-prof >"$LOGS/prof.log" 2>&1
grep -q "\[prof\] self-test ok" "$LOGS/prof.log" || fail "professions self-test did not finish"
grep -q "\[prof\] zone hub: 5 nodes, stations \[kitchen, still, campfire\]" "$LOGS/prof.log" || fail "hub nodes / stations not built"
for k in delving foraging angling scrounging; do
  grep -qE "\[prof\] harvest hub/node[0-9]+ .* xp=$k\+[0-9]+" "$LOGS/prof.log" || fail "no $k harvest"
  grep -qE "\[skills\] xp .*$k\+[0-9]+" "$LOGS/prof.log" || fail "no $k XP"
done
for k in hearthcraft stillwork; do
  grep -qE "\[prof\] crafted [a-z_]+ x[0-9]+ .* xp=$k\+[0-9]+" "$LOGS/prof.log" || fail "no $k craft"
done
grep -qE "\[skills\] xp .*anvilwork\+[0-9]+" "$LOGS/prof.log" || fail "smelting gave no Anvilwork XP"
grep -q "\[prof\] focus hit: Perfect" "$LOGS/prof.log" || fail "the focus hit was not perfect"
grep -qE "\[prof\] crafted cook_grilled_mudskip x1 fine=1" "$LOGS/prof.log" || fail "no fine batch from the focus hit"
grep -q "\[prof\] ate Grilled Mudskip" "$LOGS/prof.log" || fail "could not eat a meal"
grep -q "\[prof\] coated the weapon" "$LOGS/prof.log" || fail "no coating"
grep -q "\[prof\] learned recipe" "$LOGS/prof.log" || fail "recipe note not learned"
grep -q "\[prof\] threw Spore Bomb" "$LOGS/prof.log" || fail "no bomb thrown"
grep -q "\[prof\] hook gathered" "$LOGS/prof.log" && grep -q "\[prof\] hook crafted" "$LOGS/prof.log" && grep -q "\[prof\] hook caught" "$LOGS/prof.log" || fail "quest hooks not called"
no_errors "$LOGS/prof.log" || fail "errors in the professions run"
echo "   $(grep -c "\[prof\] harvest " "$LOGS/prof.log") harvests, $(grep -c "\[prof\] crafted " "$LOGS/prof.log") crafts"

echo "== professions (co-op: two players work the same node; a camp-fire feast feeds both)"
"$GODOT" --headless --path godot --quit-after 3000 -- --connect="$URL" --world=prof --zone=hub --name=Alpha --prof-test=coop --prof-feast --skill-xp=hearthcraft:7000 --profile=prof-a >"$LOGS/pra.log" 2>&1 &
A=$!
sleep 1
"$GODOT" --headless --path godot --quit-after 3000 -- --connect="$URL" --world=prof --zone=hub --name=Bravo --prof-test=coop --profile=prof-b >"$LOGS/prb.log" 2>&1 &
B=$!
wait "$A" "$B"
grep -qE "\[prof\] harvest hub/node0 " "$LOGS/pra.log" || fail "Alpha did not harvest the pool"
grep -qE "\[prof\] harvest hub/node0 " "$LOGS/prb.log" || fail "Bravo did not harvest the same pool (per-player copies)"
grep -q "\[prof\] Alpha gathering at hub/node0 active=true" "$LOGS/prb.log" || fail "Bravo did not see Alpha gathering"
grep -q "\[prof\] Bravo gathered" "$LOGS/pra.log" || fail "Alpha did not see Bravo's loot pop"
grep -q "\[prof\] cooked feast Camp Stew for 1 allies nearby" "$LOGS/pra.log" || fail "Alpha's feast had nobody to serve"
grep -q "\[prof\] ate Camp Stew from Alpha" "$LOGS/prb.log" || fail "the feast did not feed Bravo"
no_errors "$LOGS/pra.log" && no_errors "$LOGS/prb.log" || fail "errors in the co-op professions run"

echo "== shared gate (mossgate_walk)"
"$GODOT" --headless --path godot --quit-after 3000 -- --connect="$URL" --world=gate --zone=mossgate_walk --name=Alpha --bot --route= --pull-levers-after=5 --profile=gate-a >"$LOGS/ga.log" 2>&1 &
A=$!
sleep 1
"$GODOT" --headless --path godot --quit-after 3000 -- --connect="$URL" --world=gate --zone=mossgate_walk --name=Bravo --bot --route= --profile=gate-b >"$LOGS/gb.log" 2>&1 &
B=$!
sleep 9
"$GODOT" --headless --path godot --quit-after 800 -- --connect="$URL" --world=gate --zone=mossgate_walk --name=Charlie --bot --route= --profile=gate-c >"$LOGS/gc.log" 2>&1 &
C=$!
wait "$A" "$B" "$C"
grep -qE "test hook: pulled mossgate_walk/lever|lever pulled: mossgate_walk/lever" "$LOGS/ga.log" || fail "Alpha did not pull the lever"
grep -q "gate opened: mossgate_walk/gate" "$LOGS/ga.log" || fail "Alpha's gate did not open"
grep -q "shared prop mossgate_walk/lever.* opened by the party" "$LOGS/gb.log" || fail "Bravo never got the lever"
grep -q "gate opened: mossgate_walk/gate" "$LOGS/gb.log" || fail "Bravo's gate did not open"
grep -q "zone welcome: zone=mossgate_walk .* props=[1-9]" "$LOGS/gc.log" || fail "late joiner got no prop state"
grep -q "gate opened: mossgate_walk/gate" "$LOGS/gc.log" || fail "late joiner's gate is closed"
for l in ga gb gc; do no_errors "$LOGS/$l.log" || fail "errors in $l"; done

echo "== enemy roster (solo, each kind)"
for k in shellgrub gloam_moth bloomspitter stonehorn driplurk anvilback slagworm cinderpot sparkmite; do
  "$GODOT" --headless --path godot --quit-after 3600 -- --solo --bot --fight --zone=rootwound --enemies=$k --hit-mul=9 --respawn=12 --profile=kind-$k >"$LOGS/kind-$k.log" 2>&1
  grep -q "\[combat\] kill e=.* k=$k " "$LOGS/kind-$k.log" || fail "solo bot killed no $k"
  no_errors "$LOGS/kind-$k.log" || fail "errors fighting $k"
  echo "   $k: $(grep -c "\[combat\] kill e=" "$LOGS/kind-$k.log") kill(s), hurt $(grep -c "hurt by e=" "$LOGS/kind-$k.log")x"
done
"$GODOT" --headless --path godot --quit-after 3600 -- --solo --bot --fight --zone=rootwound --all-elite --hit-mul=9 --respawn=12 --profile=kind-elite >"$LOGS/elite.log" 2>&1
grep -q "\[enemies\] elite e=.* Shielded" "$LOGS/elite.log" || fail "no shielded elite"
grep -q "\[combat\] kill e=" "$LOGS/elite.log" || fail "no elite kill"
no_errors "$LOGS/elite.log" || fail "errors with elites"

echo "== boss (solo)"
"$GODOT" --headless --path godot --quit-after 9000 -- --solo --bot --fight --zone=shardcrown_arena --hit-mul=260 --invulnerable --profile=boss-solo >"$LOGS/boss-solo.log" 2>&1
for want in "\[boss\] intro 1" "\[boss\] arena gate sealed" "\[boss\] phase 2" "\[boss\] phase 3" "\[boss\] victory over colossus e=[0-9]* first=" "\[boss\] arena gate opened"; do
  grep -q -- "$want" "$LOGS/boss-solo.log" || fail "solo boss: missing '$want'"
done
no_errors "$LOGS/boss-solo.log" || fail "errors in the solo boss fight"

echo "== boss (co-op: late joiner, authority quits mid-fight)"
# (Combo finishers made the party hit harder: --hit-mul keeps the fight longer than Alpha stays.)
"$GODOT" --headless --path godot --quit-after 4400 -- --connect="$URL" --world=boss --zone=shardcrown_arena --name=Alpha --bot --fight --hit-mul=45 --invulnerable --profile=boss-a >"$LOGS/bossa.log" 2>&1 &
A=$!
sleep 1
"$GODOT" --headless --path godot --quit-after 16000 -- --connect="$URL" --world=boss --zone=shardcrown_arena --name=Bravo --bot --fight --hit-mul=45 --invulnerable --profile=boss-b >"$LOGS/bossb.log" 2>&1 &
B=$!
sleep 12
"$GODOT" --headless --path godot --quit-after 14000 -- --connect="$URL" --world=boss --zone=shardcrown_arena --name=Charlie --bot --fight --hit-mul=45 --invulnerable --profile=boss-c >"$LOGS/bossc.log" 2>&1 &
C=$!
wait "$A" "$B" "$C"
AID=$(wid "$LOGS/bossa.log"); BID=$(wid "$LOGS/bossb.log")
grep -q "\[boss\] intro 1" "$LOGS/bossa.log" || fail "boss never woke for Alpha"
grep -q "\[boss\] intro 1" "$LOGS/bossb.log" || fail "Bravo did not see the intro"
grep -qE "\[boss\] fight state e=[0-9]+ phase=[1-3] hp=[0-9]+/[0-9]+ auth=other" "$LOGS/bossc.log" || fail "late joiner did not get the fight state"
grep -q "zone welcome: zone=shardcrown_arena .* props=[1-9]" "$LOGS/bossc.log" || fail "late joiner got no gate state"
grep -q "\[boss\] arena gate sealed" "$LOGS/bossc.log" || fail "late joiner's arena gate is open"
grep -q "took over authority: replaying" "$LOGS/bossb.log" || fail "Bravo did not take over the boss fight"
for l in bossb bossc; do
  grep -q "\[boss\] victory over colossus" "$LOGS/$l.log" || fail "no victory in $l"
  grep -q "\[boss\] arena gate opened" "$LOGS/$l.log" || fail "gate stayed sealed in $l"
done
grep -q "\[combat\] kill e=[0-9]* n=1 .*k=colossus auth=#$BID" "$LOGS/bossc.log" || fail "the boss kill was not made by the new authority"
# Phase changes Charlie saw (after joining) are exactly the last ones Bravo saw, in order.
grep -o "\[boss\] phase [0-9]" "$LOGS/bossb.log" >"$LOGS/bossb.phases"
grep -o "\[boss\] phase [0-9]" "$LOGS/bossc.log" >"$LOGS/bossc.phases"
echo "   phases: Bravo=[$(paste -sd' ' "$LOGS/bossb.phases" | sed 's/\[boss\] phase //g')] Charlie=[$(paste -sd' ' "$LOGS/bossc.phases" | sed 's/\[boss\] phase //g')]"
grep -q "phase 3" "$LOGS/bossb.phases" || fail "Bravo never saw phase 3"
[ "$(grep -c . "$LOGS/bossc.phases")" -ge 1 ] || fail "Charlie saw no phase change"
[ "$(tail -n "$(grep -c . "$LOGS/bossc.phases")" "$LOGS/bossb.phases")" = "$(cat "$LOGS/bossc.phases")" ] || fail "phase changes differ between Bravo and Charlie"
for l in bossa bossb bossc; do
  kills_consistent "$LOGS/$l.log" || fail "kill numbering in $l"
  no_errors "$LOGS/$l.log" || fail "errors in $l"
done

echo "== abilities (co-op: party buff, shell, party heal)"
"$GODOT" --headless --path godot --quit-after 1800 -- --connect="$URL" --world=kit --zone=hub --name=Alpha --bot --kit-bot --kindle-full --bar=lantern_pulse,quickening_chime --profile=kit-a >"$LOGS/ka.log" 2>&1 &
A=$!
sleep 1
"$GODOT" --headless --path godot --quit-after 1500 -- --connect="$URL" --world=kit --zone=hub --name=Bravo --bot --kit-bot --kindle-full --bar=barkward --hurt-self=6 --profile=kit-b >"$LOGS/kb.log" 2>&1 &
B=$!
wait "$A" "$B"
AID=$(wid "$LOGS/ka.log"); BID=$(wid "$LOGS/kb.log")
grep -q "\[ability\] remote cast by #$AID Alpha: Quickening Chime" "$LOGS/kb.log" || fail "Bravo did not see Alpha's chime"
grep -q "\[effect\] me +haste from #$AID" "$LOGS/kb.log" || fail "Alpha's party haste did not reach Bravo"
grep -q "\[effect\] remote Bravo#$BID +shielded" "$LOGS/ka.log" || fail "Alpha did not see Bravo's shell"
grep -q "\[ability\] remote cast by #$AID Alpha: Lantern Pulse" "$LOGS/kb.log" || fail "Bravo did not see Alpha's pulse"
grep -qE "\[ability\] healed by #$AID Alpha \+[1-9]" "$LOGS/kb.log" || fail "the party heal did not land on Bravo"
grep -qE "\[ability\] #$BID healed \+[1-9][0-9]* by me" "$LOGS/ka.log" || fail "Alpha did not see its heal land"
for l in ka kb; do no_errors "$LOGS/$l.log" || fail "errors in $l"; done
echo "== world: every exit of every zone"
"$GODOT" --headless --path godot --quit-after 40000 -- --solo --bot --route= --invulnerable --exit-tour --profile=smoke-exits >"$LOGS/exits.log" 2>&1
grep -q "\[tour\] exits ok: [0-9]* links walked, \([0-9]*\) zones reached, \1 zones in the world" "$LOGS/exits.log" || fail "exit walk-through incomplete"
[ "$(grep -c "\[tour\] .* ok$" "$LOGS/exits.log")" -ge 40 ] || fail "fewer exit links than expected"
no_errors "$LOGS/exits.log" || fail "errors walking the exits"
echo "   $(grep -o "exits ok: .*" "$LOGS/exits.log")"

echo "== waypoints (light, fast travel, unlock persisted)"
"$GODOT" --headless --path godot --quit-after 3000 -- --solo --bot --route= --invulnerable --zone=cinder_gate --waypoint-tour=hub,cinder_gate --profile=smoke-wp >"$LOGS/wp1.log" 2>&1
grep -q "\[zone\] waypoint unlocked: cinder_gate" "$LOGS/wp1.log" || fail "waypoint not lit"
grep -q "\[zone\] waypoint travel -> hub" "$LOGS/wp1.log" || fail "no fast travel to the hub"
grep -q "entered hub from cinder_gate" "$LOGS/wp1.log" || fail "fast travel did not arrive in the hub"
grep -q "entered cinder_gate from hub" "$LOGS/wp1.log" || fail "fast travel back did not arrive"
"$GODOT" --headless --path godot --quit-after 2000 -- --solo --bot --route= --invulnerable --zone=hub --waypoint-tour=cinder_gate --profile=smoke-wp >"$LOGS/wp2.log" 2>&1
grep -q "travel to cinder_gate (lit=true)" "$LOGS/wp2.log" || fail "lit waypoint not remembered by the character"
grep -q "entered cinder_gate from hub" "$LOGS/wp2.log" || fail "second-session fast travel"
for l in wp1 wp2; do no_errors "$LOGS/$l.log" || fail "errors in $l"; done

echo "== zone memory (two clients: kills persist across leave/re-enter, a rest revives)"
# Bravo waits in the hub (keeping the world alive). Alpha clears part of rootwound and leaves
# the world; rootwound is now empty. Bravo walks in: it simulates the zone from Alpha's last
# snapshot (the dead stay dead), then rests: the fallen come back.
"$GODOT" --headless --path godot --quit-after 16000 -- --connect="$URL" --world=memory --zone=hub --name=Bravo --bot --route= --invulnerable --enter-zone-after=40:rootwound --rest-after=55 --profile=mem-b >"$LOGS/memb.log" 2>&1 &
B=$!
sleep 2
"$GODOT" --headless --path godot --quit-after 4000 -- --connect="$URL" --world=memory --zone=rootwound --name=Alpha --bot --fight --hit-mul=24 --invulnerable --profile=mem-a >"$LOGS/mema.log" 2>&1 &
A=$!
wait "$A" "$B"
BID=$(wid "$LOGS/memb.log")
grep -q "\[combat\] kill e=" "$LOGS/mema.log" || fail "Alpha killed nothing in rootwound"
grep -q "zone welcome: zone=rootwound authority=$BID present=\[\]" "$LOGS/memb.log" || fail "Bravo is not the authority of the empty zone"
grep -qE "\[zone\] memory: [0-9]+ enemies, [1-9][0-9]* still down" "$LOGS/memb.log" || fail "the dead did not stay dead for the next authority"
grep -q "\[zone\] rested: the world's enemies return" "$LOGS/memb.log" || fail "Bravo did not rest"
grep -qE "\[zone\] [1-9][0-9]* fallen enemies return in rootwound" "$LOGS/memb.log" || fail "the rest did not bring rootwound's dead back"
for l in mema memb; do no_errors "$LOGS/$l.log" || fail "errors in $l"; done
echo "   $(grep -oE "memory: [0-9]+ enemies, [0-9]+ still down \(empty [0-9]+s\)" "$LOGS/memb.log" | head -1)"

echo "== second boss (solo)"
"$GODOT" --headless --path godot --quit-after 12000 -- --solo --bot --fight --zone=wraith_arena --hit-mul=260 --invulnerable --profile=boss2-solo >"$LOGS/boss2-solo.log" 2>&1
for want in "\[boss\] intro 1 e=[0-9]* (Kilnwraith)" "\[boss\] arena gate sealed" "\[boss\] phase 2" "\[boss\] phase 3" "\[boss\] victory over kilnwraith e=[0-9]* first=" "\[boss\] arena gate opened" "music -> Some(Boss2)"; do
  grep -q -- "$want" "$LOGS/boss2-solo.log" || fail "solo Kilnwraith: missing '$want'"
done
no_errors "$LOGS/boss2-solo.log" || fail "errors in the solo Kilnwraith fight"

echo "== second boss (co-op: late joiner, authority quits mid-fight)"
"$GODOT" --headless --path godot --quit-after 4400 -- --connect="$URL" --world=boss2 --zone=wraith_arena --name=Alpha --bot --fight --hit-mul=78 --invulnerable --profile=boss2-a >"$LOGS/boss2a.log" 2>&1 &
A=$!
sleep 1
"$GODOT" --headless --path godot --quit-after 16000 -- --connect="$URL" --world=boss2 --zone=wraith_arena --name=Bravo --bot --fight --hit-mul=78 --invulnerable --profile=boss2-b >"$LOGS/boss2b.log" 2>&1 &
B=$!
sleep 12
"$GODOT" --headless --path godot --quit-after 14000 -- --connect="$URL" --world=boss2 --zone=wraith_arena --name=Charlie --bot --fight --hit-mul=78 --invulnerable --profile=boss2-c >"$LOGS/boss2c.log" 2>&1 &
C=$!
wait "$A" "$B" "$C"
BID=$(wid "$LOGS/boss2b.log")
grep -q "\[boss\] intro 1" "$LOGS/boss2a.log" || fail "Kilnwraith never woke for Alpha"
grep -q "\[boss\] intro 1" "$LOGS/boss2b.log" || fail "Bravo did not see the Kilnwraith intro"
grep -qE "\[boss\] fight state e=[0-9]+ phase=[1-3] hp=[0-9]+/[0-9]+ auth=other" "$LOGS/boss2c.log" || fail "late joiner did not get the Kilnwraith fight state"
grep -q "\[boss\] arena gate sealed" "$LOGS/boss2c.log" || fail "late joiner's kiln gate is open"
grep -q "took over authority: replaying" "$LOGS/boss2b.log" || fail "Bravo did not take over the Kilnwraith fight"
for l in boss2b boss2c; do
  grep -q "\[boss\] victory over kilnwraith" "$LOGS/$l.log" || fail "no Kilnwraith victory in $l"
  grep -q "\[boss\] arena gate opened" "$LOGS/$l.log" || fail "kiln gate stayed sealed in $l"
done
grep -q "\[combat\] kill e=[0-9]* n=1 .*k=kilnwraith auth=#$BID" "$LOGS/boss2c.log" || fail "the Kilnwraith kill was not made by the new authority"
grep -o "\[boss\] phase [0-9]" "$LOGS/boss2b.log" >"$LOGS/boss2b.phases"
grep -o "\[boss\] phase [0-9]" "$LOGS/boss2c.log" >"$LOGS/boss2c.phases"
grep -q "phase 3" "$LOGS/boss2b.phases" || fail "Bravo never saw the Kilnwraith's phase 3"
[ "$(grep -c . "$LOGS/boss2c.phases")" -ge 1 ] || fail "Charlie saw no Kilnwraith phase change"
[ "$(tail -n "$(grep -c . "$LOGS/boss2c.phases")" "$LOGS/boss2b.phases")" = "$(cat "$LOGS/boss2c.phases")" ] || fail "Kilnwraith phase changes differ"
for l in boss2a boss2b boss2c; do
  kills_consistent "$LOGS/$l.log" || fail "kill numbering in $l"
  no_errors "$LOGS/$l.log" || fail "errors in $l"
done

echo "== quests: opening (tutorial through dialogue)"
# A new character: Wick's dialogue, the tutorial's jumps / dashes / slashes (the fight bot's),
# breaking a pot, the Mossgate shellgrubs, the Skills tab, meeting the station keepers through
# their stations, resting, until the main story starts.
"$GODOT" --headless --path godot --quit-after 40000 -- --solo --bot --fight --quest-bot --zone=hub --enemies=shellgrub --hit-mul=3 --respawn=8 --profile=smoke-qbot >"$LOGS/quest-open.log" 2>&1
for want in "\[quest\] bootstrap: new character -> active=\[first_light\]" "\[dialogue\] end wick_intro (finished)" \
    "\[quest\] complete first_light" "\[quest\] complete moss_and_teeth" "\[quest\] complete kindred_flames" \
    "\[ui\] station opened: Pell's Wares" "\[quest\] started the_dimming" "\[quest-test\] opening done"; do
  grep -q -- "$want" "$LOGS/quest-open.log" || { grep -E "quest" "$LOGS/quest-open.log" | tail -15; fail "quest opening: missing '$want'"; }
done
no_errors "$LOGS/quest-open.log" || fail "errors in the quest opening"

echo "== quests: main chain (fast-forwarded objectives, real travel and dialogue)"
"$GODOT" --headless --path godot --quit-after 200000 -- --solo --quest-ff --zone=hub --invulnerable --profile=smoke-qff >"$LOGS/quest-ff.log" 2>&1
grep -q "\[quest-test\] main chain done" "$LOGS/quest-ff.log" || { grep -E "quest-test" "$LOGS/quest-ff.log" | tail -10; fail "main chain did not finish"; }
[ "$(grep -c "\[quest\] complete " "$LOGS/quest-ff.log")" -ge 14 ] || fail "main chain: too few quests completed"
grep -q "\[quest\] main chain complete" "$LOGS/quest-ff.log" || fail "the last main quest did not report the end"
no_errors "$LOGS/quest-ff.log" || fail "errors in the main chain run"
echo "   $(grep -c "\[dialogue\] end" "$LOGS/quest-ff.log") dialogues"

echo "== quests: co-op (shared kills count for both, hand-ins are individual)"
QC="--connect=$URL --world=quests --zone=rootwound --enemies=shellgrub --respawn=10 --invulnerable --quest-start=grub_cull,jorys_pack"
# shellcheck disable=SC2086
"$GODOT" --headless --path godot --quit-after 4000 -- $QC --name=Ann --profile=smoke-qa --bot --fight --hit-mul=3 --quest-give=961:2 --quest-talk=jory@20 >"$LOGS/quest-a.log" 2>&1 &
A=$!
sleep 2
# shellcheck disable=SC2086
"$GODOT" --headless --path godot --quit-after 3800 -- $QC --name=Bea --profile=smoke-qb >"$LOGS/quest-b.log" 2>&1 &
B=$!
wait "$A" "$B"
grep -qE "\[quest\] progress grub_cull #0 [2-8]/8" "$LOGS/quest-b.log" || fail "Bea's kill objective did not count Ann's kills"
grep -q "\[combat\] kill e=.* by=#$(wid "$LOGS/quest-b.log") " "$LOGS/quest-b.log" && fail "Bea was not supposed to fight"
grep -q "\[quest\] delivered 961x2 to jory" "$LOGS/quest-a.log" || fail "Ann's hand-in to Jory"
grep -q "\[quest\] complete jorys_pack" "$LOGS/quest-a.log" || fail "Ann's hand-in quest did not complete"
grep -qE "\[quest\] (progress|complete) jorys_pack" "$LOGS/quest-b.log" && fail "Ann's hand-in advanced Bea's quest"
grep -q "\[quest\] #[0-9]* is talking" "$LOGS/quest-b.log" || fail "Bea did not see Ann talking"
for l in quest-a quest-b; do no_errors "$LOGS/$l.log" || fail "errors in $l"; done

echo "OK (logs in $LOGS)"
