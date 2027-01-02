#!/usr/bin/env bash
# Headless end-to-end smoke tests, as independent named stages.
#
#   scripts/smoke.sh                  # the full suite (every stage), in parallel
#   scripts/smoke.sh core             # the fast subset CI runs on every push
#   scripts/smoke.sh solo boss-coop   # just these stages (names or groups, any mix)
#   scripts/smoke.sh --list           # stages, groups and what each covers
#
# Options: -jN or --jobs=N (parallel stages; default SMOKE_JOBS or 3), --no-build (use the existing
# target/debug build), --exported=<game binary> (run against an exported build instead of
# `godot --path godot`; implies --no-build; the server is $SMOKE_SERVER or target/*/coop-server),
# --keep (keep the logs of passing stages), --timeout-mul=F (scale every stage's timeout),
# --shard=I/N (run every N-th selected stage, from the I-th: splits a suite over runners).
# SMOKE_LOGS=<dir> puts the logs there instead of a temporary directory.
#
# Every stage gets its own log directory, user-data directory (XDG_DATA/CONFIG/CACHE_HOME) and,
# when it needs one, its own relay server on its own port (from a random base, or SMOKE_PORT),
# so stages share nothing with each other or with other runs on the machine. Each stage runs in
# its own process group with a timeout; cleanup only ever signals the process groups this
# script started (never processes by name). A failing stage prints why and the tail of its logs.
#
# Since the skills rebalance enemies have 3x the HP and the bosses ~13x: the --hit-mul values of
# the fight stages were scaled by the same factors to keep their fight lengths. Regular enemies
# stay dead until someone rests; fight stages that need repeated kills pass --respawn.
set -uo pipefail

ROOT="${SMOKE_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$ROOT" || exit 1
GODOT="${GODOT:-godot}"
JOBS="${SMOKE_JOBS:-3}"
BUILD=1
EXPORTED=""
KEEP=0
SHARD=""
TMUL="${SMOKE_TIMEOUT_MUL:-1}"
WANT=()

# ---------------------------------------------------------------------------------------------
# Stage table: name | timeout (s) | groups | description
# ---------------------------------------------------------------------------------------------
STAGES="
solo|120|core export|solo fight bot in a tiled zone: extension loads, audio self-test, kills
creator|60|core|character creator cycles every part and colour
frontend|240|core|title -> new character -> solo -> pause -> settings (rebind) -> title -> delete
play|180|core|real input events (input script): title -> character -> solo -> move/jump/slash/dash -> menus
ui-audit|600|core|every solo screen (front end, menus, stations, map, pause, HUD busy with boss + event + party of 8) with key and pad prompts, at UI scale 125 % and 150 %, with larger and largest text, the plain typeface and high contrast: no text clipped, offscreen or overlapping (layout check)
pad|120|core|gamepad only: title -> solo, Wick's dialogue (A next, B leave), Start pause, B back, LB menu
rpg|360|core|RPG layer self-test (loot, equipment, inventory, saves)
econ|360|core|merchant, forge, stash, bounties, compendium, save/reload
bag-keys|180|core|three hundred stacks in the bag and as many in the stash, with real keys and the mouse: filter and orders both ways, Home, End and page steps, Destroy asks first, the wheel, taken from the stash; the choice is kept; nothing is lost
bag-pad|120|core|the same pages with the gamepad alone: filter, orders, page steps, stored and, newest first, taken back
bag-many|120||five thousand stacks each: bag and stash open, scroll, sort, store, pick up and save, how long each takes; an older save's stack that waited for room arrives
bounty-board|240||the notice board with real keys: hunts only for foes of places this character has been (a new one, one after the first road, one who has seen everything); online two characters with different boards
kit|150|core|abilities solo: bar, casts, ability hits, statuses, Hearthmend, class special
skills|150|core|skills solo: running/jumping/fighting train skills, level-up, tree node
migrate|60|core|a version-4 save loads converted into skills
saves|90|core|a torn character save loads its backup; a newer-version account file is never overwritten
prof-migrate|60|core|a pre-professions v5 save loads with the new skills at 1 and its relic slots
prof|240|core|professions solo: mine, forage, fish, scrounge; cook, brew, smelt; eat, coat, learn, throw; a fishing check cut by a hit, then quit (no leak)
charts|120|core|treasure charts solo: a plain one, a torn one and a hunt over three places are dug up, guards come and fall, every cache pays once
charts-quest|120|core|Tamsin's quest played through: the first chart from her, the dig, back to her, four scraps, a second chart
charts-input|120|core|a chart with real keys: a spade in the wrong place, the right one, the cache, the page in the character menu; and with the gamepad alone: scraps pieced together, folded, taken in hand
charts-left|120|core|a cache and a restart: dug up but not opened, it is there to dig again and pays once; the loot of a share left lying comes along once, by travel or when the game is closed; the same chart dug again pays nothing
lamps-solo|150||lamps of one's own alone: all six reasons put right, a lamp built and dressed at each post, paid once; they burn after the game was closed
lamps-coop|240||two mend dead posts together and share a lamp; whoever comes late finds it, warms their hands once a day; it burns after the server was killed
lamps-quest|120||Wick's quest played through: the loose page, the lamp in Mossgate Walk put right and built, back to him
lamps-eight|90||eight lamps lit in one zone, twice as many as there can be, in three regions, with a fight going on: nothing breaks
lamps-input|120||a lamp of one's own with real keys (words typed), with a gamepad alone and with the mouse: post, strip, menu, map; read aloud; the layout
charts-coop|150||a friend sees the chart one unfolds, digs along and has a whole share
charts-late|150||a friend who comes into the zone when the owner has had their share and holds the next chart of the hunt still finds the cache open
charts-hands|180||a chart given in a trade and one put in the friends' chest are followed by who got them: theirs, one share, and nothing left with who gave them
charts-lost|180||the server dies while the guards of a dig are up: it goes on in the game and the cache lies open; and after both are started again the same chart is dug anew, and pays once
prof-coop|150||professions co-op: two players work the same node; a camp-fire feast feeds both
zones|120||route bot walks hub -> rootwound -> hub
multiplayer|420|core|two clients: drop-in, zone changes, party, travel to ally, one leaves, shared XP
ally-late|180|core|travel to an ally who entered the zone just before and says where they stand only later
talk-quit|240|core|somebody leaves in the middle of a talk; whoever saw it changes zones after
social|240||emotes, chat bubbles, profiles, inspect between two clients
combat|300|core|shared combat: two bots agree on every hit and kill; downed + revived
revive-far|180|core|a player whose last shrine is in another zone goes down beside a friend: revived, they get up where they lay; bled out, and dead alone, they get up at that shrine
gone-fight|300|core|four bots; whoever was there first quits in the middle of the fight, one is killed, one freezes: the last one fights on without a jump, a pause or a kill seen twice
two-zones|300||two fights at once in two zones of one world; one of the first four walks into the hub mid-fight: nobody else notices, and nobody sees the other fight
skills-coop|300||shared kill XP in each player's weapon skill; combat/total level seen
gate|240||shared lever/gate, late joiner gets the prop state
kind-shellgrub|120||solo bot fights shellgrubs
kind-gloam_moth|120||solo bot fights gloam moths
kind-bloomspitter|120||solo bot fights bloomspitters
kind-stonehorn|120||solo bot fights stonehorns
kind-driplurk|120||solo bot fights driplurks
kind-anvilback|120||solo bot fights anvilbacks
kind-slagworm|120||solo bot fights slagworms
kind-cinderpot|120||solo bot fights cinderpots
kind-sparkmite|120||solo bot fights sparkmites
elite|120||every spawn elite; shielded elite seen and killed
elite-session|240||which foes roll elite: another set in another session, the same with the same seed, others after a rest, none in the first zone; online a second player, a late joiner, a rest and a return to the emptied zone all agree on the elites and their seed, whoever has left; a rest with nobody there brings another
boss|300|core|Lantern Colossus solo: intro, phases, victory, gate
boss-coop|420||Colossus co-op: a late joiner, whoever came first quits mid-fight, phases agree
kit-coop|300||party buff, shell and party heal seen by both clients
exits|900||every exit of every zone walked through
waypoints|180||light a waypoint, fast travel, persisted unlock
conveyor|60||a conveyor belt carries a player standing still on it
world-page|240|core|the World page: a player who left is listed with when they were last here, also after the server restarted; from the pause menu and the Party window with real keys; a --no-store server says it keeps nothing; a world locked by its maker: no or a wrong password leads back to the connect screen with the reason, typed right there it lets one in, the password in no log
version-mismatch|90||a relay one network version older, then one newer: the connect screen says who must update (no hang, no offline session)
join-fails|120|core|a server that can't be joined (refused, no address, silent, no such name) leads back to the connect screen with the address and world code kept: with keys Play solo instead, or the address put right and in; cancelled while connecting; the same with a gamepad; lost in play, a Reconnect that fails goes on solo
host-online|240|core|a world hosted from the menus and joined with its code, all with keys: the code copied, hidden and shown, another one asked for, the guest in the window; both leave; the same world again under a new code, with both fighting; neither code nor a tunnel's address in any log
join-code-fails|150|core|no code, an address in its place, a code nobody has, a full world, a dead online server: each says so on the page with the code still there, and solo is a way on
online-unset|60|core|without an online server nothing of hosting and codes is in the play menu, the settings or Help
remove-guest|240||the host removes a guest and changes the code: told why, no way back with the old code or their key, the friend who is in plays on, somebody else comes in with the new code; a closed world lets nobody new in
host-quits|240||the host stops hosting, hosts again and quits, then a host is killed: each time the guest reads that the world is closed and plays on alone; Join again; the developer command title closes it too
relayed|120||a guest who hides their address plays through the online server, and both see so
hide-address|150||hiding one's address is one choice for joining and another for hosting: with keys a guest ticks the box, is relayed, and then hosts without hiding, connected directly to a friend; with a gamepad a host ticks theirs, which covers a guest who hides nothing: relayed, told so, their own choice as it was; for one who finds that world full the box is ticked and locked, for this code only
hide-rejoin|300||settings from when it was one choice for both; the relayed guest loses the way with the online server, joins again with the same code from the pause menu, and is relayed again
hide-dusk|150||a guest who hides is told that the host's world is too dark for them, joins once more from that page all the same, and is relayed both times
lily-away|240||the online server goes in the middle of a game: who is connected directly plays on, the host is told, also by the open Party window; when it is back the old code works again
host-retry|150||the host's troubles: the world can't be saved, and is hosted without keeping it; the online server's key is wrong, is put right in the settings, and Try again brings the world online; more friends than before get a new code, and a closed world stays closed
code-many-worlds|120||a dedicated server with many worlds, joined by its code: the page asks which world, a password missing or wrong comes back to that field, and in
lily-hangs|90||an online server that takes connections and says nothing: the host plays, and quitting takes no time and crashes nothing
full-party|150||a guest is killed in a full party and gets back in at once; a stranger does not
reconnect|90|core|server unreachable -> clear message on the connect screen; server drops mid-session -> offline, pause menu Reconnect rejoins
panic-kept|180|core|the code of the game panics: over a message from the network that message is skipped and the game goes on; in a tick the session ends saved, with a sentence on the connect screen, solo too
memory|420||zone memory across leave/re-enter with two clients; a rest revives
rest-rule|180||a cleared zone stays cleared: well past the old 150 s timer, after leaving and coming back, after dying; the quest that wants more says to rest; a rest brings everyone back
where-to|180|core|where one chooses the way, with real keys, then with the gamepad in the largest letters: the map, the waypoint's list and the quest log say how strong a place's foes are, the tracker what fits while the quest leads too far up, Pell speaks in passing and talks again once met, and under the word of a fall stands whose blow it was
second-look|90|core|small things that left a player guessing, with real keys: an empty ability slot says so, PgUp / PgDn turn the tabs of the dressing room and of a shop with a row picked, gear under a look of the wardrobe says why it is not seen, a filter kept from last time what it hides, and the word of a fall is not under the box of a world event
reward-no-kill|60|core|an event pays while a foe stands unhurt beside the player: nothing is entered as beaten, in the feed or in the account
fallen-coins|90|core|what a death costs: coins fall, are still there after the way back from the rest point in another zone and after a restart of the game, and come back in full, once
loot-along|180|core|loot left lying goes into the bag when one leaves the area, once and with one line: a boss's spoils by travel, then after a restart; with a death, whose coins stay where they fell; when the game is closed; when the server was lost in between; nobody gets a friend's; a friend who stays hears of a rare find once
rest-moment|60||the rest itself with real keys at the hub's shrine: refused right after a hit; then sit, light, bell, and health and kindle fill within 1.5 s
photo|300|core|photo mode alone with the keyboard: refused over the map; from the pause menu and by its key every row, the camera, two photos of the exact size and crisp; foes and clock stand still, and everything is as before afterwards
photo-pad|300||photo mode with only a gamepad, then with only the mouse: rows, sticks, zoom, the page away and back, a photo each, one press leaves
photo-folder|120||a photo goes to Lanterns Below in the system's pictures folder, the page says which folder and file, and Open folder shows that folder; with the HUD off it stays off
photo-coop|240|core|photo mode in a shared world: it goes on; a hit, a request to a duel, another zone, a fall and the server's end each close it at once with everything as before and the input free; hiding a friend is for one's own screen
stuck|60||I'm stuck in the pause menu, with keys, gamepad and mouse: refused right after a blow and in a sealed arena; back to the shrine in another zone without healing or XP, from there home
way-out|300||Former traps, left with starting movement: keys up the Hollow Drop and the Prism Chimney; the planning bot out of the Ivy Cistern, the Bell Deeps' gallery, the Bellows Shaft, Glimmerdeep's east corridor and the nets of the Slack Lines
stuck-coop|150||I'm stuck online: refused after a blow until calm, then to the rest point in another zone while a friend stays, then home; the server puts the player there
rest-coop|240||a rest with others in the zone: only the fallen off every screen return at once, the rest once nobody sees them, also when one of them has left
boss2|360||Kilnwraith solo
boss2-coop|420||Kilnwraith co-op: a late joiner, whoever came first quits mid-fight, phases agree
gone-boss|420||a boss fight with four: one quits, one is killed, one freezes; the last one's fight goes on without a jump, a reset or a heal and is won once
lost-boss|240|core|the server dies in the middle of a boss fight: it goes on in the game from where it stood, to the victory
lost-trial|300||the server dies in the middle of a trial: the run goes on in the game, wave after wave, and pays once
left-fight|300||everybody leaves a dedicated server in the middle of a boss fight; whoever returns finds the boss whole, no sealed arena, and can beat it
first-frame|240||a latecomer sees the zone as it stands: shots in the air, nothing that is over happens again
host-stands|240||the host goes to town, opens the pause menu, and then its game stands still for 8 s: the guest's fight goes on without a pause
dodge|240|core|two players amid foes, a boss and shooters, one over a connection that loses 4 %: no strike and no shot comes sooner after its warning than the wind-up takes
wrong-downs|300||two players whose own count is far too high, over a bad connection: foes that went down by it get up at the zone's word, and only its kills pay
dev-switch|300|core|who may use the developer tools online: nobody on a server that says nothing, also after losing it; in a hosted world everybody, then the host, then nobody, at once and remembered
quest-open|300||quests: a bot plays the opening (tutorial) through dialogue until the main story
first-play|60|core|a fresh install: only Enter (then a gamepad) from the title makes a character with a name and look of its own, two installs differ; backing out saves nothing; the next launch goes to the character select; an older install's untouched Wanderer still plays
first-minutes|420||a fresh install played for ten minutes by the human-like pilot after real menu keys (new character, Wick, the tutorial, the first companion, the belfry), once with the blade (Wick's training weapon declined) and once with the bow taken from Wick: at most 2 tips and 10 notices in any minute, nothing said twice, no HUD piece on another, no key name that doesn't exist, the first kill quest done within two minutes, few falls
weapon-gift|240|core|Wick's free training weapon: with real keys declined, looked at, the bow taken off his rack (in hand and in the save together), with a gamepad after a restart not offered again; a skipper picks with the mouse; a character from an old save takes one into the bag; two clients: a friend's choice leaves one's own
quest-ff|600||quests: the main chain fast-forwarded to its end (real travel and dialogue)
quest-eaves|900||quests: the six side quests of the Eaves, each asked for and handed in through real dialogue; a save that finished act six starts act seven by itself and still travels where it could; the stripe of morning in Lanternrest for who opened the shutter, not for others
quest-coop|240||quests co-op: shared kills count for both, hand-ins are individual
trials-input|240||real keys, then a gamepad: Trial Gate board, trial shop (buy the badge, wear it from the dressing room), open a trial, ring the bell, leave from the bell, Help and its topics; a restart keeps the seals and shows no hint card twice
challenges-solo|240|core|challenges solo: a fight bot finishes a forced daily, paid once; after a restart progress and glints are kept and it isn't paid again; a second character of the account finishes the same slot and is refused; with an account of a newer game version nothing is paid until that file can be written again
challenges-rollover|180||challenges: the day turns mid-fight: the begun daily stays, is finished and paid for its own day; the untouched ones go and new ones come
challenges-coop|300||challenges with two: party kills count for both, each is paid by its own ledger with the friends' bonus; kills with a weapon only count for who hit
challenges-input|240||challenges with real keys, then a gamepad: character menu -> Challenges -> glint shelf -> buy a dye, the Bounty Board's tabs, the page turning with the day; a restart keeps the dye and the glints
challenges-mouse|180||challenges with the mouse: menu -> page -> a row, the shelf, Cancel, buy, Close, the Bounty Board's tabs; online every click lands while a friend's kills keep changing the open page
challenges-kept|240||challenges in a kept world: the server dies and comes back in mid-challenge: progress goes on, foes that lie there and the zone one wakes up in count for nothing, a place gone to is paid once
deeds|180|core|deeds: a fight bot's kills count and pay once; after a restart, with a second character and after what an older game leaves of the account nothing pays again; an account of a newer version counts nothing
deeds-old-save|150|core|deeds: a save of 0.1.0 is credited with what it shows in one line, and with nothing the next time, also after 0.2.0 wrote it
deeds-coop|240||deeds with two: a big one is read by a friend in another zone, a small one and an old save's are not, and of a flood only three lines show
bestiary|150|core|the bestiary: a fight bot's foe gets a page when it is seen and more on it when it falls, each told once in the feed; after a restart nothing is told again, and what an older game leaves of the account costs no reward
bestiary-input|240|core|the bestiary with real keys, then a gamepad, then the mouse: menu -> Compendium -> Bestiary, filters, a page, its moves, chapters, the next page, back out; read aloud
deeds-input|240||the deeds' page with real keys, then a gamepad: character menu -> Deeds -> track one, its line under the quest, Nearly there, Done; the tracked one after a restart
comfort-settings|150||Settings -> Gameplay with real keys (flashes, quest tracker, hints, status colours, revive toggle); after a restart each is in effect and changes what it should
wardrobe|120|core|real input events: character menu -> Wardrobe -> dressing room -> pick looks, tabs, Done keeps them
companion-tab|120|core|the Companions tab with real keys, a gamepad and the mouse: focus, send home / take out, typing a name (menu keys are only letters), Esc drops only the edit, a colour not earned yet
outfit-codes|90|core|outfit codes: wear a code in the dressing room, save an outfit slot, reload the account
cosmetics-migrate|60|core|a pre-cosmetics save's look (old face = eyes + mouth + brows) loads and plays
cosmetics-coop|240||two clients: a live look change, a companion and a group photo seen by the other; wishlist from inspect
cosmetics-crowd|90||20 dressed puppets: composed looks cached, draw calls logged, no errors; background-composed looks pixel-identical to Godot-loaded ones
coop-party|300|core|two clients: every ping kind both ways, a late joiner sees a dialogue in progress, a trade (items + coins, saved)
coop-travel|240||travel to player: party window, channel, lands next to an ally in another zone
world-event|420||vigil to its goal: 3 clients (late joiners), one restarts mid-event (resumes, paid once), one after it was paid (not again)
world-event-hunt|780||elite hunt to its goal: the quarry roams, 2 clients + 2 late joiners, whoever came first quits mid-hunt and another freezes: the others notice nothing and are paid once
world-event-left|120||the hunters leave the zone and come back, solo and online: the quarry is where it was left on the event's floor, not on a ledge
world-event-rush|300||glowfall to its goal: gatherers on 2 clients + a late joiner, points relayed to the zone
world-event-solo|300||each event kind completed solo (vigil, hunt, glowfall), paid once; the game begun again after a win doesn't have the vigil start over
net-interest|240||interest management: a far client measures a fighter's motion at 5 Hz (no jumps), sees the zone right after teleporting to the fight, still has it right when the fighter has gone, and a late joiner gets the whole zone
coop-eight|240||eight real clients fighting in one zone: everyone sees everyone, kills agree, smooth motion, traffic per client
coop-input|150||real keyboard, mouse and gamepad events on the co-op screens: Party window (P, R3+Y, click), trade by mouse, ping wheel, Up on a player
trade-music|120||trading and instruments: no note answers an invitation, the card comes once the instrument is away; a yes to our own request puts it away and opens the window
trade-crash|240||a server that keeps nothing: a client killed after saving its escrow / after committing: on restart both sides resolve, nothing lost or duplicated
trade-server|420||a server that keeps the world settles trades: a client killed before its half is sent, after it was, and after saving what it got: the other one has its outcome while it is gone, nothing lost or duplicated
market|240|core|the market on the server: the seller leaves, the server is killed and started again, two buyers reach for one thing (one gets it), the seller comes back to the news and collects; saves and the world's record add up
market-crash|300||a client killed right after asking (putting up, buying, collecting) and right after a delivery was saved, and the server killed while they are away: after a restart exactly one owner and the price paid once
stash-kill|300||a client killed (-9) at the stash before, between (either file first) and after the two saves of each kind of move, solo and on a server, then at random moments while two characters move things without pause (STASH_ROUNDS=160 of those), now and then with a torn file: after each restart both files together hold exactly what there was; a lost stash file is said and nothing is done again; one of a newer version takes nothing
glint-kill|240||a client killed (-9) before, between (either file first) and after the two saves while challenges are paid and a dye, a look, a title and a furnishing are bought for glints: after a restart both files are as if nobody had died
second-window|90||a second game on the same characters says so before it reads or writes anything: Quit (keys), Play anyway (keys, gamepad, mouse); a launch that skips the menus only logs it; after a kill -9 of the first one a new game starts as always
chest|180||the friends' chest: put in, taken by a friend who joins later, a gift for somebody who is away, the log; a server without storage says so and takes nothing
market-input|180||the market with real keys, a gamepad and the mouse: filters, buy, put up, another price, the chest
market-one-hand|240||one hand on the keyboard or on either half of a gamepad puts something up at the market for twice its price; on the left half an invitation to trade is declined, the next accepted, coins given by taps, the window left
coop-crowd|180||30 simulated players + 2 game clients in one zone: bandwidth per client and relay CPU; no errors
gale-walk|240||route bot across the Banner Bridges into the Breathing Hall (wind moves it) and down the Cinder Lift's shaft into the Sighing Stair
kind-galeshrike|120||solo bot fights galeshrikes (anti-air rakes)
kind-reelhook|120||solo bot fights reelhooks (hook pulls, bites)
kind-cairnwarden|120||solo bot fights cairnwardens (linked pairs)
kind-hushpiper|120||solo bot fights hushpipers (summoned motes)
boss3|360||the Soughmother solo: intro, three phases, inhale pull, victory, gate
boss3-coop|420||the Soughmother co-op: a late joiner, whoever came first quits mid-fight, phases agree
tide-walk|300||route bot down the Weeping Steps and through the Tidelocks (it swims, rides the tide up) into Wreckers' Row; the Soughing Throat's west door opens on the kill and leads down
daylight-walk|420||route bot up the Long Rope and through the Landing, the Covered Rooms and the Rafter Walk to the Clock Case, by shafts, sweeping shafts and wakelamps; the Great Balance's far door opens on the kill and leads up
hollow-walk|300||route bot down the Loose Stair (light, heavy, turning hollows) to Riggers' Rest and on through Upside Row to the Slack Lines, waiting for the turns; the False Harbour's west door opens on the kill and leads down
kind-wicklure|120||solo bot fights wicklures (disguised lanterns)
kind-ballastback|120||solo bot fights ballastbacks (ricochet rolls)
kind-knelljelly|120||solo bot fights knelljellies (toll rings)
kind-inkcuttle|120||solo bot fights inkcuttles (ink bolts, ink clouds)
kind-oarsman|120||solo bot fights drowned oarsmen (sweep / overhead)
kind-brinechoir|120||solo bot fights brinechoirs
kind-ferrymaster|120||solo bot fights the Ferrymaster (the elite oarsman)
boss4|360||the Falselight solo: intro, three phases, beam, flood, summons, victory, gate
boss4-coop|420||the Falselight co-op: a late joiner, whoever came first quits mid-fight, phases agree
kind-thudkin|120||solo bot fights thudkins (arcs onto a marked spot)
kind-glintwing|120||solo bot fights glintwings (star-bolts at the farthest)
kind-lacuna|120||solo bot fights lacunas (steps out beside it, cuts)
kind-lintelhob|120||solo bot fights lintelhobs (armoured above and behind)
kind-lodehulk|120||solo bot fights lodehulks (heavy feet, press rings)
kind-splicer|120||solo bot fights splicers
kind-assayer|120||solo bot fights the Assayer (the elite lacuna)
kind-dustkin|120||solo bot fights dustkins (loose and thick)
kind-douser|120||solo bot fights dousers
kind-swathe|120||solo bot fights swathes (hidden under their sheets)
kind-castor|120||solo bot fights castors (charges that come back)
kind-pincushion|120||solo bot fights pincushions (pins)
kind-quarterjack|120||solo bot fights quarterjacks (strokes on the beat)
boss5|360||the Counterpoise solo: intro, three phases, the arena tips and levels, summons, victory, gate
boss6|360||the Caretaker solo: intro, three phases, a lamp capped, the great sheet, the night-light out in the open, summons, victory, gate
boss6-coop|420||the Caretaker co-op: a late joiner, whoever came first quits mid-fight, phases agree
boss5-coop|420||the Counterpoise co-op: a late joiner, whoever came first quits mid-fight, phases agree
afterlight|240|core|one who has beaten the Lantern Colossus opens the afterlight with real keys, fights the afterlit one and wins: time, deed and trophy once
afterlight-coop|300||one of two opens the afterlight, both see the other boss, a third comes late into the fight; everybody has the win, whoever had never beaten it too; one who joins later finds it closed
afterlight-halls|420||the other four afterlit bosses, each in its hall: both moves of its own, all phases, the win, deed and trophy; the title for all five only with the fifth
mini-solo|180|core|a mini-boss solo: asleep until struck, its bar, the first win's reward; after a rest it is back and the second win is worth an elite's loot only
mini-coop|300||a mini-boss with three clients: a late joiner sees its bar and state, whoever came first leaves mid-fight, the others finish it and are both rewarded
rare-coop|240||a rare foe with three clients: everyone has the same one in the same place, late joiners too and whoever has left; caught, both are paid; a rest makes an ordinary foe of it again
mini-kept|300||a kept world whose server dies in the middle of a fight with a mini-boss: whole and asleep again after the restart, the same rare foe still stands in; beaten, it stays down over another restart
named|300|core|named gear solo: every weapon's and armour piece's effect goes off in real fights (blade, hammer, bow, dagger, staff, focuses), the mini-boss that is a source brings its piece, which is in the save and heard of in the compendium after a restart
dusk|300|core|a darker world alone: strays, Smouldering and Warding elites and their fire, the dark that falls at a boss and the piece it brings, the three dark pieces at work, a fall that costs a weak character nothing
dusk-coop|240|core|a darker world on a server: only its founder sets it, everyone inside hears, whoever is too weak is told before they are let in, and it is still dark after a restart
foe-falls|180|core|foes stay in the zone: Stonehorns charging at the open shaft stop at its rim; one that falls in is brought back for both players, also when one of them has left, and is no kill
foe-physics|900||our own foe bodies (crates/sim/src/body.rs, terrain.rs) beside the engine's in every zone: the same single steps, and every kind of foe chasing the same player for 40 s on both sides, end up in the same places
named-coop|300||named gear between friends: the Night Door's shell reaches a friend and its keeper takes a part of a friend's blow; both see each other's pieces at work and know them from then on
mini-kill|300||a first win over a mini-boss whose reward is a title, the game killed before, between and after its two saves: a win that counts always has its title, and is paid once
sounding|1100||the Sounding solo: three fixed-seed dives (Pack Hunters, a shaft room, Squalls) from the well to a cleared fathom 6
sounding-coop|420||the Sounding co-op: two divers, a third drops in mid-run by travel-to-ally; the landing vote is shared
trials-solo|150|core|Lantern Trials solo: the Trial Gate opens each trial and a bot clears all four (lantern, plates, tethers, borrowed light); full rewards once each; a shop piece bought with seals
trials-repeat|150||trials solo: the week's featured trial pays its bonus once, a repeat the same day pays seals only, records and seals survive a restart
trials-lantern-coop|240||Gloam Crossing with two: opened at the gate, joined from the trial board in the hub, carried by one while the other guards, both paid
trials-plates-coop|240||Twinlock Vault with two: every lock opened with a player on each plate (Kinship), both paid
trials-linked-coop|240||Tethered Hall with two: tethers of two felled together over four waves (Kinship), both paid
trials-latejoin|300||a third player joins a running Tethered Hall from the hub's trial board: the run's state on arrival, fights the last waves, paid with the others
broken-trial|300||the zone of a running trial breaks for good, with two in it, one of them down: both are told and get back to the Trial Gate on their feet, unpaid, no foe is there twice; the next trial breaks another way, and the one after that is played to its end and paid once
gone-trial|300||Gloam Crossing with three: the bearer's client dies (the lantern drops where it was last seen), then the next one's freezes while carrying, whoever is left takes it, delivers and is paid once
trials-eight|300||eight players start the Tethered Hall together: tethers of four, all eight see it start and finish
trials-pilot-lantern|420||Gloam Crossing with two human-like pilots (real keys, real damage, no teamwork): the gloom bites whoever leaves the light, hits on the bearer dim the flame on both clients, no trade prompt mid-run
trials-week|150||trials solo: the week turns while the featured trial runs; the bonus it began with is still paid
giant-solo|420|core|Old Fathom alone, from Riggers' Rest: down the Low Line, called for 400 coins, fought by a bot through all three parts and seen off; paid once with the first three gifts, up again to where it came from; the next one the same day pays little
giant-clock|420||Old Fathom comes by the clock: horns before it to whoever is far enough, none to a beginner; it waits for somebody and comes up when one goes down
giant-coop|600||Old Fathom with three: called by one, the world hears of it; a second is there from the start, a third comes in late and finds it as it stands; one's game dies and is back in the same fight; everybody is paid once
giant-fall|240||everybody falls: Old Fathom withdraws, nobody loses coins, all stand at the landing's shrine within seconds, and the next call is free
giant-lost|420|core|the server dies in the middle of the fight with Old Fathom: it goes on in the game from where it stood, and pays once
giant-broken|300||the landing breaks in the middle of the fight: once, and the fight goes on; for good, and both are told, the caller has the next one free, and it can be called again
giant-crowd|180||thirty at the landing at once: nobody is thrown out, and what the server needs for it
lamp-cart-solo|420|core|the Dead Mile alone with the human-like pilot (real keys, real damage): Hob's yard opens a road, the cart is brought from its start to Mile's End, paid in full once with the first gift; back to Hob
lamp-cart-coop|540||the Dead Mile with two, from the Halfway House on: one opens it, the other goes after them through the party list; both push, fetch and turn, both are paid once
lamp-cart-late|300||somebody comes to a journey half-way: they are set down at the cart, find it as it stands and lend a hand; the cart never hops
lamp-cart-can|300||somebody's game ends while they carry oil: the can lies where they were, whoever is left goes on with it
lamp-cart-left|300||everybody leaves the road: who is back within a minute goes on where the cart stood; after that it is given up, and its name leads back to Hob
lamp-cart-lost|240|core|nobody fetches oil: low, out, dragged back, lost; paid by the way made, the day's first journey stays open
lamp-cart-8|540||eight on the Dead Mile from the Halfway House on: nobody is thrown out, the work is shared out, all eight are paid once
trials-abandon|180||a run everyone left mid-way, entered again by its id while the relay remembers it: no stale lobby, back to the Trial Gate
critical-path|7200|nightly measure|the main path's fights with the human-like pilot (real keys, real damage) at each zone's level: every story zone from Mossgate to the Long Plumb swept for 4 min, the five bosses fought to the end, in the gear one finds and, after 25 minutes without a win, in forged gear as a player would who went to the forge; prints downs per zone (difficulty spikes) and who needed the forge; fails on a zone that can't be played or a boss that isn't beaten in forged gear either
forge-list|120|core|six things made in a row at the forge, far down its long list, with real keys: each is made, and the chosen row stays where it is on the screen, also with the largest text and the UI at 150 %
lodge-solo|90|core|lodgings solo: the hub door into your own room, a sparse room bought and placed through the room rules; after a restart the room is the same (hash); Odile's quest counts it and pays its five furnishings
lodge-visit|240||lodgings co-op: a visitor knocks at the hub door, is let in, sees the owner's room and every live edit (same layout hash as the owner)
lodge-owner-leaves|300||lodgings co-op: the owner walks out while a visitor is inside, then disconnects: the visitor keeps the last layout, read-only, without errors; the owner comes back to the same room id: the visitor notices, stays where they are and gets the owner's live layout, also after the owner walks in
lodge-away|420||lodgings in a kept world: the owner decorates and leaves, the server restarts; visitors find the room at the hub door (away), see the same layout, sign and admire; the owner comes back into the room they are in and gets the note and the admire once; a closed door refuses while the owner is away
lodge-door|240||lodgings co-op: a party-only door admits a player who met the owner and refuses one who didn't; a closed door refuses everyone
lodge-guestbook|240||lodgings co-op: a visitor signs the guest book and admires the room (Kinship for both, once a day); the note survives the owner's restart; a second admire the same day is refused
lodge-deaf|180||lodgings in a kept world: the owner's client hangs without closing its connection; a note signed meanwhile is there when they come back
lodge-eight|300||lodgings co-op: eight players in one room (five knock at the door, two follow the owner in from the Party window); all seven end on the owner's layout after live edits
lodge-input|420||lodgings through real input: decorating (palette by keys and the mouse wheel, place, flip, move, store, done) with keys, then a gamepad; nothing covers the room while decorating; a visitor signs the guest book by typing (keyboard) and with a ready-made note (gamepad); the hub door's list with keys, gamepad and mouse, to an owner who is away
lodge-hostile|240||lodgings co-op: an owner's client sends hostile layouts (thousands of pieces, junk ids and text) and an oversized note: the visitor clamps them, keeps running, and follows the next real edit
monkey|480|nightly|30 min of random input solo (keys, menus, dialogue, stations): no errors, no stuck player, no bad numbers, the save loads
monkey-coop|300|nightly|four clients of random input in one world for 2.5 min: no errors, no stuck player, no bad numbers, saves load
perf|1800|perf|release build: perf harness budget scenes (scripts/perf.sh --check budget, 3 runs each) within scripts/perf-budgets.txt
dev-character|180|core|developer tools: levels, items, kit, unlocks and quests set by commands; a snapshot brings everything back, also after a restart; automatic backup, export / import, test characters; god mode and one-hit kills in a fight; noclip through a wall
dev-character-coop|180||developer tools with two players: the other one sees a changed level; loading a snapshot online reconnects with the old values
dev-ui|150|core|developer tools with real keys, mouse and gamepad: the console on the title screen, the dev menu (search, run a row), Tab completion and history, a key bound to a command; no key, stick or click reaches the game while they are open and it takes input again after; rebinding; the pause-menu entry; switched off in Settings the keys are dead
dev-zones|300|core|developer tools travel, and every area loads: tp into every zone, a trial of each kind (solo and party rules, a modifier), the Sounding (shallow, landing, deep), the lodging and its samples; no error or warning from any of them
dev-world|300|core|developer tools solo: spawn and kill (elites too), a boss fight started, skipped through its phases and won, each world event started, advanced and ended, freeze, time scale, pause and step
dev-coop|300||developer tools with friends: what one spawns is seen by all, late joiners too and whoever has left, an event started by one is joined by the others, time scale only while alone, hostile lines are ignored
speech|120|core|Read aloud with real keys (its log, no voice needed): title, settings, character select, creator, character menu, a dialogue and the pause menu say something sensible at every focus change; no control without a name
sound-cues|120|core|captions and signs for sounds: an ordinary foe's wind-up beside the player and a boss's out of sight are told by name with their direction, the boss gets a sign at the edge; with the options off no caption, and signs only for what strikes at the player from out of view
pad-remap|120|core|gamepad only, with Attack, Jump, the tonic, Interact, Dash and Ping on other buttons: LT + X / Y / B / A cast the three abilities and Hearthmend and do nothing else; an ability on a button of its own; without LT each button does what it is bound to; the tap-to-toggle modifier casts once and gives up after 3 s
one-hand|240|core|the layouts for one hand on the keyboard and both halves of a gamepad, each from the title through the first character into play, and out of a connection that waits or fails, with that hand's inputs only: runs on after a tap, jumps, repeats attacks while held, charges with one press, casts, opens the menu, changes its tab, closes it, pauses and resumes
taps|120|core|taps in place of holds with real keys and a bow: the ping wheel (pick, "here" on the second tap, cancel), aiming, shots while Attack is held, the charged attack with one press, running on and stopping for a menu
taps-magic|120||the same with a focus, on keys and the mouse: held, a wisplamp sends wisp after wisp and bursts each in the gold without ever going dark, a censer throws at its own pace; one press of the charged attack pours the special once
osk-chat|120|core|a line of chat by gamepad in co-op: Pause -> Chat, the on-screen keyboard, Done sends, Cancel does not; the character walks again after
osk|120|core|the on-screen keyboard by gamepad: names the first character, types a server address and a world code, cancels; by the left half of a gamepad and with the mouse; nothing reaches the screen behind; no layout issue at 100 and 150 % UI
options|150|core|Settings with real keys and clicks: frame cap, UI scale, vsync, fit filter, fit scaling (kept), a window size left unanswered (reverted after 10 s), graphics preset Low, high contrast, large text, captions, reel toggle, dead zone, vibration; after a restart each is in effect
access-options|150|core|the Access page with real keys: every preset turned on, one option on its own, one page reset, Back to where one came from; a restart has them all in effect; then the pause menu's entry with a gamepad
first-launch|120|core|a fresh profile gets the accessibility step before the title: presets by keys, More options and back, Continue; not again after a restart; another fresh profile leaves it with one press on a gamepad
look|150|core|the options for the eyes in a fight: with high contrast or chosen colours the player, foes, shots and spikes get their outline, the backdrop darkens, the marker is on; with the defaults none of it; the calm picture stops every flash; the flash limit holds flashes back; the picture checks' own tests
look-flashes|900|nightly|a minute of the Kilnwraith fight recorded (needs xvfb): flashes counted after WCAG 2.3.1, at most 3 a second with the defaults, 2 with the limit, 1 with the calm picture
weather|150|core|the weather underground: a zone's schedule with short slots (the next is as announced, none twice running); none in a boss's arena, nor in a trial though the flag asks for rain; Off, Light and Full as told to the light rig and as loops that play, at once in play and inside the solo pause menu, the atmosphere there too; after a restart; a settings file from before it; the flag, the console (no window: what is drawn is looked at by contrast)
weather-coop|150|full|two in one world, one comes later: the same weather at the same time through its changes, another world has its own; the world's code is in no weather line
contrast|400|nightly|a zone of each region in pictures, with the air between the lamps and without, and one in rolling mist (needs xvfb): no foe, shot, mark, spike, chest, lever or way out is harder to see with it, full or reduced, nor in a boss fight; no hiding foe is given away; no shader error
assist|150|core|assist options solo: a blow and thorns at half and at nothing, foes' wind-ups measured half as long again, the usual numbers without them
assist-coop|300||assist options in co-op: a friend arrives and the wind-ups are the usual ones again, the friend takes full damage, both get the same XP for the same kills
dev-debug|240|core|developer tools: every layer of the debug view in the hub, a fight, a boss arena and a trial, free camera, HUD off and on, engine warnings in the console; all off again leaves no nodes
dev-net|300|core|developer tools: two clients fight, one behind simulated latency, jitter and loss: both agree on every kill; reconnect, two local bots join and are gone again, no process left
ranged-bow|120|core|solo bot with a bow: arrows and Fantails loosed, hits, kills, quiver runs dry and refills
ranged-arbalest|120||solo bot with an arbalest: Throughbolts through more than one foe, kills
ranged-sling|120||solo bot with a sling: hits off a bounce, Shatterstone splinters, kills
ranged-gate|120||real keys: shots stop at a closed gate and fly through once it is open; they pass a sleeping boss and stop at its sealed gate
ranged-mouse|120|core|real mouse with an arbalest, a sling and a bow: held and let go the shot goes to the pointer (the bow's special too), not where the player faces; a menu over a draw, or right after the click, lets it down, a button held through a menu or clicked on one looses nothing; the keys aim as ever, and what the right stick drew goes where it was pushed; with Hold to keep attacking it goes on shooting while held
aim-up|90||real keys, then a gamepad: a bow and a blade beside a townsperson and a shrine; Up with an attack (before, with or after it) opens nothing, Up alone does
ranged-coop|300|core|a bow and a blade in one zone: both screens agree on every hit and kill, the archer's shots are seen and ended on the other one
ranged-pilot|150|core|the human-like pilot with a bow (real keys, real damage) clears foes in Rootwound: shots, hits, kills, no errors
music-input|150|core|instruments with real keys, then a gamepad: take out, notes, held notes end, full scale and sharps, the beat, chat and the tune book over it, record, put away; no key reaches the game meanwhile and all do after
music-one-hand|150|core|an instrument with one hand, on the keyboard and on both halves of a gamepad: taken out while running on, the five easy notes in three octaves, sharp and octave kept by a tap, the beat, the tune book, put away with a note held: no attack, no jump, no pause menu
music-duet|150|core|two players hear each other in time: without a beat every note comes the same quarter second later, to the shared beat exactly a bar later, also behind a jittery network; a late joiner has the same beat and hears both
music-leave|240||a player who drops with a note held falls silent for the others; a muted player is not heard; one who comes back, changes instrument, or is met again after a walk through the next zone is; a blow puts the instrument away
music-tunes|150||a written tune played through to the beat is known by heart after; a tune recorded, given to a friend, kept by both after a restart
magic-wisplamp|120|core|solo bot with a wisplamp: the wisp is let out and steered through foes, bursts in the gold, kills
magic-spindle|120||solo bot with a spindle: needles tie knots, knotted foes echo, Drawtight, kills
magic-censer|120||solo bot with a censer: coals smoulder where they land and bite, Flare-up, kills
magic-gate|180||real keys: wisp, needle and coal pull no lever, stop at a closed gate and pass once it is open; a needle stops at a sealed boss gate; a wisp kept out too long gutters the lamp
magic-coop|300|core|a censer and a blade in one zone: both screens agree on every hit and kill, the caster's coals are seen and ended on the other one, the blade strikes out lights the caster limned
companion-quest|150|core|companions: a character that did the first quest hears of the candle ends from Odile (real dialogue), follows the wax along the Mossgate Walk, the wickling comes along at once and home to Odile; account and character are saved with it, after a restart it is out
companion-travel|150|core|a companion is beside its owner after walking through a zone's exit, after waypoint travel both ways and after a respawn; asleep while its owner rests at the shrine; Up pets it when nothing else is in reach, the prompt for it shows only after it was called
companion-coop|180||two clients see each other's companion with name, colour, accessory and bond; a new name and colour arrive live; a late joiner sees both as they are now; petting and calling reach the others
companion-fetch|150||two clients with a fetcher each and drops of their own lying among the other's, out of the magnet's reach: each gets exactly its own coins, once, and what lies too far for one stays there
companion-pilot|180||the human-like pilot sweeps Rootwound with a fetcher out as without one: foes fall, it never gets stuck, its companion never takes an Up press or a prompt from the zone, no errors
kept-world|300|core|the server keeps the world: a lever pulled and foes felled are so after a polite restart, after a kill -9, and after everyone left; a rest while the zone is empty brings the foes back, for good
kept-boss|240||the server killed in the middle of a boss fight: the next visitor finds the arena open and the boss whole, not a sealed door or a half-fought boss
kept-off|120||--no-store: a world is gone when its last player leaves, as before
kept-full-disk|180||a player whose request the server never took down comes back while the disk refuses: told so and promised nothing; when the disk takes writes again the client asks again by itself and it is carried out once
duel|300|core|a friendly duel between two bots while a third watches: asked, accepted, best of three to the last light; the loser and the winner agree on the score, the watcher reads it, and health, kindle, quiver, bag, coins and XP of both are what they were
duel-styles|400||duels between the styles: a bow, a focus and a blade with abilities against a blade, each side's log agrees on every blow; blows are taken, dodged and deflected
duel-refused|240|core|no duel when requests are off (the asker reads so and no card is shown), when the other says no or doesn't answer in time, while they are in one already, in a trial, in a boss's arena
duel-leaves|300|core|walking out of the zone and giving up lose the duel; a killed client, a frozen one and a lost server break it off for the other at once, who has everything back; the killed one's save is what it was
duel-goes-on|300|core|whoever was in the zone first leaves in the middle of a duel of two others: the duel goes on to its end; somebody who comes in late knows the ring and the score
duel-input|240|core|real keys, then a gamepad: Up beside a friend, the menu, the rules changed, asking; the card answered; the bag stays shut meanwhile; given up in the pause menu
old-client|60|core|a client of the version before (its Hello ends earlier) is told which side must update, and so is one of a version to come
"
STAGE_GROUPS="core nightly full export perf measure"

stage_names() { echo "$STAGES" | awk -F'|' 'NF>2{print $1}'; }
stage_field() { echo "$STAGES" | awk -F'|' -v s="$1" -v f="$2" '$1==s{print $f}'; }
in_group() { # stage group
  # `full` is every stage except the perf budgets (they want the machine to themselves).
  if [ "$2" = full ]; then
    case " $(stage_field "$1" 3) " in *" perf "* | *" measure "*) return 1 ;; esac
    return 0
  fi
  case " $(stage_field "$1" 3) " in *" $2 "*) return 0 ;; esac
  return 1
}

usage() {
  sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'
  echo
  echo "Stages (timeout s, groups):"
  echo "$STAGES" | awk -F'|' 'NF>2{printf "  %-18s %4ss  %-12s %s\n", $1, $2, $3, $4}'
  echo "Groups: $STAGE_GROUPS (full = every stage but perf and measure)"
}

for a in "$@"; do
  case "$a" in
    -h | --help | --list) usage; exit 0 ;;
    -j*) JOBS="${a#-j}" ;;
    --jobs=*) JOBS="${a#--jobs=}" ;;
    --no-build) BUILD=0 ;;
    --exported=*) EXPORTED="${a#--exported=}"; BUILD=0 ;;
    --keep) KEEP=1 ;;
    --timeout-mul=*) TMUL="${a#--timeout-mul=}" ;;
    --shard=*) SHARD="${a#--shard=}" ;;
    -*) echo "unknown option $a"; exit 2 ;;
    *) WANT+=("$a") ;;
  esac
done
[ "${#WANT[@]}" -eq 0 ] && WANT=(full)

# Resolve names and groups into an ordered stage list (table order, no duplicates).
SELECTED=()
for s in $(stage_names); do
  for w in "${WANT[@]}"; do
    if [ "$w" = "$s" ] || { [[ " $STAGE_GROUPS " == *" $w "* ]] && in_group "$s" "$w"; }; then
      SELECTED+=("$s")
      break
    fi
  done
done
# --shard=i/n: every n-th selected stage starting at the i-th (CI splits the full suite).
if [ -n "$SHARD" ]; then
  si="${SHARD%/*}"; sn="${SHARD#*/}"
  KEEPS=()
  for idx in "${!SELECTED[@]}"; do
    [ $((idx % sn)) -eq $((si - 1)) ] && KEEPS+=("${SELECTED[$idx]}")
  done
  SELECTED=("${KEEPS[@]}")
fi
for w in "${WANT[@]}"; do
  if ! [[ " $STAGE_GROUPS " == *" $w "* ]] && ! stage_names | grep -qx -- "$w"; then
    echo "unknown stage or group: $w (see --list)"; exit 2
  fi
done

if [ "$BUILD" = 1 ]; then
  # (The server with the way to be joined by a code, which is off without an online server.)
  cargo build -p coop-client -p coop-server --features coop-server/lilypad || exit 1
  cargo build -p coop-server --example crowd || exit 1
  cargo build -p coop-client --example lily_server || exit 1
fi
# No stage may ask a real Lilypad server, also not a packaged build, which has the address of one
# in it. A stage about hosting sets that of the server it starts itself. (Not above: the client is
# compiled with what is set then, and would be built anew each time.)
export LILYPAD_SERVER=off

SERVER_BIN="${SMOKE_SERVER:-}"
if [ -z "$SERVER_BIN" ]; then
  for c in target/debug/coop-server target/release/coop-server; do
    [ -x "$c" ] && { SERVER_BIN="$ROOT/$c"; break; }
  done
fi

if [ -n "$EXPORTED" ]; then
  PROJ=()
  GODOT="$EXPORTED"
else
  PROJ=(--path godot)
  # Import once (cached in godot/.godot; fast when nothing changed).
  echo "== import"
  "$GODOT" --headless --path godot --import >/dev/null 2>&1 || true
fi

if [ -n "${SMOKE_LOGS:-}" ]; then
  LOGS="$(mkdir -p "$SMOKE_LOGS" && cd "$SMOKE_LOGS" && pwd)"
else
  LOGS="$(mktemp -d "${TMPDIR:-/tmp}/smoke.XXXXXX")"
fi
BASE_PORT="${SMOKE_PORT:-$((20000 + RANDOM % 20000))}"

# ---------------------------------------------------------------------------------------------
# Helpers available inside stages ($D = the stage's log dir, $URL = its server once started)
# ---------------------------------------------------------------------------------------------
# Pacing. Headless Godot renders frames as fast as it can, so a frame budget (--quit-after)
# meant a different amount of game time on a busy or an idle machine (the source of "flaky
# under load" stages). Single-client stages use a fixed 1/60 s step (--fixed-fps 60): a frame
# is always 1/60 s of game time, and they run as fast as the CPU allows (5-10x faster than
# real time). Stages with a relay server stay in real time (no flag): clients talk to each
# other through the wall clock, and --fixed-fps disables real-time sync (--max-fps does not
# bring it back headless), so their scripts wait on log events instead of fixed sleeps.
gd() {
  local pace=() ev=()
  [ -z "${URL:-}" ] && pace=(--fixed-fps 60)
  # World events follow the wall clock: one starting in a stage's zone toughens or replaces its
  # enemies and has failed combat, skills and quest-open that way. Every game launch that does not
  # ask for an event of its own gets them pinned to the hub, far apart.
  case " $* " in
    *" --world-event="*) ;;
    *" -- "*) ev=(--world-event=vigil@hub:100000:60) ;;
  esac
  # And for the giant, which comes at every even hour.
  case " $* " in
    *" --giant-every="*) ;;
    *" -- "*) ev+=(--giant-every=100000000000) ;;
  esac
  # The same for rare foes: they stand in for an ordinary one now and then.
  case " $* " in
    *" --rare="*) ;;
    *" -- "*) ev+=(--rare=off) ;;
  esac
  # A fresh profile would show the accessibility step before the title; the stage that tests it
  # asks for it with ACCESS_STEP=1.
  case " $* " in
    *" -- "*) [ -n "${ACCESS_STEP:-}" ] || ev+=(--no-access-step) ;;
  esac
  # Which foes roll elite differs from session to session: every launch that does not choose a
  # roll of its own gets the fixed one, or a fight stage would meet other foes every time.
  # (SMOKE_ELITE_SEED=clock lets them vary, to see which stages mind.)
  case " $* " in
    *" --elite-seed="*) ;;
    *" -- "*) ev+=(--elite-seed="${SMOKE_ELITE_SEED:-0}") ;;
  esac
  "$GODOT" --headless "${pace[@]}" "${PROJ[@]}" "$@" "${ev[@]}"
}
fail() { echo "FAIL: $*" >"$D/.fail"; exit 1; }
# (A game with a window says so on a machine without a sound card or a voice.)
no_errors_window() { ! grep -E "ERROR|panicked|SCRIPT ERROR" "$1" | grep -v 'Condition "status < 0" is true\|Parameter "synth" is null'; }
no_errors() { ! grep -E "ERROR|panicked|SCRIPT ERROR" "$1"; }
# Kill lines "[combat] kill e=E n=N by=#P max=M auth=zone" -> fails on duplicated or skipped kill
# numbers for any entity (lost/duplicated kills). Entity ids restart in every zone, so a client
# that walks into another one ("entered B from A") starts a new count.
kills_consistent() {
  { grep -oE "\[combat\] kill e=[0-9]+ n=[0-9]+|entered [^ ]+ from [^ ]+" "$1" || true; } |
    awk '/^entered/ { split("", last); next }
         { e=$3; n=$4; sub("e=", "", e); sub("n=", "", n);
           if ((e in last) && n != last[e] + 1) { print "kill numbering broken: e=" e " " last[e] " -> " n; bad=1 } last[e]=n }
         END { exit bad }'
}
# Every blow and kill these logs show is one the server's zones resolved, and no kill was seen twice.
as_the_zone_says() { # log...
  local l
  grep -oE "\[combat\] (hit|kill) e=.* auth=zone" "$D/server.log" | sort -u >"$D/zone.said"
  for l; do
    grep -oE "\[combat\] (hit|kill) e=.* auth=zone" "$l" | sort >"$l.saw"
    [ -s "$l.saw" ] || { echo "$(basename "$l") saw no blow at all"; return 1; }
    sort -u "$l.saw" | comm -13 "$D/zone.said" - | grep . && { echo "$(basename "$l") saw what never happened"; return 1; }
    # (Number 0: what a status takes, which may be the same again in the foe's next life.)
    uniq -d "$l.saw" | grep -v "by=#[0-9]*:0 " | grep . && { echo "$(basename "$l") saw it twice"; return 1; }
  done
  return 0
}
# Two who fought together ($2 came second and left first): while both were there, every hit and kill stands
# in both logs the same, and the server's zone resolved it.
same_fight() { # log log
  local a="$1" b="$2" k MAXES
  as_the_zone_says "$a" "$b" || return 1
  # (Max HPs scaled for two players: the values the second ever saw.)
  MAXES=$(grep -oE "\[combat\] (hit|kill) e=.*auth=zone" "$b" | grep -oE "(/|max=)[0-9]+ " | grep -oE "[0-9]+" | sort -u | paste -sd'|')
  pick() { grep -o "\[combat\] $2 e=.*auth=zone" "$1" | grep -E "(/|max=)($MAXES) " | sort -u; }
  for k in hit kill; do pick "$b" $k >"$b.$k"; done
  # (Up to the last hit both saw: what the first does while the second's game closes is nobody's miss.)
  awk 'NR==FNR { seen[$0]=1; next } { l[FNR]=$0; if ($0 in seen) last=FNR }
    END { for (n=1; n<=last; n++) print l[n] }' "$b.hit" "$a" >"$a.both"
  pick "$a.both" hit >"$a.hit"; pick "$a" kill >"$a.kill"
  echo "   hits: $(wc -l <"$a.hit") and $(wc -l <"$b.hit"); kills: $(wc -l <"$a.kill") and $(wc -l <"$b.kill")"
  [ "$(wc -l <"$b.hit")" -ge 3 ] || { echo "too few shared hits to compare"; return 1; }
  [ "$(wc -l <"$b.kill")" -ge 1 ] || { echo "no shared kill to compare"; return 1; }
  for k in hit kill; do
    [ -z "$(comm -13 "$a.$k" "$b.$k")" ] || { echo "the first missed a $k"; return 1; }
    # (One may still be on its way as the second leaves.)
    [ "$(comm -23 "$a.$k" "$b.$k" | wc -l)" -le 1 ] || { echo "the second missed a $k"; return 1; }
  done
}
# Whoever stayed while others went (with --interp-log): the foes were never silent, none was set down
# somewhere else, none had more health again without falling first. $2: only this foe (else all of them).
nothing_happened() { # log [id]
  local worst e="${2:-[0-9]*}"
  worst=$(grep -o "longest silence [0-9.]*" "$1" | grep -o "[0-9.]*$" | sort -n | tail -1)
  echo "   $(basename "$1" .log): longest silence of the foes ${worst:-?} s"
  awk -v w="${worst:-99}" 'BEGIN { exit !(w < 1.5) }' || { echo "the foes stood still"; return 1; }
  ! grep "\[foes\] e=$e jumped" "$1" || { echo "a foe jumped"; return 1; }
  ! grep "\[boss\] reset" "$1" || return 1
  # (Scaled for another number of players it keeps its share of health, to the nearest point.)
  grep "\[combat-status\]" "$1" | grep -o "[[ ]e$e:[0-9]*/[0-9]*" | tr -d '[ ' |
    awk -F'[:/]' '{ n++; more = $3 == max[$1] ? $2 > low[$1] : $2 - 1 > (low[$1] + 1) * $3 / (max[$1] + !max[$1])
        if (low[$1] && more) { print $1 " went from " low[$1] "/" max[$1] " to " $2 "/" $3; bad = 1 }
        low[$1] = $2; max[$1] = $3 }
      END { if (!n) print "no foe was seen"; exit bad || !n }'
}
wid() { grep -o "welcome: id=[0-9]*" "$1" | head -1 | cut -d= -f2; }
# The server simulates the zones: what a stage wants of their foes and events ($SIM: the game's own
# flags) is told to it, with the pins of `gd`, and what happens in them is in its log ("zone" lines).
start_server() { # [server flags...]; again after stopping the first: the same worlds
  [ -n "$SERVER_BIN" ] || fail "no coop-server binary (build it or set SMOKE_SERVER)"
  local sim="${SIM:-}"
  case "$sim" in *--world-event=*) ;; *) sim+=" --world-event=vigil@hub:100000:60" ;; esac
  case "$sim" in *--rare=*) ;; *) sim+=" --rare=off" ;; esac
  case "$sim" in *--giant-every=*) ;; *) sim+=" --giant-every=100000000000" ;; esac
  case "$sim" in *--elite-seed=*) ;; *) sim+=" --elite-seed=${SMOKE_ELITE_SEED:-0}" ;; esac
  NO_COLOR=1 RUST_LOG="${RUST_LOG:-info,zone=debug}" "$SERVER_BIN" --bind 127.0.0.1 --port "$PORT" --data "$D/worlds" --sim-flags="$sim" "$@" >>"$D/server.log" 2>&1 &
  SERVER_PID=$!
  for _ in $(seq 50); do
    (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null && break
    sleep 0.1
  done
  URL="ws://127.0.0.1:$PORT"
}

# ---------------------------------------------------------------------------------------------
# Stages
# ---------------------------------------------------------------------------------------------
stage_solo() {
  gd --quit-after 1800 -- --solo --bot --fight --zone=rootwound --respawn=12 --hit-mul=3 --profile=smoke-solo >"$D/solo.log" 2>&1
  grep -q "Session started (solo)" "$D/solo.log" || fail "solo session did not start"
  grep -q "\[audio\] self-test ok" "$D/solo.log" || fail "audio self-test (events/streams/buses)"
  grep -q "\[combat\] kill e=" "$D/solo.log" || fail "solo fight bot killed nothing"
  grep -q "player_attack_swing=" "$D/solo.log" || fail "no swing sounds requested"
  no_errors "$D/solo.log" || fail "errors in solo run"
}

stage_creator() {
  gd --quit-after 30 -- --customise --bot --profile=smoke-cc >"$D/creator.log" 2>&1
  grep -q "creator self-test ok" "$D/creator.log" || fail "creator self-test"
}

stage_frontend() {
  # Driven by the same handlers as the buttons, plus the real input map for Esc; the test quits
  # by itself when done (--quit-after is only a safety net for slow machines).
  gd --quit-after 12000 -- --frontend-test --profile=smoke-fe >"$D/frontend.log" 2>&1
  grep -q "frontend self-test ok" "$D/frontend.log" || { grep "fe-test" "$D/frontend.log" | tail -20; fail "front-end flow"; }
  no_errors "$D/frontend.log" || fail "errors in the front-end run"
}

stage_play() {
  # Real input events through Godot's input pipeline (no bot shortcuts): the title screen,
  # character select, play menu, then moving, jumping, slashing, dashing and the menus.
  gd --quit-after 6000 -- --input-script="$ROOT/scripts/input/play.txt" >"$D/play.log" 2>&1
  grep -q "\[input\] script done" "$D/play.log" || fail "input script did not finish"
  grep -q "Session started (solo)" "$D/play.log" || fail "the menus did not lead into a solo session"
  grep -qE "\[skills\] xp .*stride\+" "$D/play.log" || fail "walking with real input trained nothing"
  grep -qE "\[skills\] xp .*vaulting\+" "$D/play.log" || fail "jumping with real input trained nothing"
  grep -q "\[input\] focus: .*'Resume'" "$D/play.log" || fail "the pause menu did not take focus"
  no_errors "$D/play.log" || fail "errors in the input-script run"
}

stage_pad() {
  # Godot's ui_accept / ui_cancel have no gamepad buttons by default: menus could be navigated
  # but nothing pressed. Everything here is gamepad events only.
  local L="$D/pad.log"
  gd --quit-after 6000 -- --input-script="$ROOT/scripts/input/pad.txt" >"$L" 2>&1
  grep -q "\[input\] script done\|\[input\] quit" "$L" || fail "input script did not finish"
  grep -q "Session started (solo)" "$L" || fail "gamepad A did not get through the title / character / play menus"
  grep -q "\[dialogue\] end wick_intro (left)" "$L" || fail "gamepad could not advance / leave Wick's dialogue"
  grep -q "\[ui\] pause menu opened" "$L" && grep -q "\[ui\] pause menu closed" "$L" || fail "Start / B did not open and close the pause menu"
  grep -q "\[ui\] menu opened" "$L" && grep -q "\[ui\] menu closed" "$L" || fail "LB / B did not open and close the character menu"
  no_errors "$L" || fail "errors in the gamepad run"
}

# A character's settings for a stage: $1 the profile, $2 the JSON.
settings_for() {
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  mkdir -p "$UD"
  echo "$2" >"$UD/settings_$1.json"
}

stage_pad-remap() {
  local L="$D/remap.log" b
  btn() { printf '{"pad":[{"t":"button","index":%s},null],"keys":[{"t":"key","code":%s},null,null]}' "$1" "$2"; }
  settings_for remap "{\"access\":{\"asked\":true},\"controls\":{\"attack\":$(btn 10 74),\"jump\":$(btn 9 32),\"use_potion\":$(btn 13 81),\"interact\":$(btn 0 69),\"dash\":$(btn 2 75),\"ping\":$(btn 3 71),\"world_map\":$(btn 1 77),\"ability_1\":$(btn 7 49),\"emote\":$(btn 8 84)}}"
  gd --quit-after 9000 -- --solo --zone=hub --learn-all --kindle-full --bar=cinder_bolt,rootquake,spore_veil --input-script="$ROOT/scripts/input/pad_remap.txt" --profile=remap >"$L" 2>&1
  grep -q "\[input\] quit" "$L" || fail "the script did not finish"
  sed -n '/state before/,/state after/p' "$L" >"$D/held.log"
  for b in "cast Cinder Bolt (slot 1)" "cast Rootquake (slot 2)" "cast Spore Veil (slot 3)" "mend started"; do
    [ "$(grep -cF "$b" "$D/held.log")" = 1 ] || fail "with LT: '$b' not exactly once"
  done
  [ "$(st_x "$L" before)" = "$(st_x "$L" after)" ] || fail "a cast also dashed"
  ! grep -q "ping sent\|world map opened" "$D/held.log" || fail "a cast also did what its button is bound to"
  sed -n '/state after/,/tap the modifier/p' "$L" >"$D/alone.log"
  grep -qF "cast Cinder Bolt (slot 1)" "$D/alone.log" || fail "an ability bound to L3 did not cast by itself"
  grep -q "ping sent" "$D/alone.log" || fail "Ping on Y does not ping without LT"
  grep -q "world map opened" "$D/alone.log" || fail "World map on B does not open without LT"
  [ "$(st_x "$L" before)" != "$(st_x "$L" map)" ] || fail "Dash on X did not dash without LT"
  sed -n '/tap the modifier/,$p' "$L" >"$D/tap.log"
  [ "$(grep -c "cast Rootquake" "$D/tap.log")" = 1 ] || fail "a tapped modifier did not cast exactly once"
  grep -q "ping sent" "$D/tap.log" || fail "the tapped modifier never gave up"
  no_errors "$L" || fail "errors in the run"
}
stage_one-hand() {
  local h L n
  for h in left_keys right_keys left_pad right_pad; do
    L="$D/$h.log"
    settings_for "$h" '{"access":{"asked":true}}'
    gd --quit-after 9000 -- --learn-all --kindle-full --bar=cinder_bolt,rootquake,spore_veil --input-script="$ROOT/scripts/input/one_hand_$h.txt" --profile="$h" >"$L" 2>&1
    grep -q "\[input\] quit" "$L" || fail "$h: the script did not finish"
    grep -q "Session started (solo)" "$L" || fail "$h: no way through the title, the new character and the play menu"
    # The first character: its name typed with that hand, one step back from the look, and on again.
    n=$(sed -n '/\[input\] back$/,$p' "$L" | grep -m1 -o "LineEdit) '.*'" | cut -d"'" -f2)
    case "$h" in
      left_keys) [ "$n" = sa ] ;;
      right_keys) [ "$n" = bob ] ;;
      # (A gamepad is on Next again. One letter was added to the name offered.)
      *) n=$(grep -o "name offered: .*" "$L" | cut -d' ' -f3)g
        grep -q "\[osk\] Done: ${#n} characters" "$L" ;;
    esac || fail "$h: the name is '$n'"
    [ "$(grep "created character" "$L" | cut -d"'" -f2)" = "$n" ] || fail "$h: not one character called '$n'"
    [ "$(grep -c "screen NewCharacter" "$L")" = 2 ] || fail "$h: no step back from the look to the name"
    ! grep -q "left: nothing saved" "$L" || fail "$h: thrown out of the new character"
    [ "$(st_x "$L" start)" != "$(st_x "$L" running)" ] || fail "$h: a tap did not run on"
    grep -q "\[hands\] runs on: 0" "$L" || fail "$h: the same way again did not stop"
    n=$(st_swings "$L" stopped); n=$(($(st_swings "$L" attacked) - n))
    [ "$n" -ge 3 ] || fail "$h: holding Attack swung $n times"
    [ "$(st_swings "$L" charged)" -gt "$(st_swings "$L" attacked)" ] || fail "$h: one press did not charge and let go"
    grep -qF "cast Cinder Bolt (slot 1)" "$L" || fail "$h: no ability cast"
    grep "state map:" "$L" | grep -q "screen=overlay" || fail "$h: the map did not open"
    grep "state map-closed:" "$L" | grep -q "screen=none" || fail "$h: the map did not close"
    grep "state menu:" "$L" | grep -q "screen=menu" || fail "$h: the character menu did not open"
    grep "state menu-closed:" "$L" | grep -q "screen=none" || fail "$h: the character menu did not close"
    # The focus moved: another tab, another widget, down the pause menu to Settings.
    grep -q "focus: .*'Settings'" "$L" || fail "$h: the pause menu's choice did not move"
    grep "state settings:" "$L" | grep -q "screen=pause" || fail "$h: the pause menu is not open"
    grep "state end:" "$L" | grep -q "screen=none" || fail "$h: the pause menu did not close"
    grep "\[ui-check\]" "$L" | grep -qv " 0 issue" && fail "$h: layout issues"
    no_errors "$L" || fail "$h: errors in the run"
  done
  # Joining (in real time: the network is), from a server that says nothing.
  python3 -c "import socket, time; s = socket.create_server(('127.0.0.1', $PORT)); time.sleep(140)" &
  local SP=$! P=()
  sleep 0.5
  for h in left_keys right_keys left_pad right_pad; do
    settings_for "join-$h" '{"access":{"asked":true}}'
    URL=x gd --quit-after 9000 -- --connect="127.0.0.1:$PORT" --world=lamps --name=Ann --input-script="$ROOT/scripts/input/one_hand_join_$h.txt" --profile="join-$h" >"$D/join-$h.log" 2>&1 &
    P+=($!)
  done
  wait "${P[@]}"
  kill "$SP" 2>/dev/null
  for h in left_keys right_keys left_pad right_pad; do
    L="$D/join-$h.log"
    grep -q "\[input\] quit" "$L" || fail "join $h: the script did not finish"
    # The button, then the way back.
    [ "$(grep -c "\[net\] joining cancelled" "$L")" = 2 ] || fail "join $h: no way out while connecting"
    # (With one letter too many it is a name nobody answers to.)
    case "$h" in
      *_pad) n="Can't reach the server at 127.0.0.1:${PORT}g" ;;
      *) n='"no server" is not a server address' ;;
    esac
    grep -qF "[ui] connect screen: $n" "$L" || fail "join $h: no message about the other address"
    case "$h" in
      *_pad) grep -q "\[osk\] Done: [0-9]* characters" "$L" || fail "join $h: the on-screen keyboard did not write the address" ;;
      right_keys) grep -q "focus: .*LineEdit) 'no server'" "$L" || fail "join $h: Backspace did not take back a letter" ;;
    esac
    sed -n '/\[input\] failed$/,$p' "$L" | grep -q "focus: .*'Play solo instead'" || fail "join $h: no way to 'Play solo instead'"
    grep -q "Session started (solo) as Ann" "$L" || fail "join $h: no game after the failed connection"
    grep "\[ui-check\]" "$L" | grep -qv " 0 issue" && fail "join $h: layout issues"
    no_errors "$L" || fail "join $h: errors in the run"
  done
  return 0
}
stage_osk() {
  local A="$D/name.log" B="$D/world.log" n
  settings_for osk '{"access":{"asked":true}}'
  gd --quit-after 6000 -- --input-script="$ROOT/scripts/input/osk.txt" --profile=osk >"$A" 2>&1
  grep -q "\[input\] quit" "$A" || fail "the script did not finish"
  [ "$(grep -c "\[osk\] opened" "$A")" = 2 ] || fail "A on the name did not open the keyboard twice"
  n=$(sed -n '/\[input\] offered$/,$p' "$A" | grep -m1 -o "LineEdit) '.*'" | cut -d"'" -f2)
  [ -n "$n" ] || fail "the gamepad did not reach the name"
  sed -n '/\[input\] page$/,$p' "$A" | grep -m1 "focus:" | grep -q "'Next'" || fail "a gamepad did not start on Next"
  grep -q "\[osk\] Cancel: $((${#n} + 1)) characters" "$A" || fail "B did not cancel"
  sed -n '/\[input\] kept$/,$p' "$A" | grep -m1 "focus:" | grep -q "LineEdit) '$n'" || fail "cancel changed the field"
  grep -q "created character 'Gda'" "$A" || fail "no character named by gamepad"
  settings_for osk2 '{"access":{"asked":true,"largest_text":true},"video":{"ui_scale":150,"large_text":true}}'
  gd --quit-after 6000 -- --name=Ann --input-script="$ROOT/scripts/input/osk_world.txt" --profile=osk2 >"$B" 2>&1
  grep -q "\[input\] quit" "$B" || fail "the second script did not finish"
  # (The log has only how long the text is: what is typed can be a code or a password.)
  ! grep "\[osk\]" "$A" "$B" | grep "ws://\|Gda\|go7" || fail "the on-screen keyboard logs what is typed"
  grep -q "\[osk\] Done: [0-9]* characters" "$B" && grep -q "focus: .*LineEdit) 'ws://.*g'" "$B" || fail "no server address by gamepad"
  ! grep -q "\[net\] connecting" "$B" || fail "Done in one field joined before the other was filled in"
  grep -q "focus: .*LineEdit) 'go7'" "$B" || fail "no world code by gamepad and mouse"
  grep -q "focus: .*LineEdit) 'ws://.*h'" "$B" || fail "the left half of a gamepad did not type"
  grep -B1 "state end" "$B" | grep -q "LineEdit) 'ws://[^g]*h'" || fail "Back did not cancel"
  for l in "$A" "$B"; do
    grep -q "Session started" "$l" && fail "a press went through to the screen behind"
    grep "\[ui-check\]" "$l" | grep -v " 0 issue" && fail "layout issues"
    no_errors "$l" || fail "errors in $(basename "$l")"
  done
  return 0
}
stage_taps() {
  local L="$D/taps.log"
  settings_for taps '{"access":{"asked":true},"controls":{"charge":{"keys":[{"t":"key","code":72},null,null],"pad":[null,null]}}}'
  gd --quit-after 9000 -- --solo --zone=hub --weapon=bow --input-script="$ROOT/scripts/input/taps.txt" --profile=taps >"$L" 2>&1
  grep -q "\[input\] quit" "$L" || fail "the script did not finish"
  grep "state wheel:" "$L" | grep -q "screen=overlay" || fail "a tap of Ping did not open the wheel"
  grep "state picked:" "$L" | grep -q "screen=none" || fail "Jump did not pick from the wheel"
  grep "state cancelled:" "$L" | grep -q "screen=none" || fail "Esc did not close the wheel"
  [ "$(grep -o "ping sent kind=.*" "$L" | tr '\n' ',')" = "ping sent kind=Help!,ping sent kind=Here," ] || fail "pings: $(grep "ping sent" "$L" | tr '\n' ',')"
  [ "$(st_x "$L" aim)" = "$(st_x "$L" aim-held)" ] || fail "the aim was not on after a tap"
  [ "$(st_x "$L" aim-held)" != "$(st_x "$L" aim-off)" ] || fail "the second tap did not end the aim"
  local n f
  n=$(sed -n '/holding Attack/,/one press/p' "$L" | grep -c "\[ranged\] loose")
  f=$(sed -n '/one press/,/a tap runs/p' "$L" | grep -c "\[ranged\] loosed .*full")
  [ "$n" -ge 3 ] || fail "holding Attack loosed $n arrows"
  [ "$f" = 3 ] || fail "one press of the charged attack loosed $f arrows, not one volley of 3"
  [ "$(st_x "$L" aim-off)" != "$(st_x "$L" runs)" ] || fail "a tap did not run on"
  [ "$(st_x "$L" after-menu)" = "$(st_x "$L" still)" ] || fail "still running after a menu"
  no_errors "$L" || fail "errors in the run"
}

stage_taps-magic() {
  local w L part
  for w in wisplamp censer; do
    L="$D/$w.log"
    settings_for "taps-$w" '{"access":{"asked":true},"controls":{"charge":{"keys":[{"t":"key","code":72},null,null],"pad":[null,null]}}}'
    gd --quit-after 9000 -- --solo --zone=hub --weapon="$w" --input-script="$ROOT/scripts/input/taps_magic.txt" --profile="taps-$w" >"$L" 2>&1
    grep -q "\[input\] quit" "$L" || fail "$w: the script did not finish"
    no_errors "$L" || fail "$w: errors in the run"
  done
  count() { sed -n "/$2/,/$3/p" "$1" | grep -cE "$4"; } # log from to what
  L="$D/wisplamp.log"
  for part in "holding Attack,one press" "holding the mouse,log done"; do
    [ "$(count "$L" "${part%,*}" "${part#*,}" "\[magic\] special .* bright")" -ge 2 ] || fail "wisplamp, ${part%,*}: not burst after burst in the gold"
  done
  grep -q "\[magic\] guttered" "$L" && fail "wisplamp: went dark by itself"
  [ "$(count "$L" "one press" "holding the mouse" "\[magic\] wisp out")" = 1 ] || fail "wisplamp: one press is not one wisp"
  L="$D/censer.log"
  [ "$(count "$L" "holding Attack" "one press" "\[magic\] cast ")" -ge 8 ] || fail "censer: holding Attack does not go on throwing"
  [ "$(count "$L" "holding Attack" "one press" "\[magic\] special ")" = 0 ] || fail "censer: holding Attack poured the special"
  [ "$(count "$L" "holding the mouse" "log done" "\[magic\] cast ")" -ge 5 ] || fail "censer: holding the mouse does not go on throwing"
  for L in "$D/wisplamp.log" "$D/censer.log"; do
    [ "$(count "$L" "one press" "holding the mouse" "\[magic\] special ")" = 1 ] || fail "$L: one press of the charged attack did not pour the special once"
  done
}

stage_osk-chat() {
  local L="$D/chat.log"
  start_server
  settings_for oskchat '{"access":{"asked":true}}'
  gd -- --connect="$URL" --world=oskchat --zone=hub --name=Pad --input-script="$ROOT/scripts/input/osk_chat.txt" --profile=oskchat >"$L" 2>&1
  grep -q "\[input\] quit" "$L" || fail "the script did not finish"
  grep -q "\[osk\] Done: 3 characters" "$L" || fail "nothing typed"
  [ "$(grep -c "sent chat: g g" "$L")" = 1 ] && [ "$(grep -c "sent chat:" "$L")" = 2 ] || fail "not exactly the two lines sent"
  grep "state chat:" "$L" | grep -q "screen=overlay" || fail "no chat line"
  grep "state sent:" "$L" | grep -q "screen=none" || fail "the chat line stayed"
  [ "$(st_x "$L" sent)" != "$(st_x "$L" walked)" ] || fail "the game did not get its input back"
  grep "state cancelled:" "$L" | grep -q "screen=none" || fail "cancel left the chat line open"
  grep "state held:" "$L" | grep -q "screen=none" || fail "the game had its input back while Enter was down"
  grep "state let-go:" "$L" | grep -q "screen=pause" || fail "no input after Enter came up"
  grep "\[ui-check\]" "$L" | grep -v " 0 issue" && fail "layout issues"
  no_errors "$L" || fail "errors in the run"
}
st_swings() { grep "\[input\] state $2:" "$1" | grep -o "swings=[0-9]*" | cut -d= -f2; }
# x of the player at `state $2` of log $1.
st_x() { grep "\[input\] state $2:" "$1" | grep -o "pos=[0-9-]*"; }

stage_ui-audit() {
  # The UI tour opens every screen it can reach solo and runs the layout check on each
  # (nodes/ui_check.rs); once with keyboard prompts and once with gamepad prompts.
  # (An event is on all the while. Not one a minute: events go by the wall clock, and where one ended and the
  # next began its results lay over whatever screen the tour had come to.)
  local p
  for p in $(seq 7200 97 12000); do [ $(($(date +%s) % p)) -lt 5000 ] && break; done
  local ev="--world-event=rush@ivy_cistern:$p:$((p - 1))"
  gd --quit-after 20000 -- --ui-tour "$ev" --profile=ui-kb >"$D/kb.log" 2>&1 &
  local K=$!
  gd --quit-after 20000 -- --ui-tour --ui-tour-pad "$ev" --profile=ui-pad >"$D/pad.log" 2>&1
  wait "$K"
  # Settings -> Video -> UI scale and Settings -> Access (larger text, high contrast).
  gd --quit-after 20000 -- --ui-tour --ui-tour-ui=125 "$ev" --profile=ui-125 >"$D/ui125.log" 2>&1 &
  K=$!
  gd --quit-after 20000 -- --ui-tour --ui-tour-ui=150 --ui-tour-pad "$ev" --profile=ui-150 >"$D/ui150.log" 2>&1
  wait "$K"
  gd --quit-after 20000 -- --ui-tour --ui-tour-large-text "$ev" --profile=ui-large >"$D/large.log" 2>&1 &
  K=$!
  gd --quit-after 20000 -- --ui-tour --ui-tour-large-text --ui-tour-ui=150 --ui-tour-contrast "$ev" --profile=ui-lc >"$D/large150.log" 2>&1
  wait "$K"
  gd --quit-after 20000 -- --ui-tour --ui-tour-largest-text "$ev" --profile=ui-largest >"$D/largest.log" 2>&1 &
  K=$!
  gd --quit-after 20000 -- --ui-tour --ui-tour-plain-font "$ev" --profile=ui-plain >"$D/plain.log" 2>&1
  wait "$K"
  gd --quit-after 20000 -- --ui-tour --ui-tour-plain-font --ui-tour-large-text "$ev" --profile=ui-pl >"$D/plainlarge.log" 2>&1 &
  K=$!
  gd --quit-after 20000 -- --ui-tour --ui-tour-plain-font --ui-tour-largest-text --ui-tour-ui=150 --ui-tour-contrast "$ev" --profile=ui-plc >"$D/plain150.log" 2>&1
  wait "$K"
  grep -q "started .*largest true, plain font true, high contrast true" "$D/plain150.log" || fail "the tour did not turn the plain typeface on"
  for v in kb pad ui125 ui150 large large150 largest plain plainlarge plain150; do
    grep -q "\[ui-tour\] total" "$D/$v.log" || fail "$v: the UI tour did not finish"
    if ! grep -q "\[ui-tour\] total 0 issue" "$D/$v.log"; then
      grep "\[ui-check\]" "$D/$v.log" | grep -v " 0 issue" | head -20
      fail "$v: layout issues: $(grep "\[ui-tour\] total" "$D/$v.log")"
    fi
    no_errors "$D/$v.log" || fail "errors in the $v UI tour"
  done
}

stage_rpg() {
  gd --quit-after 20000 -- --solo --rpg-selftest --zone=hub --profile=smoke-rpg >"$D/rpg.log" 2>&1
  grep -q "rpg self-test ok" "$D/rpg.log" || fail "rpg self-test"
  no_errors "$D/rpg.log" || fail "errors in rpg run"
}

stage_econ() {
  gd --quit-after 20000 -- --solo --econ-selftest --zone=hub --profile=smoke-econ >"$D/econ.log" 2>&1
  grep -q "economy self-test ok" "$D/econ.log" || fail "economy self-test"
  no_errors "$D/econ.log" || fail "errors in economy run"
}

# Stacks and pieces in the bag and the stash of profile $1's files.
goods_of() {
  python3 - "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg" "$1" <<'PY'
import glob, json, sys
c = json.load(open(glob.glob(f"{sys.argv[1]}/characters_{sys.argv[2]}/*.json")[0]))["character"]
a = json.load(open(f"{sys.argv[1]}/characters_{sys.argv[2]}.account.json"))["account"]
both = [i for i in c["bag"] + a["stash"] if i]
print(len(both), sum(i.get("count", 1) for i in both))
PY
}

# The bag's and the stash's page in script $2 with profile $1; its log is $D/$1.log.
bag_pages() {
  gd --quit-after 9000 -- --solo --zone=hub --quest-at=44,22 --many-items=300 --speech-log --input-script="$ROOT/scripts/input/$2" --profile="$1" >"$D/$1.log" 2>&1
  grep -q "\[input\] done" "$D/$1.log" || fail "the input script did not finish"
  grep -q "\[ui\] station opened: Stash" "$D/$1.log" || fail "the stash did not open"
  ! grep "\[ui-check\]" "$D/$1.log" | grep -v " 0 issue" || fail "layout issues"
  ! grep "unnamed focusable control" "$D/$1.log" || fail "a control without a name"
  no_errors "$D/$1.log" || fail "errors in the run"
}

# Fails unless log $1 has these lines in this order.
in_order() {
  local L="$1" at=0 n
  shift
  for n in "$@"; do
    n="$(awk -v at="$at" -v p="$n" 'NR > at && index($0, p) {print NR; exit}' "$L")"
    [ -n "$n" ] || fail "missing, or not in this place: $1 (after line $at)"
    at="$n"; shift
  done
}

stage_bag-keys() {
  bag_pages bag-keys bag_keys.txt
  local L="$D/bag-keys.log"
  in_order "$L" "Show: Weapons, shows" "Show: Armour, shows" "Show: Weapons, shows" "Show: All, shows 300 of 300" \
    "[ui] Bag: highest level first" "[ui] Bag: lowest level first" "focus | Empty slot" "'Really destroy?'" \
    "[ui] station opened: Stash" "Newest, newest first" "[ui] Stash: Took " "[ui] station closed: Stash"
  ! grep -q "\[ui\] Destroyed\|\[ui\] Dropped" "$L" || fail "a thing went without a second press"
  sed -n '/the wheel leaves the row in focus/,$p' "$L" | grep "\[input\] focus: " | grep -qv "focus: none" || fail "after the wheel nothing had the focus"
  # What was put there at the start, and what the character had.
  [ "$(goods_of bag-keys | cut -d' ' -f1)" -ge 599 ] || fail "things are gone: $(goods_of bag-keys)"
  python3 - "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/settings_bag-keys.json" <<'PY' || fail "the pages' choices were not kept"
import json, sys
l = json.load(open(sys.argv[1]))["lists"]
assert l["bag"] == {"sort": "level", "back": True, "show": "all"} and l["stash"]["sort"] == "newest" and l["chest"]["sort"] == "kind", l
PY
}

stage_bag-pad() {
  bag_pages bag-pad bag_pad.txt
  local L="$D/bag-pad.log" name
  in_order "$L" "Show: Other, shows" "Show: All, shows 300 of 300" "[ui] Bag: dearest first" "[ui] Bag: cheapest first" \
    "[ui] station opened: Stash" "[ui] Stash: Stored " "Newest, newest first" "[ui] Stash: Took "
  name="$(grep -o "\[ui\] Stash: Stored .*" "$L" | cut -d' ' -f4-)"
  grep -qF "[ui] Stash: Took $name" "$L" || fail "the newest thing in the stash was not $name"
}

stage_bag-many() {
  local L="$D/many.log" F
  gd --quit-after 9000 -- --solo --zone=hub --many-items=5000 --bag-measure --profile=bag-many >"$L" 2>&1
  grep -q "\[bag\] measured all: 5003 and 4999 stacks" "$L" || fail "not all of it was done, or something is gone"
  no_errors "$L" || fail "errors with 5000 stacks"
  # (A debug build on a busy machine: only what would be a mistake in the way it is done.)
  # Waiting for the disk, which the game never does in play, is the machine's own time.
  awk '/\[bag\] measured .*: [0-9.]+ ms/ && $(NF-1) > (/wait for the disk/ ? 8000 : 1500) {print; bad = 1} END {exit bad}' "$L" || fail "something took far too long"
  # What 0.5.1 kept back for want of room.
  F="$(ls "$XDG_DATA_HOME"/godot/app_userdata/coop-action-rpg/characters_bag-many/*.json)"
  python3 - "$F" <<'PY'
import json, sys
s = json.load(open(sys.argv[1]))
s["character"]["minis_owed"] = [{"def": 201}]
s["character"].setdefault("coop", {}).setdefault("custody", {})["owed"] = [{"def": 901, "count": 2}]
json.dump(s, open(sys.argv[1], "w"))
PY
  gd --quit-after 900 -- --solo --zone=hub --profile=bag-many >"$D/owed.log" 2>&1
  python3 - "$F" <<'PY' || fail "what waited for room did not arrive"
import json, sys
c = json.load(open(sys.argv[1]))["character"]
assert not c.get("minis_owed") and not c["coop"]["custody"].get("owed"), "still waiting"
assert sum(1 for i in c["bag"] if i) >= 5004
PY
  no_errors "$D/owed.log" || fail "errors after the restart"
}

# The last board logged in $1, without the day and the places.
board_of() { grep -o "\[bounty\] board .*" "$1" | tail -1 | sed 's/^.*\]: //'; }

stage_bounty-board() {
  # (Day 20001 has a hunt first, alone and in world "board21": not Shellgrubs, the beginner's. New
  # foe kinds change the draw: then pick another day or world.)
  local C=(--zone=hub --shop-day=20001 --input-script="$ROOT/scripts/input/bounty_board.txt") rest n
  gd --quit-after 3000 -- --solo "${C[@]}" --quest-at=36,22 --profile=bb-new >"$D/new.log" 2>&1
  gd --quit-after 3000 -- --solo "${C[@]}" --profile=bb-road \
    --console="god; tp mossgate_walk; wait 1; tp hub; wait 1; goto 584 368" >"$D/road.log" 2>&1
  gd --quit-after 3000 -- --solo "${C[@]}" --profile=bb-late --console="unlock map; goto 584 368" >"$D/late.log" 2>&1
  for n in new road late; do
    grep -q "\[ui-check\] taken" "$D/$n.log" || fail "$n: the script did not get to the end"
    ! grep -E "\[ui-check\] .*: [1-9][0-9]* issue" "$D/$n.log" || fail "$n: layout issues on the board"
    no_errors "$D/$n.log" || fail "$n: errors in the log"
    echo "   $n: $(board_of "$D/$n.log")"
  done
  # Never been anywhere: the hunt says so and can't be taken; the other notices are there.
  [[ "$(board_of "$D/new.log")" == "no hunt yet | "*" | "* ]] || fail "a new character's board"
  grep -q "\[challenge\] also today: Bounty: a hunt, once you have been out | " "$D/new.log" || fail "the challenges' page has no gap for the hunt"
  ! grep -q "Bounty Board: Accepted" "$D/new.log" || fail "accepted a hunt that isn't one"
  # After the first road its foes, after every road the day's draw; each can be taken.
  grep -q "\[bounty\] board day=20001 zones=2 hunts=\[shellgrub\]: Defeat [0-9]* Shellgrubs | " "$D/road.log" || fail "no hunt for the first road"
  grep -q "Bounty Board: Accepted: Defeat [0-9]* Shellgrubs" "$D/road.log" || fail "the first hunt could not be taken"
  grep -q "Bounty Board: Accepted: Defeat " "$D/late.log" || fail "the late hunt could not be taken"
  [ "$(board_of "$D/late.log" | cut -d'|' -f1)" != "$(board_of "$D/road.log" | cut -d'|' -f1)" ] || fail "the travelled character has the beginner's hunt"
  # The rest of the board is everyone's.
  rest="$(board_of "$D/new.log" | cut -d'|' -f2-)"
  for n in road late; do
    [ "$(board_of "$D/$n.log" | cut -d'|' -f2-)" = "$rest" ] || fail "$n: other notices than the new character"
  done
  # Online, in one world on one day: each sees their own hunt.
  start_server --allow-dev
  gd -- --connect="$URL" --world=board21 --name=Alpha "${C[@]}" --profile=bb-a --console="waitfor welcome; unlock map; goto 584 368" >"$D/a.log" 2>&1 &
  local A=$!
  gd -- --connect="$URL" --world=board21 --name=Bravo "${C[@]}" --profile=bb-b \
    --console="waitfor welcome; god; tp mossgate_walk; wait 1; tp hub; wait 1; goto 584 368" >"$D/b.log" 2>&1 &
  local B=$!
  for n in a b; do
    wait_log "$D/$n.log" "\\[ui-check\\] taken" 300 || fail "$n: no board online"
    echo "   $n: $(board_of "$D/$n.log")"
  done
  wait "$A" "$B" 2>/dev/null
  [ "$(board_of "$D/a.log" | cut -d'|' -f2-)" = "$(board_of "$D/b.log" | cut -d'|' -f2-)" ] || fail "friends have different shared notices"
  [ "$(board_of "$D/a.log")" != "$(board_of "$D/b.log")" ] || fail "both have the same hunt"
  grep -q "\[bounty\] board .* hunts=\[shellgrub\]: .*Shellgrubs" "$D/b.log" || fail "Bravo's hunt is not from the road"
  for n in a b; do no_errors "$D/$n.log" || fail "errors in $n"; done
}

stage_kit() {
  gd --quit-after 3600 -- --solo --bot --fight --kit-bot --learn-all --kindle-full --bar=cinder_bolt,rootquake,spore_veil --relics=venom_gland --zone=rootwound --hurt-self=6 --respawn=12 --hit-mul=3 --profile=smoke-kit >"$D/kit.log" 2>&1
  grep -q "\[ability\] kit: bar=\[Cinder Bolt, Rootquake, Spore Veil\]" "$D/kit.log" || fail "ability bar not set up"
  grep -q "\[ability\] cast " "$D/kit.log" || fail "no ability was cast"
  grep -q "\[ability\] hit e=" "$D/kit.log" || fail "no ability hit an enemy"
  grep -qE "\[effect\] e=[0-9]+ \+(burn|stagger|poison)" "$D/kit.log" || fail "no status landed on an enemy"
  grep -q "\[combat\] kill e=" "$D/kit.log" || fail "ability bot killed nothing"
  grep -q "\[kindle\] mend complete" "$D/kit.log" || fail "Hearthmend never completed"
  grep -q "\[ability\] special " "$D/kit.log" || fail "no charged heavy special"
  no_errors "$D/kit.log" || fail "errors in the ability run"
  echo "   casts: $(grep -c "\[ability\] cast " "$D/kit.log")  ability hits: $(grep -c "\[ability\] hit e=" "$D/kit.log")  statuses: $(grep -cE "\[effect\] e=[0-9]+ \+" "$D/kit.log")"
}

stage_skills() {
  # A fight bot runs, jumps and fights: the right skills gain XP (running -> stride, jumps/dashes
  # -> vaulting, hits/kills -> the wielded short blade's skill), a kill's XP is split, a skill
  # levels up, and the skill bot buys a Stride node that changes run speed.
  # (World events pinned to the hub: a scheduled one in Mossgate Walk toughened the enemies
  # mid-stage depending on the wall clock, and the weapon skill never levelled.)
  gd --quit-after 3600 -- --solo --bot --fight --zone=mossgate_walk --hit-mul=3 --respawn=12 --skill-bot --skill-xp=stride:470 --world-event=vigil@hub:100000:60 --profile=smoke-skills >"$D/skills.log" 2>&1
  local L="$D/skills.log"
  grep -q "\[skills\] data: 30 skills" "$L" || fail "skills data not loaded"
  for k in stride vaulting thornblade; do
    [ "$(grep -cE "\[skills\] xp .*$k\+[0-9]+" "$L")" -ge 2 ] || fail "no $k XP in play"
  done
  grep -qE "\[skills\] kill xp=[0-9]+ lvl=[0-9]+ \(own\) -> .*thornblade\+" "$L" || fail "kill XP did not go to the weapon skill"
  grep -qE "\[skills\] level up thornblade 1 -> [0-9]+" "$L" || fail "weapon skill never levelled up"
  local BOUGHT
  BOUGHT=$(grep -oE "\[skills\] bought stride/light_feet rank 1: speed [0-9.]+ -> [0-9.]+" "$L" | head -1)
  [ -n "$BOUGHT" ] || fail "skill bot did not buy the first Stride node"
  echo "$BOUGHT" | awk '{ if (!($(NF) > $(NF-2))) exit 1 }' || fail "Stride node did not raise run speed ($BOUGHT)"
  grep -qE "\[skills\] avatar speed_mul now 1\.0[1-9]" "$L" || fail "faster run speed not applied to the avatar"
  no_errors "$L" || fail "errors in the skills run"
}

stage_migrate() {
  # A version-4 save (one level 22, Might/Vigor/Agility spent, a hammer) loads as skills.
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  mkdir -p "$UD/characters_smoke-mig"
  cat >"$UD/characters_smoke-mig/old-hero.json" <<'JSON'
{"version": 4, "character": {"name": "Old Hero", "level": 22, "xp": 3000,
 "attributes": {"might": 30, "vigor": 24, "agility": 9}, "points": 0, "coins": 77,
 "equipment": {"Weapon": {"def": 103, "ilvl": 20}},
 "kit": {"learned": ["cinder_bolt", "moonhook"], "bar": ["moonhook", null, null]}}}
JSON
  gd --quit-after 600 -- --solo --zone=hub --profile=smoke-mig >"$D/migrate.log" 2>&1
  grep -qE "\[save\] migrated v4 save 'Old Hero': combat (2[2-9]|3[0-9]) total [0-9]+ unspent [0-9]+ wall_jump=true double_jump=true skills=\[stonebreak 27" "$D/migrate.log" || fail "v4 save not migrated fairly"
  grep -q "Session started (solo) as Old Hero" "$D/migrate.log" || fail "migrated character did not play"
  no_errors "$D/migrate.log" || fail "errors loading a migrated save"
  grep -q '"version": 5' "$UD/characters_smoke-mig/old-hero.json" || fail "migrated save was not written back as v5"
}

stage_saves() {
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  # Two sessions make a save and its backup; then the save is torn (as by a crash).
  gd --quit-after 300 -- --solo --zone=hub --name=Tess --profile=sv >"$D/s1.log" 2>&1
  gd --quit-after 300 -- --solo --zone=hub --profile=sv >"$D/s2.log" 2>&1
  local f="$UD/characters_sv/tess.json"
  [ -f "$f" ] && [ -f "$f.bak" ] || fail "no save + backup after two sessions"
  : >"$f"
  gd --quit-after 300 -- --solo --zone=hub --profile=sv >"$D/s3.log" 2>&1
  grep -q "unreadable; loaded its backup" "$D/s3.log" || fail "a torn save did not fall back to its backup"
  grep -q "Session started (solo) as Tess" "$D/s3.log" || fail "the character was lost after a torn save"
  # An account file from a newer game version stays byte-for-byte untouched.
  local acct="$UD/characters_sv.account.json"
  echo '{"version": 99, "account": {"vault": 12345}}' >"$acct"
  local before
  before=$(cksum <"$acct")
  gd --quit-after 600 -- --solo --zone=hub --profile=sv >"$D/s4.log" 2>&1
  [ "$(cksum <"$acct")" = "$before" ] || fail "a newer-version account file was overwritten"
  grep -q "newer game version" "$D/s4.log" || fail "no warning about the newer account file"
  for l in s1 s2 s3 s4; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_prof-migrate() {
  # A v5 save from before the professions (18 skills, Total 109, no `prof` field): the six profession
  # three ranged and three magic skills start at 1 (Total 121) and the relic slots stay at 2 (unshifted thresholds give 3).
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  mkdir -p "$UD/characters_smoke-v5"
  cat >"$UD/characters_smoke-v5/smith.json" <<'JSON'
{"version": 5, "character": {"name": "Smith", "coins": 55,
 "skills": {"xp": {"thornblade": 844890, "barkhide": 445790, "stride": 208890, "anvilwork": 208890}, "trees": {}},
 "equipment": {"Weapon": {"def": 101}}}}
JSON
  gd --quit-after 300 -- --solo --zone=hub --profile=smoke-v5 >"$D/v5.log" 2>&1
  grep -qE "\[prof\] professions: delving 1 foraging 1 angling 1 scrounging 1 hearthcraft 1 stillwork 1 total 121 relic_slots=2" "$D/v5.log" || fail "pre-professions save: new skills / relic slots"
  grep -q "Session started (solo) as Smith" "$D/v5.log" || fail "pre-professions character did not play"
  no_errors "$D/v5.log" || fail "errors loading a pre-professions save"
  grep -q '"prof"' "$UD/characters_smoke-v5/smith.json" || fail "the professions state was not saved"
}

stage_prof() {
  local L="$D/prof.log"
  gd --quit-after 2400 -- --solo --zone=hub --prof-test --skill-xp=foraging:7000 --challenge-day=20812 --challenge-set=craft/hearthcraft:100,craft/stillwork:100 --profile=smoke-prof >"$L" 2>&1
  grep -q "\[prof\] self-test ok" "$L" || fail "professions self-test did not finish"
  grep -q "\[prof\] zone hub: 5 nodes, stations \[kitchen, still, campfire\]" "$L" || fail "hub nodes / stations not built"
  for k in delving foraging angling scrounging; do
    grep -qE "\[prof\] harvest hub/node[0-9]+ .* xp=$k\+[0-9]+" "$L" || fail "no $k harvest"
    grep -qE "\[skills\] xp .*$k\+[0-9]+" "$L" || fail "no $k XP"
  done
  for k in hearthcraft stillwork; do
    grep -qE "\[prof\] crafted [a-z_]+ x[0-9]+ .* xp=$k\+[0-9]+" "$L" || fail "no $k craft"
  done
  grep -qE "\[skills\] xp .*anvilwork\+[0-9]+" "$L" || fail "smelting gave no Anvilwork XP"
  grep -q "\[prof\] focus hit: Perfect" "$L" || fail "the focus hit was not perfect"
  grep -qE "\[prof\] crafted cook_grilled_mudskip x1 fine=1" "$L" || fail "no fine batch from the focus hit"
  grep -q "\[prof\] ate Grilled Mudskip" "$L" || fail "could not eat a meal"
  grep -q "\[prof\] coated the weapon" "$L" || fail "no coating"
  grep -q "\[prof\] learned recipe" "$L" || fail "recipe note not learned"
  grep -q "\[prof\] threw Spore Bomb" "$L" || fail "no bomb thrown"
  grep -q "\[prof\] hook gathered" "$L" && grep -q "\[prof\] hook crafted" "$L" && grep -q "\[prof\] hook caught" "$L" || fail "quest hooks not called"
  # A challenge counts what is made while the station is up and pauses the game: at once, once.
  local made
  for k in hearthcraft stillwork; do
    made=$(grep -oE "\[prof\] hook crafted [a-z_]+ \($k\) .* x[0-9]+" "$L" | grep -oE "[0-9]+$" | awk '{n += $1} END {print n + 0}')
    grep -B1 "\[prof\] hook crafted [a-z_]* ($k)" "$L" | grep -q "\[challenge\] step daily 20812/. craft/$k " || fail "a $k craft did not count at once"
    [ "$(grep "\[challenge\] step daily 20812/. craft/$k " "$L" | tail -1 | grep -oE "[0-9]+/100" | cut -d/ -f1)" = "$made" ] || fail "$k: $made made, but counted otherwise"
  done
  no_errors "$L" || fail "errors in the professions run"
  # A fishing check knocked out by a hit, then quitting at once: nothing left behind.
  local I="$D/prof-interrupt.log"
  gd --quit-after 1200 -- --solo --zone=hub --prof-test=interrupt --prof-bot --profile=smoke-prof-int >"$I" 2>&1
  grep -qE "\[prof\] interrupted at hub/node[0-9]+" "$I" || fail "the fishing check was not interrupted by the hit"
  grep -qE "\[prof\] test: interrupted check busy=false orphans before=([0-9]+) after=\1$" "$I" ||
    fail "the interrupted check left orphan nodes"
  ! grep -qE "leaked at exit|resources still in use" "$I" || fail "objects leaked after the interrupted check"
  no_errors "$I" || fail "errors in the interrupted check"
  echo "   $(grep -c "\[prof\] harvest " "$L") harvests, $(grep -c "\[prof\] crafted " "$L") crafts"
}

stage_charts() {
  local l
  gd --quit-after 2400 -- --solo --zone=mossgate_walk --chart-give=plain:mossgate_walk --chart-bot --invulnerable --seed=5 --profile=ch-a >"$D/plain.log" 2>&1 &
  local A=$!
  gd --quit-after 9000 -- --solo --zone=mossgate_walk --chart-give=riddled --chart-bot --bot --fight --hit-mul=50 --invulnerable --seed=3 --profile=ch-b >"$D/hunt.log" 2>&1 &
  local B=$!
  gd --quit-after 6000 -- --solo --zone=hub --chart-give=torn:crucible_hall --chart-bot --bot --fight --hit-mul=50 --invulnerable --seed=7 --profile=ch-c >"$D/torn.log" 2>&1
  wait "$A" "$B"
  for l in plain hunt torn; do
    grep -q "\[game\] You've found what Halfpace hid!" "$D/$l.log" || { grep "\[chart\]" "$D/$l.log" | tail; fail "$l: not followed to its end"; }
    [ "$(grep -o "\[chart\] share of [0-9a-f]*" "$D/$l.log" | sort | uniq -d | wc -l)" = 0 ] || fail "$l: paid twice for one chart"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
  [ "$(grep -c "\[chart\] share of" "$D/hunt.log")" -ge 3 ] || fail "the hunt had fewer than three places"
  grep -q "is guarded" "$D/hunt.log" && grep -q "the guards of .* are down" "$D/hunt.log" || fail "no guards on the whole hunt"
}

stage_charts-quest() {
  local L="$D/quest.log" want
  gd --quit-after 12000 -- --solo --zone=hub --name=Wren --invulnerable --quest-done=first_light,lost_lines --quest-flags=tamsin_rescued --quest-play=short_legs --chart-bot --seed=5 --profile=ch-q >"$L" 2>&1
  for want in "\[dialogue\] chose: What are all those scraps?" "\[quest\] started short_legs" "\[chart\] got [0-9a-f]* Plain" \
      "\[chart\] share of .* ours=true" "\[dialogue\] end tamsin_short_done" "\[quest\] complete short_legs" "\[quest-test\] short_legs done"; do
    grep -qE -- "$want" "$L" || { grep -E "quest|dialogue|chart" "$L" | tail -15; fail "missing '$want'"; }
  done
  no_errors "$L" || fail "errors in the quest"
}

stage_charts-input() {
  local K="$D/keys.log" P="$D/pad.log" l
  gd --quit-after 6000 -- --solo --zone=mossgate_walk --chart-give=plain:mossgate_walk:77:20 --invulnerable --prof-bot --speech-log --seed=5 --input-script="$ROOT/scripts/input/charts.txt" --profile=ch-k >"$K" 2>&1 &
  local A=$!
  gd --quit-after 6000 -- --solo --zone=mossgate_walk --chart-give=scraps --invulnerable --prof-bot --seed=5 --speech-log --input-script="$ROOT/scripts/input/charts_pad.txt" --profile=ch-p >"$P" 2>&1
  wait "$A"
  for l in "$K" "$P"; do
    grep -q "\[input\] script done" "$l" || fail "$(basename "$l"): the script did not finish"
    grep -q "\[ui\] station opened: Halfpace's Charts" "$l" || fail "$(basename "$l"): the menu's button did not open the page"
    ! grep "\[ui-check\]" "$l" | grep -qv " 0 issue" || fail "layout issues: $(grep "\[ui-check\]" "$l" | grep -v " 0 issue" | head -3)"
    no_errors "$l" || fail "errors in $(basename "$l")"
  done
  grep -q "\[chart\] probed: " "$K" || fail "keys: Up did not dig in the wrong place"
  grep -q "\[chart\] share of .* ours=true" "$K" || { grep -E "\[chart\]|state" "$K"; fail "keys: no share of the cache"; }
  grep -q "\[speech\].*Plain Halfpace Chart" "$K" || fail "read aloud: the chart is not said"
  grep -q "\[speech\].*The picture: .*The cross is " "$P" || fail "read aloud: the picture is not described"
  grep -q "Pieced together: Plain Halfpace Chart" "$P" || fail "pad: the scraps were not pieced together"
  grep -q "Folded it up" "$P" || fail "pad: the chart was not folded up"
  grep -q "\[chart\] \(probed\|digging\)" "$P" || fail "pad: D-pad up did not dig"
}

stage_charts-left() {
  local P n before after want G=(--solo --chart-give=plain:mossgate_walk:61:20 --zone=mossgate_walk --invulnerable --seed=5)
  brought() { grep -cE "^\[loot\] Brought along: " "$1"; }
  # What a share is worth, as the log tells it: coins and things.
  share_of() { grep -oE "^\[chart\] share of .*" "$1" | python3 -c '
import re, sys
t = sys.stdin.read()
print(sum(map(int, re.findall(r"Coins\((\d+)\)", t))), sum(map(int, re.findall(r"count: (\d+)", t))))'; }
  for P in travel closed; do
    # Dug up, and the game is closed before the cache is opened: nothing is paid, the chart is still there.
    gd --quit-after 3600 -- "${G[@]}" --quest-at=61,20 --prof-bot --profile="ch-l-$P" --input-script="$ROOT/scripts/input/charts_dig.txt" \
      --console="waitfor cache 30; quit" >"$D/$P-dug.log" 2>&1
    grep -q "^\[chart\] .* lies open" "$D/$P-dug.log" || fail "$P: nothing was dug up"
    ! grep -q "^\[chart\] share of" "$D/$P-dug.log" || fail "$P: paid before it was opened"
    before=$(goods_in_bag "ch-l-$P")
    # The same place again (and a second chart of the same number): a share, and we are off at once.
    gd --quit-after 3600 -- "${G[@]}" --chart-bot --profile="ch-l-$P" \
      --console="waitfor share 30; $([ "$P" = travel ] && echo "tp hub; wait 2; ")quit" >"$D/$P-share.log" 2>&1
    [ "$(grep -c "^\[chart\] share of" "$D/$P-share.log")" = 1 ] || fail "$P: not one share"
    [ "$(brought "$D/$P-share.log")" = 1 ] || fail "$P: came along $(brought "$D/$P-share.log") times"
    # (One chart was given and one went for the share.)
    want=$(echo "$before $(share_of "$D/$P-share.log")" | awk '{print $1+$4, $2+$5, 0}')
    after=$(goods_in_bag "ch-l-$P")
    [ "$after" = "$want" ] || fail "$P: coins and things $after, expected $want (before: $before)"
    # Back after a restart, where it lay, and away: no second time.
    gd --quit-after 2400 -- --solo --zone=mossgate_walk --seed=5 --profile="ch-l-$P" --console="wait 2; tp hub; wait 1; quit" >"$D/$P-back.log" 2>&1
    [ "$(brought "$D/$P-back.log")" = 0 ] || fail "$P: came along again"
    [ "$(goods_in_bag "ch-l-$P")" = "$want" ] || fail "$P: after a restart $(goods_in_bag "ch-l-$P"), expected $want"
    # The same chart dug again, with real keys.
    gd --quit-after 2400 -- "${G[@]}" --quest-at=61,20 --prof-bot --profile="ch-l-$P" --input-script="$ROOT/scripts/input/charts_again.txt" >"$D/$P-again.log" 2>&1
    grep -q "^\[chart\] paid already" "$D/$P-again.log" || fail "$P: Up did not dig in the place"
    ! grep -qE "^\[chart\] (share of|.* lies open|digging)" "$D/$P-again.log" || fail "$P: the same chart paid again"
    [ "$(goods_in_bag "ch-l-$P" | cut -d' ' -f1)" = "${want%% *}" ] || fail "$P: coins for the same chart"
    for n in dug share back again; do no_errors "$D/$P-$n.log" || fail "errors in $P-$n.log"; done
  done
}

stage_lamps-solo() {
  local z l N T F=(--solo --bot --fight --stay --route= --hit-mul=50 --invulnerable --prof-bot --lamp-bot --lamp-quit --seed=5) P=()
  # Together these zones have every reason there is.
  local Z=(mossgate_walk hollow_drop sunken_belfry)
  for z in "${Z[@]}"; do
    gd --quit-after 9000 -- "${F[@]}" --zone="$z" --profile="lamp-$z" >"$D/$z.log" 2>&1 &
    P+=($!)
  done
  wait "${P[@]}"
  cat "$D"/*.log >"$D/all.txt"
  for l in dry nested crooked choked shy named; do
    grep -q "\[lamp\] post [0-9]* ($l) stands at 100" "$D/all.txt" || fail "no $l post was put right"
  done
  for z in "${Z[@]}"; do
    l="$D/$z.log"
    grep -q "\[lamp\] bot: done in $z" "$l" || { grep "\[lamp\]" "$l" | tail -5; fail "$z: not every post carries a lamp"; }
    N=$(grep -c "\[lamp\] lit $z/[0-9]* alone" "$l")
    [ "$N" -ge 1 ] && [ "$(grep -c "\[lamp\] mended $z/" "$l")" = "$N" ] || fail "$z: $N lamps, not as many paid for"
    [ "$(grep -c "\[lamp\] dressed $z/" "$l")" = "$N" ] || fail "$z: not every lamp was dressed"
    no_errors "$l" || fail "errors in $z"
  done
  # A blow in the middle of building: the strip is gone, what was chosen is kept.
  gd --quit-after 3000 -- --solo --stay --zone=mossgate_walk --bot --fight --route= --hit-mul=50 --prof-bot --lamp-bot=1 --lamp-hurt --lamp-quit --seed=5 --profile=lamp-hurt >"$D/hurt.log" 2>&1
  grep -A3 "\[lamp\] bot: a blow of Some" "$D/hurt.log" | grep -q "a blow closes the strip" || { grep "\[lamp\]" "$D/hurt.log" | tail -5; fail "a blow does not close the strip"; }
  grep -q "dressed mossgate_walk/1: Mine { foot: 1, head: 1, " "$D/hurt.log" || { grep "dressed" "$D/hurt.log"; fail "what was chosen is lost with a blow"; }
  # Another day: they burn, and nothing is paid again.
  z=${Z[0]}
  T=$(grep -c "\[lamp\] lit $z/" "$D/$z.log")
  gd --quit-after 400 -- "${F[@]}" --zone="$z" --profile="lamp-$z" >"$D/again.log" 2>&1
  grep -q "\[lamp\] $T burn in $z" "$D/again.log" || fail "the lamps went out with the game"
  ! grep -q "\[lamp\] \(mended\|lit\)" "$D/again.log" || fail "a post was put right twice"
  no_errors "$D/again.log" || fail "errors in again"
}

stage_lamps-quest() {
  local L="$D/quest.log" want
  gd --quit-after 12000 -- --solo --zone=hub --name=Wren --invulnerable --quest-done=first_light,kindred_flames,the_dimming --quest-play=nobodys_round --lamp-bot=1 --prof-bot --seed=5 --profile=la-q >"$L" 2>&1
  for want in "\[dialogue\] chose: What's that loose page?" "\[quest\] started nobodys_round" "\[lamp\] lit mossgate_walk/1" \
      "\[dialogue\] end wick_round_done" "\[quest\] complete nobodys_round" "\[quest-test\] nobodys_round done"; do
    grep -qE -- "$want" "$L" || { grep -E "quest|dialogue|lamp" "$L" | tail -15; fail "missing '$want'"; }
  done
  no_errors "$L" || fail "errors in the quest"
}

stage_lamps-eight() {
  local z P=()
  for z in rootwound cinder_gate long_rope; do
    gd --quit-after 1500 -- --solo --bot --fight --hit-mul=20 --invulnerable --respawn=6 --zone="$z" --lamp-parade=8 --profile="l8-$z" >"$D/$z.log" 2>&1 &
    P+=($!)
  done
  wait "${P[@]}"
  for z in rootwound cinder_gate long_rope; do
    grep -q "\\[lamp\\] a row of 8 in $z" "$D/$z.log" || fail "$z: not eight lamps"
    no_errors "$D/$z.log" || fail "errors in $z"
  done
}

stage_lamps-input() {
  local K="$D/keys.log" P="$D/pad.log" M="$D/mouse.log" l G=(--solo --zone=mossgate_walk --lamp-bot=1 --lamp-idle --invulnerable --prof-bot --seed=5)
  gd --quit-after 3000 -- "${G[@]}" --speech-log --input-script="$ROOT/scripts/input/lamps.txt" --profile=la-k >"$K" 2>&1 &
  local A=$!
  gd --quit-after 3000 -- "${G[@]}" --input-script="$ROOT/scripts/input/lamps_pad.txt" --profile=la-p >"$P" 2>&1
  gd --quit-after 3000 -- "${G[@]}" --input-script="$ROOT/scripts/input/lamps_mouse.txt" --profile=la-m >"$M" 2>&1
  wait "$A"
  for l in "$K" "$P" "$M"; do
    grep -q "\[input\] script done" "$l" || fail "$(basename "$l"): the script did not finish"
    grep -q "\[lamp\] building at post 1" "$l" || fail "$(basename "$l"): the strip did not open"
    ! grep "\[ui-check\]" "$l" | grep -qv " 0 issue" || fail "layout issues: $(grep "\[ui-check\]" "$l" | grep -v " 0 issue" | head -3)"
    no_errors "$l" || fail "errors in $(basename "$l")"
  done
  grep -q 'dressed mossgate_walk/1: Mine { foot: 1, head: 1, glass: 2, hung: 1, words: "Mind the third plank."' "$K" ||
    { grep "dressed" "$K"; fail "keys: not the lamp that was chosen"; }
  grep -q "\[speech\].*Foot: Cut Stone" "$K" || fail "read aloud: the part is not said"
  grep -q 'dressed mossgate_walk/1: Mine { foot: 1, head: 1, glass: 0, hung: 0, words: "Nearly there."' "$P" ||
    { grep "dressed" "$P"; fail "pad: not the lamp that was chosen"; }
  grep -q 'dressed mossgate_walk/1: Mine { foot: 0, head: 1, glass: 2, ' "$M" || { grep "dressed" "$M"; fail "mouse: not the lamp that was chosen"; }
}

stage_lamps-coop() {
  local Z=sunken_belfry A B C
  start_server
  local G=(--connect="$URL" --world=lamps --zone=$Z --bot --fight --stay --route= --hit-mul=50 --invulnerable --prof-bot)
  gd --quit-after 40000 -- "${G[@]}" --name=Ada --lamp-bot --lamp-wait=2 --profile=la-a >"$D/a.log" 2>&1 &
  A=$!
  gd --quit-after 40000 -- "${G[@]}" --name=Bryn --lamp-bot --lamp-share --lamp-wait=2 --profile=la-b >"$D/b.log" 2>&1 &
  B=$!
  wait_log "$D/a.log" "\[lamp\] lit $Z/" 300 || { grep "\[lamp\]" "$D/a.log" | tail; fail "Ada lit nothing"; }
  wait_log "$D/b.log" "\[lamp\] lit $Z/" 50 || fail "Bryn did not see it"
  wait_log "$D/server.log" "burns=true" 50 || fail "the server keeps no lamp"
  wait_log "$D/b.log" "\[lamp\] shares $Z/" 100 || fail "Bryn does not share it"
  gd --quit-after 40000 -- "${G[@]}" --name=Cleo --lamp-bot --lamp-warm --profile=la-c >"$D/c.log" 2>&1 &
  C=$!
  wait_log "$D/c.log" "\[lamp\] [1-9] burn in $Z" 150 || fail "whoever comes late finds no lamp"
  wait_log "$D/c.log" "\[lamp\] warmed $Z/" 100 || fail "Cleo's hands stay cold"
  sleep 2
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  stop_client "$A"; stop_client "$B"; stop_client "$C"
  start_server
  gd --quit-after 900 -- "${G[@]}" --name=Cleo --lamp-bot --lamp-warm --profile=la-c >"$D/c2.log" 2>&1
  grep -q "\[lamp\] [1-9] burn in $Z" "$D/c2.log" || fail "the lamps went out with the server"
  grep -q "\[lamp\] post [0-9]*: no, Again" "$D/c2.log" || fail "the world forgot whose hands are warm"
  for l in a b c c2; do no_errors "$D/$l.log" || fail "errors in $l"; done
  ! grep -iE "panick" "$D/server.log" || fail "errors on the server"
}

stage_charts-coop() {
  start_server
  local G=(--connect="$URL" --world=charts --zone=mossgate_walk --bot --fight --stay --hit-mul=50 --invulnerable --chart-bot)
  gd --quit-after 3000 -- "${G[@]}" --name=Ada --chart-give=riddled:mossgate_walk:42:20 --profile=ch-a >"$D/a.log" 2>&1 &
  local A=$! l
  gd --quit-after 3000 -- "${G[@]}" --name=Bryn --profile=ch-b >"$D/b.log" 2>&1 &
  local B=$!
  wait "$A" "$B"
  grep -q "\[chart\] Ada#[0-9]* shows" "$D/b.log" || fail "Bryn did not see Ada's chart"
  grep -q "^\[chart\] unfolded .* (Of(" "$D/b.log" || fail "Ada's chart opened by itself, or Bryn could not take it out"
  grep -q "\[chart\] share of .* ours=true" "$D/a.log" || fail "the owner had no share"
  grep -q "\[chart\] share of .* ours=false" "$D/b.log" || fail "the friend had no share"
  for l in a b; do
    grep -q "is guarded" "$D/$l.log" || fail "$l: no guards"
    [ "$(grep -c "\[chart\] share of" "$D/$l.log")" = 1 ] || fail "$l: not exactly one share"
    ! grep "the zone says nothing" "$D/$l.log" || fail "$l: opened without a word from the zone, past the guards"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
  ! grep -iE "panick|refused" "$D/server.log" || fail "errors on the server"
}

stage_charts-hands() {
  start_server
  local C=(--connect="$URL" --world=hands --zone=hub --bot --route= --invulnerable) A B l n
  # A trade: the last thing in the bag changes hands.
  gd --quit-after 200000 -- "${C[@]}" --name=Ada --chart-give=plain:mossgate_walk:42:20 --trade-test --profile=chh-a >"$D/a.log" 2>&1 &
  A=$!
  wait_log "$D/a.log" "^\\[chart\\] got " || fail "Ada has no chart"
  gd --quit-after 200000 -- "${C[@]}" --name=Bryn --trade-test --profile=chh-b >"$D/b.log" 2>&1 &
  B=$!
  wait_log "$D/a.log" "\\[trade\\] done with" 300 && wait_log "$D/b.log" "\\[trade\\] done with" 100 || fail "no trade"
  sleep 1
  stop_client "$A"; stop_client "$B"
  # The chest: put in by one, taken out by another.
  gd --quit-after 200000 -- "${C[@]}" --name=Cleo --chart-give=plain:mossgate_walk:61:20 --chest-put=1802:1 --profile=chh-c >"$D/c.log" 2>&1 &
  A=$!
  wait_log "$D/c.log" "It is in the chest" 300 || fail "the chart is not in the chest"
  sleep 1
  stop_client "$A"
  gd --quit-after 200000 -- "${C[@]}" --name=Dov --chest-take=1 --profile=chh-d >"$D/d.log" 2>&1 &
  B=$!
  wait_log "$D/d.log" "Took .*Chart.* from the chest" 300 || fail "Dov did not get the chart"
  sleep 1
  stop_client "$B"
  # Each takes what they have now in hand: who got one follows it, who gave it has none.
  for l in a b c d; do
    gd --quit-after 2000 -- --solo --zone=mossgate_walk --bot --fight --stay --hit-mul=50 --invulnerable --chart-bot --profile="chh-$l" >"$D/$l-dig.log" 2>&1
    no_errors "$D/$l.log" && no_errors "$D/$l-dig.log" || fail "errors in $l"
  done
  for l in b d; do
    [ "$(grep -c "^\\[chart\\] share of .* ours=true" "$D/$l-dig.log")" = 1 ] || fail "$l: no share of the chart that is theirs now"
  done
  for l in a c; do
    # (Cleo's test flag has made her a second one.)
    n=$(grep -oE "^\[chart\] got [0-9a-f]+" "$D/$l.log" | head -1 | awk '{print $3}')
    ! grep "^\[chart\] .*$n" "$D/$l-dig.log" || fail "$l still has the chart"
  done
}

stage_charts-lost() {
  start_server
  local C=(--connect="$URL" --world=lost --zone=mossgate_walk --name=Ada --invulnerable --chart-bot) A
  gd --quit-after 200000 -- "${C[@]}" --chart-give=riddled:mossgate_walk:42:20 --go="$D/go" --console="waitfor go 90; kill all; wait 4; kill all; wait 4; kill all" --profile=chx-a >"$D/a.log" 2>&1 &
  A=$!
  wait_log "$D/a.log" "^\\[chart\\] .* is guarded" || fail "no guards"
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  wait_log "$D/a.log" "\\[zone\\] goes on here" 200 || fail "the zone did not go on"
  touch "$D/go"
  wait_log "$D/a.log" "^\\[chart\\] share of .* ours=true" 120 || fail "the cache never opened once the server was gone"
  stop_client "$A"
  # Both die in the middle of a dig, and come back.
  start_server
  C[0]="--connect=$URL"
  gd --quit-after 200000 -- "${C[@]}" --chart-give=riddled:mossgate_walk:61:20 --profile=chx-b >"$D/b1.log" 2>&1 &
  A=$!
  wait_log "$D/b1.log" "^\\[chart\\] .* is guarded" || fail "no guards the second time"
  sleep 1
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  stop_client "$A" KILL
  start_server
  C[0]="--connect=$URL"
  gd --quit-after 200000 -- "${C[@]}" --bot --fight --stay --hit-mul=50 --profile=chx-b >"$D/b2.log" 2>&1 &
  A=$!
  wait_log "$D/b2.log" "^\\[chart\\] share of .* ours=true" || fail "the chart did not lead anywhere after a restart"
  sleep 1
  stop_client "$A"
  [ "$(cat "$D"/b?.log | grep -c "^\\[chart\\] share of")" = 1 ] || fail "not one share"
  for A in a b1 b2; do no_errors "$D/$A.log" || fail "errors in $A"; done
  ! grep -iE "panick" "$D/server.log" || fail "errors on the server"
}

stage_charts-late() {
  start_server --allow-dev
  local G=(--connect="$URL" --world=charts-late --invulnerable) id
  gd --quit-after 200000 -- "${G[@]}" --zone=hub --name=Bryn --go="$D/go" --console="waitfor go 90; tp mossgate_walk; wait 4; quit" --profile=chl-b >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/b.log" "^\[zone\] entered hub" || fail "Bryn is not there"
  gd --quit-after 200000 -- "${G[@]}" --zone=mossgate_walk --bot --fight --stay --hit-mul=50 --chart-bot --name=Ada --chart-give=crooked:mossgate_walk:42:20:2 --profile=chl-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_count "$D/b.log" "^\[chart\] .* shows " 2 || fail "Bryn did not see both charts"
  touch "$D/go"
  wait "$B"
  kill "$A"; wait "$A" 2>/dev/null
  id=$(grep -oE "^\[chart\] share of [0-9a-f]+" "$D/a.log" | head -1 | awk '{print $4}')
  [ -n "$id" ] || fail "the owner had no share"
  grep -q "^\[chart\] got .* leg 2/2" "$D/a.log" || fail "the hunt did not go on"
  grep -q "^\[chart\] Ada#[0-9]* shows $id" "$D/b.log" || fail "Bryn did not see the first chart"
  grep "^\[chart\]" "$D/b.log" | grep -qv "shows $id" || fail "Bryn did not see the second chart"
  # (Nothing opens by itself over the quest tracker of somebody who hasn't asked for it.)
  ! grep -qE "^\[chart\] (drew|unfolded)" "$D/b.log" || fail "a friend's chart is in Bryn's hand unasked"
  grep -q "^\[chart\] $id lies open" "$D/b.log" || fail "the cache is not open to who comes late"
  no_errors "$D/a.log" && no_errors "$D/b.log" || fail "errors"
  ! grep -iE "panick|refused" "$D/server.log" || fail "errors on the server"
}

stage_prof-coop() {
  start_server
  gd --quit-after 3000 -- --connect="$URL" --world=prof --zone=hub --name=Alpha --prof-test=coop --prof-feast --skill-xp=hearthcraft:7000 --profile=prof-a >"$D/pra.log" 2>&1 &
  local A=$!
  sleep 1
  gd --quit-after 3000 -- --connect="$URL" --world=prof --zone=hub --name=Bravo --prof-test=coop --profile=prof-b >"$D/prb.log" 2>&1 &
  local B=$!
  wait "$A" "$B"
  grep -qE "\[prof\] harvest hub/node0 " "$D/pra.log" || fail "Alpha did not harvest the pool"
  grep -qE "\[prof\] harvest hub/node0 " "$D/prb.log" || fail "Bravo did not harvest the same pool (per-player copies)"
  grep -q "\[prof\] Alpha gathering at hub/node0 active=true" "$D/prb.log" || fail "Bravo did not see Alpha gathering"
  grep -q "\[prof\] Bravo gathered" "$D/pra.log" || fail "Alpha did not see Bravo's loot pop"
  grep -q "\[prof\] cooked feast Camp Stew for 1 allies nearby" "$D/pra.log" || fail "Alpha's feast had nobody to serve"
  grep -q "\[prof\] ate Camp Stew from Alpha" "$D/prb.log" || fail "the feast did not feed Bravo"
  no_errors "$D/pra.log" && no_errors "$D/prb.log" || fail "errors in the co-op professions run"
}

stage_zones() {
  gd --quit-after 4000 -- --solo --bot --zone=hub --route=2,1 --profile=smoke-zones >"$D/zones.log" 2>&1
  grep -q "entered rootwound from hub" "$D/zones.log" || fail "bot did not walk into rootwound"
  grep -q "entered hub from rootwound" "$D/zones.log" || fail "bot did not walk back to the hub"
  no_errors "$D/zones.log" || fail "errors in zones run"
}

stage_multiplayer() {
  start_server
  # Until everything was seen, not for so many frames: a busy machine draws fewer of them a second.
  gd -- --connect="$URL" --world=smoke --name=Alpha --bot --rpg-selftest --zone=hub --route=2 --profile=smoke-a >"$D/a.log" 2>&1 &
  local A=$! k
  wait_log "$D/a.log" "welcome: id=" || fail "Alpha never got in"
  gd -- --connect="$URL" --world=smoke --name=Bravo --bot --zone=hub --route= --travel-to-ally --profile=smoke-b >"$D/b.log" 2>&1 &
  local B=$!
  for k in "a|online self-test ok" "a|in=rootwound world='smoke' remotes=\[Bravo" "b|XP from a kill" \
    "b|in=rootwound world='smoke' remotes=\[Alpha" "b|\[zone\] joined ally #" "b|appearance changed: Alpha"; do
    wait_log "$D/${k%%|*}.log" "${k#*|}" 500 || fail "never came: ${k#*|} in ${k%%|*}.log"
  done
  stop_client "$A"
  wait_log "$D/b.log" "player left: Alpha" 150 || fail "Bravo did not see Alpha leave"
  stop_client "$B"
  grep -q "present=\[Alpha" "$D/b.log" || fail "Bravo's snapshot did not contain Alpha"
  grep -q "player joined: Bravo" "$D/a.log" || fail "Alpha did not see Bravo join"
  grep -q "remotes=\[Bravo@" "$D/a.log" || fail "Alpha never saw Bravo's position"
  grep -q "player left: Alpha" "$D/b.log" || fail "Bravo did not see Alpha leave"
  grep -q "online self-test ok" "$D/a.log" || fail "Alpha's online RPG self-test"
  grep -q "appearance changed: Alpha" "$D/b.log" || fail "Bravo did not see Alpha's new gear"
  grep -q "XP from a kill" "$D/b.log" || fail "kill XP was not shared with Bravo"
  grep -q "in=rootwound world='smoke' remotes=\[Bravo" "$D/a.log" || fail "Alpha did not see Bravo in rootwound"
  grep -q "in=rootwound world='smoke' remotes=\[Alpha" "$D/b.log" || fail "Bravo did not see Alpha in rootwound"
  grep -q "player left the zone: Alpha#[0-9]* -> Rootwound" "$D/b.log" || fail "Bravo did not see Alpha change zone in place"
  [ "$(grep -c "connecting to" "$D/a.log")" -eq 1 ] || fail "zone changes must not reconnect"
  grep -q "\[party\] Alpha is in rootwound" "$D/b.log" || fail "party presence: Bravo never learned Alpha's zone"
  grep -q "bot picks shrine option 'Travel to Alpha (Rootwound Terrace)'" "$D/b.log" || fail "travel to ally"
  grep -q "\[zone\] joined ally #" "$D/b.log" || fail "travel to ally did not land next to Alpha"
  no_errors "$D/a.log" && no_errors "$D/b.log" || fail "errors in client logs"
}

stage_ally-late() {
  start_server
  gd --quit-after 200000 -- --connect="$URL" --world=late --name=Alpha --bot --invulnerable --zone=hub --route=2 --slow-zone=1500 --profile=late-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "\[net\] zone welcome: zone=hub" || fail "Alpha never entered the hub"
  gd --quit-after 200000 -- --connect="$URL" --world=late --name=Bravo --bot --zone=hub --route= --travel-to-ally --challenge-day=20812 --challenge-set=reach/rootwound --profile=late-b >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/b.log" "\[zone\] \(joined\|not joining\) ally #" 200 || fail "Bravo did nothing about the ally"
  grep -A99 "\[net\] zone welcome: zone=rootwound .*present=\[Alpha" "$D/b.log" | grep -q "\[net\] first state from #" || fail "the test is not one: Alpha's position was already known"
  wait_log "$D/b.log" "\[challenge\] paid daily 20812/0 glints=15 .*friends=true" 60 || fail "going to Alpha was no step in company: $(grep "\[challenge\]" "$D/b.log" | tail -3)"
  grep -q "\[zone\] joined ally #" "$D/b.log" || fail "Bravo did not land next to Alpha: $(grep "not joining" "$D/b.log")"
  stop_client "$A"; stop_client "$B"
  no_errors "$D/a.log" && no_errors "$D/b.log" || fail "errors in client logs"
}

stage_talk-quit() {
  start_server --allow-dev
  # Alpha never gets to the end of the talk (nine players don't come), and Bravo goes on to the next
  # zone when told to.
  gd --quit-after 200000 -- --connect="$URL" --world=talk --name=Alpha --bot --route= --invulnerable --zone=hub --quest-talk=wick@1 --wait-for-party=9 --profile=talk-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "\[dialogue\] wick" || fail "Alpha never opened a dialogue"
  gd --quit-after 200000 -- --connect="$URL" --world=talk --name=Bravo --bot --route= --invulnerable --zone=hub --profile=talk-b --go="$D/go" \
    --console="waitfor go 300; tp rootwound" >"$D/b.log" 2>&1 &
  local B=$! TWO=("$D/a.log=Alpha" "$D/b.log=Bravo")
  wait_log "$D/b.log" "\[net\] zone welcome: zone=hub .*present=\[Alpha" || fail "Bravo did not meet Alpha in the hub"
  wait_log "$D/b.log" "\[quest\] #[0-9]* is talking" || fail "$(apart "Bravo did not see Alpha talk" "${TWO[@]}")"
  stop_client "$A"
  wait_log "$D/b.log" "\[net\] player left: Alpha" || fail "Bravo did not see Alpha leave"
  touch "$D/go"
  wait_log "$D/b.log" "\[zone\] in=rootwound" || fail "Bravo did not get to the next zone: $(grep -m1 -A1 "panicked" "$D/b.log")"
  stop_client "$B"
  no_errors "$D/b.log" || fail "errors in b"
}

stage_social() {
  start_server
  gd --quit-after 200000 -- --connect="$URL" --world=social --name=Alpha --bot --zone=hub --route= --social-test --profile=social-a >"$D/sa.log" 2>&1 &
  local A=$!
  wait_log "$D/sa.log" "zone welcome: zone=hub" || fail "Alpha did not get in"
  gd --quit-after 200000 -- --connect="$URL" --world=social --name=Bravo --bot --zone=hub --route= --social-test --profile=social-b >"$D/sb.log" 2>&1 &
  local B=$!
  for pair in "sa Bravo" "sb Alpha"; do
    set -- $pair
    for k in "emote from $2: " "chat bubble $2: hi! $2 here" "inspect $2 combat=" "self-test ok"; do
      wait_log "$D/$1.log" "\[social\] $k" || fail "$(apart "never in $1.log: $k" "$D/sa.log=Alpha" "$D/sb.log=Bravo")"
    done
  done
  stop_client "$B"; stop_client "$A"
  for pair in "sa Bravo" "sb Alpha"; do
    set -- $pair
    grep -q "\[social\] emote from $2: " "$D/$1.log" || fail "$1 never saw an emote from $2"
    grep -q "\[social\] chat bubble $2: hi! $2 here" "$D/$1.log" || fail "$1 never saw $2's chat bubble"
    grep -q "\[social\] profile $2: Lv[0-9]* title='Newcomer' gear=[0-9]" "$D/$1.log" || fail "$1 never got $2's profile (title)"
    grep -q "\[social\] inspect $2 combat=[0-9]* gear=" "$D/$1.log" || fail "$1 could not inspect $2"
    grep -q "\[social\] self-test ok" "$D/$1.log" || fail "social self-test in $1"
    no_errors "$D/$1.log" || fail "errors in $1"
  done
}

stage_wardrobe() {
  local L="$D/wardrobe.log"
  gd --quit-after 6000 -- --input-script="$ROOT/scripts/input/wardrobe.txt" --name=Ash --profile=smoke-wardrobe >"$L" 2>&1
  grep -q "\[input\] script done\|\[input\] quit" "$L" || fail "input script did not finish"
  grep -q "\[input\] focus: .*'Open the dressing room'" "$L" || fail "the Wardrobe tab has no dressing-room button in reach"
  grep -q "\[wardrobe\] dressing room opened (creator=false)" "$L" || fail "the dressing room did not open from the menu"
  [ "$(grep -c "\[wardrobe\] picked hair " "$L")" -ge 2 ] || fail "keys did not pick two hairstyles"
  grep -q "\[wardrobe\] tab " "$L" || fail "could not reach another tab"
  grep -q "\[wardrobe\] dressing room closed: look kept" "$L" || fail "Esc did not keep the look"
  no_errors "$L" || fail "errors in the wardrobe run"
}

stage_companion-tab() {
  local L="$D/tab.log"
  gd --quit-after 6000 -- --solo --zone=hub --console="unlock companion/wickling" --input-script="$ROOT/scripts/input/companions.txt" --profile=smoke-tab >"$L" 2>&1
  grep -q "\[input\] script done\|\[input\] quit" "$L" || fail "input script did not finish"
  [ "$(grep -c "\[ui\] menu opened" "$L")" = 2 ] || fail "a typed letter, Esc or B closed or opened the menu"
  [ "$(grep -c "\[companion\] out: 0 " "$L")" = 2 ] || fail "Send home (keys, mouse) did not work twice"
  [ "$(grep -c "\[companion\] out: 13 " "$L")" = 2 ] || fail "Take out (keys, mouse) did not work twice"
  [ "$(grep -c "\[ui\] Its name is" "$L")" = 2 ] || fail "not exactly the two kept names were kept"
  grep -q "\[ui\] Its name is Pip i m" "$L" || fail "the typed name was not kept"
  grep -q "\[ui\] .*: from bond " "$L" || fail "a locked colour did not say what it needs"
  no_errors "$L" || fail "errors in the Companions tab run"
}

stage_outfit-codes() {
  local L="$D/codes.log"
  gd --quit-after 900 -- --solo --zone=hub --cosmetics-test=codes --profile=smoke-codes >"$L" 2>&1
  grep -q "\[cos-test\] codes round trip worn=true saved=true reloaded_same=true" "$L" || { grep "cos-test" "$L"; fail "outfit code did not survive wear / save / reload"; }
  grep -q "\[cos-test\] codes ok" "$L" || fail "codes self-test"
  no_errors "$L" || fail "errors in the outfit-codes run"
}

stage_cosmetics-migrate() {
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  mkdir -p "$UD/characters_smoke-cmig"
  # A save from before the cosmetics update: face 2 was eyes + mouth + brows in one layer.
  cat >"$UD/characters_smoke-cmig/old-look.json" <<'JSON'
{"version": 5, "character": {"name": "Old Look", "coins": 5,
 "appearance": {"skin": {"r": 198, "g": 134, "b": 94, "a": 255}, "parts": [
   ["Body", {"id": 1, "tint": {"r": 255, "g": 255, "b": 255, "a": 255}}],
   ["Top", {"id": 2, "tint": {"r": 60, "g": 110, "b": 170, "a": 255}}],
   ["Face", {"id": 2, "tint": {"r": 255, "g": 255, "b": 255, "a": 255}}],
   ["Hair", {"id": 3, "tint": {"r": 70, "g": 45, "b": 30, "a": 255}}]]},
 "dyes": {"Top": {"r": 60, "g": 110, "b": 170, "a": 255}}}}
JSON
  local L="$D/cmig.log"
  gd --quit-after 600 -- --solo --zone=hub --cosmetics-test=migrate --profile=smoke-cmig >"$L" 2>&1
  grep -q "Session started (solo) as Old Look" "$L" || fail "the old save did not play"
  grep -q "\[cos-test\] look v=1 face=2 mouth=2 brows=1 hair=3" "$L" || { grep "cos-test" "$L"; fail "old face not split into eyes / mouth / brows"; }
  no_errors "$L" || fail "errors loading the old look"
}

stage_cosmetics-coop() {
  start_server
  gd --quit-after 200000 -- --connect="$URL" --world=dress --name=Alpha --bot --zone=hub --route= --cosmetics-test=coop-a --profile=cos-a >"$D/ca.log" 2>&1 &
  local A=$!
  wait_log "$D/ca.log" "zone welcome: zone=hub" || fail "Alpha did not get in"
  gd --quit-after 200000 -- --connect="$URL" --world=dress --name=Bravo --bot --zone=hub --route= --cosmetics-test=coop-b --profile=cos-b >"$D/cb.log" 2>&1 &
  local B=$!
  wait_log "$D/ca.log" "\[cos-test\] coop-a ok" || fail "$(apart "Alpha did not get through" "$D/ca.log=Alpha" "$D/cb.log=Bravo")"
  wait_log "$D/cb.log" "\[cos-test\] coop-b ok" || fail "$(apart "Bravo did not get through" "$D/ca.log=Alpha" "$D/cb.log=Bravo")"
  stop_client "$B"; stop_client "$A"
  grep -q "\[cos-test\] look changed hat=[0-9]* companion=1" "$D/ca.log" || fail "Alpha did not dress up"
  grep -q "\[net\] appearance changed: Alpha code=LB2-.* companion=1" "$D/cb.log" || fail "Bravo never got Alpha's new look"
  grep -q "\[cos-test\] remote companion seen species=1" "$D/cb.log" || fail "Bravo never saw Alpha's companion"
  grep -q "\[photo\] Alpha called a photo; posing" "$D/cb.log" || fail "Bravo did not pose for Alpha's group photo"
  grep -q "\[wardrobe\] wishlist + Alpha" "$D/cb.log" || fail "Bravo could not save Alpha's look to the wishlist"
  grep -q "\[cos-test\] coop-a ok" "$D/ca.log" || fail "cosmetics co-op test in Alpha"
  grep -q "\[cos-test\] coop-b ok" "$D/cb.log" || fail "cosmetics co-op test in Bravo"
  for l in ca cb; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_cosmetics-crowd() {
  local L="$D/crowd.log"
  gd --quit-after 900 -- --solo --zone=hub --bot --route= --cosmetics-test=crowd=20 --profile=smoke-crowd >"$L" 2>&1
  grep -q "\[perf-cos\] crowd of 20 spawned (layered=false)" "$L" || fail "crowd not spawned"
  grep -q "\[perf-cos\] crowd=20 layered=false draw_calls_avg=" "$L" || fail "no crowd frame stats"
  no_errors "$L" || fail "errors with a crowd of dressed players"
  grep "\[perf-cos\] crowd=" "$L" | tail -1 | sed 's/^/   /'
  # Looks composed by the background pipeline (PNG decoded by the game) are pixel-identical to
  # the ones composed from Godot's image loader.
  gd --quit-after 200 -- --solo --zone=hub --bot --route= --cosmetics-test=compose-check --profile=smoke-cc >"$D/check.log" 2>&1
  grep -q "\[cos-test\] compose-check ok" "$D/check.log" || { grep "compose-check" "$D/check.log"; fail "composed looks differ between the pipeline and Godot's loader"; }
}

stage_combat() {
  SIM="--respawn=6" start_server
  # Alpha is invulnerable so it is always up to revive Bravo (rootwound's stonehorn knocks
  # bots into the thorn pit); hits on players are covered by Bravo and the kind stages.
  # After 14 s Bravo walks to Alpha and goes down beside it (24 s at the latest): the
  # terrace has a pit both can cross now, and with a fixed time Bravo could go down a screen
  # away, behind a stonehorn, with 15 s to bleed out.
  # (World events pinned to the hub: a scheduled vigil in Rootwound spawned mid-stage
  # depending on the wall clock.)
  local EV=--world-event=vigil@hub:100000:60
  gd --quit-after 200000 -- --connect="$URL" --world=fight --zone=rootwound --name=Alpha --bot --stay --fight --hit-mul=9 --invulnerable --respawn=6 "$EV" --profile=fight-a >"$D/fa.log" 2>&1 &
  local A=$!
  wait_log "$D/fa.log" "zone welcome: zone=rootwound" || fail "Alpha did not get in"
  gd --quit-after 200000 -- --connect="$URL" --world=fight --zone=rootwound --name=Bravo --bot --stay --fight --hit-mul=9 --down-after=14 --respawn=6 "$EV" --profile=fight-b >"$D/fb.log" 2>&1 &
  local B=$!
  wait_log "$D/fb.log" "zone welcome: zone=rootwound" || fail "Bravo did not get in"
  local AID BID TWO=("$D/fa.log=Alpha" "$D/fb.log=Bravo")
  AID=$(wid "$D/fa.log"); BID=$(wid "$D/fb.log")
  wait_log "$D/fb.log" "\[combat\] downed" 450 || fail "$(apart "Bravo never went down" "${TWO[@]}")"
  wait_log "$D/fb.log" "revived by #$AID" || fail "$(apart "Alpha never revived Bravo" "${TWO[@]}")"
  wait_count "$D/fa.log" "\[combat\] hit e=[0-9]* by=#$BID:.*auth=zone" 3 || fail "$(apart "Alpha saw too few of Bravo's hits" "${TWO[@]}")"
  wait_count "$D/fb.log" "\[combat\] hit e=[0-9]* by=#$AID:.*auth=zone" 3 || fail "$(apart "Bravo saw too few of Alpha's hits" "${TWO[@]}")"
  wait_count "$D/fb.log" "\[combat\] kill e=.*auth=zone" 3 || fail "$(apart "too few shared kills" "${TWO[@]}")"
  stop_client "$B"; sleep 1; stop_client "$A"
  grep -q "zone welcome: .* scale=2" "$D/fb.log" || fail "Bravo never got the 2-player enemy scaling"
  same_fight "$D/fa.log" "$D/fb.log" || fail "the two saw different fights"
  grep -q "\[combat\] downed" "$D/fb.log" || fail "Bravo never went down"
  grep -q "revived by #$AID" "$D/fb.log" || fail "Alpha never revived Bravo"
  kills_consistent "$D/fa.log" && kills_consistent "$D/fb.log" || fail "kill numbering"
  no_errors "$D/fa.log" && no_errors "$D/fb.log" || fail "errors in combat logs"
}

stage_revive-far() {
  SIM="--respawn=12" start_server --allow-dev
  local C=(--connect="$URL" --world=far --invulnerable) L="$D/pat.log" W
  # Alpha holds Interact beside the place where Pat goes down first; the second time Pat is out of reach.
  printf 'wait 1\ndown E\n' >"$D/hold.txt"
  gd --quit-after 90000 -- "${C[@]}" --zone=rootwound --name=Alpha --profile=far-a \
    --console="waitfor welcome; wait 1; kill all; wait 1; goto 250 368; echo READY" --input-script="$D/hold.txt" >"$D/alpha.log" 2>&1 &
  local A=$!
  wait_log "$D/alpha.log" "^\[dev\] READY" || fail "Alpha is not in place"
  gd --quit-after 90000 -- "${C[@]}" --zone=hub --quest-at=22,24 --name=Pat --profile=far-b \
    --console="waitfor welcome; goto 440 400; wait 1; tp rootwound; wait 1; goto 240 368; waitfor friend; wait 1; echo FIRST; die; waitfor alive; wait 3; echo SECOND; goto 480 368; wait 1; die; waitfor alive 40; wait 3; echo THIRD; wait 2.5; echo END" >"$L" 2>&1 &
  local B=$!
  wait_log "$L" "^\[dev\] END" 400 || fail "Pat's script did not finish"
  stop_client "$B"; stop_client "$A"
  part() { sed -n "/^\[dev\] $1/,/^\[dev\] $2/p" "$L"; }
  part FIRST SECOND | grep -q "\[combat\] revived by #$(wid "$D/alpha.log")" || fail "Alpha never revived Pat"
  part FIRST SECOND | grep "entered " && fail "the revived player was taken to another zone"
  W=$(part FIRST SECOND | grep "\[status\]" | tail -1)
  echo "$W" | grep -qE "pos=\(2[34][0-9]," || fail "not where they lay after the revive: ${W:-no status}"
  part SECOND THIRD | grep -q "\[combat\] died (bled out)" || fail "Pat did not bleed out"
  part SECOND THIRD | grep -q "entered hub from rootwound" || fail "bled out: not back in the zone of the last shrine"
  W=$(part THIRD END | grep "\[status\]" | tail -1)
  echo "$W" | grep -qE "pos=\(4[234][0-9],400\)" || fail "bled out: not at the last shrine: ${W:-no status}"
  no_errors "$L" && no_errors "$D/alpha.log" || fail "errors in the logs"
  # Alone.
  L="$D/solo.log"
  URL="" gd --quit-after 1500 -- --solo --zone=hub --quest-at=22,24 --profile=far-s \
    --console="wait 1; goto 440 400; wait 1; tp rootwound; wait 1; echo FIRST; die; waitfor alive; wait 3; echo END" >"$L" 2>&1
  part FIRST END | grep -q "entered hub from rootwound" || fail "dead alone: not back in the zone of the last shrine"
  no_errors "$L" || fail "errors alone"
}

# A fight bot with ranged weapon $1 in Rootwound.
ranged_solo() { # weapon
  local L="$D/$1.log"
  gd --quit-after 5400 -- --solo --bot --fight --zone=rootwound --weapon="$1" --hit-mul=5 --invulnerable --respawn=12 --profile="ranged-$1" >"$L" 2>&1
  local loosed hits kills
  loosed=$(grep -c "\[ranged\] loosed" "$L"); hits=$(grep -c "\[ranged\] hit e=" "$L"); kills=$(grep -c "\[combat\] kill e=" "$L")
  echo "   $1: loosed $loosed, hits $hits, kills $kills"
  [ "$loosed" -ge 20 ] || fail "only $loosed shots loosed"
  [ "$hits" -ge 10 ] || fail "only $hits hits"
  [ "$kills" -ge 2 ] || fail "only $kills kills"
  grep -q "\[ranged\] loosed .* full" "$L" || fail "the special was never loosed"
  # Every shot ends (but the few in the air at the end).
  [ $((loosed - $(grep -c "\[ranged\] ended" "$L"))) -le 4 ] || fail "shots that never ended"
  no_errors "$L" || fail "errors fighting with a $1"
}
stage_ranged-bow() {
  ranged_solo bow
  grep -q "\[ranged\] hit e=.* full" "$D/bow.log" || fail "no Fantail arrow hit"
}
stage_ranged-arbalest() { ranged_solo arbalest; }
stage_ranged-sling() {
  ranged_solo sling
  grep -qE "\[ranged\] hit e=.* bounces=[1-9]" "$D/sling.log" || fail "no stone hit off a bounce"
}

# Where shots of a log's part (between two echoes) ended: "how x" lines.
shot_ends() { # log from to
  sed -n "/^\[dev\] $2/,/^\[dev\] $3/p" "$1" | grep "\[ranged\] ended" | sed -E 's/.*how=([a-z]+) at=\((-?[0-9]+),.*/\1 \2/'
}
stage_aim-up() {
  # Wick stands at x 376, the shrine at x 440. Before: Up a few frames ahead of the attack
  # opened both.
  local w at L n
  for w in bow blade; do
    for at in 24,24:Npc 27,24:Prop; do
      L="$D/$w-${at#*:}.log"
      gd --quit-after 1800 -- --solo $([ "$w" = bow ] && echo --weapon=bow) --zone=hub --quest-at="${at%:*}" --profile="aim-$w" \
        --input-script="$ROOT/scripts/input/aim_up.txt" >"$L" 2>&1
      n=$(sed -n '/\[input\] aims/,/\[input\] uses/p' "$L" | grep -c "\[interact\]")
      [ "$n" = 0 ] || fail "$w: Up with an attack used the ${at#*:} $n time(s)"
      if [ "$w" = bow ]; then
        n=$(grep -c "\[ranged\] loosed" "$L")
      else
        n=$(grep "\[input\] state aimed" "$L" | grep -oE "swings=[0-9]+" | cut -d= -f2)
      fi
      [ "${n:-0}" -ge 6 ] || fail "$w: only ${n:-0} attacks beside the ${at#*:}"
      grep "\[input\] state aimed" "$L" | grep -q "screen=none" || fail "$w: a screen is open after aiming"
      for k in key dpad stick; do
        grep "\[input\] state $k:" "$L" | grep -q "screen=overlay" || fail "$w: Up alone ($k) did not use the ${at#*:}"
      done
      no_errors "$L" || fail "errors in $L"
    done
  done
}

stage_ranged-mouse() {
  local w L n X Y
  part() { sed -n "/^\[input\] $1/,/^\[input\] $2/p" "$L" | grep "\[ranged\] loosed"; }
  # Shots of a part that go up at the pointer (`to=`), which is $1 (-1 left, 1 right) and above the
  # player: within 14 degrees (the Fantail's outer arrows are 11 off), a lobbed stone higher.
  aimed() { # side
    awk -v w="$w" -v s="$1" -v x="$X" -v y="$Y" '
      { a = $0; sub(/.* aim=/, "", a); a += 0
        t = $0; if (!sub(/.* to=\(/, "", t)) next
        split(t, p, /[,)]/); dx = p[1] - x; dy = y - 17 - p[2]
        want = atan2(dy, dx) * 57.29578; off = (a - want) * s
        if (dx * s > 80 && dy > 50 && off > -14 && off < (w == "sling" ? 50 : 14)) n++ }
      END { print n + 0 }'
  }
  for w in arbalest sling bow; do
    L="$D/$w.log"
    gd --quit-after 3000 -- --solo --zone=hub --weapon="$w" --input-script="$ROOT/scripts/input/ranged_mouse.txt" --profile="mouse-$w" >"$L" 2>&1
    grep -q "\[input\] done" "$L" || fail "$w: the script did not finish"
    read -r X Y < <(grep "state stands:" "$L" | grep -oE "pos=[0-9]+,[0-9]+" | tr '=,' '  ' | cut -d' ' -f2-)
    part "at the pointer" "the pointer moves" >"$D/$w.at"
    part "the pointer moves" "a menu over it" >"$D/$w.moved"
    echo "   $w at $X,$Y: $(grep -ohE "aim=.*" "$D/$w.at" "$D/$w.moved" | paste -sd';')"
    # (The bow shoots on the press, then three arrows as it is let go.)
    n=$([ "$w" = bow ] && echo 4 || echo 1)
    [ "$(wc -l <"$D/$w.at")" = "$n" ] && [ "$(aimed -1 <"$D/$w.at")" = "$n" ] || fail "$w: held and let go, not $n shot(s) at the pointer"
    grep -q " full" "$D/$w.at" || fail "$w: a full draw was not the special"
    if [ "$w" = bow ]; then n=1; else
      n=0
      [ "$(wc -l <"$D/$w.moved")" = 1 ] && [ "$(aimed 1 <"$D/$w.moved")" = 1 ] || fail "$w: not one shot to where the pointer was as the button came up"
    fi
    [ "$(part "a menu over it" "a menu at once" | wc -l)" = "$n" ] || fail "$w: a draw under a menu was loosed"
    [ "$(part "a menu at once" "held through a menu" | wc -l)" = "$n" ] || fail "$w: a click just before a menu shot after it"
    [ "$(part "held through a menu" "a click on a menu" | wc -l)" = "$n" ] || fail "$w: the button held through a menu shot after it"
    [ "$(part "a click on a menu" "by keys" | wc -l)" = 0 ] || fail "$w: the click that closed the menu shot"
    grep "state played on" "$L" | grep -q "screen=none" || fail "$w: the menu is still open"
    part "by keys" "by stick" >"$D/$w.keys"
    [ "$(wc -l <"$D/$w.keys")" = 1 ] && ! grep -q " to=" "$D/$w.keys" || fail "$w: the key did not shoot by the keys"
    part "by stick" "on by itself" >"$D/$w.stick"
    [ -s "$D/$w.stick" ] && ! grep -v " aim=90 " "$D/$w.stick" || fail "$w: what the stick drew did not go up where it was pushed"
    # Settings -> Access -> Hold to keep attacking.
    part "on by itself" "done" >"$D/$w.on"
    n=$(wc -l <"$D/$w.on")
    [ "$n" -ge 3 ] && [ "$(aimed -1 <"$D/$w.on")" = "$n" ] || fail "$w: holding the button does not go on shooting at the pointer ($n)"
    no_errors "$L" || fail "$w: errors in the run"
  done
}

stage_ranged-gate() {
  # Mossgate's old gate is the cell x 176-192; the archer stands right of it.
  local L="$D/lever.log" n
  gd --quit-after 1500 -- --solo --weapon=bow --zone=mossgate_walk --pull-levers-after=8 --profile=ranged-gate \
    --console="god; freeze on; goto 240 336; echo closed; wait 9; echo open; wait 6; echo done" \
    --input-script="$ROOT/scripts/input/ranged_gate.txt" >"$L" 2>&1
  shot_ends "$L" closed open >"$D/closed"; shot_ends "$L" open "done" >"$D/open"
  echo "   closed gate: $(paste -sd, "$D/closed")  open: $(paste -sd, "$D/open")"
  [ -s "$D/closed" ] || fail "no shot at the closed gate"
  awk '$1 != "solid" || $2 < 190 || $2 > 200 { bad=1 } END { exit bad }' "$D/closed" || fail "a shot did not stop at the closed gate"
  # (The Fantail's lowest arrow may meet the floor on the way.)
  awk '$2 < 170 { n++ } END { exit n < 2 }' "$D/open" || fail "no shots through the open gate"
  no_errors "$L" || fail "errors at the lever gate"
  # The arena: the sleeping Colossus stands at x 304, its gate is the cell x 704-720.
  L="$D/boss.log"
  gd --quit-after 1500 -- --solo --weapon=arbalest --zone=shardcrown_arena --profile=ranged-boss \
    --console="god; goto 690 368; echo asleep; wait 9; boss colossus; waitfor boss; freeze on; goto 640 368; echo sealed; wait 6; echo done" \
    --input-script="$ROOT/scripts/input/ranged_boss.txt" >"$L" 2>&1
  shot_ends "$L" asleep sealed >"$D/asleep"; shot_ends "$L" sealed "done" >"$D/sealed"
  echo "   sleeping boss: $(paste -sd, "$D/asleep")  sealed gate: $(paste -sd, "$D/sealed")"
  awk '$1 == "spent" && $2 < 290 { ok=1 } $1 == "foe" { bad=1 } END { exit bad || !ok }' "$D/asleep" || fail "no shot flew past the sleeping boss"
  grep -q "arena gate sealed" "$L" || fail "the arena never sealed"
  n=$(awk '$1 == "solid" && $2 >= 695 && $2 <= 706' "$D/sealed" | wc -l)
  [ "$n" -ge 1 ] && [ "$n" = "$(wc -l <"$D/sealed")" ] || fail "a shot did not stop at the sealed gate"
  no_errors "$L" || fail "errors at the boss gate"
}

stage_ranged-coop() {
  SIM="--respawn=6" start_server
  gd --quit-after 200000 -- --connect="$URL" --world=ranged --zone=rootwound --name=Blade --bot --stay --fight --hit-mul=9 --invulnerable --respawn=6 --profile=ranged-a >"$D/ra.log" 2>&1 &
  local A=$!
  wait_log "$D/ra.log" "zone welcome: zone=rootwound" || fail "the blade did not get in"
  gd --quit-after 200000 -- --connect="$URL" --world=ranged --zone=rootwound --name=Archer --bot --stay --fight --weapon=bow --hit-mul=9 --invulnerable --respawn=6 --profile=ranged-b >"$D/rb.log" 2>&1 &
  local B=$!
  wait_log "$D/rb.log" "zone welcome: zone=rootwound" || fail "the archer did not get in"
  local AID BID TWO=("$D/ra.log=Blade" "$D/rb.log=Archer")
  AID=$(wid "$D/ra.log"); BID=$(wid "$D/rb.log")
  wait_count "$D/rb.log" "\[ranged\] loosed seq=" 30 || fail "$(apart "too few shots" "${TWO[@]}")"
  wait_count "$D/rb.log" "\[combat\] hit e=.*by=#$BID:.*auth=zone" 12 || fail "$(apart "too few hits by the archer" "${TWO[@]}")"
  wait_count "$D/rb.log" "\[combat\] kill e=.*auth=zone" 5 || fail "$(apart "too few shared kills" "${TWO[@]}")"
  stop_client "$B"; sleep 1; stop_client "$A"
  same_fight "$D/ra.log" "$D/rb.log" || fail "the two saw different fights"
  [ "$(grep -c "by=#$BID:" "$D/rb.log.hit")" -ge 5 ] || fail "too few hits by the archer"
  # Every shot loosed was seen on the other screen, and its end.
  grep -oE "\[ranged\] loosed seq=[0-9]+" "$D/rb.log" | grep -oE "[0-9]+$" | sort >"$D/loosed"
  grep -oE "remote shot by #$BID seq=[0-9]+" "$D/ra.log" | grep -oE "[0-9]+$" | sort >"$D/seen"
  grep -oE "remote ended by #$BID seq=[0-9]+ how=[a-z]+" "$D/ra.log" | sed 's/.*seq=//' | sort >"$D/seen_end"
  grep -oE "\[ranged\] ended seq=[0-9]+ how=[a-z]+" "$D/rb.log" | sed 's/.*seq=//' | sort >"$D/ended"
  echo "   shots: loosed $(wc -l <"$D/loosed"), seen by the other $(wc -l <"$D/seen"); ended $(wc -l <"$D/ended"), seen $(wc -l <"$D/seen_end")"
  [ "$(wc -l <"$D/loosed")" -ge 10 ] || fail "too few shots"
  [ -z "$(comm -13 "$D/loosed" "$D/seen")" ] || fail "a shot nobody loosed"
  [ "$(comm -23 "$D/loosed" "$D/seen" | wc -l)" -le 1 ] || fail "shots the other screen never saw"
  [ -z "$(comm -13 "$D/ended" "$D/seen_end")" ] || fail "the screens disagree how a shot ended"
  [ "$(comm -23 "$D/ended" "$D/seen_end" | wc -l)" -le 1 ] || fail "ends the other screen never saw"
  kills_consistent "$D/ra.log" && kills_consistent "$D/rb.log" || fail "kill numbering"
  no_errors "$D/ra.log" && no_errors "$D/rb.log" || fail "errors in the logs"
}

# A fight bot with focus $1 in Rootwound; every cast logs "$2".
magic_solo() { # weapon cast-line skill
  local L="$D/$1.log" casts hits kills lit styled air
  gd --quit-after 5400 -- --solo --bot --fight --zone=rootwound --weapon="$1" --hit-mul=2 --invulnerable --respawn=12 --challenge-day=20812 --challenge-set="style/$3:400,air:400" --profile="magic-$1" >"$L" 2>&1
  casts=$(grep -c "\[magic\] $2" "$L"); hits=$(grep -c "\[magic\] hit e=" "$L"); kills=$(grep -c "\[combat\] kill e=" "$L")
  lit=$(grep -c "\[effect\] e=.* +limned" "$L")
  styled=$(grep -c "\[challenge\] step daily 20812/0 style/$3 " "$L"); air=$(grep -c "\[challenge\] step daily 20812/1 air " "$L")
  echo "   $1: casts $casts, hits $hits, kills $kills, limned $lit; challenges: $styled kills in style, $air hits off the ground"
  [ "$casts" -ge 10 ] || fail "only $casts casts"
  [ "$hits" -ge 10 ] || fail "only $hits hits"
  [ "$kills" -ge 2 ] || fail "only $kills kills"
  [ "$lit" -ge 5 ] || fail "only $lit foes limned"
  [ "$styled" -ge 2 ] || fail "only $styled of $kills kills count for the $3 challenge"
  # (This bot stands still to steer a wisp.)
  [ "$1" = wisplamp ] || { [ "$air" -ge 1 ] && [ "$air" -lt "$hits" ]; } || fail "$air of $hits hits count as off the ground"
  grep -q "\[magic\] special .* bright" "$L" || fail "the special was never poured out bright"
  grep -q "\[magic\] hit e=.* special" "$L" || fail "the special hit nobody"
  no_errors "$L" || fail "errors fighting with a $1"
}
stage_magic-wisplamp() {
  magic_solo wisplamp "wisp out" mothlight
  grep -q "\[magic\] hit e=.* wisp" "$D/wisplamp.log" || fail "the wisp struck nobody"
}
stage_magic-spindle() {
  magic_solo spindle "cast seq=" threadwork
  local L="$D/spindle.log"
  grep -q "\[magic\] ended seq=.* Knot" "$L" || fail "no knot tied"
  grep -q "\[magic\] hit e=.* echo" "$L" || fail "no knotted foe felt another's needle"
  # Every needle ends (but the few in the air at the end).
  [ $(($(grep -c "\[magic\] cast seq=" "$L") - $(grep -c "\[magic\] ended" "$L"))) -le 2 ] || fail "needles that never ended"
}
stage_magic-censer() {
  magic_solo censer "cast seq=" smoulder
  local L="$D/censer.log"
  grep -q "\[magic\] smoulder at=" "$L" || fail "no coal came to rest"
  grep -q "\[magic\] hit e=.* smoulder" "$L" || fail "the burning ground bit nobody"
  grep -q "\[effect\] e=.* +burn" "$L" || fail "Flare-up set nobody alight"
  [ $(($(grep -c "\[magic\] cast seq=" "$L") - $(grep -c "\[magic\] ended" "$L"))) -le 2 ] || fail "coals that never ended"
}

# Where casts of a log's part (between two echoes) ended: x of needles and coals, of the wisp when
# it was called home.
cast_ends() { # log from to
  sed -n "/^\[dev\] $2/,/^\[dev\] $3/p" "$1" | grep -E "\[magic\] (ended|wisp home)" | sed -E 's/.*=\((-?[0-9]+),.*/\1/'
}
stage_magic-gate() {
  # Mossgate's old gate is the cell x 176-192, its lever stands at x 632 on a ledge.
  local w L
  for w in wisplamp spindle censer; do
    L="$D/$w.log"
    gd --quit-after 1500 -- --solo --weapon="$w" --zone=mossgate_walk --pull-levers-after=9 --profile="magic-gate-$w" \
      --console="god; freeze on; goto 612 224; echo lever; wait 5; goto 240 336; echo closed; wait 6; echo open; wait 8; echo done" \
      --input-script="$ROOT/scripts/input/magic_gate.txt" >"$L" 2>&1
    cast_ends "$L" lever closed >"$D/$w.lever"; cast_ends "$L" closed open >"$D/$w.closed"; cast_ends "$L" open "done" >"$D/$w.open"
    echo "   $w: at the lever $(paste -sd, "$D/$w.lever")  closed gate: $(paste -sd, "$D/$w.closed")  open: $(paste -sd, "$D/$w.open")"
    awk '$1 > 640 { ok=1 } END { exit !ok }' "$D/$w.lever" || fail "$w: nothing flew over the lever"
    ! sed -n "/^\[dev\] lever/,/^\[dev\] closed/p" "$L" | grep -q "\[zone\] lever pulled" || fail "$w: a cast pulled the lever"
    [ -s "$D/$w.closed" ] || fail "$w: nothing cast at the closed gate"
    awk '$1 < 190 { bad=1 } END { exit bad }' "$D/$w.closed" || fail "$w: a cast passed the closed gate"
    awk '$1 < 176 { ok=1 } END { exit !ok }' "$D/$w.open" || fail "$w: nothing passed the open gate"
    no_errors "$L" || fail "errors in $L"
  done
  grep -q "\[magic\] guttered" "$D/wisplamp.log" || fail "the lamp never went out"
  # The arena's gate is the cell x 704-720.
  L="$D/boss.log"
  gd --quit-after 1100 -- --solo --weapon=spindle --zone=shardcrown_arena --profile=magic-boss \
    --console="god; boss colossus; waitfor boss; freeze on; goto 640 368; echo sealed; wait 12; echo done" \
    --input-script="$ROOT/scripts/input/magic_boss.txt" >"$L" 2>&1
  cast_ends "$L" sealed "done" >"$D/sealed"
  echo "   sealed gate: $(paste -sd, "$D/sealed")"
  grep -q "arena gate sealed" "$L" || fail "the arena never sealed"
  [ -s "$D/sealed" ] || fail "nothing cast at the sealed gate"
  awk '$1 < 695 || $1 > 706 { bad=1 } END { exit bad }' "$D/sealed" || fail "a needle did not stop at the sealed gate"
  no_errors "$L" || fail "errors at the boss gate"
}

stage_magic-coop() {
  SIM="--respawn=6" start_server
  gd --quit-after 200000 -- --connect="$URL" --world=magic --zone=rootwound --name=Blade --bot --stay --fight --hit-mul=2 --invulnerable --respawn=6 --profile=magic-a >"$D/ma.log" 2>&1 &
  local A=$!
  wait_log "$D/ma.log" "zone welcome: zone=rootwound" || fail "the blade did not get in"
  gd --quit-after 200000 -- --connect="$URL" --world=magic --zone=rootwound --name=Caster --bot --stay --fight --weapon=censer --hit-mul=2 --invulnerable --respawn=6 --profile=magic-b >"$D/mb.log" 2>&1 &
  local B=$!
  wait_log "$D/mb.log" "zone welcome: zone=rootwound" || fail "the caster did not get in"
  local AID BID TWO=("$D/ma.log=Blade" "$D/mb.log=Caster")
  AID=$(wid "$D/ma.log"); BID=$(wid "$D/mb.log")
  wait_count "$D/mb.log" "\[magic\] cast seq=" 25 || fail "$(apart "too few casts" "${TWO[@]}")"
  wait_count "$D/mb.log" "\[combat\] hit e=.*by=#$BID:.*auth=zone" 8 || fail "$(apart "too few hits by the caster" "${TWO[@]}")"
  wait_log "$D/ma.log" "\[magic\] remote cast by #$BID seq=[0-9]* Censer special" 450 || fail "$(apart "no Flare-up seen on the other screen" "${TWO[@]}")"
  wait_log "$D/server.log" "\[magic\] light of e=.* struck out by #$AID" 450 || fail "$(apart "the blade struck out no light" "${TWO[@]}")"
  wait_log "$D/mb.log" "\[magic\] our light on e=.* struck out" || fail "$(apart "the caster never noticed" "${TWO[@]}")"
  wait_count "$D/mb.log" "\[combat\] kill e=.*auth=zone" 3 450 || fail "$(apart "too few shared kills" "${TWO[@]}")"
  stop_client "$B"; sleep 1; stop_client "$A"
  same_fight "$D/ma.log" "$D/mb.log" || fail "the two saw different fights"
  [ "$(grep -c "by=#$BID:" "$D/mb.log.hit")" -ge 5 ] || fail "too few hits by the caster"
  # Every coal was seen on the other screen, and what became of it.
  grep -oE "\[magic\] cast seq=[0-9]+" "$D/mb.log" | grep -oE "[0-9]+$" | sort >"$D/cast"
  grep -oE "\[magic\] remote cast by #$BID seq=[0-9]+ Censer$" "$D/ma.log" | grep -oE "seq=[0-9]+" | cut -d= -f2 | sort >"$D/seen"
  grep -oE "\[magic\] ended seq=[0-9]+ [A-Z][a-z]+" "$D/mb.log" | sed 's/.*seq=//' | sort >"$D/ended"
  grep -oE "\[magic\] remote lit by #$BID seq=[0-9]+ [A-Z][a-z]+" "$D/ma.log" | sed 's/.*seq=//' | sort >"$D/seen_end"
  echo "   coals: cast $(wc -l <"$D/cast"), seen by the other $(wc -l <"$D/seen"); ended $(wc -l <"$D/ended"), seen $(wc -l <"$D/seen_end")"
  [ "$(wc -l <"$D/cast")" -ge 10 ] || fail "too few casts"
  [ -z "$(comm -13 "$D/cast" "$D/seen")" ] || fail "a coal nobody cast"
  [ "$(comm -23 "$D/cast" "$D/seen" | wc -l)" -le 1 ] || fail "coals the other screen never saw"
  [ -z "$(comm -13 "$D/ended" "$D/seen_end")" ] || fail "the screens disagree what became of a coal"
  [ "$(comm -23 "$D/ended" "$D/seen_end" | wc -l)" -le 1 ] || fail "ends the other screen never saw"
  grep -q "\[magic\] remote cast by #$BID seq=[0-9]* Censer special" "$D/ma.log" || fail "no Flare-up seen on the other screen"
  # The caster limns, the blade strikes the light out, and the caster hears of it.
  echo "   lights: limned $(grep -c "+limned by #$BID" "$D/server.log"), struck out by the blade $(grep -c "\[magic\] light of e=.* struck out by #$AID" "$D/server.log"), noticed by the caster $(grep -c "\[magic\] our light on e=" "$D/mb.log")"
  grep -q "+limned by #$BID" "$D/server.log" || fail "the caster limned nobody"
  grep -q "\[magic\] light of e=.* struck out by #$AID" "$D/server.log" || fail "the blade struck out no light"
  ! grep -q "\[magic\] light of e=.* struck out by #$BID" "$D/server.log" || fail "a cast struck out a light"
  grep -q "\[magic\] our light on e=.* struck out" "$D/mb.log" || fail "the caster never noticed"
  kills_consistent "$D/ma.log" && kills_consistent "$D/mb.log" || fail "kill numbering"
  no_errors "$D/ma.log" && no_errors "$D/mb.log" || fail "errors in the logs"
}

stage_gone-fight() {
  SIM="--respawn=12" start_server
  # Alpha, who was there first, quits; Bravo's process is killed; Charlie's stands still (its connection
  # stays open for a while). Delta fights on and notices nothing but fewer friends.
  local C=(--connect="$URL" --world=gone --zone=rootwound --bot --stay --fight --hit-mul=9 --invulnerable --respawn=12) P=() n l
  for n in Alpha Bravo Charlie Delta; do
    gd --quit-after 200000 -- "${C[@]}" --name=$n --interp-log --profile="gone-$n" >"$D/$n.log" 2>&1 &
    P+=($!)
    wait_log "$D/$n.log" "zone welcome: zone=rootwound" || fail "$n did not get in"
  done
  wait_log "$D/Delta.log" "zone welcome: .* scale=4" || fail "no 4-player scaling"
  # All are in the fight before anybody goes.
  for n in Alpha Bravo Charlie Delta; do
    wait_log "$D/Delta.log" "\[combat\] hit e=.*by=#$(wid "$D/$n.log"):.*auth=zone" || fail "$n hit nothing"
  done
  stop_client "${P[0]}"
  wait_log "$D/Delta.log" "the zone scaled enemies for 3 players" || fail "no re-scaling after Alpha quit"
  stop_client "${P[1]}" KILL
  wait_log "$D/Delta.log" "the zone scaled enemies for 2 players" || fail "no re-scaling after Bravo's end"
  freeze_client "${P[2]}"
  wait_log "$D/Delta.log" "player left: Charlie" 400 || fail "Charlie, silent, is still there"
  n=$(grep -c "\[combat\] kill e=" "$D/Delta.log")
  wait_count "$D/Delta.log" "\[combat\] kill e=.*auth=zone" $((n + 2)) || fail "Delta's fight came to a stop"
  stop_client "${P[2]}" KILL; stop_client "${P[3]}"
  for l in Alpha Bravo Charlie Delta; do
    as_the_zone_says "$D/$l.log" || fail "$l saw another fight than the zone's"
    kills_consistent "$D/$l.log" || fail "kill numbering in $l"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
  nothing_happened "$D/Delta.log" || fail "Delta noticed"
}

stage_two-zones() {
  SIM="--respawn=12" start_server
  # Two fights at once in one world, and Alpha walks out of the first in the middle of it.
  local C=(--connect="$URL" --world=two --bot --stay --fight --hit-mul=9 --invulnerable --respawn=12) P=() n l z
  for n in Alpha/rootwound/--zone-hop-after=12 Bravo/rootwound/--interp-log Charlie/slag_galleries/--interp-log Delta/slag_galleries/--interp-log; do
    IFS=/ read -r n z l <<<"$n"
    gd --quit-after 200000 -- "${C[@]}" --zone="$z" --name="$n" "$l" --profile="two-$n" >"$D/$n.log" 2>&1 &
    P+=($!)
    wait_log "$D/$n.log" "zone welcome: zone=$z" || fail "$n did not get in"
  done
  wait_log "$D/Alpha.log" "test hook: leaving rootwound for hub mid-fight" || fail "Alpha never left mid-fight"
  wait_log "$D/Alpha.log" "zone welcome: zone=hub" || fail "Alpha did not arrive in the hub"
  wait_log "$D/Bravo.log" "player left the zone: Alpha#$(wid "$D/Alpha.log") -> " || fail "Bravo did not see Alpha change zone"
  wait_log "$D/Charlie.log" "\[party\] Alpha is in hub" || fail "party roster did not follow Alpha"
  for n in Bravo Charlie Delta; do
    l=$(grep -c "\[combat\] kill e=" "$D/$n.log")
    # (The worm of the galleries alone takes the two of them 50 s.)
    wait_count "$D/$n.log" "\[combat\] kill e=.*auth=zone" $((l + 2)) 600 || fail "$n's fight came to a stop"
  done
  for n in "${P[@]}"; do stop_client "$n"; done
  [ "$(grep -c "\[zone\] entered" "$D/Alpha.log")" -eq 2 ] || fail "Alpha did not stay in the hub"
  for z in rootwound slag_galleries; do
    grep "\[combat\] kill e=" "$D/server.log" | grep "zone=\"$z\"" | grep -oE "\[combat\] kill e=.* auth=zone" | sort >"$D/$z.kills"
    echo "   $z: $(wc -l <"$D/$z.kills") kills"
  done
  # Each saw the fights of its own zone, and no other.
  for n in Bravo/rootwound Charlie/slag_galleries Delta/slag_galleries; do
    grep -oE "\[combat\] kill e=.* auth=zone" "$D/${n%/*}.log" | sort | comm -13 "$D/${n#*/}.kills" - | grep . && fail "${n%/*} saw a kill that was not in ${n#*/}"
    nothing_happened "$D/${n%/*}.log" || fail "${n%/*}'s zone faltered"
  done
  for l in Alpha Bravo Charlie Delta; do
    kills_consistent "$D/$l.log" || fail "kill numbering in $l"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
}


stage_skills-coop() {
  SIM="--respawn=8" start_server
  # Alpha is trained to combat level 9; both fight in mossgate_walk. Bravo must see Alpha's
  # combat level, and kill XP must land in each player's own weapon skill.
  gd --quit-after 200000 -- --connect="$URL" --world=skills --zone=mossgate_walk --name=Alpha --bot --stay --fight --hit-mul=6 --invulnerable --respawn=8 --skill-xp=thornblade:6000,barkhide:6000,emberlore:6000 --profile=skills-a >"$D/ska.log" 2>&1 &
  local A=$!
  wait_log "$D/ska.log" "zone welcome: zone=mossgate_walk" || fail "Alpha did not get in"
  gd --quit-after 200000 -- --connect="$URL" --world=skills --zone=mossgate_walk --name=Bravo --beside=Alpha --bot --stay --fight --hit-mul=6 --invulnerable --respawn=8 --profile=skills-b >"$D/skb.log" 2>&1 &
  local B=$!
  wait_log "$D/skb.log" "zone welcome: zone=mossgate_walk" || fail "Bravo did not get in"
  local ACOMBAT TWO=("$D/ska.log=Alpha" "$D/skb.log=Bravo")
  ACOMBAT=$(grep -oE "\[skills\] session: combat [0-9]+" "$D/ska.log" | head -1 | grep -oE "[0-9]+$")
  [ "${ACOMBAT:-1}" -ge 5 ] || fail "Alpha's test skills did not raise combat level ($ACOMBAT)"
  wait_count "$D/skb.log" "\[skills\] ally Alpha combat $ACOMBAT total [0-9]+" 1 || fail "$(apart "Bravo did not see Alpha's combat level $ACOMBAT" "${TWO[@]}")"
  wait_count "$D/ska.log" "\[skills\] ally Bravo combat 1 total 30" 1 || fail "$(apart "Alpha did not see Bravo's combat/total level" "${TWO[@]}")"
  wait_count "$D/skb.log" "\[skills\] kill xp=[0-9]+ lvl=[0-9]+ \((assist|shared)\) -> .*thornblade\+" 2 || fail "$(apart "no shared kill XP in Bravo's weapon skill" "${TWO[@]}")"
  wait_count "$D/ska.log" "\[skills\] kill xp=" 2 || fail "$(apart "Alpha got no kill XP" "${TWO[@]}")"
  stop_client "$B"; stop_client "$A"
  no_errors "$D/ska.log" && no_errors "$D/skb.log" || fail "errors in the co-op skills run"
}

stage_gate() {
  start_server
  gd --quit-after 200000 -- --connect="$URL" --world=gate --zone=mossgate_walk --name=Alpha --bot --route= --wait-for-party=2 --pull-levers-after=3 --profile=gate-a >"$D/ga.log" 2>&1 &
  local A=$!
  wait_log "$D/ga.log" "zone welcome: zone=mossgate_walk" || fail "Alpha did not get in"
  gd --quit-after 200000 -- --connect="$URL" --world=gate --zone=mossgate_walk --name=Bravo --bot --route= --profile=gate-b >"$D/gb.log" 2>&1 &
  local B=$!
  # The late joiner arrives once the lever is pulled (not on a fixed delay).
  wait_count "$D/ga.log" "lever pulled|pulled mossgate_walk/lever" 1 || fail "$(apart "Alpha did not pull the lever" "$D/ga.log=Alpha" "$D/gb.log=Bravo")"
  wait_log "$D/gb.log" "gate opened: mossgate_walk/gate" || fail "$(apart "Bravo's gate did not open" "$D/ga.log=Alpha" "$D/gb.log=Bravo")"
  gd --quit-after 200000 -- --connect="$URL" --world=gate --zone=mossgate_walk --name=Charlie --bot --route= --profile=gate-c >"$D/gc.log" 2>&1 &
  local C=$!
  wait_log "$D/gc.log" "gate opened: mossgate_walk/gate" || fail "late joiner's gate is closed"
  stop_client "$C"; stop_client "$B"; stop_client "$A"
  grep -qE "test hook: pulled mossgate_walk/lever|lever pulled: mossgate_walk/lever" "$D/ga.log" || fail "Alpha did not pull the lever"
  grep -q "gate opened: mossgate_walk/gate" "$D/ga.log" || fail "Alpha's gate did not open"
  grep -q "shared prop mossgate_walk/lever.* opened by the party" "$D/gb.log" || fail "Bravo never got the lever"
  grep -q "gate opened: mossgate_walk/gate" "$D/gb.log" || fail "Bravo's gate did not open"
  grep -q "zone welcome: zone=mossgate_walk .* props=[1-9]" "$D/gc.log" || fail "late joiner got no prop state"
  grep -q "gate opened: mossgate_walk/gate" "$D/gc.log" || fail "late joiner's gate is closed"
  for l in ga gb gc; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

# No wind-up may rest: every one shows its drawn anticipation row ([pose] lines, nodes/enemy.rs).
poses_held() { # log
  ! grep "\[pose\]" "$1" | grep -qE ": row (idle|walk|run|hover|glide|fly|cling|crawl|drift|swim|disguise)(_[23])? "
}

kind_stage() {
  local k="$1"
  gd --quit-after 3600 -- --solo --bot --fight --zone=rootwound --enemies="$k" --hit-mul=9 --respawn=12 --profile=kind-"$k" >"$D/kind-$k.log" 2>&1
  grep -q "\[combat\] kill e=.* k=$k " "$D/kind-$k.log" || fail "solo bot killed no $k"
  poses_held "$D/kind-$k.log" || fail "$k rests while winding up: $(grep -m1 "\[pose\]" "$D/kind-$k.log")"
  no_errors "$D/kind-$k.log" || fail "errors fighting $k"
  echo "   $k: $(grep -c "\[combat\] kill e=" "$D/kind-$k.log") kill(s), hurt $(grep -c "hurt by e=" "$D/kind-$k.log")x"
}
for k in shellgrub gloam_moth bloomspitter stonehorn driplurk anvilback slagworm cinderpot sparkmite galeshrike reelhook cairnwarden hushpiper \
    wicklure ballastback knelljelly inkcuttle oarsman brinechoir ferrymaster \
    thudkin glintwing lacuna lintelhob lodehulk splicer assayer \
    dustkin douser swathe castor pincushion quarterjack; do
  eval "stage_kind-$k() { kind_stage $k; }"
done

stage_elite() {
  gd --quit-after 3600 -- --solo --bot --fight --zone=rootwound --all-elite --hit-mul=9 --respawn=12 --profile=kind-elite >"$D/elite.log" 2>&1
  grep -q "\[enemies\] elite e=.* Shielded" "$D/elite.log" || fail "no shielded elite"
  grep -q "\[combat\] kill e=" "$D/elite.log" || fail "no elite kill"
  no_errors "$D/elite.log" || fail "errors with elites"
}

# The elites of zone $2 as $1 logged them, its $3-th line (default the last).
elites_of() {
  grep -o "\[enemies\] elites in $2: \[[^]]*\]" "$1" | sed 's/^.*: //' | { if [ -n "${3:-}" ]; then sed -n "${3}p"; else tail -1; fi; }
}

stage_elite-session() {
  local n Z=glimmer_hall
  # Alone: once in and out of the zone, a rest in town, in again; the first zone last.
  for n in 16 16b 17 0 clock clockb; do
    gd --quit-after 900 -- --solo --zone="$Z" --elite-seed="${n%b}" --profile="es-$n" \
      --console="god; wait 1; tp hub; wait 1; tp $Z; wait 1; tp hub; wait 1; rest; wait 1; tp $Z; wait 1; tp mossgate_walk" >"$D/s$n.log" 2>&1
    no_errors "$D/s$n.log" || fail "errors in $n"
    [ "$(grep -c "elites in $Z:" "$D/s$n.log")" = 3 ] || fail "$n: did not enter $Z three times"
    echo "   seed $n: $(elites_of "$D/s$n.log" "$Z" 1) after a rest $(elites_of "$D/s$n.log" "$Z" 3)"
    [ "$(elites_of "$D/s$n.log" "$Z" 1)" = "$(elites_of "$D/s$n.log" "$Z" 2)" ] || fail "$n: other elites on coming back"
    [ "$(elites_of "$D/s$n.log" mossgate_walk | grep -o ":" | wc -l)" = 1 ] || fail "$n: a rolled elite in the first zone"
  done
  [ "$(elites_of "$D/s16.log" "$Z" 1)" = "$(elites_of "$D/s16b.log" "$Z" 1)" ] || fail "one seed, two rolls"
  [ "$(elites_of "$D/s16.log" "$Z" 3)" = "$(elites_of "$D/s16b.log" "$Z" 3)" ] || fail "one seed, two rolls after a rest"
  [ "$(elites_of "$D/s16.log" "$Z" 1)" != "$(elites_of "$D/s17.log" "$Z" 1)" ] || fail "two sessions, the same elites"
  [ "$(elites_of "$D/s16.log" "$Z" 1)" != "$(elites_of "$D/s16.log" "$Z" 3)" ] || fail "a rest left the elites as they were"
  # Seed 0 is the roll every session had before they varied, a rest or not.
  [ "$(elites_of "$D/s0.log" "$Z" 1)" = "[0:Volatile 1:Shielded 2:Volatile]" ] || fail "seed 0 is not the fixed roll"
  [ "$(elites_of "$D/s0.log" "$Z" 3)" = "[0:Volatile 1:Shielded 2:Volatile]" ] || fail "seed 0 changed with a rest"
  # Without one the session brings its own number.
  [ "$(grep -o "elite number [0-9]*" "$D/sclock.log")" != "$(grep -o "elite number [0-9]*" "$D/sclockb.log")" ] || fail "two launches with one number"
  ! grep -q "elite number 0$" "$D/sclock.log" "$D/sclockb.log" || fail "a launch without a number of its own"

  # Online: every player has another number, but the zone has one seed, the server's, and
  # one set of elites. (Keeper stays in town, so the world is never empty.)
  SIM="--elite-seed=clock" start_server --allow-dev
  local C=(--connect="$URL" --world=elites --invulnerable) want seed P=() l
  join() { # name log number zone flags...
    gd -- "${C[@]}" --name="$1" --elite-seed="$3" --zone="$4" --profile="es-$1" "${@:5}" >"$D/$2.log" 2>&1 &
    P+=($!)
  }
  same() { # log how
    [ "$(elites_of "$D/$1.log" "$Z")" = "$want" ] || fail "$2: $(elites_of "$D/$1.log" "$Z") instead of $want"
    [ "$(seed_of "$D/$1.log")" = "$seed" ] || fail "$2: seed $(seed_of "$D/$1.log") instead of $seed"
  }
  # How often the server drew foes for the zone.
  rolls() { grep "elites in $Z:" "$D/server.log" | grep -c "we run it, [1-9]"; }
  seed_of() { grep "elites in $Z:" "$1" | tail -1 | grep -o "seed=[0-9a-z]*"; }
  join Keeper k 15 hub
  join Alpha a 16 "$Z"
  wait_log "$D/a.log" "elites in $Z: .*told" 300 || fail "Alpha was told nothing"
  [ "$(rolls)" = 1 ] || fail "the zone was not rolled for Alpha"
  want="$(elites_of "$D/a.log" "$Z")"
  seed="$(seed_of "$D/a.log")"
  [ "$seed" != "seed=none" ] && [ "$want" = "$(elites_of "$D/server.log" "$Z")" ] || fail "Alpha has $want $seed, not the zone's"
  sleep 1
  join Bravo b 17 "$Z"
  wait_log "$D/b.log" "elites in $Z: .*told" 300 || fail "Bravo was told nothing"
  same b "Bravo"
  stop_client "${P[1]}"
  # A late joiner, who rests there; then Bravo quits.
  join Charlie c 13 "$Z" --rest-after=3
  wait_log "$D/c.log" "elites in $Z: .*told" 300 || fail "Charlie was told nothing"
  same c "Charlie, a late joiner"
  wait_log "$D/b.log" "\\[rest\\] Charlie rested" 200 || fail "Charlie's rest did not reach Bravo"
  stop_client "${P[2]}"
  sleep 1
  same b "Bravo until the end"
  same c "Charlie after a rest"
  stop_client "${P[3]}"
  join Delta d 14 "$Z"
  wait_log "$D/d.log" "elites in $Z: .*told" 300 || fail "Delta was told nothing"
  # (A zone put down after a rest gets a new seed in the rest's stead: what rises from then on.)
  [ "$(elites_of "$D/d.log" "$Z")" = "$want" ] || fail "Delta in the emptied zone: $(elites_of "$D/d.log" "$Z") instead of $want"
  seed="$(seed_of "$D/d.log")"
  stop_client "${P[4]}"
  # A rest in town with nobody in the zone: it starts fresh, with a seed of its own.
  join Foxtrot f 12 hub --rest-after=2
  wait_log "$D/f.log" "\\[zone\\] rested: the world" 300 || fail "Foxtrot did not rest"
  sleep 1
  join Golf g 18 "$Z"
  wait_log "$D/g.log" "elites in $Z: .*told" 300 || fail "Golf was told nothing"
  [ "$(seed_of "$D/g.log")" != "$seed" ] || fail "the old seed after a rest in the empty zone"
  stop_client "${P[0]}"; stop_client "${P[5]}"; stop_client "${P[6]}"
  echo "   online: $want $seed, after a rest $(elites_of "$D/g.log" "$Z") $(seed_of "$D/g.log")"

  for l in a b c d f g k; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_boss() {
  gd --quit-after 9000 -- --solo --bot --fight --zone=shardcrown_arena --hit-mul=260 --invulnerable --profile=boss-solo >"$D/boss-solo.log" 2>&1
  for want in "\[boss\] intro 1" "\[boss\] arena gate sealed" "\[boss\] phase 2" "\[boss\] phase 3" "\[boss\] victory over colossus e=[0-9]* first=" "\[boss\] arena gate opened"; do
    grep -q -- "$want" "$D/boss-solo.log" || fail "solo boss: missing '$want'"
  done
  grep -q "\[pose\] .* k=colossus now slam: row slam UpTo(1)" "$D/boss-solo.log" || fail "the slam wind-up did not hold its pose"
  poses_held "$D/boss-solo.log" || fail "the boss rests while winding up"
  no_errors "$D/boss-solo.log" || fail "errors in the solo boss fight"
}

# Co-op boss: two bots fight, a late joiner arrives mid-fight, whoever was there first quits mid-fight.
# Only the first fight is compared: after the victory the bots may start a rematch, and one
# client quitting partway through that would make the phase lists differ (flake seen once).
boss_coop() { # zone hit-mul boss-id label
  local zone="$1" mul="$2" boss="$3" p="$4"
  start_server
  # Alpha waits at the door until Bravo is in the arena, so Bravo sees the
  # intro however slowly its client starts on a loaded machine (it used to be a 1 s head start).
  gd --quit-after 16000 -- --connect="$URL" --world=boss --zone="$zone" --name=Alpha --bot --fight --wait-for-party=2 --hit-mul="$mul" --invulnerable --profile="$p-a" >"$D/${p}a.log" 2>&1 &
  local A=$!
  wait_log "$D/${p}a.log" "zone welcome: zone=$zone" 300 || fail "Alpha did not get in"
  gd --quit-after 16000 -- --connect="$URL" --world=boss --zone="$zone" --name=Bravo --bot --fight --hit-mul="$mul" --invulnerable --profile="$p-b" >"$D/${p}b.log" 2>&1 &
  local B=$!
  # The late joiner arrives once the fight is on (intro seen), not on a fixed delay.
  for _ in $(seq 300); do grep -q "\[boss\] intro 1" "$D/${p}b.log" 2>/dev/null && break; sleep 0.1; done
  sleep 6
  gd --quit-after 14000 -- --connect="$URL" --world=boss --zone="$zone" --name=Charlie --bot --fight --hit-mul="$mul" --invulnerable --profile="$p-c" >"$D/${p}c.log" 2>&1 &
  local C=$!
  # Alpha goes in the middle of the fight: the late joiner is in it, and two thirds of the boss are left.
  # (After so many frames it might be over before that on a busy machine.)
  wait_log "$D/${p}c.log" "\[boss\] fight state e=" 300 || fail "late joiner did not get the fight state"
  wait_log "$D/${p}a.log" "\[boss\] phase 2" 300 || fail "the boss never came to phase 2"
  ! grep -q "\[boss\] victory over" "$D/${p}a.log" || fail "the boss fell before Alpha could leave"
  stop_client "$A"
  wait "$B" "$C"
  grep -q "\[boss\] intro 1" "$D/${p}a.log" || fail "boss never woke for Alpha"
  grep -q "\[boss\] intro 1" "$D/${p}b.log" || fail "Bravo did not see the intro"
  grep -qE "\[boss\] fight state e=[0-9]+ phase=[1-3] hp=[0-9]+/[0-9]+ by=server" "$D/${p}c.log" || fail "late joiner did not get the fight state"
  grep -q "zone welcome: zone=$zone .* props=[1-9]" "$D/${p}c.log" || fail "late joiner got no gate state"
  grep -q "\[boss\] arena gate sealed" "$D/${p}c.log" || fail "late joiner's arena gate is open"
  ! grep "\[boss\] reset" "$D/${p}b.log" "$D/${p}c.log" || fail "the fight started over"
  as_the_zone_says "$D/${p}a.log" "$D/${p}b.log" "$D/${p}c.log" || fail "a player saw another fight than the zone's"
  for l in "${p}b" "${p}c"; do
    grep -q "\[boss\] victory over $boss" "$D/$l.log" || fail "no victory in $l"
    grep -q "\[boss\] arena gate opened" "$D/$l.log" || fail "gate stayed sealed in $l"
  done
  grep -q "\[combat\] kill e=[0-9]* n=1 .*k=$boss auth=zone" "$D/${p}c.log" || fail "Charlie did not see the boss fall"
  # The late joiner's boss holds its wind-up poses too.
  grep -q "\[pose\] .* k=$boss late " "$D/${p}c.log" || fail "no wind-up pose on the late joiner's boss"
  for l in "${p}a" "${p}b" "${p}c"; do poses_held "$D/$l.log" || fail "the boss rests while winding up in $l"; done
  # Phase changes up to the first victory: Charlie's (after joining) are the last of Bravo's.
  first_fight() { awk '/\[boss\] victory over/{exit} /\[boss\] phase [0-9]/{match($0, /\[boss\] phase [0-9]/); print substr($0, RSTART, RLENGTH)}' "$1"; }
  first_fight "$D/${p}b.log" >"$D/${p}b.phases"
  first_fight "$D/${p}c.log" >"$D/${p}c.phases"
  echo "   phases: Bravo=[$(paste -sd' ' "$D/${p}b.phases" | sed 's/\[boss\] phase //g')] Charlie=[$(paste -sd' ' "$D/${p}c.phases" | sed 's/\[boss\] phase //g')]"
  grep -q "phase 3" "$D/${p}b.phases" || fail "Bravo never saw phase 3"
  [ "$(grep -c . "$D/${p}c.phases")" -ge 1 ] || fail "Charlie saw no phase change"
  [ "$(tail -n "$(grep -c . "$D/${p}c.phases")" "$D/${p}b.phases")" = "$(cat "$D/${p}c.phases")" ] || fail "phase changes differ between Bravo and Charlie"
  for l in "${p}a" "${p}b" "${p}c"; do
    kills_consistent "$D/$l.log" || fail "kill numbering in $l"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
}

# The boss fight on, with four in it, three go one after another: a goodbye, a killed process, one that stands
# still. Delta, who came last, ends it.
stage_gone-boss() {
  start_server
  local C=(--connect="$URL" --world=goneb --zone=shardcrown_arena --bot --fight --hit-mul=28 --invulnerable) P=() n
  local W=--wait-for-party=4
  for n in Alpha Bravo Charlie Delta; do
    [ $n = Delta ] && W=--stay # (The bot would stop again as soon as somebody has gone.)
    gd --quit-after 200000 -- "${C[@]}" --name=$n $W --interp-log --profile="gb-$n" >"$D/$n.log" 2>&1 &
    P+=($!)
    wait_log "$D/$n.log" "zone welcome: zone=shardcrown_arena" || fail "$n did not get in"
  done
  wait_log "$D/Delta.log" "\[boss\] intro 1" || fail "the boss never woke"
  wait_log "$D/Delta.log" "\[combat\] hit e=3 by=.*auth=zone" || fail "nobody hit the boss"
  stop_client "${P[0]}"
  wait_log "$D/Delta.log" "player left: Alpha" 100 || fail "Alpha did not go"
  stop_client "${P[1]}" KILL
  wait_log "$D/Delta.log" "player left: Bravo" 100 || fail "Bravo did not go"
  freeze_client "${P[2]}"
  wait_log "$D/Delta.log" "\[boss\] phase 2" 900 || fail "no phase 2"
  ! grep -q "\[boss\] victory" "$D/Delta.log" || fail "the boss fell too early"
  wait_log "$D/Delta.log" "\[boss\] victory over colossus" 1200 || fail "Delta did not win"
  wait_log "$D/Delta.log" "\[boss\] arena gate opened" 50 || fail "the gate stayed sealed"
  sleep 3
  stop_client "${P[2]}" KILL; stop_client "${P[3]}"
  [ "$(grep -c "\[boss\] victory over" "$D/Delta.log")" = 1 ] || fail "won more than once"
  [ "$(grep -c "\[boss\] arena gate sealed" "$D/Delta.log")" = 1 ] || fail "the arena was sealed more than once"
  sed '/\[boss\] victory over/,$d' "$D/Delta.log" >"$D/fight.log"
  nothing_happened "$D/fight.log" 3 || fail "Delta noticed"
  for n in Alpha Bravo Charlie Delta; do
    as_the_zone_says "$D/$n.log" || fail "$n saw another fight than the zone's"
    no_errors "$D/$n.log" || fail "errors in $n"
  done
}

# The server dies in the middle of a boss fight: it goes on in the game from what is on the screen, to its end.
stage_lost-boss() {
  start_server
  local L="$D/a.log" A HP
  gd --quit-after 200000 -- --connect="$URL" --world=lost --zone=shardcrown_arena --name=Alpha --bot --fight --hit-mul=40 --invulnerable --interp-log --profile=lost-a >"$L" 2>&1 &
  A=$!
  wait_log "$L" "\[boss\] phase 2" 600 || fail "no phase 2 while online"
  sleep 2
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  wait_log "$L" "\[zone\] goes on here" 200 || fail "the zone did not go on"
  wait_log "$L" "\[boss\] victory over colossus" 900 || fail "no victory alone"
  wait_log "$L" "\[boss\] arena gate opened" 50 || fail "the gate stayed sealed"
  sleep 2
  stop_client "$A"
  echo "   $(grep -o "\[zone\] goes on here.*" "$L")"
  sed '/\[boss\] victory over/,$d' "$L" >"$D/fight.log"
  nothing_happened "$D/fight.log" 3 || fail "the fight did not simply go on"
  [ "$(grep -c "\[boss\] intro 1" "$L")" = 1 ] || fail "the boss woke again"
  [ "$(grep -c "\[boss\] victory over" "$L")" = 1 ] || fail "won more than once"
  no_errors "$L" || fail "errors"
}

# The same in a trial: the run goes on where it was, to its end, and pays once.
stage_lost-trial() {
  start_server
  local L="$D/a.log" A Z=trial-k-99-9-0
  gd --quit-after 200000 -- --connect="$URL" --world=lostt --zone=$Z --name=Alpha --bot --fight --hit-mul=8 --invulnerable --trial-bot --interp-log --profile=lostt-a >"$L" 2>&1 &
  A=$!
  wait_log "$D/server.log" "\[trial\] wave 2: " 600 || fail "no wave 2 while online"
  sleep 1
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  wait_log "$L" "\[zone\] goes on here" 200 || fail "the zone did not go on"
  wait_log "$L" "\[trial\] reward " 900 || fail "the run never came to its end"
  sleep 2
  stop_client "$A"
  ! grep -q "\[trial\] wave 1: \|\[trial\] bell rung" "$L" || fail "the run began anew"
  grep -q "\[trial\] wave 3: " "$L" || fail "the next wave did not come"
  [ "$(grep -c "\[trial\] reward " "$L")" = 1 ] || fail "paid more than once"
  awk '/\[trial\] status Running/ { match($0, /t=[0-9.]+/); t = substr($0, RSTART + 2, RLENGTH - 2) + 0
      if (t < last) { print "its clock went from " last " to " t; bad = 1 } last = t } END { exit bad }' "$L" || fail "the run's clock went back"
  nothing_happened "$L" || fail "the run did not simply go on"
  no_errors "$L" || fail "errors"
}

# Everybody leaves in the middle of a boss fight; whoever returns finds the boss whole and the arena open.
stage_left-fight() {
  start_server
  local C=(--connect="$URL" --world=left --zone=shardcrown_arena --bot --invulnerable) P=() n HP
  for n in Alpha Bravo; do
    gd --quit-after 200000 -- "${C[@]}" --name=$n --fight --hit-mul=40 --wait-for-party=2 --profile="lf-$n" >"$D/$n.log" 2>&1 &
    P+=($!)
    wait_log "$D/$n.log" "zone welcome: zone=shardcrown_arena" || fail "$n did not get in"
  done
  wait_log "$D/Bravo.log" "\[boss\] phase 2" 600 || fail "no phase 2"
  stop_client "${P[0]}"; stop_client "${P[1]}" KILL
  sleep 3
  gd --quit-after 200000 -- "${C[@]}" --name=Alpha --route= --profile=lf-Alpha >"$D/back.log" 2>&1 &
  P=($!)
  wait_count "$D/back.log" "\[combat-status\]" 2 || fail "Alpha did not get back in"
  HP=$(grep "\[combat-status\]" "$D/back.log" | tail -1 | grep -o "e3:[0-9]*/[0-9]*:[A-Za-z]*")
  [[ "$HP" =~ ^e3:([0-9]+)/([0-9]+): ]] && [ "${BASH_REMATCH[1]}" = "${BASH_REMATCH[2]}" ] || fail "the boss is not whole: $HP"
  ! grep -q "\[boss\] pulled into the arena" "$D/back.log" || fail "pulled into a fight that is over"
  stop_client "${P[0]}"
  grep -q "\[boss\] the fight nobody was left in is over" "$D/server.log" || fail "the fight is not over"
  # And it can be fought again, to its end.
  gd --quit-after 200000 -- "${C[@]}" --name=Alpha --fight --hit-mul=400 --profile=lf-Alpha >"$D/again.log" 2>&1 &
  P=($!)
  wait_log "$D/again.log" "\[boss\] victory over colossus" 600 || fail "the boss cannot be fought again"
  stop_client "${P[0]}"
  for n in Alpha back again; do no_errors "$D/$n.log" || fail "errors in $n"; done
}

# What a latecomer sees first is the zone as it stands: the foes with their health, and the shots in the air.
stage_first-frame() {
  start_server --allow-dev
  local C=(--connect="$URL" --world=first --zone=rootwound --bot --stay --invulnerable) A B i shots=0 hurt
  gd --quit-after 200000 -- "${C[@]}" --fight --name=Alpha --profile=ff-a --console="waitfor welcome; wait 1; spawn bloomspitter 8" >"$D/a.log" 2>&1 &
  A=$!
  wait_count "$D/a.log" "\[combat\] hit e=" 5 || fail "Alpha fights nobody"
  # (Somebody has to be down, and somebody hurt.)
  wait_log "$D/server.log" "\[combat\] kill e=" || fail "Alpha felled nobody"
  for i in $(seq 16); do
    # (They all fire at once every few seconds: not at the same moment of that each time.)
    sleep "0.$((i * 3 % 10))"
    cp "$D/server.log" "$D/before$i"
    gd --quit-after 200000 -- "${C[@]}" --route= --name=Bravo --profile=ff-b >"$D/b$i.log" 2>&1 &
    B=$!
    wait_log "$D/b$i.log" "\[combat-status\]" || fail "Bravo saw nothing"
    stop_client "$B"
    no_errors "$D/b$i.log" || fail "errors in b$i"
    shots=$((shots + $(grep -o "zone welcome: .* shots=[0-9]*" "$D/b$i.log" | head -1 | grep -o "[0-9]*$")))
    [ "$i" -ge 3 ] && [ "$shots" -ge 1 ] && break
  done
  stop_client "$A"
  # Whoever was down before Bravo came doesn't fall again, nor stand in the first status line, and none that
  # Alpha had wounded is whole. (Its share of health: there is one player more. Nobody comes back here.)
  for i in "$D"/b*.log; do
    [ "$(grep -c "\[mini\]\|\[boss\] intro" "$i")" = 0 ] || fail "$(basename "$i"): a boss woke for Bravo"
    i="${i##*/b}"; i="${i%.log}"
    awk -v n="$i" '
      function of(key) { return match($0, " " key "=[0-9]+") ? substr($0, RSTART + length(key) + 2, RLENGTH - length(key) - 2) : "" }
      NR == FNR && /\[combat\] kill e=/ { fell[of("e") " " of("n")] = 1; if (!(of("e") in down)) dead++; down[of("e")] = 1; next }
      NR == FNR && /\[combat\] hit e=/ { match($0, / hp=[0-9]+\/[0-9]+/); split(substr($0, RSTART + 4, RLENGTH - 4), h, "/"); share[of("e")] = h[1] / h[2]; next }
      NR == FNR { next }
      /zone welcome: / { in_it = 1; next }
      in_it && /\[combat\] kill e=/ && (of("e") " " of("n")) in fell { print "b" n ": fell again: " $0; bad = 1 }
      in_it && /\[combat-status\]/ && !looked {
        looked = 1; sub(/.*enemies=\[/, ""); sub(/\].*/, ""); m = split($0, foes, " ")
        for (k = 1; k <= m; k++) {
          split(foes[k], f, /[:\/]/); e = substr(f[1], 2); hp = f[2]; max = f[3]
          if (e in down) { if (hp > 0) { print "b" n ": a fallen foe stands: " foes[k]; bad = 1 } }
          else if (e in share) { hurt++; if (hp - 1 > (share[e] + 0.01) * max) { print "b" n ": a foe is well again: " foes[k] ", was at " share[e]; bad = 1 } }
        }
      }
      END { print "   b" n ": " dead + 0 " fallen and " hurt + 0 " wounded before Bravo came"; exit bad || !looked || !dead }
    ' "$D/before$i" "$D/b$i.log" | tee -a "$D/looks" || fail "something that had been over happened again for Bravo"
  done
  hurt=$(grep -o "[0-9]* wounded" "$D/looks" | awk '{ n += $1 } END { print n + 0 }')
  [ "$hurt" -ge 1 ] || fail "nobody was wounded as Bravo came in: nothing says that they stay so"
  echo "   $shots shot(s) in the air as Bravo came in"
  [ "$shots" -ge 1 ] || fail "no shot was in the air in so many arrivals"
  no_errors "$D/a.log" || fail "errors in a"
}

# Over a connection that loses packets no strike comes sooner after its warning than the wind-up takes
# (scripts/feel.sh measures it at length).
stage_dodge() {
  start_server --allow-dev
  local C=(--connect="$URL" --world=dodge --zone=rootwound --invulnerable --feel-log) A B
  gd --quit-after 200000 -- "${C[@]}" --name=Near --profile=dg-a --console="waitfor welcome; goto 300 368; waitfor friend 60; wait 1; spawn shellgrub 3; spawn stonehorn 2; spawn anvilback 2; spawn bloomspitter 3; spawn cinderpot 2; spawn colossus 3" >"$D/Near.log" 2>&1 &
  A=$!
  wait_log "$D/Near.log" "zone welcome" || fail "Near did not get in"
  gd --quit-after 200000 -- "${C[@]}" --name=Far --profile=dg-b --console="waitfor welcome; netsim 75 0 4; goto 300 368" >"$D/Far.log" 2>&1 &
  B=$!
  wait_count "$D/Far.log" "\[feel\] dodge (strike|shot) .*k=colossus" 70 450 || fail "the boss hardly struck"
  stop_client "$A"; stop_client "$B"
  python3 "$ROOT/scripts/feel_report.py" dodge "$D" --check || fail "somebody had less time to dodge than the wind-up"
  for l in Near Far; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

# A foe that is down by our own count alone pays nothing, and gets up as soon as the zone says that it stands.
# (Everybody counts three times what their blows do, or it hardly ever happened.)
stage_wrong-downs() {
  SIM="--respawn=4" start_server --allow-dev
  local C=(--connect="$URL" --world=wrong --zone=rootwound --invulnerable --bot --fight --stay --hit-mul=2 --overcount=3 --feel-log) A B l
  gd --quit-after 200000 -- "${C[@]}" --name=Ada --profile=wd-a --console="waitfor welcome; netsim 75 0 2" >"$D/a.log" 2>&1 &
  A=$!
  wait_log "$D/a.log" "zone welcome" || fail "Ada did not get in"
  gd --quit-after 200000 -- "${C[@]}" --name=Bob --beside=Ada --profile=wd-b --console="waitfor welcome; netsim 75 0 2" >"$D/b.log" 2>&1 &
  B=$!
  for l in a b; do
    wait_count "$D/$l.log" "\[feel\] wrong down" 8 600 || fail "$l: too few foes got up again"
    wait_count "$D/$l.log" "\[combat\] kill e=" 4 600 || fail "$l: too few kills"
  done
  sleep 1
  stop_client "$A"; stop_client "$B"
  as_the_zone_says "$D/a.log" "$D/b.log" || fail "a player saw another fight than the zone's"
  for l in a b; do
    # Between going down and getting up again nothing of that foe's is paid: every pay-out follows a kill.
    awk '/\[combat\] kill e=/ { k++ } /XP from a kill/ { p++; if (p > k) { print "paid without a kill: " $0; bad = 1 } }
      END { print "   " k " kills, paid " p " times"; exit bad || p > k || p < k - 1 }' "$D/$l.log" || fail "$l was paid otherwise than for the zone's kills"
    awk -v w="$(grep -oE "wrong down .* after [0-9.]+" "$D/$l.log" | grep -oE "[0-9.]+$" | sort -n | tail -1)" 'BEGIN { print "   wrongly down for " w " s at most"; exit !(w <= 1.0) }' || fail "$l: a foe lay there for longer than an answer takes"
    kills_consistent "$D/$l.log" && no_errors "$D/$l.log" || fail "$l: kill numbering, or errors"
  done
}

# The host's game may do what it likes: its guests' fights don't wait for it. It goes to town, sits in the
# pause menu, and stands still for eight seconds.
stage_host-stands() {
  local A B n
  start_lily
  friend Ada --host-online --host-dev=host --host-code-file="$D/code" --zone=rootwound --block-after=40:8 \
    --console="waitfor friend 60; wait 4; tp hub; wait 2; echo in town" --respawn=6 \
    --input-script="$(steps 'wait 30\nkey Escape\nwait 1\nlog in the menu\nwait 600\n')"; A=$FRIEND_PID
  wait_code "$D/code"
  friend Bryn --join-code-file="$D/code" --bot --stay --fight --zone=rootwound --hit-mul=1.5 --respawn=6 --interp-log; B=$FRIEND_PID
  wait_log "$D/Bryn.log" "zone welcome: zone=rootwound" || fail "Bryn did not get in"
  wait_log "$D/Ada.log" "\[dev\] in town" || fail "the host did not go to town"
  wait_log "$D/Ada.log" "\[input\] in the menu" 300 && grep -q "\[ui\] pause menu opened" "$D/Ada.log" || fail "the host did not open the pause menu"
  wait_log "$D/Ada.log" "test hook: standing still" 400 || fail "the host's game did not stand still"
  n=$(grep -c "\[combat\] hit e=" "$D/Bryn.log")
  sleep 7
  ! grep -q "test hook: going on" "$D/Ada.log" || fail "the host's game went on too early"
  echo "   Bryn landed $(($(grep -c "\[combat\] hit e=" "$D/Bryn.log") - n)) blows meanwhile"
  [ "$(grep -c "\[combat\] hit e=" "$D/Bryn.log")" -ge $((n + 3)) ] || fail "the fight waited for the host"
  wait_log "$D/Ada.log" "test hook: going on" 60 || fail "the host's game did not go on"
  sleep 3
  grep "\[status\]" "$D/Ada.log" | tail -1 | grep -q "online=true" || fail "the host lost its own world"
  stop_client "$B"; stop_client "$A"
  nothing_happened "$D/Bryn.log" || fail "Bryn noticed"
  online_logs_ok Ada Bryn
}

# Who may use the developer tools in a world with others.
stage_dev-switch() {
  local A B L
  # A server that says nothing of them: nobody. Not after it is gone, either.
  start_server
  L="$D/closed.log"
  gd --quit-after 200000 -- --connect="$URL" --world=closed --zone=hub --name=Pat --profile=ds-p --console="waitfor welcome; god; echo in" \
    --input-script="$(printf 'wait 3\nkey F1\nwait 1\nlog asked\nwait 8\nkey F1\nwait 1\nlog again\n' >"$D/f1.txt"; echo "$D/f1.txt")" >"$L" 2>&1 &
  A=$!
  wait_log "$L" "\[input\] asked" || fail "F1 was not pressed"
  kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  wait_log "$L" "connection to the server was lost" 100 || fail "no loss"
  wait_log "$L" "\[input\] again" || fail "F1 was not pressed again"
  stop_client "$A"
  ! grep -q "^\[dev\] in$\|\[dev\] god" "$L" || fail "a command ran on a server without the tools"
  [ "$(grep -c "^\[dev\] refused" "$L")" -ge 2 ] || fail "F1 was not refused: $(grep "\[dev\]" "$L")"
  no_errors "$L" || fail "errors in closed"
  # A hosted world: everybody's, then only the host's, then nobody's.
  start_lily
  friend Ada --host-online --host-dev=everyone --host-code-file="$D/code" --zone=rootwound --go="$D/go" \
    --console="waitfor friend 60; waitfor go 400; online dev host; wait 3; spawn gloam_moth 1; wait 3; online dev off; wait 1; echo off"; A=$FRIEND_PID
  wait_code "$D/code"
  friend Bryn --join-code-file="$D/code" --zone=rootwound --console="waitfor welcome; god; spawn shellgrub 2; wait 3; echo done; wait 4; wait 4; wait 4; spawn shellgrub 5; echo still"; B=$FRIEND_PID
  wait_log "$D/Bryn.log" "^\[dev\] done" || fail "the guest could not use the tools"
  wait_log "$D/Ada.log" "^\[dev\] enemy e=5001 shellgrub seen" 100 || fail "the guest's foes are not there"
  wait_log "$D/Ada.log" "Bryn .*developer tools" 50 || fail "the host is not told who uses them: $(grep "developer" "$D/Ada.log")"
  touch "$D/go"
  wait_log "$D/Bryn.log" "^\[dev\] switched off" 100 || fail "the guest's tools were not taken away"
  wait_log "$D/Bryn.log" "^\[dev\] enemy e=5002 gloam_moth seen" 100 || fail "the host's own do not work"
  wait_log "$D/Ada.log" "^\[dev\] switched off" 200 || fail "the host's tools did not go off"
  sleep 12
  ! grep -q "^\[dev\] still" "$D/Bryn.log" || fail "the guest's script ran on"
  ! grep -q "^\[dev\] off$" "$D/Ada.log" || fail "the host's script ran on"
  stop_client "$B"; stop_client "$A"
  online_logs_ok Ada Bryn
  # Remembered with the world.
  friend Ada --host-online --host-code-file="$D/code2" --console="waitfor welcome; echo in"; A=$FRIEND_PID
  wait_code "$D/code2"; sleep 3; stop_client "$A"
  ! grep -q "^\[dev\] in$" "$D/Ada.log" || fail "the switch was not remembered"
}

# (Combo finishers made the party hit harder: --hit-mul keeps the fight longer than Alpha stays.)
stage_boss-coop() { boss_coop shardcrown_arena 45 colossus boss; }
# (At --hit-mul=98 the three bots felled it within 2 s of Alpha leaving: one fight in three it
# died first, and nobody left during the fight.)
stage_boss2-coop() { boss_coop wraith_arena 68 kilnwraith boss2; }
stage_boss3-coop() { boss_coop sough_arena 70 soughmother boss3; }
stage_boss4-coop() { boss_coop false_harbour 94 falselight boss4; }
stage_boss5-coop() { boss_coop great_balance 100 counterpoise boss5; }

# The afterlight before the Lantern Colossus's hall (docs/REMATCHES.md), opened with real keys.
stage_afterlight() {
  local LIT_KEYS=(--zone=shardcrown_arena --input-script="$ROOT/scripts/input/afterlight.txt")
  local L="$D/solo.log" P="$D/pad.log"
  gd --quit-after 2400 -- --solo "${LIT_KEYS[@]}" --profile=lit --speech-log \
    --console="quest shardcrown done; god; kit 30; goto 728 367" >"$L" 2>&1
  grep -q "\[input\] end\|\[input\] lit" "$L" || fail "the keys did not get there"
  [ "$(grep -c "\[afterlight\] lit" "$L")" = 2 ] && [ "$(grep -c "e=3 is colossus now" "$L")" = 1 ] || fail "it did not open, close and open"
  grep -q "\[ui-check\] afterlight: 0 issue" "$L" || fail "the menu's layout"
  no_errors "$L" || fail "errors before the fight"
  # The same menu with a gamepad.
  gd --quit-after 1500 -- --solo --zone=shardcrown_arena --input-script="$ROOT/scripts/input/afterlight_pad.txt" --profile=lit-pad \
    --console="quest shardcrown done; god; goto 728 367" >"$P" 2>&1
  [ "$(grep -c "\[afterlight\] lit" "$P")" = 1 ] && [ "$(grep -c "e=3 is colossus now" "$P")" = 1 ] || fail "the gamepad did not open and close it"
  no_errors "$P" || fail "errors with the gamepad"
  # The fight itself by the bot, to its end and beyond. (At --hit-mul=12 it fell now and then before its
  # first plant.)
  L="$D/fight.log"
  gd --quit-after 24000 -- --solo --bot --fight --afterlit --zone=shardcrown_arena --hit-mul=6 --invulnerable --profile=lit >"$L" 2>&1
  for want in "(The Afterlit Colossus)\|(Afterlit Colossus)" "\[boss\] phase 2" "\[boss\] phase 3" "k=colossus_afterlit now reap: row reap_windup" \
      "k=colossus_afterlit now plant: row plant_windup" "\[boss\] victory over colossus e=[0-9]* first=" \
      "\[afterlight\] colossus fell: n=1 time=[0-9:.]* players=1 first=true" "\[deed\] done road_lamps/1" "New furnishing for your lodging: Road Lamp"; do
    grep -q -- "$want" "$L" || fail "the fight: missing '$want'"
  done
  [ "$(grep -c "New furnishing for your lodging: Road Lamp" "$L")" = 1 ] || fail "the trophy came twice"
  poses_held "$L" || fail "it rests while winding up"
  no_errors "$L" || fail "errors in the fight"
}

stage_afterlight-coop() {
  local LIT_KEYS=(--zone=shardcrown_arena --input-script="$ROOT/scripts/input/afterlight.txt")
  start_server --allow-dev
  local C=(--connect="$URL" --world=lit) A B L l
  gd --quit-after 40000 -- "${C[@]}" --name=Alpha "${LIT_KEYS[@]}" --profile=lit-a --console="quest shardcrown done; god; goto 728 367" >"$D/a.log" 2>&1 &
  A=$!
  wait_log "$D/a.log" "zone welcome: zone=shardcrown_arena" 300 || fail "Alpha did not get in"
  # (Who has never beaten it and may only close it.)
  gd --quit-after 40000 -- "${C[@]}" --name=Bravo --zone=shardcrown_arena --profile=lit-b --console="god" >"$D/b.log" 2>&1 &
  B=$!
  wait_log "$D/a.log" "\[input\] lit" 300 || fail "Alpha's keys did not get there"
  wait_log "$D/b.log" "e=3 is a colossus_afterlit (seen)" 100 || fail "Bravo sees the other boss"
  gd --quit-after 40000 -- "${C[@]}" --name=Charlie --zone=shardcrown_arena --bot --fight --hit-mul=160 --invulnerable --profile=lit-c >"$D/c.log" 2>&1 &
  L=$!
  for l in a b c; do
    wait_log "$D/$l.log" "\[afterlight\] colossus fell: n=1" 1200 || fail "$l has no win"
    grep -q "\[boss\] victory over colossus" "$D/$l.log" || fail "$l: no victory"
    wait_log "$D/$l.log" "\[afterlight\] out" 50 || fail "$l: it still burns"
  done
  grep -q "k=colossus_afterlit late " "$D/b.log" || fail "no wind-up pose on Bravo's screen"
  grep -q "fell: n=1 time=[0-9:.]* players=3" "$D/a.log" || fail "Alpha's time: $(grep "fell: n=" "$D/a.log")"
  # Somebody who comes now finds the boss as it is, or what is left of it.
  stop_client "$L"
  gd --quit-after 3000 -- "${C[@]}" --name=Delta --zone=shardcrown_arena --profile=lit-d >"$D/d.log" 2>&1
  ! grep -q "\[afterlight\] lit" "$D/d.log" || fail "Delta finds it open"
  as_the_zone_says "$D/a.log" "$D/b.log" "$D/c.log" || fail "a player saw another fight than the zone's"
  stop_client "$A"; stop_client "$B"
  for l in a b c d; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

# The other four (docs/REMATCHES.md), two at a time; one character each, so nobody has all five.
afterlit_hall() {  # <zone> <boss> <move> <move> <deed> <trophy>
  local L="$D/$2.log" want
  gd --quit-after 24000 -- --solo --bot --fight --afterlit --zone="$1" --hit-mul=40 --invulnerable --profile="lit-$2" >"$L" 2>&1
  for want in "\[boss\] phase 2" "\[boss\] phase 3" "k=$2_afterlit now $3: row $3_windup" "k=$2_afterlit now $4: row $4_windup" \
      "\[boss\] victory over $2 e=[0-9]* first=" "\[afterlight\] $2 fell: n=1 time=[0-9:.]* players=1 first=true" "\[deed\] done $5/1" "New furnishing for your lodging: $6"; do
    grep -q -- "$want" "$L" || fail "$2: missing '$want'"
  done
  ! grep -q "\[deed\] done as_it_was" "$L" || fail "$2: the title for all five after one"
  poses_held "$L" || fail "$2 rests while winding up"
  no_errors "$L" || fail "errors in the fight with $2"
}

stage_afterlight-halls() {
  local p=() x
  (afterlit_hall wraith_arena kilnwraith blow shut shut_that_door "Glass Float") & p+=($!)
  (afterlit_hall sough_arena soughmother knell furl for_whom "Quiet Bell") & p+=($!)
  for x in "${p[@]}"; do wait "$x" || exit 1; done
  p=()
  (afterlit_hall false_harbour falselight landfall foghorn fair_warning "Harbour Horn") & p+=($!)
  (afterlit_hall great_balance counterpoise lend settle paid_in_full "Day and Night") & p+=($!)
  for x in "${p[@]}"; do wait "$x" || exit 1; done
}

stage_boss3() {
  # (At --hit-mul=90 she fell in some 35 blows, now and then before her first summon in every fight.)
  gd --quit-after 40000 -- --solo --bot --fight --zone=sough_arena --hit-mul=25 --invulnerable --profile=boss3-solo >"$D/boss3-solo.log" 2>&1
  for want in "\[boss\] intro 1 e=[0-9]* (The Soughmother)" "\[boss\] arena gate sealed" "\[boss\] phase 2" "\[boss\] phase 3" \
      "\[boss\] summoned [1-9]" "\[boss\] victory over soughmother e=[0-9]* first=" "\[boss\] arena gate opened" "music -> Some(Boss3)"; do
    grep -q -- "$want" "$D/boss3-solo.log" || fail "solo Soughmother: missing '$want'"
  done
  no_errors "$D/boss3-solo.log" || fail "errors in the solo Soughmother fight"
}

stage_boss4() {
  gd --quit-after 24000 -- --solo --bot --fight --zone=false_harbour --hit-mul=99 --invulnerable --profile=boss4-solo >"$D/boss4-solo.log" 2>&1
  for want in "\[boss\] intro 1 e=[0-9]* (The Falselight)" "\[boss\] arena gate sealed" "\[boss\] phase 2" "\[boss\] phase 3" \
      "\[boss\] summoned [1-9]" "\[boss\] beam burns e=" "\[boss\] the harbour floods" "\[boss\] the harbour drains" "\[boss\] victory over falselight e=[0-9]* first=" "\[boss\] arena gate opened" "music -> Some(Boss4)"; do
    grep -q -- "$want" "$D/boss4-solo.log" || fail "solo Falselight: missing '$want'"
  done
  poses_held "$D/boss4-solo.log" || fail "the Falselight rests while winding up"
  no_errors "$D/boss4-solo.log" || fail "errors in the solo Falselight fight"
  # Come from the Bell Deeps, as players do: it stands on the harbour floor (feet at y=480; the
  # zone just left once pushed it 48 px into it).
  gd --quit-after 1200 -- --solo --bot --fight --zone=bell_deeps --enter-zone-after=4:false_harbour --invulnerable --profile=boss4-in >"$D/boss4-in.log" 2>&1
  local at
  at=$(sed -n '/entered false_harbour from bell_deeps/,$p' "$D/boss4-in.log" | grep -o "/91584:[A-Za-z]*@[0-9]*,[0-9]*" | sed 's/.*,//' | sort -u | paste -sd' ')
  [ "$at" = 480 ] || fail "the Falselight does not stand on its floor (feet at y: $at)"
  no_errors "$D/boss4-in.log" || fail "errors on the way into the False Harbour"
}

stage_mini-solo() {
  # Nobody strikes it: it sleeps on, with someone standing about.
  local Z="$D/mini-sleep.log"
  gd --quit-after 3000 -- --solo --invulnerable --zone=mossgate_walk --mini=tollbar --profile=mini-sleep \
    --seed=11 --console="wait 1; goto 1040 336; wait 8; echo finished; quit" >"$Z" 2>&1
  dev_done "$Z" || fail "the script beside the sleeper did not run to its end"
  grep -q "\[boss\] intro" "$Z" && fail "it woke unprovoked"
  no_errors "$Z" || fail "errors beside the sleeper"
  local L="$D/mini.log"
  gd --quit-after 40000 -- --solo --bot --fight --zone=mossgate_walk --mini=tollbar --hit-mul=4 --invulnerable --profile=mini-solo \
    --challenge-day=20812 --challenge-set=named/tollbar \
    --seed=11 --console="waitfor mini 200; waitfor nomini 300; wait 4; rest; waitfor mini 200; waitfor nomini 300; wait 4; echo finished; quit" >"$L" 2>&1
  dev_done "$L" || fail "the fight script did not run to its end"
  grep -q "\[boss\] intro 1 e=920 (Old Tollbar)" "$L" || fail "it never woke"
  grep -qE "\[mini\] bar e=920 tollbar hp=[0-9]+/[0-9]+ by=solo" "$L" || fail "no bar"
  grep -q "\[mini\] met tollbar" "$L" || fail "it was not put on the map"
  [ "$(grep -c "\[mini\] beat tollbar e=920" "$L")" = 2 ] || fail "it was not beaten twice"
  [ "$(grep -c "\[mini\] beat tollbar e=920 first=true brings Bent Toll Penny" "$L")" = 1 ] || fail "the reward did not come exactly once"
  grep -q "\[mini\] reward: First victory over Old Tollbar: Bent Toll Penny" "$L" || fail "no reward moment"
  [ "$(grep -c "\[challenge\] paid " "$L")" = 1 ] || fail "the challenge for it was not paid once"
  # The first win's XP is well over the second's.
  local X
  X=$(awk '/\[mini\] beat tollbar/{want=1; next} want && /XP from a kill/{gsub(/[^0-9]/, "", $2); print $2; want=0}' "$L" | paste -sd' ')
  set -- $X
  [ "${1:-0}" -gt "$((${2:-0} * 2))" ] && [ "${2:-0}" -gt 0 ] || fail "XP of the two wins: $X"
  grep -q "\[boss\] arena gate" "$L" && fail "a gate moved"
  no_errors "$L" || fail "errors in the mini-boss fight"
}

# Alpha and Bravo wake it, Charlie comes in the middle, Alpha goes: the others end it.
stage_mini-coop() {
  SIM="--mini=tollbar --respawn=8" start_server
  local C=(--connect="$URL" --world=mini --zone=mossgate_walk --mini=tollbar --bot --stay --fight --hit-mul=1.5 --invulnerable)
  gd --quit-after 90000 -- "${C[@]}" --name=Alpha --wait-for-party=2 --profile=mini-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "zone welcome: zone=mossgate_walk" || fail "Alpha did not get in"
  gd --quit-after 90000 -- "${C[@]}" --name=Bravo --profile=mini-b >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/b.log" "\[mini\] bar e=920 tollbar" || fail "Bravo saw no bar"
  gd --quit-after 90000 -- "${C[@]}" --name=Charlie --profile=mini-c >"$D/c.log" 2>&1 &
  local CC=$!
  wait_log "$D/c.log" "\[mini\] bar e=920 tollbar hp=[0-9]*/[0-9]* by=server" || fail "the late joiner saw no bar"
  stop_client "$A"
  local l
  for l in b c; do
    wait_log "$D/$l.log" "\[mini\] beat tollbar e=920 first=true" 600 || fail "$l did not win"
  done
  sleep 1
  stop_client "$B"; stop_client "$CC"
  # Beaten once, not put back to sleep on the way: the fight went on without Alpha.
  grep -q "\[mini\] beat" "$D/a.log" && fail "it fell before Alpha left"
  for l in b c; do
    [ "$(grep -c "\[mini\] beat tollbar" "$D/$l.log")" = 1 ] || fail "$l was paid more than once"
    grep -q "\[boss\] reset" "$D/$l.log" && fail "it went back to sleep in the middle"
    kills_consistent "$D/$l.log" || fail "kill numbering in $l"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
  no_errors "$D/a.log" || fail "errors in a"
}

named_run() { # name "patterns, one a line" [flags...] -> plays until every pattern was logged, then stops
  local n="$1" pats="$2" l="$D/$1.log" p
  shift 2
  gd --quit-after 200000 -- --solo --stay --profile="named-$n" --respawn=8 --invulnerable "$@" >"$l" 2>&1 &
  local pid=$!
  while IFS= read -r p; do
    [ -z "$p" ] && continue
    wait_log "$l" "$p" 900 || { stop_client "$pid"; echo "$n: never saw \"$p\"" >>"$D/missing"; return 1; }
  done <<<"$pats"
  stop_client "$pid"
  no_errors "$l" >>"$D/missing" || return 1
}

stage_named() {
  local pids=() p bad=0 Z=(--bot --route= --fight --kit-bot --kindle-full --learn-all --bar=cinder_bolt)
  local P=(--pilot --pilot-level=8 --pilot-seed=3 --pilot-sweep=3000)
  named_run blade $'\\[named\\] the shade slashes\n\\[named\\] dash again\n\\[named\\] hit e=[0-9]* dash' \
    "${P[@]}" --zone=rootwound --wear=1701,1727,1728,1729:10 & pids+=($!)
  # (A bot seldom slashes down out of a fall, so the hammer's own effect has a run to itself.)
  named_run door $'\\[named\\] Cellar Door' --zone=rootwound --wear=1703:10 --input-script="$ROOT/scripts/input/cellar_door.txt" \
    --console="goto 464 240; wait 1.5; goto 464 240; wait 1.5; goto 464 240; wait 1.5; goto 464 240; wait 1.5; goto 464 240" & pids+=($!)
  named_run hammer $'\\[named\\] Night Door shell\n\\[named\\] hit e=.* echo' \
    "${P[@]}" --zone=rootwound --wear=1703,1722,1717,1715:10 & pids+=($!)
  named_run bow $'\\[named\\] Homesick\n\\[ability\\] hit e=[0-9]* by Homesick' \
    --bot --route= --fight --zone=rootwound --wear=1709,1724,1725,1726:10 & pids+=($!)
  named_run dagger $'\\[named\\] small print\n+limned\n\\[named\\] Call and Answer' \
    "${Z[@]}" --zone=rootwound --wear=1705,1721,1722,1723:10 & pids+=($!)
  for p in "${pids[@]}"; do wait "$p" || bad=1; done
  pids=()
  named_run staff $'\\[named\\] Kind Regards\n\\[named\\] a light for us' \
    --bot --route= --fight --zone=rootwound --wear=1707,1718,1719,1720:10 --hurt-self=3 & pids+=($!)
  named_run axe $'\\[named\\] Round Trip\n\\[ability\\] hit e=[0-9]* by Round Trip' \
    --bot --route= --fight --zone=rootwound --wear=1706:10 & pids+=($!)
  named_run sling 'by Knock-On Effect' --bot --route= --fight --zone=rootwound --wear=1711:10 & pids+=($!)
  named_run spindle 'knots handed down' --bot --route= --fight --zone=rootwound --wear=1713:10 & pids+=($!)
  for p in "${pids[@]}"; do wait "$p" || bad=1; done
  # A source: the Snuffer brings its blanket, once the count says so.
  local S=(--solo --stay --zone=glimmer_hall --profile=named-src)
  gd --quit-after 60000 -- "${S[@]}" --bot --fight --mini=snuffer --hit-mul=3000 --invulnerable --named-luck >"$D/src.log" 2>&1 &
  p=$!
  wait_log "$D/src.log" "\[named\] found Nightwatch Blanket" 900 || fail "the Snuffer did not bring its piece"
  stop_client "$p"
  [ "$(grep -c "\[named\] found Nightwatch Blanket first=true" "$D/src.log")" = 1 ] || fail "the Snuffer did not bring its piece once"
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  grep -rq '"def": 1719' "$UD/characters_named-src" || fail "the piece is not in the save"
  grep -rq '1719' "$UD/characters_named-src.account.json" || fail "the compendium does not know the piece"
  gd --quit-after 3000 -- "${S[@]}" --console="wait 1; echo finished; quit" >"$D/src2.log" 2>&1
  grep -rq '"def": 1719' "$UD/characters_named-src" || fail "the piece is gone after a restart"
  for p in src src2; do no_errors "$D/$p.log" || fail "errors in $p"; done
  [ "$bad" = 0 ] || fail "$(paste -sd';' "$D/missing")"
}

stage_dusk() {
  local pids=() p bad=0
  # Every fight has its elites and strays, and flames on the floor; a wary bot meets both new kinds.
  named_run zone $'\\[dusk\\] this world is at step 3\n\\[dusk\\] a stray \n elite e=[0-9]* Smouldering\n elite e=[0-9]* Warding\n\\[dusk\\] e=[0-9]* burns the floor' \
    --bot --route= --fight --all-elite --zone=cinder_gate --dusk=3 & pids+=($!)
  # A boss: the dark falls, and leaves what only it has.
  named_run boss $'\\[dusk\\] the dark falls\n\\[named\\] found Candle Thief' \
    --pilot --pilot-level=50 --pilot-gear=forged --pilot-sweep=900 --zone=shardcrown_arena --dusk=1 --named-luck --hit-mul=6 & pids+=($!)
  # The three pieces.
  named_run thief $'\\[named\\] stolen: ' --bot --route= --fight --all-elite --hit-mul=40 --zone=rootwound --dusk=1 --wear=1730:58 & pids+=($!)
  named_run shadow $'\\[named\\] the long shadow e=' --pilot --pilot-level=30 --pilot-seed=3 --pilot-sweep=3000 --hit-mul=9 --zone=rootwound --wear=1731:30 & pids+=($!)
  for p in "${pids[@]}"; do wait "$p" || bad=1; done
  # Yesterday's Coat, and a fall that costs nothing. (Not with --invulnerable.)
  gd --quit-after 200000 -- --solo --stay --profile=dusk-weak --bot --route= --fight --respawn=8 --zone=rootwound --dusk=2 --wear=1732:20 >"$D/weak.log" 2>&1 &
  p=$!
  wait_log "$D/weak.log" "\[named\] back to where we stood" 900 || fail "the coat never took a blow back"
  wait_log "$D/weak.log" "\[dusk\] a fall costs nothing here" 900 || fail "a weak character never fell for nothing"
  stop_client "$p"
  grep -q "Dropped .* coins" "$D/weak.log" && fail "a fall in a world too dark cost coins"
  no_errors "$D/weak.log" || fail "errors in weak"
  [ "$bad" = 0 ] || fail "$(paste -sd';' "$D/missing")"
}

stage_dusk-coop() {
  start_server
  # (In Lanternrest: no foe there to put Alpha in a fight, and nobody walks off.)
  local C=(--connect="$URL" --world=dim --zone=hub --stay)
  # Alpha makes the world, Bravo is in it when it gets dark, Carol comes too late and is too weak.
  gd --quit-after 200000 -- "${C[@]}" --name=Alpha --profile=dusk-a --dusk-ask=2@14 >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "zone welcome: zone=" || fail "Alpha did not get in"
  gd --quit-after 200000 -- "${C[@]}" --name=Bravo --bot --route= --wait-for-party=9 --profile=dusk-b --dusk-ask=1@2 >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/b.log" "Only whoever made this world" 300 || fail "Bravo was not refused"
  wait_log "$D/b.log" "\[dusk\] step 2 now" 600 || fail "Bravo did not hear of the dark"
  wait_log "$D/a.log" "\[dusk\] step 2 now" || fail "Alpha did not hear of the dark"
  gd --quit-after 3000 -- "${C[@]}" --name=Carol --profile=dusk-c >"$D/c.log" 2>&1
  grep -q "rejected: Darker { step: 2 }" "$D/c.log" || fail "Carol was let in unwarned"
  grep -q "connect screen: This world is dark now: Nightfall" "$D/c.log" || fail "Carol was not told why"
  stop_client "$A"; stop_client "$B"
  # The world stays dark while nobody is there, and over a restart of the server.
  kill -TERM "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  start_server
  gd --quit-after 1500 -- "${C[@]}" --name=Bravo --bot --route= --profile=dusk-b >"$D/b2.log" 2>&1
  grep -q "\[dusk\] this world is at step 2\|\[dusk\] step 2 now" "$D/b2.log" || fail "the dark was forgotten"
  for l in a b c b2; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_foe-falls() {
  start_server --allow-dev
  # Rootwound Terrace: floor y=368, the shaft down to the Prism Chimney x=1152..1200, its gate open.
  # A charge ends after 368 px in a skid of up to 57: from these places one of them ends at the rim.
  local C=(--connect="$URL" --world=falls --zone=rootwound --stay --invulnerable --profile) RUN="open; goto 860 368" x
  for x in 768 776 784 792 800; do RUN="$RUN; spawn stonehorn 1 normal here $x 368"; done
  gd --quit-after 200000 -- --solo --stay --invulnerable --zone=rootwound --profile=falls-s --name=Solo \
    --console="$RUN; wait 6; echo charged" >"$D/solo.log" 2>&1 &
  local S=$!
  wait_log "$D/solo.log" "^\[dev\] charged" || fail "the charges did not end"
  stop_client "$S"
  [ "$(grep -c "k=stonehorn now charge" "$D/solo.log")" -ge 3 ] || fail "too few charges"
  ! grep "\[foe\] .* brought home" "$D/solo.log" || fail "a charging Stonehorn fell out"
  # One set down in the shaft falls out, and is back at its home, for both.
  gd --quit-after 200000 -- "${C[@]}=falls-a" --name=Alpha \
    --console="waitfor friend 60; open; wait 1; spawn stonehorn 1 normal here 1000 368; put 5000 1176 420; wait 5; spawn shellgrub 1 normal here 1000 368; freeze on; put 5001 1176 370; wait 1.5; quit" >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "zone welcome: zone=rootwound" || fail "Alpha did not get in"
  gd --quit-after 200000 -- "${C[@]}=falls-b" --name=Bravo --go="$D/go" --console="waitfor welcome; goto 700 368; waitfor go 400; freeze off" >"$D/b.log" 2>&1 &
  local B=$! E F
  wait_log "$D/server.log" "\[foe\] e=[0-9]* brought home from .*Outside" || fail "$(apart "nobody was brought back" "$D/a.log=Alpha" "$D/b.log=Bravo")"
  E=$(grep -o "\[foe\] e=[0-9]* brought" "$D/server.log" | head -1 | grep -o "[0-9]*")
  wait_count "$D/b.log" "combat-status.* e$E:([0-9]+)/\1:[A-Za-z]+@[0-9]+,368" 1 || fail "Bravo does not see e=$E back on its floor"
  # The next one hangs in the shaft (frozen) until Alpha, who froze it, has gone and Bravo thaws it.
  wait_log "$D/b.log" "player left: Alpha" || fail "Alpha did not go"
  touch "$D/go"
  wait_count "$D/server.log" "\[foe\] e=[0-9]* brought home from .*Outside" 2 || fail "the next one was not brought back"
  F=$(grep -o "\[foe\] e=[0-9]* brought" "$D/server.log" | tail -1 | grep -o "[0-9]*")
  [ "$F" != "$E" ] || fail "e=$E fell out again"
  wait_count "$D/b.log" "combat-status.* e$F:([0-9]+)/\1:[A-Za-z]+@[0-9]+,368" 1 || fail "e=$F is not back on its floor"
  stop_client "$B"; wait "$A" 2>/dev/null
  ! grep "\[combat\] kill e=" "$D/a.log" "$D/b.log" || fail "it counted as a kill"
  [ "$(grep -c "\[foe\] .* brought home" "$D/server.log")" -eq 2 ] || fail "somebody was brought back more than once"
  for x in solo a b; do no_errors "$D/$x.log" || fail "errors in $x"; done
}

stage_foe-physics() {
  gd --quit-after 400000 -- --foe-physics --profile=foe-physics >"$D/p.log" 2>&1
  grep -E "^\[physics\] (kind|steps)=" "$D/p.log"
  ! grep -q "^\[physics\] FAILED" "$D/p.log" || { grep -E "^\[physics\].*(parts at|gates differ| step size=)" "$D/p.log" | tail -30; fail "our bodies go another way than the engine's"; }
  grep -q "^\[physics\] ok" "$D/p.log" || fail "it did not come to an end"
  no_errors "$D/p.log" || fail "errors in the run"
}

stage_named-coop() {
  SIM="--respawn=6" start_server
  # They never leave the zone and Bravo is always next to Alpha: who isn't, is what failed.
  local TWO=("$D/a.log=Alpha" "$D/b.log=Bravo")
  local C=(--connect="$URL" --world=named --zone=rootwound --bot --stay --fight --respawn=6)
  # Alpha keeps the door, Bravo is the one who gets hit: lightly dressed, as Alpha's part of a blow
  # of less than 4 is nothing.
  gd --quit-after 200000 -- "${C[@]}" --name=Alpha --wear=1703,1715,1716,1717:20 --invulnerable --profile=named-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "zone welcome: zone=rootwound" || fail "Alpha did not get in"
  gd --quit-after 200000 -- "${C[@]}" --name=Bravo --beside=Alpha --wear=1706:10 --profile=named-b >"$D/b.log" 2>&1 &
  local B=$!
  # (Hammer or boots, whichever of her falls comes first.)
  wait_log "$D/b.log" "\[named\] #[0-9]*: \(Cellar Door\|Heavy Welcome\)" 900 || fail "$(apart "Bravo never saw Alpha's gear at work" "${TWO[@]}")"
  wait_log "$D/a.log" "\[named\] #[0-9]*: Round Trip" 900 || fail "$(apart "Alpha never saw Bravo's axe fly" "${TWO[@]}")"
  wait_log "$D/b.log" "\[effect\] me +shielded from" 900 || fail "$(apart "Alpha's shell did not reach Bravo" "${TWO[@]}")"
  wait_log "$D/a.log" "\[named\] took [0-9]* for" 900 || fail "$(apart "Alpha took no part of Bravo's blows" "${TWO[@]}")"
  sleep 2
  stop_client "$A"; stop_client "$B"
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  tr -d ' \n' <"$UD/characters_named-b.account.json" | grep -q '"named_seen":\[1703,1715,1716,1717\]' || fail "Bravo does not know Alpha's pieces"
  for l in a b; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_mini-kill() {
  local at pids=() p
  mini_dies() { # stop
    local at=$1 P="mk$1" PID L="$D/$1.log" now
    gd --quit-after 40000 -- --solo --bot --fight --zone=mossgate_walk --mini=standard --hit-mul=8 --invulnerable --name=Ada --profile="$P" \
      --stash-do=mini --stash-stop="$at" >"$L" 2>&1 &
    PID=$!
    wait_log "$L" "\[stash\] test: waits to be killed ($at)" 300 || fail "$at: did not get there"
    stop_client "$PID" KILL
    gd --quit-after 400 -- --solo --zone=hub --profile="$P" >"$D/$at-2.log" 2>&1
    now=$(python3 - "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$P" <<'PY'
import json, sys
c = json.load(open(sys.argv[1] + "/ada.json"))["character"]
a = json.load(open(sys.argv[1] + ".account.json"))["account"]
print(c["minis_beaten"].get("standard", 0), "last_to_stand" in a["titles"])
PY
)
    echo "   killed at $at: wins, title: $now"
    case "$at $now" in
      # (What the win set off may have saved the character already. With the account alone saved the
      # title is a gift, and the win still to come.)
      "before 0 False" | "before 1 True" | "account 0 True" | "account 1 True" | "character 1 True" | "both 1 True") ;;
      *) fail "$at: $now" ;;
    esac
    no_errors "$L" && no_errors "$D/$at-2.log" || fail "errors at $at"
  }
  for at in before account character both; do mini_dies "$at" & pids+=($!); done
  for p in "${pids[@]}"; do wait "$p" || exit 1; done
}

stage_mini-kept() {
  local C=(--world=minikept --zone=rootwound --bot --invulnerable) A E HP
  SIM="--rare=mosswink" start_server --allow-dev
  gd --quit-after 40000 -- --connect="$URL" "${C[@]}" --rare=mosswink --pilot=competent --pilot-level=5 --pilot-mini --pilot-mini-near --name=Alpha --profile=mk-a >"$D/a1.log" 2>&1 &
  A=$!
  wait_log "$D/server.log" "\[rare\] mosswink stands in at e=" 300 || fail "no rare foe was rolled"
  E=$(grep -o "mosswink stands in at e=[0-9]*" "$D/server.log" | head -1 | grep -o "[0-9]*$")
  wait_log "$D/a1.log" "\[combat\] hit e=920 by=#1:[2-9][0-9] " 400 || fail "Alpha did not wound the mini-boss"
  sleep 3
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  stop_client "$A"
  grep -q "\[mini\] beat" "$D/a1.log" && fail "it fell before the server did"
  SIM="--rare=mosswink" start_server --allow-dev
  gd --quit-after 900 -- --connect="$URL" "${C[@]}" --route= --name=Bravo --profile=mk-b >"$D/b1.log" 2>&1
  grep -q "\[zone\] memory: " "$D/server.log" || fail "no zone memory after the restart"
  grep -q "\[rare\] e=$E is a mosswink (seen)" "$D/b1.log" || fail "the rare foe at e=$E is gone"
  [ "$(grep -c "\[rare\] .* stands in" "$D/server.log")" = 1 ] || fail "rolled again"
  HP=$(grep -o "e920:[0-9]*/[0-9]*:[A-Za-z]*" "$D/b1.log" | tail -1)
  [[ "$HP" =~ ^e920:([0-9]+)/([0-9]+):Idle$ ]] && [ "${BASH_REMATCH[1]}" = "${BASH_REMATCH[2]}" ] || fail "the mini-boss is not whole and asleep: $HP"
  gd --quit-after 40000 -- --connect="$URL" "${C[@]}" --fight --hit-mul=30 --route= --name=Alpha --profile=mk-a --console="waitfor welcome; goto 1112 208; wait 2; kill; wait 3; echo finished" >"$D/a2.log" 2>&1 &
  A=$!
  wait_log "$D/a2.log" "\[mini\] beat tangle e=920 first=true" 300 || fail "Alpha did not win"
  sleep 3
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  stop_client "$A"
  SIM="--rare=mosswink" start_server --allow-dev
  gd --quit-after 900 -- --connect="$URL" "${C[@]}" --route= --name=Alpha --profile=mk-a >"$D/a3.log" 2>&1
  ! grep -q "e920:[1-9][0-9]*/" "$D/a3.log" || fail "the beaten mini-boss came back with the restart"
  ! grep -q "\[mini\] beat" "$D/a3.log" || fail "paid twice"
  for l in a1 a2 a3 b1; do no_errors "$D/$l.log" || fail "errors in $l"; done
  echo "   mosswink at e=$E, $HP after the restart"
}

rare_kinds_at() { # log -> every spawner that changed kind, with its last kind
  grep -oE "\[rare\] (e=[0-9]+ is a [a-z_]+|[a-z_]+ stands in at e=[0-9]+)" "$1" |
    awk '{ if ($2 ~ /^e=/) k[$2]=$5; else k[$6]=$2 } END { for (e in k) print e, k[e] }' | sort
}

stage_rare-coop() {
  SIM="--rare=mosswink" start_server --allow-dev
  local C=(--connect="$URL" --world=rare --zone=rootwound --rare=mosswink --bot --route= --invulnerable)
  gd --quit-after 90000 -- "${C[@]}" --name=Alpha --profile=rare-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/server.log" "\[rare\] mosswink stands in at e=" || fail "no rare foe was rolled"
  local E
  E=$(grep -o "mosswink stands in at e=[0-9]*" "$D/server.log" | head -1 | grep -o "[0-9]*$")
  gd --quit-after 90000 -- "${C[@]}" --name=Bravo --profile=rare-b \
    --console="waitfor welcome; waitfor friend 60; wait 1; echo here" >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/b.log" "\[rare\] e=$E is a mosswink (seen)" || fail "Bravo has another foe at e=$E"
  # Charlie, late, sees it too; Alpha goes and it stays.
  gd --quit-after 90000 -- "${C[@]}" --name=Charlie --profile=rare-c \
    --console="waitfor welcome; waitfor friend 60; wait 12; kill; wait 3; rest; wait 6; echo finished" >"$D/c.log" 2>&1 &
  local CC=$!
  wait_log "$D/c.log" "\[rare\] e=$E is a mosswink (seen)" || fail "the late joiner has another foe at e=$E"
  stop_client "$A"
  local l
  for l in b c; do
    wait_log "$D/$l.log" "\[mini\] caught mosswink e=$E first=true brings Companion wear: Moss Monocle" || fail "$l was not paid for it"
  done
  wait_log "$D/c.log" "^\[dev\] finished" || fail "Charlie's script did not end"
  grep -q "\[rare\] rest 1 in rootwound" "$D/server.log" || fail "the rest rolled nothing"
  grep -qE "\[rare\] e=$E is a [a-z_]+ again" "$D/server.log" || fail "the rest left the caught mosswink at e=$E"
  stop_client "$B"; stop_client "$CC"
  rare_kinds_at "$D/b.log" >"$D/b.kinds"
  rare_kinds_at "$D/c.log" >"$D/c.kinds"
  cmp -s "$D/b.kinds" "$D/c.kinds" || fail "after the rest they disagree: $(paste -sd, "$D/b.kinds") / $(paste -sd, "$D/c.kinds")"
  [ "$(grep -c "\[rare\] .* stands in" "$D/server.log")" -le 2 ] || fail "more than one rare foe"
  for l in a b c; do no_errors "$D/$l.log" || fail "errors in $l"; done
  echo "   after the rest: $(paste -sd, "$D/b.kinds")"
}

stage_boss5() {
  gd --quit-after 24000 -- --solo --bot --fight --zone=great_balance --hit-mul=99 --invulnerable --profile=boss5-solo >"$D/boss5-solo.log" 2>&1
  for want in "\[boss\] intro 1 e=[0-9]* (The Counterpoise)" "\[boss\] arena gate sealed" "\[boss\] phase 2" "\[boss\] phase 3" \
      "\[boss\] summoned [1-9]" "\[boss\] the balance tips: " "\[boss\] the balance is level" "\[boss\] victory over counterpoise e=[0-9]* first=" "\[boss\] arena gate opened" "music -> Some(Boss5)"; do
    grep -q -- "$want" "$D/boss5-solo.log" || fail "solo Counterpoise: missing '$want'"
  done
  poses_held "$D/boss5-solo.log" || fail "the Counterpoise rests while winding up"
  no_errors "$D/boss5-solo.log" || fail "errors in the solo Counterpoise fight"
}

stage_boss6() {
  gd --quit-after 24000 -- --solo --bot --fight --zone=last_shutter --hit-mul=60 --invulnerable --profile=boss6-solo >"$D/boss6-solo.log" 2>&1
  for want in "\[boss\] intro 1 e=[0-9]* (The Caretaker)" "\[boss\] arena gate sealed" "\[boss\] phase 2" "\[boss\] phase 3" \
      "\[boss\] summoned [1-9]" "\[light\] lamp_cap in last_shutter" "\[boss\] victory over caretaker e=[0-9]* first=" "\[boss\] arena gate opened" "music -> Some(Boss6)"; do
    grep -q -- "$want" "$D/boss6-solo.log" || fail "solo Caretaker: missing '$want'"
  done
  poses_held "$D/boss6-solo.log" || fail "the Caretaker rests while winding up"
  no_errors "$D/boss6-solo.log" || fail "errors in the solo Caretaker fight"
}

stage_boss6-coop() { boss_coop last_shutter 60 caretaker boss6; }

stage_daylight-walk() {
  local L="$D/daylight-walk"
  # From the bottom of the Long Rope to the Clock Case, by every kind of light; and the way in: the Great
  # Balance's far door opens on the Counterpoise's fall.
  gd --quit-after 40000 -- --solo --bot --route=2,2,2 --route-planned --invulnerable --zone=long_rope --profile=smoke-light >"$L.log" 2>&1 &
  local A=$!
  gd --quit-after 40000 -- --solo --bot --route=2 --route-planned --invulnerable --zone=rafter_walk --profile=smoke-light3 >"$L-up.log" 2>&1 &
  local B=$!
  gd --quit-after 24000 -- --solo --bot --fight --zone=great_balance --hit-mul=400 --invulnerable --walk-to=90:1224 --profile=smoke-light2 >"$L-door.log" 2>&1 &
  wait "$A" "$B" $!
  local want
  for want in "entered the_landing from long_rope" "entered covered_rooms from the_landing" "entered rafter_walk from covered_rooms"; do
    grep -q "$want" "$L.log" || fail "the Eaves' walk: missing '$want'"
  done
  grep -q "entered clock_case from rafter_walk" "$L-up.log" || fail "the Eaves' walk: never crossed the Rafter Walk"
  grep -q "\[light\] lamp_wake" "$L.log" || fail "the Eaves' walk: no lamp woke"
  grep -q "entered long_rope from great_balance" "$L-door.log" || fail "the Great Balance's far door does not lead up"
  no_errors "$L.log" && no_errors "$L-up.log" && no_errors "$L-door.log" || fail "errors walking the Eaves"
}

stage_tide-walk() {
  local L="$D/tide-walk"
  # Down the terraces to the quay, through the Tidelocks on the tide, into Wreckers' Row; and
  # the way in: the Throat's west door opens on the Soughmother's fall.
  gd --quit-after 18000 -- --solo --bot --route=2,2,2 --invulnerable --zone=weeping_steps --profile=smoke-tide >"$L.log" 2>&1 &
  local A=$!
  gd --quit-after 24000 -- --solo --bot --fight --zone=sough_arena --hit-mul=400 --invulnerable --walk-to=90:10 --profile=smoke-tide2 >"$L-door.log" 2>&1 &
  wait "$A" $!
  local want
  for want in "entered lantern_quay from weeping_steps" "entered tidelocks from lantern_quay" "entered wreckers_row from tidelocks"; do
    grep -q "$want" "$L.log" || fail "Slackwater walk: missing '$want'"
  done
  grep -q "\[tide\] swimming in" "$L.log" || fail "Slackwater walk: the bot never swam"
  grep -q "\[tide\] turned" "$L.log" || fail "Slackwater walk: no tide turned"
  grep -q "entered weeping_steps from sough_arena" "$L-door.log" || fail "the Soughing Throat's west door does not lead down"
  no_errors "$L.log" && no_errors "$L-door.log" || fail "errors walking the Slackwater"
}

stage_hollow-walk() {
  local L="$D/hollow-walk"
  # Down the Loose Stair to Riggers' Rest and along Upside Row into the Slack Lines, floating and
  # waiting for hollows to turn; and the way in: the False Harbour's west door opens on the
  # Falselight's fall.
  gd --quit-after 24000 -- --solo --bot --route=2,2,2 --invulnerable --zone=loose_stair --profile=smoke-hollow >"$L.log" 2>&1 &
  local A=$!
  gd --quit-after 24000 -- --solo --bot --fight --zone=false_harbour --hit-mul=400 --invulnerable --walk-to=90:10 --profile=smoke-hollow2 >"$L-door.log" 2>&1 &
  wait "$A" $!
  local want
  for want in "entered riggers_rest from loose_stair" "entered upside_row from riggers_rest" "entered slack_lines from upside_row"; do
    grep -q "$want" "$L.log" || fail "Plumbless walk: missing '$want'"
  done
  for want in light heavy "turned"; do
    grep -q "\[hollow\] $want" "$L.log" || fail "Plumbless walk: missing '[hollow] $want'"
  done
  grep -q "entered loose_stair from false_harbour" "$L-door.log" || fail "the False Harbour's west door does not lead down"
  no_errors "$L.log" && no_errors "$L-door.log" || fail "errors walking the Plumbless"
}

stage_gale-walk() {
  local L="$D/gale-walk.log"
  # Across the Banner Bridges (gust lanes, rotten planks, updrafts out of the chasm) into the
  # Breathing Hall; then down the Cinder Lift's shaft into the Sighing Stair.
  gd --quit-after 12000 -- --solo --bot --route=2 --invulnerable --zone=banner_bridges --profile=smoke-gale >"$L" 2>&1
  gd --quit-after 3000 -- --solo --bot --route=3 --invulnerable --zone=cinder_lift --profile=smoke-gale2 >"$L.2" 2>&1
  grep -q "entered breathing_hall from banner_bridges" "$L" || fail "Galewell walk: never crossed the Banner Bridges"
  grep -qE "\[wind\] (gust push|updraft lift)" "$L" "$L.2" || fail "Galewell walk: no wind moved the player"
  grep -q "entered gale_stair from cinder_lift" "$L.2" || fail "Galewell walk: the Cinder Lift's shaft does not lead down"
  no_errors "$L" && no_errors "$L.2" || fail "errors walking the Galewell"
  echo "   $(grep -ohE "\[wind\] [a-z]+ [a-z]+" "$L" "$L.2" | sort -u | paste -sd, -)"
}

stage_sounding() {
  # Fixed weekly seeds (the rooms are a function of the week): 2963 votes Pack Hunters into
  # an eight-foe room at fathom 6 (foes rise again after 25 s), 2958 dives through the
  # Tidelocks (a tide room) into the Prism Chimney (entered from the top), 2960 votes Squalls.
  # Unit test `every_room_of_many_weeks_can_be_cleared` sweeps the generator over hundreds of
  # weeks. A change to the room pool reshuffles them: pick new ones with the same properties.
  local w pids=()
  for w in 2963 2958 2960; do
    gd --quit-after 40000 -- --solo --bot --fight --zone=windbreak_gallery --sounding-bot=6 --sounding-seed=$w:1 --hit-mul=40 --invulnerable --profile=smoke-sd$w >"$D/sounding-$w.log" 2>&1 &
    pids+=($!)
  done
  # (Each stops once it is where it was to go: what is left of its frames would be idle.)
  local i=0
  for w in 2963 2958 2960; do
    wait_log "$D/sounding-$w.log" "\[sounding\] bot reached fathom 6" 1700
    stop_client "${pids[i++]}"
  done
  for w in 2963 2958 2960; do
    local L="$D/sounding-$w.log"
    for want in "\[sounding\] new dive sounding-" "\[sounding\] fathom 1 cleared (reward true)" "\[sounding\] fathom 4 cleared" \
        "\[sounding\] fathom 5 (landing true)" "\[sounding\] bot voted 0" "\[sounding\] descending to sounding-[0-9a-f]*-[0-9a-f]*-6-[1-9a-f]" \
        "\[sounding\] fathom 6 cleared" "\[sounding\] bot reached fathom 6"; do
      grep -q -- "$want" "$L" || { grep "\[sounding\]" "$L" | tail -5; fail "Sounding week $w: missing '$want'"; }
    done
    no_errors "$L" || fail "errors in the Sounding (week $w)"
  done
  echo "   weeks 2963 2958 2960: $(cat "$D"/sounding-*.log | grep -c "\[sounding\] fathom [0-9]* cleared") fathoms cleared"
}

stage_sounding-coop() {
  start_server
  # Alpha starts the dive and goes down; Bravo follows at once and Charlie later, both from the
  # well through travel-to-ally (the party window's channel): each must land in Alpha's room.
  gd --quit-after 30000 -- --connect="$URL" --world=sound --zone=windbreak_gallery --name=Alpha --bot --fight --sounding-bot=6 --sounding-seed=2960:1 --hit-mul=40 --invulnerable --profile=sd-a >"$D/sda.log" 2>&1 &
  local A=$!
  wait_log "$D/sda.log" "\[sounding\] new dive" || fail "Alpha never started a dive"
  gd --quit-after 26000 -- --connect="$URL" --world=sound --zone=windbreak_gallery --name=Bravo --bot --route= --travel-to-player=3 --invulnerable --profile=sd-b >"$D/sdb.log" 2>&1 &
  local B=$!
  wait_log "$D/sda.log" "\[sounding\] fathom 3 cleared" 900 || fail "Alpha did not reach fathom 3"
  gd --quit-after 12000 -- --connect="$URL" --world=sound --zone=windbreak_gallery --name=Charlie --bot --route= --travel-to-player=2 --invulnerable --profile=sd-c >"$D/sdc.log" 2>&1 &
  local C=$!
  wait "$A" "$B" "$C"
  grep -q "\[sounding\] fathom 6 (landing false)" "$D/sda.log" || { grep "\[sounding\]" "$D/sda.log" | tail -5; fail "Alpha did not reach fathom 6"; }
  grep -qE "\[sounding\] descending to sounding-[0-9a-f]+-[0-9a-f]+-6-[1-9a-f]" "$D/sda.log" || fail "the landing vote added no modifier"
  grep -qE "entered sounding-[0-9a-f]+-[0-9a-f]+-[0-9a-f]+-[0-9a-f]+ from windbreak_gallery" "$D/sdb.log" || fail "Bravo did not drop in"
  grep -qE "entered sounding-[0-9a-f]+-[0-9a-f]+-[0-9a-f]+-[0-9a-f]+ from windbreak_gallery" "$D/sdc.log" || fail "Charlie (late) did not drop in"
  grep -qE "\[sounding\] built sounding-" "$D/sdc.log" || fail "Charlie did not build the room"
  grep -qE "zone welcome: zone=sounding-" "$D/sdc.log" || fail "Charlie got no welcome in the room"
  # (Entity ids restart in every room, so kill numbers are only checked for the ones who stay.)
  for l in sdb sdc; do kills_consistent "$D/$l.log" || fail "kill numbering in $l"; done
  for l in sda sdb sdc; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

# Lantern Trials (docs/TRIALS.md). Bots: --trial-bot plays any trial it is in (rings the bell
# once --trial-wait=N players are in, carries / holds plates / chases tethers by short teleports),
# --trial-open=l,p,k opens trials at the Trial Gate in turn, --trial-join joins a party member's.
trials_paid() { # log kind-letter -> fails unless that trial's result and reward are logged
  grep -qE "\[trial\] result trial-$2-[0-9a-f]+-[0-9a-f]+-[0-9a-f]+ rank=(Gold|Silver|Bronze)" "$1" || return 1
}

stage_trials-solo() {
  local L="$D/solo.log"
  gd --quit-after 20000 -- --solo --zone=hub --trial-open=l,p,k,b --trial-bot --trial-leave --trial-buy --trial-quit --bot --fight --invulnerable --hit-mul=20 --profile=trial-solo >"$L" 2>&1
  for k in l p k b; do
    trials_paid "$L" "$k" || { grep "\[trial\]" "$L" | grep -v status | tail -8; fail "solo trial $k not cleared"; }
  done
  [ "$(grep -c "\[trial\] reward seals=[0-9]* coins=[1-9][0-9]* .*first_today=true" "$L")" -eq 4 ] || fail "not four first clears with coins"
  grep -q "\[trial\] lock 4 opened (1 player(s))" "$L" || fail "the vault's last lock (four plates) never opened alone"
  grep -q "\[trial\] wave 3: [0-9]* tether(s) of 2" "$L" && ! grep -q "\[trial\] wave 4:" "$L" || fail "the Tethered Hall alone is not three waves"
  grep -q "\[trial\] lantern delivered by me" "$L" || fail "the lantern was never delivered"
  grep -qE "\[trial\] bought badge/seal for 20 seals" "$L" || fail "nothing bought in the trial shop"
  grep -q "\[trial\] bot done" "$L" || fail "the trial bot did not finish"
  no_errors "$L" || fail "errors in the solo trials"
  echo "   $(grep "\[trial\] result" "$L" | sed 's/.*result \(trial-.\)[^ ]* rank=\([A-Za-z]*\).* time=\([0-9.]*\).*/\1 \2 \3s/' | tr '\n' ' ')"
}

stage_trials-repeat() {
  local L1="$D/r1.log" L2="$D/r2.log"
  # The week's featured trial twice: its weekly bonus once, then a same-day repeat.
  gd --quit-after 16000 -- --solo --zone=hub --trial-open=f,f --trial-bot --trial-leave --trial-quit --bot --fight --invulnerable --hit-mul=20 --profile=trial-rep >"$L1" 2>&1
  grep -qE "\[trial\] reward seals=(2[0-9]) .*first_today=true featured=true" "$L1" || { grep "\[trial\] reward" "$L1"; fail "the featured trial paid no weekly bonus"; }
  [ "$(grep -c "\[trial\] reward .*featured=true" "$L1")" -eq 1 ] || fail "featured bonus more than once"
  grep -qE "\[trial\] reward seals=[1-3] coins=0 xp=0 loot=0 first_today=false" "$L1" || { grep "\[trial\] reward" "$L1"; fail "a repeat the same day paid more than seals"; }
  local SEALS
  SEALS=$(grep -o "\[trial\] bot done: seals=[0-9]*" "$L1" | cut -d= -f2)
  [ -n "$SEALS" ] || fail "no seal total"
  # A restart: the board shows the same seals and records.
  gd --quit-after 600 -- --solo --zone=hub --trial-board --profile=trial-rep >"$L2" 2>&1
  grep -q "\[trial\] board: seals=$SEALS " "$L2" || { grep "\[trial\] board" "$L2"; fail "seals not saved ($SEALS)"; }
  grep -qE "\[trial\] board: .*bests=\[[a-z_]+:[0-9]+/2\]" "$L2" || fail "the trial's record (two clears) not saved"
  for l in r1 r2; do no_errors "$D/$l.log" || fail "errors in $l"; done
  echo "   seals after the day: $SEALS"
}

# Two players: Alpha opens the trial at the Trial Gate, Bravo joins it from the board.
trials_pair() { # kind-letter tag [extra Alpha flags]
  local K="$1" T="$2"; shift 2
  start_server
  local C=(--connect="$URL" --world="tr$T" --zone=hub --bot --fight --invulnerable --hit-mul=20 --trial-bot)
  gd --quit-after 20000 -- "${C[@]}" --name=Alpha --trial-open="$K" --trial-wait=2 "$@" --profile="tr$T-a" >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "\[trial\] entered trial-$K-" 300 || fail "Alpha never opened the trial"
  gd --quit-after 20000 -- "${C[@]}" --name=Bravo --trial-join --profile="tr$T-b" >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/b.log" "\[trial\] joining a party member in trial-$K-" 300 || fail "Bravo never saw the open trial on the board"
  wait_log "$D/server.log" "\[trial\] started: .* with 2 player(s)" 300 || fail "the trial never started with two"
  wait_log "$D/a.log" "\[trial\] reward " 900 || { grep "\[trial\]" "$D/a.log" | tail -5; fail "Alpha was not paid"; }
  wait_log "$D/b.log" "\[trial\] reward " 300 || { grep "\[trial\]" "$D/b.log" | tail -5; fail "Bravo was not paid"; }
  stop_client "$A"; stop_client "$B"
  for l in a b; do
    trials_paid "$D/$l.log" "$K" || fail "$l: no result"
    grep -q "party=2" <(grep "\[trial\] result" "$D/$l.log") || fail "$l: the result is not a party of two"
    kills_consistent "$D/$l.log" || fail "kill numbering in $l"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
  grep -qE "\[trial\] notice from #[0-9]+: trial-$K-[0-9a-f-]+ .* Lobby" "$D/b.log" || fail "Bravo heard no notice in the hub"
  grep -qE "\[trial\] state: phase Lobby" "$D/b.log" || fail "Bravo got no state on arrival"
}

stage_trials-lantern-coop() {
  trials_pair l lc --trial-bearer
  grep -q "\[trial\] lantern taken by #$(wid "$D/a.log")" "$D/server.log" || fail "Alpha never carried the lantern"
  grep -q "\[trial\] lantern delivered by #$(wid "$D/a.log")" "$D/server.log" || fail "the lantern was not delivered"
  grep -qE "\[trial\] status Running .* carrier=Some\([0-9]+\)" "$D/b.log" || fail "Bravo never saw the bearer"
}

stage_trials-plates-coop() {
  trials_pair p pc
  for n in 1 2 3 4 5 6 7 8; do grep -q "\[trial\] lock $n opened (2 player(s))" "$D/server.log" || fail "lock $n never opened with two"; done
  grep -q "\[trial\] kinship: lock [0-9] opened together" "$D/b.log" || fail "no Kinship for opening a lock together"
  # Both clients end with the start gate (bit 0) and all eight locks (bits 1-8) in the run's
  # state and no gate left shut, whichever message opened each one: a lock's gates open from the
  # run's state or, a moment earlier, the shared prop state.
  for l in a b; do
    grep "\[trial\] gates open" "$D/$l.log" | tail -1 | grep -q "gates open 0x1ff, 0 shut" || fail "$l: the gates did not follow the locks: $(grep "\[trial\] gates open" "$D/$l.log" | tail -1)"
  done
}

stage_trials-linked-coop() {
  trials_pair k kc
  grep -q "\[trial\] wave 1: 1 tether(s) of 2" "$D/server.log" || fail "wave 1 was not one tether of two"
  grep -q "\[trial\] wave 4: " "$D/server.log" || fail "the hall never reached wave 4"
  grep -q "\[trial\] finished: Tethered Hall" "$D/server.log" || fail "the hall was never finished"
}

stage_trials-latejoin() {
  start_server
  local C=(--connect="$URL" --world=trlate --zone=hub --bot --fight --invulnerable --hit-mul=8 --trial-bot)
  gd --quit-after 24000 -- "${C[@]}" --name=Alpha --trial-open=k --trial-wait=2 --profile=trl-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "\[trial\] entered trial-k-" 300 || fail "Alpha never opened the trial"
  gd --quit-after 24000 -- "${C[@]}" --name=Bravo --trial-join --profile=trl-b >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/server.log" "\[trial\] wave 2: " 900 || fail "the hall never reached wave 2"
  # Charlie arrives in the hub mid-run and joins from the board.
  gd --quit-after 24000 -- "${C[@]}" --name=Charlie --trial-join --profile=trl-c >"$D/c.log" 2>&1 &
  local CC=$!
  wait_log "$D/c.log" "\[trial\] joining a party member in trial-k-" 300 || fail "Charlie never saw the running trial"
  wait_log "$D/c.log" "\[trial\] state: phase Running" 300 || fail "Charlie got no running state on arrival"
  wait_log "$D/a.log" "\[trial\] reward " 1200 || fail "the run did not finish"
  wait_log "$D/c.log" "\[trial\] result " 300 || fail "Charlie saw no result"
  stop_client "$A"; stop_client "$B"; stop_client "$CC"
  grep -qE "gates open 0x1|/gate0 opened by the party" "$D/c.log" || fail "Charlie's start gate was not open"
  grep -qE "\[trial\] state: phase Running t=[0-9.]+ .* falls=[0-9]+" "$D/c.log" || fail "no state line"
  local W
  W=$(grep -o "\[trial\] state: phase Running t=[0-9.]*" "$D/c.log" | head -1 | sed 's/.*t=//')
  echo "   Charlie joined ${W}s into the run; $(grep -o "result [^ ]* rank=[A-Za-z]* .*" "$D/c.log" | head -1)"
  grep -q "party=3" <(grep "\[trial\] result" "$D/a.log") || fail "the result did not count three players"
  for l in a b c; do no_errors "$D/$l.log" || fail "errors in $l"; done
  for l in a b; do kills_consistent "$D/$l.log" || fail "kill numbering in $l"; done
}

stage_gone-trial() {
  start_server
  local Z=trial-l-77-5-0
  local C=(--connect="$URL" --world=trho --zone=$Z --bot --fight --invulnerable --hit-mul=20 --trial-bot --trial-wait=3)
  gd --quit-after 24000 -- "${C[@]}" --name=Alpha --profile=tho-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "zone welcome: zone=$Z" 300 || fail "Alpha did not get in"
  gd --quit-after 24000 -- "${C[@]}" --name=Bravo --trial-bearer --profile=tho-b >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/b.log" "zone welcome: zone=$Z" 300 || fail "Bravo did not get in"
  gd --quit-after 24000 -- "${C[@]}" --name=Charlie --interp-log --profile=tho-c >"$D/c.log" 2>&1 &
  local CC=$!
  wait_log "$D/server.log" "\[trial\] started: Gloam Crossing with 3 player(s)" 600 || fail "the crossing never started with three"
  local AID BID
  AID=$(wid "$D/a.log"); BID=$(wid "$D/b.log")
  wait_log "$D/server.log" "\[trial\] lantern taken by #$BID" 300 || fail "Bravo never took the lantern"
  # Bravo carries a while, then its client dies.
  wait_log "$D/b.log" "\[trial\] status Running t=[0-9.]* party=3 carrier=Some($BID)" 300 || fail "Bravo did not carry"
  stop_client "$B" KILL
  wait_log "$D/server.log" "\[trial\] the bearer #$BID left: lantern dropped at" 300 || fail "the zone did not drop the lantern where Bravo was"
  wait_log "$D/c.log" "\[trial\] status Running .* carrier=None" 300 || fail "Charlie did not see the lantern drop"
  # Alpha, who was there first, takes it on, carries a while, then its client freezes.
  wait_log "$D/server.log" "\[trial\] lantern taken by #$AID" 300 || fail "Alpha never took the dropped lantern"
  wait_log "$D/a.log" "\[trial\] status Running t=[0-9.]* party=3 carrier=Some($AID)" 300 || fail "Alpha did not carry"
  freeze_client "$A"
  wait_log "$D/server.log" "\[trial\] the bearer #$AID left: lantern dropped at" 400 || fail "the zone did not drop Alpha's lantern"
  wait_log "$D/server.log" "\[trial\] lantern delivered by #$(wid "$D/c.log")" 900 || fail "Charlie did not finish the crossing"
  wait_log "$D/c.log" "\[trial\] reward " 300 || fail "Charlie was not paid"
  sleep 2
  stop_client "$CC"; stop_client "$A" KILL
  [ "$(grep -c "\[trial\] reward " "$D/c.log")" = 1 ] || fail "Charlie was paid more than once"
  nothing_happened "$D/c.log" || fail "Charlie noticed"
  for l in a b c; do no_errors "$D/$l.log" || fail "errors in $l"; done
  echo "   $(grep -o "the bearer #[0-9]* left: lantern dropped at ([0-9,]*)" "$D/server.log" | tr '\n' ' ')"
}

# (The server's test hook --trip: the first zone panics often enough to start over, the second so often that
# nobody simulates it any more.)
stage_broken-trial() {
  local Z=trial-l-77-5-0 A B C l n T try life
  for try in 1 2 3; do
    SIM="--trip=$Z:16:4 --trip=trial-p-*:7:5" start_server --allow-dev
    C=(--connect="$URL" --world="trbr$try" --zone=$Z --bot --trial-bot)
    gd --quit-after 40000 -- "${C[@]}" --fight --name=Alpha --invulnerable --hit-mul=20 --trial-open=p,k --profile="tbr-a$try" >"$D/a.log" 2>&1 &
    A=$!
    wait_log "$D/a.log" "zone welcome: zone=$Z" 300 || fail "Alpha did not get in"
    T=$(date +%s%N)
    gd --quit-after 40000 -- "${C[@]}" --name=Bravo --stay --go="$D/go" --console="waitfor go 60; die" --profile="tbr-b$try" >"$D/b.log" 2>&1 &
    B=$!
    wait_log "$D/server.log" "\[trial\] started: Gloam Crossing" 200 || fail "the crossing never started"
    wait_log "$D/b.log" "zone welcome: zone=$Z" 100 || fail "Bravo did not get in"
    # Just before it breaks, or Alpha has them on their feet again by then.
    sleep "$(awk -v ms="$((14600 - ($(date +%s%N) - T) / 1000000))" 'BEGIN { print (ms > 0 ? ms / 1000 : 0) }')"
    touch "$D/go"
    wait_log "$D/b.log" "\[combat\] downed" 50 || fail "Bravo is not down"
    for l in a b; do wait_log "$D/$l.log" "\[trial\] abandoned run $Z: back to the Trial Gate" 200 || fail "$l was not told that the trial is over"; done
    # (The zone counts its own steps: on a busy machine it breaks later, and Alpha was faster. Then all over again.)
    life=$(sed '/abandoned run/,$d' "$D/b.log" | grep -oE "\[combat\] (downed|revived by|died)" | tail -1)
    echo "   Bravo's last before it broke: $life"
    [ "$life" = "[combat] downed" ] && break
    [ "$try" -lt 3 ] || fail "Bravo was never down as it broke, in three tries"
    stop_client "$A"; stop_client "$B"
    kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
    rm "$D/go"
    for l in a b server; do mv "$D/$l.log" "$D/$l.try$try"; done
  done
  for l in a b; do wait_log "$D/$l.log" "zone welcome: zone=hub" 50 || fail "$l did not get back"; done
  wait_log "$D/a.log" "\[trial\] abandoned run trial-p-" 300 || fail "the second trial did not break, or nobody was told"
  wait_log "$D/a.log" "\[trial\] entered trial-k-" 200 || fail "Alpha could not open another trial"
  wait_log "$D/a.log" "\[trial\] reward " 900 || fail "the third trial did not come to its end"
  sleep 3
  stop_client "$A"; stop_client "$B"
  [ "$(grep -c "a zone can't be taken up where it was" "$D/server.log")" = 2 ] || fail "the zones did not break as they should"
  [ "$(grep -c "\[trial\] abandoned run" "$D/a.log")" = 2 ] || fail "Alpha was told more or less than once of each"
  [ "$(grep -c "\[trial\] abandoned run" "$D/b.log")" = 1 ] || fail "Bravo was told more or less than once"
  [ "$(grep -c "\[trial\] reward " "$D/a.log")" = 1 ] && ! grep -q "\[trial\] reward " "$D/b.log" || fail "paid for a trial that broke, or twice"
  grep -q "\[trial\] result trial-k-" "$D/a.log" || fail "paid for another trial than the last"
  for l in a b; do
    # The two welcomes to the trial have as many foes, and none is listed twice.
    n=$(grep -o "zone welcome: zone=$Z .* entities=[0-9]*" "$D/$l.log" | grep -o "[0-9]*$" | sort | uniq -c | awk '{ print $1 }')
    [ "$n" = 2 ] || fail "$l: not two welcomes with the same foes"
    ! grep "\[combat-status\]" "$D/$l.log" | awk '{ split("", seen); while (match($0, /[[ ]e[0-9]+:/)) { e = substr($0, RSTART + 1, RLENGTH - 1); if (e in seen) print "twice: " e; seen[e] = 1; $0 = substr($0, RSTART + RLENGTH) } }' | grep . || fail "$l saw a foe twice"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
  # Bravo stands at the gate, and lost nothing.
  grep "\[combat-status\]" "$D/b.log" | tail -1 | grep -q "life=Alive" || fail "Bravo is still down"
  ! grep -q "\[combat\] died" "$D/b.log" || fail "Bravo died of a trial that broke"
}

stage_trials-eight() {
  start_server
  local Z=trial-k-88-9-0 pids=() i
  local C=(--connect="$URL" --world=tr8 --zone=$Z --bot --fight --invulnerable --hit-mul=20 --trial-bot --trial-wait=8)
  for i in 1 2 3 4 5 6 7 8; do
    gd --quit-after 40000 -- "${C[@]}" --name="P$i" --profile="tr8-$i" >"$D/p$i.log" 2>&1 &
    pids+=($!)
    wait_log "$D/p$i.log" "zone welcome: zone=$Z" 300 || fail "P$i did not get in"
  done
  wait_log "$D/server.log" "\[trial\] started: Tethered Hall with 8 player(s)" 600 || fail "the hall never started with eight"
  wait_log "$D/server.log" "\[trial\] wave 1: 1 tether(s) of 4" 300 || fail "eight players did not get tethers of four"
  for i in 2 3 4 5 6 7 8; do
    wait_log "$D/p$i.log" "\[trial\] phase Running (heard)" 300 || fail "P$i never saw the start"
  done
  for i in 1 2 3 4 5 6 7 8; do
    wait_log "$D/p$i.log" "\[trial\] result trial-k-" 1200 || fail "P$i saw no result"
  done
  for i in "${pids[@]}"; do stop_client "$i"; done
  grep -q "party=8" <(grep "\[trial\] result" "$D/p1.log") || fail "the result did not count eight"
  for i in 1 2 3 4 5 6 7 8; do
    kills_consistent "$D/p$i.log" || fail "kill numbering in P$i"
    no_errors "$D/p$i.log" || fail "errors in P$i"
  done
  echo "   $(grep -o "result [^ ]* rank=[A-Za-z]* score=[0-9]* time=[0-9.]*" "$D/p1.log")"
}

# Old Fathom (docs/OLD_FATHOM.md). --giant-bot fights it by a player's own input, --giant-go goes down the Low Line,
# --giant-call calls it, --giant-wait=N rings the bell with so many there (game/giant_bot.rs). --giant-in=S: it comes S seconds after a
# call; --giant-hold=X: its hold is so much weaker.
giant_won() { # log times
  [ "$(grep -c "\[giant\] settled .*won=true .*paid=true" "$1")" = "${2:-1}" ] || { grep "\[giant\]" "$1" | grep -v status | tail -8; return 1; }
}

stage_giant-solo() {
  local L="$D/solo.log"
  gd --quit-after 70000 -- --solo --zone=riggers_rest --giant-bot --giant-go=1 --giant-call --giant-again --giant-in=2 --giant-hold=0.1 \
    --giant-level=66 --giant-coins=1000 --invulnerable --giant-fights=2 --profile=giant-solo >"$L" 2>&1
  grep -q "\[zone\] entered lowest_landing from riggers_rest" "$L" || fail "never came down"
  grep -q "\[giant\] called for 400 coins" "$L" || fail "the call was not paid"
  for p in Rising Hands Haul Over LetsGo; do grep -q "\[giant\] .* -> $p fight=" "$L" || fail "no $p"; done
  giant_won "$L" 2 || fail "not two fights won and paid"
  [ "$(grep -c "\[giant\] pays .*first_ever=true first_today=true" "$L")" = 1 ] || fail "the first win did not pay as the first"
  grep -q "\[giant\] pays .*Title, Thumbprint, DeepPockets" "$L" || fail "the first gifts are missing"
  grep -q "\[giant\] pays .*gifts=\[\] first_ever=false first_today=false" "$L" || fail "the second win of the day paid like the first"
  grep -q "\[zone\] entered riggers_rest from lowest_landing" "$L" || fail "did not get up again"
  no_errors "$L" || fail "errors"
}

stage_giant-clock() {
  local L="$D/far.log" N="$D/new.log" A B
  local C=(--solo --zone=hub --giant-every=120 --giant-in=2 --invulnerable) URL=none
  # (By the real clock: for a minute of every two it waits. We begin in the other one.)
  while [ $(($(date +%s) % 120)) -lt 62 ] || [ $(($(date +%s) % 120)) -gt 95 ]; do sleep 1; done
  gd --quit-after 90000 -- "${C[@]}" --giant-bot --giant-go=9999 --giant-go-when="$D/go" --giant-level=66 --giant-beaten --profile=giant-clk >"$L" 2>&1 &
  A=$!
  gd --quit-after 90000 -- "${C[@]}" --bot --route= --profile=giant-new >"$N" 2>&1 &
  B=$!
  wait_log "$L" "\[giant\] clock: slot [0-9]* In([0-9]*)" 150 || fail "no horn before it"
  wait_log "$L" "\[giant\] clock: slot [0-9]* Here([0-9]*)" 400 || fail "nobody said that it waits"
  ! grep -q "\[giant\] fight" "$L" || fail "it came though nobody was there"
  touch "$D/go"
  wait_log "$L" "\[giant\] fight [0-9]*: it comes, by the clock" 100 || fail "it did not come by the clock"
  wait_log "$L" "\[giant\] .* -> Hands " 200 || fail "it did not come up"
  stop_client "$A"; stop_client "$B"
  ! grep -q "\[giant\] clock:" "$N" || fail "a beginner was told"
  no_errors "$L" && no_errors "$N" || fail "errors"
}

stage_giant-coop() {
  SIM="--giant-in=100 --giant-hold=0.5" start_server
  local C=(--connect="$URL" --world=giant --giant-bot --giant-level=66 --invulnerable) A B X id
  gd --quit-after 90000 -- "${C[@]}" --zone=lowest_landing --name=Alpha --giant-coins=1000 --giant-beaten --giant-call --giant-wait=2 --profile=giant-a >"$D/a.log" 2>&1 &
  A=$!
  gd --quit-after 90000 -- "${C[@]}" --zone=hub --giant-beaten --name=Gamma --giant-go=1000 --giant-go-when="$D/go" --profile=giant-c >"$D/c.log" 2>&1 &
  X=$!
  wait_log "$D/a.log" "\[giant\] called for 400 coins" 300 || fail "Alpha did not call it"
  wait_log "$D/c.log" "\[giant\] notice Coming" 100 || fail "Gamma heard nothing of it in the hub"
  gd --quit-after 90000 -- "${C[@]}" --zone=lowest_landing --name=Bravo --giant-leave=25 --profile=giant-b >"$D/b.log" 2>&1 &
  B=$!
  wait_log "$D/server.log" "\[giant\] the bell: it comes now" 300 || fail "nobody rang"
  wait_log "$D/a.log" "\[giant\] .* -> Hands " 300 || fail "no fight"
  id=$(grep -oE "\-> Hands fight=[0-9]+" "$D/a.log" | grep -oE "[0-9]+$")
  touch "$D/go"
  wait_log "$D/c.log" "\[giant\] state Hands .*fight=$id" 300 || fail "Gamma does not find it as it stands"
  wait_log "$D/b.log" "bot: this game ends here" 400 || fail "Bravo is still there"
  wait "$B" 2>/dev/null
  gd --quit-after 90000 -- "${C[@]}" --zone=lowest_landing --name=Bravo --profile=giant-b >"$D/b2.log" 2>&1 &
  B=$!
  wait_log "$D/b2.log" "\[giant\] state [A-Za-z]* .*fight=$id" 300 || fail "Bravo is not back in the same fight"
  for l in a b2 c; do wait_log "$D/$l.log" "\[giant\] settled fight=$id won=true" 1500 || { grep "\[giant\] status" "$D/server.log" | tail -2; fail "$l: not won"; }; done
  sleep 2
  for p in "$A" "$B" "$X"; do stop_client "$p"; done
  for l in a b2 c; do giant_won "$D/$l.log" || fail "$l was not paid once"; no_errors "$D/$l.log" || fail "errors in $l"; done
  # Its hold never jumps, whoever comes and goes.
  grep -oE "\[giant\] status [A-Za-z]+ .*hold=[0-9]+%" "$D/server.log" | grep -oE "[0-9]+%" | tr -d % |
    awk '{ if (NR > 1 && $1 > last + 1) { print "its hold went from " last " to " $1; bad = 1 } last = $1 } END { exit bad }' || fail "its hold jumped"
  echo "   $(grep "\[giant\] settled" "$D/a.log" | cut -c1-150)"
}

stage_giant-fall() {
  SIM="--giant-in=2" start_server
  local C=(--connect="$URL" --world=gfall --zone=lowest_landing --giant-bot --giant-lie --max-hp=20 --notice-log) A B l
  gd --quit-after 60000 -- "${C[@]}" --name=Alpha --giant-coins=1000 --giant-beaten --giant-call --giant-again --profile=gfall-a >"$D/a.log" 2>&1 &
  A=$!
  gd --quit-after 60000 -- "${C[@]}" --name=Bravo --giant-coins=500 --profile=gfall-b >"$D/b.log" 2>&1 &
  B=$!
  for l in a b; do wait_log "$D/$l.log" "\[giant\] settled .*won=false" 900 || fail "$l: it never went"; done
  wait_count "$D/a.log" "\[giant\] called for 0 coins" 1 300 || fail "the next call was not free"
  stop_client "$A"; stop_client "$B"
  grep -qE "\[giant\] it goes: (nobody stands|the lamp is out)" "$D/server.log" || fail "it went for another reason"
  for l in a b; do
    grep -q "\[giant\] up again at the shrine" "$D/$l.log" || fail "$l never got up"
    grep -q "\[notice\]" "$D/$l.log" || fail "$l logs no notices: whether coins were lost would not be seen"
    # Two went out at most, one after the other: whoever is down is up again before the next status but one.
    [ "$(grep -c "\[giant\] up again" "$D/$l.log")" -ge "$(($(grep -c "\[combat\] \(downed\|died\)" "$D/$l.log") - 1))" ] || fail "$l stayed down"
  done
  ! grep -h "Dropped .* coins" "$D/a.log" "$D/b.log" || fail "a fall cost coins"
  for l in a b; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_giant-lost() {
  SIM="--giant-in=2 --giant-hold=0.1" start_server
  local L="$D/a.log" A was
  gd --quit-after 200000 -- --connect="$URL" --world=glost --zone=lowest_landing --name=Alpha --giant-bot --giant-call --giant-coins=1000 --giant-beaten --giant-level=66 \
    --giant-in=2 --giant-hold=0.1 --invulnerable --profile=glost-a >"$L" 2>&1 &
  A=$!
  wait_log "$L" "\[giant\] .* -> Haul " 900 || fail "no second part while online"
  sleep 1
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  wait_log "$L" "\[zone\] goes on here" 200 || fail "the zone did not go on"
  wait_log "$L" "\[giant\] settled .*won=true" 900 || fail "the fight never came to its end"
  sleep 2
  stop_client "$A"
  giant_won "$L" || fail "not paid once"
  [ "$(grep -c "\[giant\] .* -> Hands " "$L")" = 1 ] || fail "the fight began anew"
  was=$(grep -oE "\-> [A-Za-z]+ fight=[0-9]+" "$L" | grep -v "fight=0" | grep -oE "[0-9]+$" | sort -u | wc -l)
  [ "$was" = 1 ] || fail "$was fights instead of one"
  no_errors "$L" || fail "errors"
}

stage_giant-broken() {
  # (It breaks once and goes on; much later it breaks for good.)
  SIM="--giant-in=2 --trip=lowest_landing:25:1" start_server --allow-dev
  local C=(--connect="$URL" --world=gbroken --zone=lowest_landing --giant-bot --giant-level=66 --invulnerable) A B id
  gd --quit-after 90000 -- "${C[@]}" --name=Alpha --giant-call --giant-again --giant-coins=1000 --giant-beaten --profile=gbr-a >"$D/a.log" 2>&1 &
  A=$!
  gd --quit-after 90000 -- "${C[@]}" --name=Bravo --profile=gbr-b >"$D/b.log" 2>&1 &
  B=$!
  wait_log "$D/a.log" "\[giant\] .* -> Hands " 400 || fail "no fight"
  id=$(grep -oE "\-> Hands fight=[0-9]+" "$D/a.log" | grep -oE "[0-9]+$" | head -1)
  wait_log "$D/server.log" "a zone panicked" 300 || fail "the zone never broke"
  sleep 6
  grep "\[giant\] the landing: .* fight $id" "$D/server.log" | grep -vq Calm || fail "the fight did not go on"
  ! grep -q "Hands -> Calm" "$D/a.log" || fail "Alpha saw it end"
  stop_client "$A"; stop_client "$B"
  kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  mv "$D/server.log" "$D/server1.log"; for l in a b; do no_errors "$D/$l.log" || fail "errors in $l"; mv "$D/$l.log" "$D/$l.1"; done
  SIM="--giant-in=2 --trip=lowest_landing:25:4" start_server --allow-dev
  C[1]=--world=gbroken2
  gd --quit-after 90000 -- "${C[@]}" --name=Alpha --giant-call --giant-again --giant-coins=1000 --profile=gbr-a2 --giant-beaten >"$D/a.log" 2>&1 &
  A=$!
  gd --quit-after 90000 -- "${C[@]}" --name=Bravo --profile=gbr-b >"$D/b.log" 2>&1 &
  B=$!
  for l in a b; do wait_log "$D/$l.log" "The line went slack" 500 || fail "$l was not told"; done
  wait_log "$D/a.log" "\[giant\] called for 0 coins" 300 || fail "the next call was not free"
  wait_count "$D/a.log" "\[giant\] .* -> Hands " 2 300 || fail "it did not come again"
  stop_client "$A"; stop_client "$B"
  for l in a b; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_giant-crowd() {
  SIM="--giant-in=1" start_server
  local CROWD; crowd_bin
  "$CROWD" "$URL" 30 40 "$SERVER_PID" zone=lowest_landing >"$D/crowd.txt" 2>&1 || fail "crowd benchmark failed"
  sed 's/^/   /' "$D/crowd.txt"
  grep -q "failures 0" "$D/crowd.txt" || fail "some could not stay"
  grep -q "\[giant\] status Hands .*crew=[23][0-9]" "$D/server.log" || { grep "\[giant\]" "$D/server.log" | tail -4; fail "it did not fight thirty"; }
}

# ---- The Dead Mile (docs/LAMP_CART.md) ----
haul_pilot() { # level seed: the flags of a pilot on the road
  echo "--pilot=competent --pilot-level=$1 --pilot-seed=$2 --haul-quit"
}
haul_paid() { # log won
  [ "$(grep -c "\[haul\] settled won=$2 .*paid=true" "$1")" = 1 ] || { grep "\[haul\]" "$1" | grep -v "bites\|status" | tail -6; return 1; }
}
# The cart as the zone has it, twice a stage at least: never further on than she rolls.
haul_rolls() { # log
  grep -oE "\[haul\] status Rolls t=[0-9]+ x=[0-9]+" "$1" | tr '=' ' ' |
    awk '{ t = $5; x = $7; if (NR > 1 && t > lt && (x - lx) / (t - lt) > 80) { print "she went from " lx " to " x " in " t - lt " s"; bad = 1 } lt = t; lx = x } END { exit bad }'
}

stage_forge-list() {
  local L n v
  # (Once as it comes, once with the largest text and the UI at 150 %.)
  { printf 'video windowed 2\noption large_text\noption large_text\noption ui_scale\noption ui_scale\n'; cat "$ROOT/scripts/input/forge_list.txt"; } >"$D/150.txt"
  cp "$ROOT/scripts/input/forge_list.txt" "$D/100.txt"
  for v in 100 150; do
    L="$D/forge$v.log"
    gd --quit-after 6000 -- --solo --zone=hub --name=Ash --input-script="$D/$v.txt" --profile="forge$v" >"$L" 2>&1
    grep -q "\[input\] made 6" "$L" || fail "$v %: the script did not finish"
    [ "$(grep -oE "\[words\] [0-9]+,[0-9]+ [0-9]+ coins$" "$L" | sort -u | wc -l)" -eq 7 ] || fail "$v %: not six made"
    n=$(grep -oE "\[words\] [0-9]+,-?[0-9]+ Rampart Stone$" "$L" | sort -u)
    [ "$(grep -c . <<<"$n")" -eq 1 ] || fail "$v %: the row moved: $(paste -sd' ' <<<"$n")"
    no_errors "$L" || fail "$v %: errors"
  done
}

stage_lamp-cart-solo() {
  local L="$D/solo.log" R="$D/again.log"
  gd --quit-after 90000 -- --solo --zone=cinder_gate --haul-open=42 $(haul_pilot 32 1) --profile=haul-solo >"$L" 2>&1
  grep -q "\[haul\] opened haul-2a-20" "$L" || fail "Hob opened no road"
  haul_paid "$L" true || fail "did not come to Mile's End, or was not paid"
  grep -q "\[haul\] pays .*gift=Some(Lamp) first_today=true" "$L" || fail "the first journey did not pay as the first"
  haul_rolls "$L" || fail "the cart hopped"
  grep "\[haul\] note: " "$L" | head -1 | grep -q "Left knee first" || fail "no note of Hob's was read while pushing"
  [ -z "$(grep "\[haul\] note: " "$L" | sort | uniq -d)" ] || fail "a note came twice"
  no_errors "$L" || fail "errors"
  echo "   $(grep "\[haul\] settled" "$L")"
  # The same character, the same day: the end of another road pays little.
  gd --quit-after 40000 -- --solo --zone=cinder_gate --haul-open=7 --haul-stop=9 $(haul_pilot 32 2) --profile=haul-solo >"$R" 2>&1
  haul_paid "$R" true || fail "the second journey was not finished"
  grep -q "\[haul\] pays .*seals=1 gift=None first_today=false" "$R" || fail "the second one paid like the first"
}

stage_lamp-cart-coop() {
  SIM="--haul-stop=6" start_server
  local A B
  gd --quit-after 90000 -- --connect="$URL" --world=haul --zone=cinder_gate --name=Alpha --haul-open=81 --haul-wait=2 $(haul_pilot 32 1) --profile=haul-a >"$D/a.log" 2>&1 &
  A=$!
  gd --quit-after 90000 -- --connect="$URL" --world=haul --zone=hub --name=Bravo --haul-join=1 $(haul_pilot 32 2) --profile=haul-b >"$D/b.log" 2>&1 &
  B=$!
  wait "$A"; wait "$B"
  for l in a b; do haul_paid "$D/$l.log" true || fail "$l: not there, or not paid once"; no_errors "$D/$l.log" || fail "errors in $l"; done
  grep -q "\[haul\] bot: after" "$D/b.log" || fail "Bravo did not go after Alpha"
  grep -q "\[haul\] status .* party\|here=2" "$D/server.log" || fail "they were never there together"
  haul_rolls "$D/server.log" || fail "the cart hopped"
  echo "   $(grep "\[haul\] settled" "$D/a.log")"
}

stage_lamp-cart-late() {
  SIM="--haul-stop=3" start_server
  local A B x y
  gd --quit-after 90000 -- --connect="$URL" --world=haul --zone=haul-2a-20 --name=Alpha $(haul_pilot 32 1) --profile=haul-a >"$D/a.log" 2>&1 &
  A=$!
  wait_log "$D/server.log" "\[haul\] status Rolls t=[3-9][0-9]" 400 || fail "Alpha did not set out"
  gd --quit-after 90000 -- --connect="$URL" --world=haul --zone=hub --name=Bravo --haul-join $(haul_pilot 32 2) --profile=haul-b >"$D/b.log" 2>&1 &
  B=$!
  wait_log "$D/b.log" "\[haul\] set down at the cart" 200 || fail "Bravo was not set down at the cart"
  x=$(grep -oE "state Rolls x=[0-9]+" "$D/b.log" | head -1 | grep -oE "[0-9]+$")
  y=$(grep -oE "set down at the cart, at [0-9]+" "$D/b.log" | grep -oE "[0-9]+$")
  [ $((x - y)) -lt 90 ] && [ $((y - x)) -lt 90 ] || fail "the cart is at $x, Bravo at $y"
  wait_log "$D/server.log" "\[haul\] status .*here=2" 200 || fail "the zone does not count two"
  wait_log "$D/server.log" "\[haul\] .* done .*players=2" 600 || fail "two brought her no further"
  stop_client "$A"; stop_client "$B"
  haul_rolls "$D/server.log" || fail "the cart hopped"
  no_errors "$D/a.log" && no_errors "$D/b.log" || fail "errors"
}

stage_lamp-cart-can() {
  SIM="--haul-stop=3" start_server
  local A B
  gd --quit-after 90000 -- --connect="$URL" --world=haul --zone=haul-2a-20 --name=Alpha --haul-leave=8 --haul-leave-can $(haul_pilot 32 1) --profile=haul-a >"$D/a.log" 2>&1 &
  A=$!
  gd --quit-after 90000 -- --connect="$URL" --world=haul --zone=haul-2a-20 --name=Bravo $(haul_pilot 32 2) --profile=haul-b >"$D/b.log" 2>&1 &
  B=$!
  wait_log "$D/a.log" "this game ends here, can in hand: true" 900 || fail "Alpha never had a can in hand"
  wait_log "$D/server.log" "\[haul\] .* left: what they carried lies at" 100 || fail "the can went with them"
  grep "\[haul\] status" "$D/server.log" | tail -1 | grep -q "Rolls" || fail "it did not go on"
  wait_log "$D/server.log" "\[haul\] status Rolls .*here=1" 100 || fail "the zone still counts two"
  sleep 20
  grep "\[haul\] status" "$D/server.log" | tail -1 | grep -q "Rolls .*here=1" || fail "it did not go on with one"
  wait "$A" 2>/dev/null; stop_client "$B"
  no_errors "$D/b.log" || fail "errors"
}

stage_lamp-cart-left() {
  SIM="--haul-stop=3" start_server
  local P x y
  local C=(--connect="$URL" --world=haul --zone=haul-2a-20 --name=Alpha)
  gd --quit-after 90000 -- "${C[@]}" $(haul_pilot 32 1) --haul-leave=20 --profile=haul-a >"$D/a.log" 2>&1 &
  P=$!
  wait_log "$D/a.log" "bot: this game ends here" 300 || fail "Alpha is still there"
  wait "$P" 2>/dev/null
  x=$(grep -oE "status Rolls t=[0-9]+ x=[0-9]+" "$D/server.log" | tail -1 | grep -oE "[0-9]+$")
  sleep 15
  # (As a player would: their game starts at Hob's, and he knows the way back to her.)
  gd --quit-after 90000 -- --connect="$URL" --world=haul --zone=cinder_gate --name=Alpha --haul-back $(haul_pilot 32 1) --haul-leave=30 --profile=haul-a >"$D/b.log" 2>&1 &
  P=$!
  wait_log "$D/b.log" "\[haul\] state Rolls" 200 || fail "the journey did not wait"
  grep -qE "state Rolls .* present=[1-9]" "$D/b.log" || fail "the time before that is forgotten"
  y=$(grep -oE "state Rolls x=[0-9]+" "$D/b.log" | head -1 | grep -oE "[0-9]+$")
  [ "$y" -ge "$x" ] && [ $((y - x)) -lt 220 ] || fail "she stood at $x and is at $y"
  wait_log "$D/b.log" "bot: this game ends here" 300 || fail "Alpha is still there"
  wait "$P" 2>/dev/null
  sleep 95
  gd --quit-after 90000 -- "${C[@]}" --profile=haul-a >"$D/c.log" 2>&1 &
  P=$!
  wait_log "$D/c.log" "\[haul\] given up: back to Hob" 200 || fail "a journey given up is still to be had"
  wait_log "$D/c.log" "\[zone\] entered cinder_gate" 100 || fail "not back at Hob's"
  stop_client "$P"
  for l in a b c; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_lamp-cart-lost() {
  local L="$D/solo.log"
  gd --quit-after 40000 -- --solo --zone=haul-7-20 --haul-stop=6 --haul-idle --haul-quit --invulnerable --pilot --pilot-level=32 --profile=haul-lost >"$L" 2>&1
  for w in Good Low Out; do grep -q "\[haul\] the lamp is $w" "$L" || fail "the lamp was never $w"; done
  grep -q "\[haul\] status Rolls .*v=-9 .*cold=[1-9]" "$L" || fail "she was not dragged back"
  haul_paid "$L" false || fail "not lost, or not paid by the way"
  grep -q "\[haul\] pays .*loot=0 seals=0 gift=None first_today=false" "$L" || fail "a lost journey paid too much"
  no_errors "$L" || fail "errors"
}

stage_lamp-cart-8() {
  SIM="--haul-stop=6" start_server
  local P=() i
  for i in 1 2 3 4 5 6 7 8; do
    gd --quit-after 90000 -- --connect="$URL" --world=haul --zone=haul-2a-20 --name="P$i" --pilot-wait=8 $(haul_pilot 32 "$i") --profile="haul-$i" >"$D/p$i.log" 2>&1 &
    P+=($!)
  done
  for i in "${P[@]}"; do wait "$i"; done
  for i in 1 2 3 4 5 6 7 8; do haul_paid "$D/p$i.log" true || fail "P$i: not there, or not paid once"; no_errors "$D/p$i.log" || fail "errors in P$i"; done
  grep -q "\[haul\] status .*here=8" "$D/server.log" || fail "never eight at once"
  haul_rolls "$D/server.log" || fail "the cart hopped"
  echo "   $(grep "\[haul\] settled" "$D/p1.log")"
}

stage_trials-input() {
  local K="$D/kb.log" R="$D/again.log" P="$D/pad.log"
  local AT=(--zone=hub --quest-at=54,19)
  gd --quit-after 12000 -- --input-script="$ROOT/scripts/input/trials.txt" --name=Ash "${AT[@]}" --trial-seals=60 --profile=tin >"$K" 2>&1
  grep -q "\[input\] end" "$K" || fail "keyboard: the script did not finish"
  grep -q "\[sounding\] menu 'The Trial Gate - Lantern Trials'" "$K" || fail "keyboard: Up at the gate opened no board"
  grep -q "\[trial\] bought badge/seal for 20 seals" "$K" || fail "keyboard: nothing bought in the shop"
  grep -q "\[wardrobe\] style Badge = 20" "$K" || fail "keyboard: the bought badge could not be worn"
  grep -q "dressing room closed: look kept" "$K" || fail "keyboard: the look was not kept"
  grep -q "\[trial\] opened trial-l-" "$K" || fail "keyboard: the board did not open the trial"
  grep -q "\[trial\] bell rung by me" "$K" || fail "keyboard: the bell did not begin the run"
  grep -q "\[trial\] leaving" "$K" || fail "keyboard: Leave at the bell did nothing"
  grep -q "\[ui\] help opened" "$K" && grep -q "\[ui\] help topic" "$K" && grep -q "\[ui\] help closed" "$K" || fail "keyboard: Help or its topics"
  [ "$(grep -c "\[ui\] pause menu opened" "$K")" -eq 1 ] || fail "keyboard: one Esc opened the pause menu twice (dressing room's Esc)"
  [ "$(grep -c "\[hint\] trials" "$K")" -eq 1 ] || fail "keyboard: the trials hint card did not show exactly once"
  grep "\[ui-check\]" "$K" | grep -qv " 0 issue" && fail "keyboard: layout issues: $(grep "\[ui-check\]" "$K" | grep -v " 0 issue" | head -3)"
  # A restart on the same profile: seals kept, no hint card shown again.
  gd --quit-after 6000 -- --input-script="$ROOT/scripts/input/trials_again.txt" "${AT[@]}" --profile=tin >"$R" 2>&1
  grep -q "\[input\] end" "$R" || fail "restart: the script did not finish"
  grep -q "\[trial\] board: seals=40 " "$R" || fail "restart: the seals were not saved"
  sed '/\[input\] after-slash/q' "$R" | grep -q "\[trial\] board:" && fail "Up with Attack held (an up-slash) opened the board"
  ! grep -q "\[hint\]" "$R" || fail "restart: a hint card showed again: $(grep "\[hint\]" "$R" | head -2)"
  # Gamepad only.
  gd --quit-after 12000 -- --input-script="$ROOT/scripts/input/trials_pad.txt" --name=Ash "${AT[@]}" --trial-seals=60 --profile=tin-pad >"$P" 2>&1
  grep -q "\[input\] end" "$P" || fail "pad: the script did not finish"
  for w in "bought badge/seal" "opened trial-l-" "bell rung by me" "leaving"; do
    grep -q "\[trial\] $w" "$P" || fail "pad: no '$w'"
  done
  grep -q "\[ui\] help opened" "$P" && grep -q "\[ui\] help topic" "$P" || fail "pad: Help or its topics"
  grep "\[ui-check\]" "$P" | grep -qv " 0 issue" && fail "pad: layout issues"
  for l in "$K" "$R" "$P"; do no_errors "$l" || fail "errors in $(basename "$l")"; done
  return 0
}

# The account's glints / a character's coins in profile $1's save.
glints_of() { jq -r '.account.challenges.glints' "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$1.account.json"; }
coins_of() { jq -r '.character.coins' "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$1/$2.json"; }

# Whether step $2 of a deed (<id>/<n>) is marked in profile $1's account, once.
deed_marked() { jq -e --arg m "deed/$2" '.account.milestones | map(select(. == $m)) | length == 1' "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$1.account.json" >/dev/null; }

# A character's coins in profile $1's save.
purse_of() { jq -r '.character.coins' "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$1/$2.json"; }

stage_deeds() {
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg" L N
  local RUN=(--solo --bot --fight --zone=rootwound --enemies=shellgrub --seed=7 --respawn=6 --hit-mul=9 --invulnerable)
  L="$D/ada.log"
  gd --quit-after 200000 -- "${RUN[@]}" --go="$D/go" --console="waitfor go 400; wait 1; quit" --name=Ada --profile=deeds >"$L" 2>&1 &
  wait_log "$L" "\\[deed\\] done clean_room/1" 300 || fail "ten foes in a row unhurt were no deed"
  # (It is said once the one before it has been read.)
  wait_log "$L" "\\[deed\\] told: Deed: A Clean Room" 100
  touch "$D/go"
  wait "$!"
  grep -q "\[deed\] count jack/thornblade 1" "$L" || fail "a kill with the blade did not count"
  [ "$(grep -c "\[deed\] done clean_room/1 coins=40 begun=true" "$L")" -eq 1 ] || fail "ten in a row unhurt were not done once"
  grep -q "\[deed\] told: Deed: A Clean Room (1 of 2). 40 coins" "$L" || fail "nothing was said"
  deed_marked deeds clean_room/1 || fail "the marker is not in the account"
  [ "$(jq '.account.deeds.clean_room' "$UD/characters_deeds.account.json")" -ge 10 ] || fail "the counter is not in the account"
  # The same again: it goes on, and nothing that was done is done again.
  L="$D/again.log"
  gd --quit-after 9000 -- "${RUN[@]}" --console="wait 3; deed return_to_sender 1; wait 2; quit" --profile=deeds >"$L" 2>&1
  grep -q "\[deed\] session: .* nothing new" "$L" || fail "restart: something was credited: $(grep "\[deed\] done" "$L" | head -3)"
  ! grep -q "\[deed\] done clean_room/1" "$L" || fail "restart: done twice"
  grep -q "\[deed\] done return_to_sender/1 coins=20 begun=true" "$L" || fail "restart: a new one was not done"
  # A second character has the same deeds and is paid for none of them.
  echo '{"version": 5, "character": {"name": "Bea", "coins": 5, "equipment": {"Weapon": {"def": 101}}}}' >"$UD/characters_deeds/bea.json"
  printf bea >"$UD/characters_deeds/last.txt"
  L="$D/bea.log"
  gd --quit-after 400 -- --solo --zone=hub --profile=deeds >"$L" 2>&1
  grep -q "Session started (solo) as Bea" "$L" || fail "the second character did not play"
  ! grep -q "\[deed\] done" "$L" || fail "the second character was paid: $(grep "\[deed\] done" "$L" | head -3)"
  [ "$(purse_of deeds bea)" -eq 5 ] || fail "the second character has $(purse_of deeds bea) coins"
  # An account of a newer version is never written, so nothing counts there.
  gd --quit-after 200 -- --solo --zone=hub --name=Cleo --profile=deedn >"$D/new0.log" 2>&1
  rm -f "$UD/characters_deedn.account.json.bak"
  echo '{"version": 99, "account": {}}' >"$UD/characters_deedn.account.json"
  N="$D/new.log"
  gd --quit-after 200000 -- "${RUN[@]}" --go="$D/went" --console="waitfor go 400; wait 1; quit" --profile=deedn >"$N" 2>&1 &
  for _ in $(seq 600); do [ "$(grep -c "\\[combat\\] kill e=" "$N")" -ge 11 ] && break; sleep 0.3; done
  touch "$D/went"
  wait "$!"
  [ "$(grep -c "\[combat\] kill e=" "$N")" -ge 10 ] || fail "newer account: the bot fought nobody"
  ! grep -q "\[deed\] \(count\|done\)" "$N" || fail "newer account: counted all the same"
  for L in ada again bea new0 new; do no_errors "$D/$L.log" || fail "errors in $L"; done
}

stage_deeds-old-save() {
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg" F="$ROOT/crates/client/tests/fixtures/saves/0907971" L A before paid
  A="$UD/characters_deedo.account.json"
  mkdir -p "$UD/characters_deedo" "$UD/world_progress"
  cp "$F/character.json" "$UD/characters_deedo/golden-hand.json"
  cp "$F/account.json" "$A"
  cp "$F/world.json" "$UD/world_progress/characters_deedo_golden-hand.json"
  before=$(purse_of deedo golden-hand)
  L="$D/first.log"
  gd --quit-after 600 -- --solo --zone=hub --profile=deedo >"$L" 2>&1
  grep -q "Session started (solo) as Golden Hand" "$L" || fail "the old save did not load"
  [ "$(grep -c "\[deed\] told:" "$L")" -eq 1 ] || fail "not one line: $(grep "\[deed\] told:" "$L")"
  grep -qE "\[deed\] told: [0-9]+ deeds were yours in part already \(\+[0-9]+ coins\)\. See Deeds\." "$L" || fail "the line is another: $(grep "\[deed\] told:" "$L")"
  ! grep -q "begun=true" "$L" || fail "something was done in play by standing there"
  paid=$(grep "\[deed\] done" "$L" | grep -oE "coins=[0-9]+" | cut -d= -f2 | paste -sd+ | bc)
  grep -q "(+$paid coins)" "$L" || fail "said another sum than was paid ($paid)"
  # (Compendium milestones may pay in the same start: at least.)
  [ "$(purse_of deedo golden-hand)" -ge $((before + paid)) ] || fail "the coins are not in the purse"
  local after
  after=$(purse_of deedo golden-hand)
  gd --quit-after 600 -- --solo --zone=hub --profile=deedo >"$D/second.log" 2>&1
  ! grep -q "\[deed\] \(done\|told\)" "$D/second.log" || fail "credited again at the next start"
  [ "$(purse_of deedo golden-hand)" -eq "$after" ] || fail "coins changed at the next start"
  # What 0.2.0 leaves of the account: no counters, none of the new dyes, titles and looks.
  jq '.account.deeds = null | del(.account.deeds) | .account.dyes = [] | .account.titles = ["newcomer"] | .account.cosmetics -= ["badge/strung"]' "$A" >"$D/old.json"
  cp "$D/old.json" "$A"
  gd --quit-after 600 -- --solo --zone=hub --profile=deedo >"$D/third.log" 2>&1
  ! grep -q "\[deed\] \(done\|told\)" "$D/third.log" || fail "after an older game: credited again"
  [ "$(purse_of deedo golden-hand)" -eq "$after" ] || fail "after an older game: coins changed"
  for L in first second third; do no_errors "$D/$L.log" || fail "errors in $L"; done
  echo "   $(grep "\[deed\] told:" "$D/first.log")"
}

stage_deeds-coop() {
  start_server --allow-dev
  local ALL=(--connect="$URL" --world=deeds) UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg" F="$ROOT/crates/client/tests/fixtures/saves/0907971"
  # Ada comes with an old save, which is news to nobody.
  mkdir -p "$UD/characters_deedc-a"
  cp "$F/character.json" "$UD/characters_deedc-a/golden-hand.json"
  cp "$F/account.json" "$UD/characters_deedc-a.account.json"
  gd --quit-after 200000 -- "${ALL[@]}" --zone=mossgate_walk --name=Bea --go="$D/done" --console="waitfor go 400; wait 1; quit" --profile=deedc-b >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/b.log" "zone welcome" 200 || fail "Bea did not get in"
  # Something small, something big, then more big ones than anybody wants to read.
  gd --quit-after 200000 -- "${ALL[@]}" --zone=hub --go="$D/done" --profile=deedc-a \
    --console="wait 4; deed remorse 1; wait 3; deed jack 14; wait 3; deed got_you 30; deed not_a_scratch 1; deed nothing_to_see_by 1; deed matching 4; waitfor go 400; quit" >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "\[deed\] done matching/1 " 400 || fail "Ada's deeds were not done"
  wait_log "$D/b.log" "\[deed\] friend: Golden Hand: Jack of All Blades$" 100 || fail "Bea did not hear of the big one in another zone"
  wait_log "$D/a.log" "\[deed\] told: .* more steps done" 200 || fail "Ada's own were not folded"
  touch "$D/done"
  wait "$A" "$B"
  grep -qiE "\[deed\] told: .*yours (in part )?already" "$D/a.log" || fail "the old save was not credited: this proves nothing"
  [ "$(grep -c "\[deed\] friend:" "$D/b.log")" -eq 3 ] || fail "Bea read $(grep -c "\[deed\] friend:" "$D/b.log") lines, not 3"
  ! grep -q "\[deed\] friend: .*Remorse" "$D/b.log" || fail "Bea heard of a small one"
  ! grep -q "is no news" "$D/b.log" || fail "a small one was sent"
  for l in a b; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_deeds-input() {
  local K="$D/kb.log" P="$D/pad.log" R="$D/again.log" l
  local GO=(--zone=hub --name=Ash --console="deed not_there 60; deed worn_soles 4900; deed fair_swap 1")
  gd --quit-after 12000 -- --input-script="$ROOT/scripts/input/deeds.txt" "${GO[@]}" --speech-log --profile=dki >"$K" 2>&1
  gd --quit-after 12000 -- --input-script="$ROOT/scripts/input/deeds_pad.txt" "${GO[@]}" --profile=dki-pad >"$P" 2>&1
  for l in "$K" "$P"; do
    grep -q "\[input\] end" "$l" || fail "$(basename "$l"): the script did not finish"
    grep -q "\[ui\] station opened: Deeds" "$l" || fail "$(basename "$l"): the menu's button did not open the page"
    grep -q "\[deed\] tracking Some(" "$l" || fail "$(basename "$l"): nothing was tracked"
    grep -q "\[deed\] tracker: Deed: " "$l" || fail "$(basename "$l"): no line on the HUD"
    ! grep "\[ui-check\]" "$l" | grep -qv " 0 issue" || fail "layout issues: $(grep "\[ui-check\]" "$l" | grep -v " 0 issue" | head -3)"
    no_errors "$l" || fail "errors in $(basename "$l")"
  done
  grep -q "\[deed\] tracking None" "$K" || fail "keys: Confirm again did not let it go"
  grep -qE "\[speech\] focus .*, [0-9]+ of [0-9]+" "$K" || fail "read aloud: a deed is said without how far it is"
  # It is still in sight after a restart.
  gd --quit-after 600 -- --solo --zone=hub --profile=dki >"$R" 2>&1
  grep -q "\[deed\] tracker: Deed: " "$R" || fail "restart: the tracked deed is gone"
  no_errors "$R" || fail "errors after the restart"
}

stage_reward-no-kill() {
  local L="$D/reward.log" F="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_rnk.account.json"
  gd --quit-after 9000 -- --solo --rare=off --elite-seed=0 --exec="$ROOT/scripts/input/reward_no_kill.txt" --profile=rnk >"$L" 2>&1
  grep -q "\[event\] reward coins=.* loot=[1-9]" "$L" || fail "the vigil paid no loot"
  grep "\[combat-status\]" "$L" | tail -1 | grep -qE "e5000:([0-9]+)/\1:" || fail "the foe beside us does not stand there unhurt"
  ! grep -q "blows and spoils" "$L" || fail "the feed enters a foe as beaten"
  [ "$(jq '.account.compendium.kills // {} | length' "$F")" = 0 ] || fail "counted as beaten: $(jq -c .account.compendium.kills "$F")"
  no_errors "$L" || fail "errors in the run"
}

stage_bestiary() {
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg" L="$D/first.log" R="$D/again.log" A="$D/older.log" F
  local RUN=(--solo --bot --fight --zone=rootwound --enemies=shellgrub --rare=off --elite-seed=0 --seed=7 --respawn=6 --hit-mul=9 --invulnerable --profile=bst)
  gd --quit-after 2400 -- "${RUN[@]}" >"$L" 2>&1
  [ "$(grep -c "\[bestiary\] Bestiary: a page for Shellgrub" "$L")" -eq 1 ] || fail "seeing it was not told once"
  [ "$(grep -c "\[bestiary\] Bestiary: Shellgrub's blows and spoils" "$L")" -eq 1 ] || fail "the first win was not told once"
  F="$UD/characters_bst.account.json"
  [ "$(jq '.account.compendium.kills.shellgrub' "$F")" -ge 1 ] || fail "no win in the account"
  # Everybody of the Ruins beaten, and the file as a game leaves it that knows nothing of the book.
  jq '.account.compendium.kills += {gloam_moth: 2, bloomspitter: 2, stonehorn: 2, driplurk: 2}
      | .account.compendium.minis += {tollbar: 1, tangle: 1, clapper: 1, siphon: 1, eavesdrop: 1}
      | .account.compendium.rares += {cutpurse: 1, mosswink: 1, crumbcaller: 1}
      | del(.account.compendium.foes_met, .account.compendium.others)' "$F" >"$D/f.json" && cp "$D/f.json" "$F"
  gd --quit-after 900 -- "${RUN[@]}" >"$R" 2>&1
  ! grep -q "\[bestiary\] Bestiary: a page for Shellgrub\|Shellgrub's blows" "$R" || fail "after a restart it was told again"
  [ "$(grep -c "milestone reached: Bestiary, Mossy Ruins: Title: Reader of Moss" "$R")" -eq 1 ] || fail "a whole region did not pay once"
  jq '.account.titles -= ["moss_reader"]' "$F" >"$D/f.json" && cp "$D/f.json" "$F"
  gd --quit-after 600 -- "${RUN[@]}" >"$A" 2>&1
  ! grep -q "milestone reached: Bestiary" "$A" || fail "the region paid twice"
  jq -e '.account.titles | index("moss_reader")' "$F" >/dev/null || fail "the title an older game threw out is not back"
  for F in "$L" "$R" "$A"; do no_errors "$F" || fail "errors in $(basename "$F")"; done
}

stage_bestiary-input() {
  local K="$D/keys.log" P="$D/pad.log" M="$D/mouse.log" l
  local GO=(--zone=hub --name=Ash --console="unlock compendium; unlock map")
  gd --quit-after 12000 -- --input-script="$ROOT/scripts/input/bestiary.txt" "${GO[@]}" --speech-log --profile=bsi-k >"$K" 2>&1 &
  local A=$!
  gd --quit-after 12000 -- --input-script="$ROOT/scripts/input/bestiary_pad.txt" "${GO[@]}" --profile=bsi-p >"$P" 2>&1 &
  local B=$!
  gd --quit-after 12000 -- --input-script="$ROOT/scripts/input/bestiary_mouse.txt" "${GO[@]}" --profile=bsi-m >"$M" 2>&1
  wait "$A" "$B" || true
  for l in "$K" "$P" "$M"; do
    grep -q "\[input\] end" "$l" || fail "$(basename "$l"): the script did not finish"
    grep -q "\[ui\] station opened: Compendium" "$l" || fail "$(basename "$l"): the menu's button did not open the page"
    # A page was open, and the button under the stage changed what is on it.
    [ "$(grep -oE "\[bestiary\] on stage: [a-z_]+ (Walk|Blow)[^ ]*" "$l" | sort -u | wc -l)" -ge 1 ] || fail "$(basename "$l"): no other move came on the stage"
    grep -q "\[ui\] station closed: Compendium" "$l" || fail "$(basename "$l"): no way back out"
    ! grep "nothing visible shows that text" "$l" || fail "$(basename "$l"): a click had nothing to land on"
    ! grep "\[ui-check\]" "$l" | grep -qv " 0 issue" || fail "layout issues: $(grep "\[ui-check\]" "$l" | grep -v " 0 issue" | head -3)"
    no_errors "$l" || fail "errors in $(basename "$l")"
  done
  grep -q "\[input\] focus: .*Region: Mossy Ruins" "$K" || fail "keys: the region's button did not turn or lost the focus"
  grep -qE "\[speech\].*Shellgrub.*beaten" "$K" || fail "read aloud: a row is said without how well it is known"
  grep -qE "\[speech\].*next move" "$K" || fail "read aloud: the button under the stage doesn't say what it does"
}

stage_challenges-solo() {
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg" L
  local RUN=(--solo --bot --fight --zone=rootwound --enemies=shellgrub --seed=7 --respawn=12 --hit-mul=3 --invulnerable --challenge-day=20812)
  local SET=--challenge-set=kind/shellgrub:2,style/thornblade:400,craft/hearthcraft:2
  gd --quit-after 3600 -- "${RUN[@]}" "$SET" --name=Ada --profile=chs >"$D/ada.log" 2>&1
  L="$D/ada.log"
  grep -q "\[challenge\] rolled day=20812 \[kind/shellgrub:2, style/thornblade:400, craft/hearthcraft:2\]" "$L" || fail "the forced set was not there"
  [ "$(grep -c "\[challenge\] done daily 20812/0 " "$L")" -eq 1 ] || fail "the bot did not finish the first daily once"
  [ "$(grep -c "\[challenge\] paid daily 20812/0 glints=10 .* friends=false .*purse=10$" "$L")" -eq 1 ] || fail "not paid exactly once"
  [ "$(grep -c "\[challenge\] paid" "$L")" -eq 1 ] || fail "something else was paid"
  local n
  n=$(grep -oE "step daily 20812/1 style/thornblade [0-9]+" "$L" | tail -1 | grep -oE "[0-9]+$")
  [ "${n:-0}" -ge 3 ] || fail "kills with the blade were not counted (${n:-0})"
  [ "$(glints_of chs)" = 10 ] || fail "the glints were not saved"
  # The same character again: it goes on where it was, nothing is paid twice.
  gd --quit-after 2400 -- "${RUN[@]}" "$SET" --profile=chs >"$D/again.log" 2>&1
  L="$D/again.log"
  grep -q "\[challenge\] session: day 20812 glints 10 owed 0 " "$L" || fail "restart: $(grep "\[challenge\] session" "$L")"
  ! grep -q "\[challenge\] \(rolled\|paid\|done daily 20812/0\)" "$L" || fail "restart: rolled, paid or finished again"
  grep -q "\[challenge\] step daily 20812/1 style/thornblade $((n + 1))/400" "$L" || fail "restart: progress did not go on from $n"
  # A second character of the account: its own progress, but the slot has paid.
  echo '{"version": 5, "character": {"name": "Bea", "equipment": {"Weapon": {"def": 101}}}}' >"$UD/characters_chs/bea.json"
  printf bea >"$UD/characters_chs/last.txt"
  gd --quit-after 3600 -- "${RUN[@]}" "$SET" --profile=chs >"$D/bea.log" 2>&1
  L="$D/bea.log"
  grep -q "Session started (solo) as Bea" "$L" || fail "the second character did not play"
  grep -q "\[challenge\] step daily 20812/0 kind/shellgrub 1/2" "$L" || fail "the second character has no progress of its own"
  grep -q "\[challenge\] refused daily 20812/0: paid to Ada" "$L" || fail "the second character was not refused"
  ! grep -q "\[challenge\] paid" "$L" || fail "the slot paid twice on one account"
  [ "$(glints_of chs)" = 10 ] || fail "glints changed: $(glints_of chs)"
  # An account file of a newer version (it is never written): the challenge waits, however often
  # one restarts, and pays once when the account can be written again.
  gd --quit-after 200 -- --solo --zone=hub --name=Cleo --challenge-day=20812 --profile=chn >"$D/new0.log" 2>&1
  local A="$UD/characters_chn.account.json"
  mv "$A" "$D/good.json"
  rm -f "$A.bak"
  echo '{"version": 99, "account": {}}' >"$A"
  gd --quit-after 3600 -- "${RUN[@]}" "$SET" --profile=chn >"$D/new1.log" 2>&1
  gd --quit-after 200 -- --solo --zone=hub --challenge-day=20812 --profile=chn >"$D/new2.log" 2>&1
  grep -q "\[challenge\] held daily 20812/0" "$D/new1.log" || fail "readonly account: not held"
  grep -q "\[challenge\] session: .* owed 1 readonly true" "$D/new2.log" || fail "readonly account: not remembered as owed"
  ! grep -q "\[challenge\] paid" "$D/new1.log" "$D/new2.log" || fail "readonly account: paid (a restart would pay again)"
  local before
  before=$(coins_of chn cleo)
  cp "$D/good.json" "$A"
  gd --quit-after 200 -- --solo --zone=hub --challenge-day=20812 --profile=chn >"$D/new3.log" 2>&1
  gd --quit-after 200 -- --solo --zone=hub --challenge-day=20812 --profile=chn >"$D/new4.log" 2>&1
  [ "$(cat "$D/new3.log" "$D/new4.log" | grep -c "\[challenge\] paid daily 20812/0 .*owed=true")" -eq 1 ] || fail "what was owed was not paid exactly once"
  [ "$(glints_of chn)" = 10 ] && [ "$(coins_of chn cleo)" -gt "$before" ] || fail "the owed pay is not in the saves"
  # An account file that can't be written (its temporary file is in the way): held, and paid at the
  # next start.
  mkdir -p "$UD/characters_chw.account.json.tmp"
  gd --quit-after 3600 -- "${RUN[@]}" "$SET" --name=Dot --profile=chw >"$D/full1.log" 2>&1
  grep -q "\[challenge\] held daily 20812/0: the account was not saved" "$D/full1.log" || fail "account not written: not held"
  ! grep -q "\[challenge\] paid" "$D/full1.log" || fail "account not written: paid all the same"
  rmdir "$UD/characters_chw.account.json.tmp"
  gd --quit-after 200 -- --solo --zone=hub --challenge-day=20812 --profile=chw >"$D/full2.log" 2>&1
  [ "$(grep -c "\[challenge\] paid daily 20812/0 .*owed=true" "$D/full2.log")" -eq 1 ] || fail "account not written: not paid at the next start"
  # Foes are numbered anew in every zone: one that was wounded elsewhere a moment ago makes nobody
  # an own kill here. (The console's `kill` marks none; party kills still count.)
  L="$D/numbers.log"
  gd --quit-after 1500 -- --solo --zone=rootwound --enemies=slagworm --seed=7 --bot --fight --hit-mul=0.2 --invulnerable --challenge-day=20812 \
    --challenge-set=unhurt:9,kind/slagworm:50 --console="wait 12; tp mossgate_walk; wait 0.3; kill all; wait 1" --profile=chz >"$L" 2>&1
  local w
  w=$(sed '/entered mossgate_walk/q' "$L" | grep -oE "\[combat\] hit e=[0-9]+" | tail -1 | grep -oE "[0-9]+$")
  [ -n "$w" ] && sed -n '/entered mossgate_walk/,$p' "$L" | grep -q "\[combat\] kill e=$w " || fail "numbers: no foe with the number of the wounded one fell"
  grep -q "step daily 20812/1 kind/slagworm" "$L" || fail "numbers: the kills did not count for the party"
  ! grep -q "step daily 20812/0 unhurt" "$L" || fail "numbers: a foe hit in another zone made an own kill"
  # Thorns: a foe felled by them alone is an own kill; its fire goes on burning, which is being hurt
  # and starts the run over.
  L="$D/thorns.log"
  gd --quit-after 2400 -- --solo --zone=rootwound --enemies=slagworm --seed=7 --respawn=4 --hit-mul=99 --challenge-day=20812 \
    --challenge-set=unhurt:9 --console="level 50; kit 50; relic thornbark_husk; goto 420 368" --profile=chu >"$L" 2>&1
  grep -q "\[ability\] thorns e=" "$L" || fail "thorns: nothing pricked itself"
  grep -q "\[challenge\] step daily 20812/0 unhurt 1/9" "$L" || fail "a foe felled by thorns alone is no own kill"
  grep "\[challenge\] run over daily 20812/0 at\|\[effect\] me dot" "$L" | grep -A1 "me dot" | grep -q "run over" || fail "burning did not start the run over"
  for L in ada again bea new0 new1 new2 new3 new4 full1 full2 numbers thorns; do no_errors "$D/$L.log" || fail "errors in $L"; done
  echo "   blade kills: $n, then on; Bea refused; owed pay came once"
}

stage_challenges-rollover() {
  # Every zone known, so that the next day has a set of its own; 25 s in, the day turns.
  local L="$D/roll.log"
  gd --quit-after 9000 -- --solo --bot --fight --zone=rootwound --enemies=shellgrub --respawn=8 --hit-mul=3 --seed=7 --invulnerable --console="unlock map" \
    --challenge-day=20812 --challenge-turn=25 --challenge-set=kind/shellgrub:12,craft/hearthcraft:2,craft/stillwork:2 --profile=chr >"$L" 2>&1
  grep -q "\[challenge\] rolled day=20812 " "$L" || fail "no set on the first day"
  local day2
  day2=$(sed -n '/\[challenge\] rolled day=20813 /,$p' "$L")
  [ -n "$day2" ] || fail "the day did not turn"
  local begun
  begun=$(grep "\[challenge\] still open: daily" <<<"$day2")
  grep -qE "daily 20812/0 [0-9]+/12 " <<<"$begun" || fail "the begun daily did not stay: $begun"
  [ "$(wc -l <<<"$begun")" -eq 1 ] || fail "untouched dailies stayed: $begun"
  grep -q "\[challenge\] rolled day=20813 \[..*, ..*, ..*\] week=2973 \[..*, ..*, ..*\]" <<<"$day2" || fail "the new day has no three of its own"
  ! grep -q "\[challenge\] paid daily 20812/0" <<<"$(sed '/\[challenge\] rolled day=20813 /q' "$L")" || fail "it was done before the day turned: this proves nothing"
  [ "$(grep -c "\[challenge\] paid daily 20812/0 " <<<"$day2")" -eq 1 ] || fail "the begun daily was not finished and paid for its own day"
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  jq -e '.account.challenges.daily | any(.when == 20812 and .index == 0)' "$UD/characters_chr.account.json" >/dev/null || fail "the ledger has no entry for its day"
  no_errors "$L" || fail "errors in the run"
  echo "   $(head -1 <<<"$begun" | sed 's/.*still open/still open/')"
}

stage_challenges-coop() {
  SIM="--enemies=shellgrub --respawn=6" start_server --allow-dev
  # Ada fights; Bea stands by, out of harm's way, and hits nothing.
  # (Bea brings the fallen back.)
  local ALL=(--connect="$URL" --world=chal --zone=rootwound --bot --invulnerable --enemies=shellgrub --respawn=6 --challenge-day=20812
    --challenge-set=kind/shellgrub:2,style/thornblade:3,ability:50)
  gd --quit-after 200000 -- "${ALL[@]}" --name=Bea --route= --go="$D/go" --console="waitfor go 400; quit" --profile=chc-b >"$D/b.log" 2>&1 &
  local B=$!
  for _ in $(seq 100); do grep -q "zone welcome" "$D/b.log" && break; sleep 0.2; done
  gd --quit-after 200000 -- "${ALL[@]}" --name=Ada --stay --fight --hit-mul=9 --wait-for-party=2 --go="$D/go" --console="waitfor go 400; quit" --profile=chc-a >"$D/a.log" 2>&1 &
  local A=$!
  for l in a b; do
    wait_log "$D/$l.log" "\[challenge\] paid daily 20812/0 " 450 || fail "$(apart "$l: the party's kills were not paid" "$D/a.log=Ada" "$D/b.log=Bea")"
  done
  wait_log "$D/a.log" "\[challenge\] paid daily 20812/1 " 300 || fail "Ada's own kills with the blade were not paid"
  sleep 2
  touch "$D/go"
  wait "$A" "$B"
  for l in a b; do
    [ "$(grep -c "\[challenge\] paid daily 20812/0 glints=15 .*friends=true .*" "$D/$l.log")" -eq 1 ] || fail "$l: the party's kills were not paid once, with the friends' bonus"
    grep -q "\[challenge\] step daily 20812/0 .* friend=true" "$D/$l.log" || fail "$l: no step in company"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
  grep -q "\[challenge\] done daily 20812/1 style/thornblade" "$D/a.log" || fail "Ada's own kills with the blade did not count"
  ! grep -q "\[challenge\] step daily 20812/1 " "$D/b.log" || fail "Bea was credited with a hit of Ada's"
  [ "$(glints_of chc-b)" = 15 ] && [ "$(glints_of chc-a)" -ge 30 ] || fail "purses: Ada $(glints_of chc-a), Bea $(glints_of chc-b)"
  # Going places together: whoever goes first is in company once the other has come after, and
  # where nobody comes one was alone.
  local WALK=(--connect="$URL" --world=chalw --zone=hub --challenge-day=20812 --challenge-set=reach/mossgate_walk,visit:3)
  gd --quit-after 200000 -- "${WALK[@]}" --name=Bea --go="$D/went" --console="waitfor friend 120; waitfor go 120; tp mossgate_walk; waitfor friend 60; wait 7; tp hub; wait 2; quit" --profile=chw-b >"$D/wb.log" 2>&1 &
  B=$!
  gd --quit-after 200000 -- "${WALK[@]}" --name=Ada --console="waitfor friend 120; wait 3; tp mossgate_walk; waitfor friend 60; wait 3; tp rootwound; wait 8; quit" --profile=chw-a >"$D/wa.log" 2>&1 &
  A=$!
  # (Bea follows once Ada is there: the game waits a few seconds for company.)
  wait_log "$D/wa.log" "\[zone\] entered mossgate_walk" 600 || fail "Ada never went to Mossgate Walk"
  touch "$D/went"
  wait "$A" "$B"
  for l in wa wb; do
    grep -q "\[challenge\] step daily 20812/1 visit 1/3 friend=true" "$D/$l.log" || fail "$l: a place visited together was no step in company"
    [ "$(grep -c "\[challenge\] paid daily 20812/0 glints=15 .*friends=true" "$D/$l.log")" -eq 1 ] || fail "$l: going there together was not paid with the friends' bonus"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
  grep -q "\[challenge\] step daily 20812/1 visit 2/3 friend=false" "$D/wa.log" || fail "a place gone to alone was not counted as such"
}

stage_challenges-input() {
  local K="$D/kb.log" R="$D/again.log" P="$D/pad.log"
  local AT=(--zone=hub --quest-at=36,19 --challenge-day=20812)
  # Whoever knows the whole map at Combat 1 (a friend's doing) has none yet; at Combat 5 they are there.
  gd --quit-after 600 -- --solo --zone=hub --challenge-day=20812 --console="unlock map; wait 3; echo before; level 5; wait 3; echo after" --profile=chl >"$D/level.log" 2>&1
  grep -q "\[dev\].*after" "$D/level.log" || fail "the script did not run to its end"
  ! sed '/\[dev\].*before/q' "$D/level.log" | grep -q "\[challenge\] rolled" || fail "challenges at Combat 1"
  sed '1,/\[dev\].*before/d' "$D/level.log" | grep -q "\[challenge\] rolled" || fail "no challenges at Combat 5"
  gd --quit-after 12000 -- --input-script="$ROOT/scripts/input/challenges.txt" --name=Ash "${AT[@]}" --challenge-glints=130 --challenge-turn=20 --console="level 5; unlock map" --speech-log --profile=chi >"$K" 2>&1
  grep -q "\[input\] end" "$K" || fail "keys: the script did not finish"
  grep -qE "\[speech\] focus .*, [0-9]+ of [0-9]+\." "$K" || fail "read aloud: a challenge is said without how far it is"
  grep -q "\[ui\] station opened: Challenges" "$K" || fail "keys: the menu's button did not open the page"
  # From the menu and at the board: "Also today" has the board's own notices.
  [ "$(grep -c "\[challenge\] also today: " "$K")" -eq 2 ] || fail "keys: not two pages with today's notices"
  [ "$(grep "\[bounty\] board day=" "$K" | sed 's/.*\]: //')" = "$(grep "\[challenge\] also today: " "$K" | sed 's/.*also today: //; s/Bounty: //g')" ] || fail "keys: the page has other notices than the board"
  grep -qE "\[challenge\] bought dye/[a-z_]+ for (45|60|80) glints" "$K" || fail "keys: no dye bought"
  [ "$(grep -c "\[challenge\] bought" "$K")" -eq 1 ] || fail "keys: bought more than once"
  grep -q "\[ui\] station opened: Bounty Board" "$K" || fail "keys: the board did not open"
  grep -q "\[challenge\] rolled day=20813 " "$K" || fail "keys: the day did not turn"
  sed -n '/\[challenge\] rolled day=20813 /,$p' "$K" | grep -q "\[challenge\] page: what it shows changed" || fail "keys: the open page did not turn with the day"
  # A restart keeps the dye and what is left.
  local dye left
  dye=$(grep -oE "bought dye/[a-z_]+" "$K" | cut -d/ -f2)
  left=$(grep -oE "[0-9]+ left" "$K" | head -1 | cut -d' ' -f1)
  gd --quit-after 600 -- --solo "${AT[@]}" --profile=chi >"$R" 2>&1
  grep -q "\[challenge\] session: day 20812 glints $left " "$R" || fail "restart: $(grep "\[challenge\] session" "$R")"
  jq -e --arg d "$dye" '.account.dyes | index($d)' "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_chi.account.json" >/dev/null || fail "restart: the dye $dye is gone"
  gd --quit-after 12000 -- --input-script="$ROOT/scripts/input/challenges_pad.txt" --name=Ash "${AT[@]}" --challenge-glints=130 --console="level 5; unlock map" --profile=chi-pad >"$P" 2>&1
  grep -q "\[input\] end" "$P" || fail "pad: the script did not finish"
  grep -q "\[ui\] station opened: Challenges" "$P" || fail "pad: the menu's button did not open the page"
  [ "$(grep -c "\[challenge\] bought dye/" "$P")" -eq 1 ] || fail "pad: no dye bought"
  # The account can't be written: nothing is bought, and the player is told.
  local N="$D/unsaved.log" UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  mkdir -p "$UD/characters_chi-no.account.json.tmp"
  gd --quit-after 12000 -- --input-script="$ROOT/scripts/input/challenges_pad.txt" --name=Ash "${AT[@]}" --challenge-glints=130 --console="level 5; unlock map" --profile=chi-no >"$N" 2>&1
  grep -q "\[challenge\] not bought dye/.*: the account was not saved" "$N" || fail "unsaved account: the purchase was not refused"
  ! grep -q "\[challenge\] bought" "$N" || fail "unsaved account: bought all the same"
  grep -q "\[ui\] Challenges: Can't: your account could not be saved" "$N" || fail "unsaved account: the player was not told"
  # (The deeds of a known map are there, and wait for the account.)
  jq -se 'all(.[].character.ledger.moves[]?.unlocks[]?; startswith("dye:tallow") or startswith("dye:wick") or startswith("dye:lamp") | not)' "$UD/characters_chi-no/ash.json" "$UD/characters_chi-no/ash.json.bak" >/dev/null || fail "unsaved account: the purchase is still in the character's log"
  for l in "$K" "$P"; do
    ! grep "\[ui-check\]" "$l" | grep -qv " 0 issue" || fail "layout issues: $(grep "\[ui-check\]" "$l" | grep -v " 0 issue" | head -3)"
  done
  for l in "$K" "$R" "$P" "$N"; do no_errors "$l" || fail "errors in $(basename "$l")"; done
}

stage_challenges-mouse() {
  local L="$D/mouse.log"
  gd --quit-after 12000 -- --input-script="$ROOT/scripts/input/challenges_mouse.txt" --name=Ash --zone=hub --quest-at=36,19 --challenge-day=20812 \
    --challenge-set=air:5,kind/shellgrub:9 --challenge-glints=130 --console="unlock map" --profile=chm >"$L" 2>&1
  grep -q "\[input\] end" "$L" || fail "the script did not finish"
  ! grep "nothing visible shows that text" "$L" || fail "a click had nothing to land on: the one before it did nothing"
  grep -A1 "clickon 'Land 5 hits off the ground'" "$L" | grep -q "\[input\] focus: .*'Land 5 hits off the ground'" || fail "the row clicked has no focus"
  [ "$(grep -c "\[challenge\] bought " "$L")" -eq 1 ] && grep -q "\[challenge\] bought dye/tallowlight for 60 glints, 70 left" "$L" || fail "not the one dye bought"
  ! sed '/\[input\] cancelled/q' "$L" | grep -q "\[challenge\] bought" || fail "Cancel bought it"
  [ "$(grep -c "\[ui\] station closed: \(Challenges\|Bounty Board\)" "$L")" -eq 2 ] || fail "Close did not close both screens"
  # Online: a friend fells foes all the while. (Not the same one within 5 s: two reports of a death
  # that close are taken for one.)
  SIM="--enemies=shellgrub --respawn=5.5" start_server --allow-dev
  local ALL=(--connect="$URL" --world=chm --zone=rootwound --invulnerable --enemies=shellgrub --challenge-day=20812 --challenge-set=kind/shellgrub:400,air:5)
  gd -- "${ALL[@]}" --name=Bea --bot --stay --fight --hit-mul=30 --respawn=5.5 --profile=chm-b >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/b.log" "\[combat\] kill e=[0-9]* n=2" 300 || fail "Bea fells nothing"
  gd -- "${ALL[@]}" --name=Ada --challenge-glints=130 --input-script="$ROOT/scripts/input/challenges_live.txt" --profile=chm-a >"$D/a.log" 2>&1
  stop_client "$B"
  grep -q "\[input\] end" "$D/a.log" || fail "online: the script did not finish"
  ! grep "nothing visible shows that text" "$D/a.log" || fail "online: a click was lost"
  ! grep -q "\[challenge\] bought" "$D/a.log" || fail "online: Cancel bought something"
  grep -q "\[ui\] station closed: Challenges" "$D/a.log" || fail "online: Close did nothing"
  local n
  n=$(sed -n '/\[ui\] station opened: Challenges/,/\[ui\] station closed/p' "$D/a.log" | grep -c "\[challenge\] page: what it shows changed")
  [ "$n" -ge 2 ] || fail "the open page changed only $n times: this proves nothing"
  for l in "$L" "$D/a.log" "$D/b.log"; do
    ! grep "\[ui-check\]" "$l" | grep -qv " 0 issue" || fail "layout issues: $(grep "\[ui-check\]" "$l" | grep -v " 0 issue" | head -3)"
    no_errors "$l" || fail "errors in $(basename "$l")"
  done
  echo "   the page changed $n times under the clicks"
}

stage_challenges-kept() {
  local C=(--world=chk --bot --invulnerable --name=Ada --enemies=shellgrub --hit-mul=9 --challenge-day=20812
    --challenge-set=kind/shellgrub:400,reach/rootwound,visit:3 --profile=chk) n
  # (Foes as ever: down until somebody rests.)
  SIM="--enemies=shellgrub" start_server --allow-dev
  gd -- --connect="$URL" "${C[@]}" --zone=rootwound --fight --console="waitfor welcome; wait 14; quit" >"$D/1.log" 2>&1
  n=$(grep -oE "step daily 20812/0 kind/shellgrub [0-9]+" "$D/1.log" | tail -1 | grep -oE "[0-9]+$")
  [ "${n:-0}" -ge 1 ] || fail "nothing was felled"
  sleep 2
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  SIM="--enemies=shellgrub" start_server --allow-dev
  # Back where one was: the dead lie there. Then the server dies again, and this time one is there:
  # one plays on alone and joins again.
  gd -- --connect="$URL" "${C[@]}" --zone=rootwound --route= --console="waitfor welcome; wait 7; echo ask; wait 12; reconnect; waitfor welcome; wait 7; quit" >"$D/2.log" 2>&1 &
  local A=$!
  wait_log "$D/2.log" "\[dev\] ask" 300 || fail "the second visit never got going"
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  SIM="--enemies=shellgrub" start_server --allow-dev
  wait "$A"
  [ "$(still_down "$D/2.log")" -ge 1 ] || fail "nobody lies there any more"
  [ "$(grep -c "\[net\] zone welcome" "$D/2.log")" -eq 2 ] || fail "not joined again"
  [ "$(grep -c "\[challenge\] session: day 20812 glints 0 owed 0 " "$D/2.log")" -eq 2 ] || fail "sessions: $(grep "\[challenge\] session" "$D/2.log")"
  ! grep "\[challenge\] \(step\|rolled\|done\|paid\)" "$D/2.log" || fail "coming back counted for something"
  # A rest brings the foes back; the place is gone to on foot this time.
  gd -- --connect="$URL" "${C[@]}" --zone=hub --rest-after=3 --fight --console="waitfor welcome; wait 6; tp rootwound; wait 14; quit" >"$D/3.log" 2>&1
  grep -q "\[zone\] rested: the world's enemies return" "$D/3.log" || fail "no rest"
  [ "$(grep -c "\[challenge\] paid daily 20812/1 glints=10 .*friends=false" "$D/3.log")" -eq 1 ] || fail "going there was not paid once"
  grep -q "\[challenge\] step daily 20812/2 visit 1/3" "$D/3.log" || fail "the visit did not count"
  grep -q "\[challenge\] step daily 20812/0 kind/shellgrub $((n + 1))/400" "$D/3.log" || fail "progress did not go on from $n"
  # Once more after the server's end: nothing is paid or counted again.
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  SIM="--enemies=shellgrub" start_server --allow-dev
  gd -- --connect="$URL" "${C[@]}" --zone=rootwound --route= --console="waitfor welcome; wait 7; quit" >"$D/4.log" 2>&1
  grep -q "\[challenge\] session: day 20812 glints 10 owed 0 " "$D/4.log" || fail "the purse did not last"
  ! grep "\[challenge\] \(step\|rolled\|done\|paid\)" "$D/4.log" || fail "counted or paid again"
  for l in 1 2 3 4; do no_errors "$D/$l.log" || fail "errors in $l"; done
  echo "   $n felled, $(still_down "$D/2.log") still down after the server's death, then on from $n"
}

stage_comfort-settings() {
  local A="$D/set.log" B="$D/check.log"
  gd --quit-after 6000 -- --input-script="$ROOT/scripts/input/comfort.txt" --name=Ash --zone=hub --profile=comfort >"$A" 2>&1
  grep -q "\[input\] end" "$A" || fail "the settings script did not finish"
  grep -q "\[prefs\] in effect: flashes=1.00 tracker=Auto hints=true colorblind=false .* revive_toggle=false" "$A" || fail "unexpected defaults"
  gd --quit-after 6000 -- --input-script="$ROOT/scripts/input/comfort_check.txt" --zone=rootwound --profile=comfort >"$B" 2>&1
  grep -q "\[input\] end" "$B" || fail "the check script did not finish"
  grep -q "\[prefs\] in effect: flashes=0.50 tracker=Off hints=false colorblind=true (bad #ff9e26) revive_toggle=true" "$B" || fail "settings did not survive the restart: $(grep "\[prefs\]" "$B")"
  grep -q "\[quest-hud\] tracker visible=false (mode Off)" "$B" && ! grep -q "\[quest-hud\] tracker visible=true" "$B" || fail "the quest tracker still showed"
  ! grep -q "\[hint\]" "$B" || fail "a hint card showed with hints off"
  grep -q "\[combat\] revive toggled: true" "$B" && grep -q "\[combat\] revive toggled: false" "$B" || fail "Interact did not toggle reviving"
  grep -qE "\[fx\] first hit flash: ([0-9.]+) asked, 0\.[0-9]+ shown" "$B" || fail "no hit flash"
  grep -o "first hit flash: [0-9.]* asked, [0-9.]* shown" "$B" | awk '{ if ($6 > $4 * 0.51 + 0.001) exit 1 }' || fail "flashes not at half strength"
  for l in "$A" "$B"; do no_errors "$l" || fail "errors in $(basename "$l")"; done
}

# --- Photo mode (docs/WEATHER_AND_PHOTOS.md) ---------------------------------------------------------
# With a window where there can be one: only then there are pictures.
photo_window() { command -v xvfb-run >/dev/null && python3 -c "import numpy, PIL" 2>/dev/null && [ -z "$EXPORTED" ]; }
photo_gd() {
  if photo_window; then
    xvfb-run -a -s "-screen 0 1280x720x24" "$GODOT" --rendering-driver opengl3 --path "$ROOT/godot" --resolution 640x360 \
      --fixed-fps 30 --quit-after 20000 "$@" --no-access-step --rare=off --elite-seed=0 \
      --world-event=vigil@hub:100000:60 --giant-every=100000000000
  else
    gd --quit-after 20000 "$@"
  fi
}
# How things stood before each photo mode is how they stand after it. $2: how many there were; $3 "still": the
# world, its foes and its clock too.
photo_whole() { # log n [still]
  local b a cut='s/ | .*//'
  [ "${3:-}" = still ] && cut=''
  b=$(grep -o "\[photo\] before .*" "$1" | sed "s/.*before //; $cut")
  a=$(grep -o "\[photo\] after .*" "$1" | sed "s/.*after //; $cut")
  [ "$(echo "$b" | grep -c .)" = "$2" ] || fail "photo mode was opened $(echo "$b" | grep -c .) times, not $2"
  [ "$a" = "$b" ] || fail "something is not as before: $(diff <(echo "$b") <(echo "$a"))"
}
photo_state() { grep "\[input\] state $1:" "$2" | tail -1 | grep -o "photo: .*" | sed -E 's/ t=[0-9.]+ hp=.*//'; } # (What follows is for scripts that steer.)
# Every photo is as large as asked, every pixel of the game one block of it, and nothing but the picture is in the file.
photo_files() { # dir size...
  python3 - "$@" <<'PY' || fail "the photos are not as they should be"
import sys, glob, os, re, struct
import numpy as np
from PIL import Image
want = sys.argv[2:]
files = sorted(glob.glob(os.path.join(sys.argv[1], "*")))
assert len(files) == len(want), files
for f, size in zip(files, want):
    name = os.path.basename(f)
    assert re.fullmatch(r"lanterns_below_\d{4}-\d\d-\d\d_\d\d-\d\d-\d\d(_\d+)?\.png", name), name
    a = np.array(Image.open(f))
    w, h = map(int, size.split("x"))
    assert a.shape == (h, w, 3), a.shape
    n = w // 640
    small = a[::n, ::n]
    assert (np.repeat(np.repeat(small, n, 0), n, 1) == a).all(), name + " is not crisp"
    assert len(np.unique(small.reshape(-1, 3), axis=0)) > 200, name + " shows nothing"
    data, i, kinds = open(f, "rb").read(), 8, set()
    while i < len(data):
        kinds.add(data[i + 4:i + 8]); i += 12 + struct.unpack(">I", data[i:i + 4])[0]
    assert kinds == {b"IHDR", b"IDAT", b"IEND"}, kinds
    print("  ", name, size, "crisp")
PY
}

stage_photo() {
  local L="$D/photo.log" r
  photo_gd -- --solo --zone=rootwound --name=Ash --profile=photo --photo-dir="$D/photos" --console="companion grant wickling; companion out wickling" \
    --speech-log --input-script="$ROOT/scripts/input/photo.txt" --input-shots="$D/shots" >"$L" 2>&1
  grep -q "\[input\] done" "$L" || fail "the script did not finish"
  grep -q "\[photo\] not now: Your hands are full just now" "$L" || fail "not refused over the world map"
  [ "$(photo_state refused "$L")" = "photo: none" ] || fail "refused and open"
  grep -q "focus: .*'Photo mode'" "$L" || fail "the row is not beside Help"
  photo_whole "$L" 3 still
  for r in "Look: Lamplight" "Frame: Punched ticket" "Size: 640 x 360" "Pose: Wave" "Moment: 2 of 4" "Facing: Left" "Emote: Wave" \
           "Weather: Dripping rain" "Strength: 100 %" "Names, marks: Shown" "Companion: Hidden" "zoom 2x" "page away" "page up"; do
    grep -qF "[photo] $r" "$L" || fail "the page did not come to '$r'"
  done
  [[ "$(photo_state last "$L")" == *"row=Leave" ]] || fail "Up from the first row is not the last: $(photo_state last "$L")"
  local at="photo: at=[0-9]*,[0-9]* zoom="
  [ "$(photo_state rows "$L" | grep -o "at=[^ ]*")" = "$(photo_state open "$L" | grep -o "at=[^ ]*")" ] || fail "the arrows moved the camera"
  [ "$(photo_state moved "$L" | grep -o "at=[^ ]*")" != "$(photo_state rows "$L" | grep -o "at=[^ ]*")" ] || fail "D did not move the camera"
  photo_state closer "$L" | grep -q "$at"3 || fail "not closer: $(photo_state closer "$L")"
  photo_state away "$L" | grep -q "page=false" || fail "the page did not go"
  photo_state farther "$L" | grep -q "$at"1 || fail "not farther: $(photo_state farther "$L")"
  [ "$(photo_state closed "$L")" = "photo: none" ] && [ "$(photo_state by-key-closed "$L")" = "photo: none" ] && [ "$(photo_state left "$L")" = "photo: none" ] || fail "one press did not close it"
  photo_state by-key "$L" | grep -q "at=" || fail "its key did not open it"
  pos() { grep "\[input\] state $1:" "$L" | grep -o "pos=[^ ]*"; }
  [ "$(pos start)" = "$(pos closed)" ] || fail "the character moved: $(pos start), $(pos closed)"
  [ "$(pos walked)" != "$(pos closed)" ] || fail "the input is not back"
  grep "\[input\] state pause" "$L" | grep -q "screen=pause" || fail "no pause menu afterwards"
  grep -q "\[speech\] title | Photo mode" "$L" && grep -q "\[speech\] choice | Look: Plain" "$L" || fail "it is not read aloud"
  grep "\[ui-check\]" "$L" | grep -v " 0 issue" && fail "layout issues"
  grep -q "HOME\|$D/photos/" <(grep "\[photo\]" "$L") && fail "a path is in the log"
  if photo_window; then
    [ "$(grep -c "\[photo\] saved lanterns_below_.* in given" "$L")" = 2 ] || fail "two photos were not saved"
    photo_files "$D/photos" 640x360 640x360
  fi
  no_errors_window "$L" || fail "errors in the photo run"
  rm -rf "$D/shots"
}

stage_photo-pad() {
  local L="$D/pad.log"
  photo_gd -- --solo --zone=hub --name=Ash --profile=photo-pad --photo-dir="$D/photos" \
    --input-script="$ROOT/scripts/input/photo_pad.txt" --input-shots="$D/shots" >"$L" 2>&1
  grep -q "\[input\] done" "$L" || fail "the script did not finish"
  photo_whole "$L" 2 still
  at() { photo_state "$1" "$L" | grep -o "at=[^ ]*"; }
  zoom() { photo_state "$1" "$L" | grep -o "zoom=[^ ]*"; }
  [ "$(at open)" = "$(at rows)" ] || fail "the D-pad moved the camera"
  [ "$(at left-stick)" != "$(at rows)" ] || fail "the left stick did not move the camera"
  [ "$(at right-stick)" != "$(at left-stick)" ] || fail "the right stick did not move the camera"
  [ "$(zoom closer)$(zoom farther)" = "zoom=3zoom=2" ] || fail "RB and the triggers: $(zoom closer), $(zoom farther)"
  photo_state away "$L" | grep -q "page=false" || fail "Y did not put the page away"
  [ "$(at d-pad)" != "$(at away)" ] || fail "with the page away the D-pad is the camera's"
  [ "$(photo_state closed "$L")" = "photo: none" ] || fail "B did not leave"
  grep "\[input\] state closed" "$L" | grep -q "screen=none" || fail "B did something else as well"
  photo_state mouse-row "$L" | grep -q "row=Pose" || fail "a click did not choose the row"
  [ "$(at dragged)" != "$(at mouse-row)" ] || fail "the picture was not dragged"
  [ "$(zoom wheel)" = "zoom=3" ] && [ "$(zoom wheel-back)" = "zoom=2" ] || fail "the wheel: $(zoom wheel), $(zoom wheel-back)"
  [ "$(zoom closest)" = "zoom=4" ] && [ "$(zoom round)" = "zoom=1" ] || fail "from the closest: $(zoom closest), $(zoom round)"
  photo_state mouse-away "$L" | grep -q "page=false" && photo_state mouse-back "$L" | grep -q "page=true" &&
    photo_state right-click "$L" | grep -q "page=false" || fail "the page did not come and go by the mouse"
  [ "$(photo_state mouse-closed "$L")" = "photo: none" ] || fail "Leave did not"
  [ "$(grep -c "\[photo\] taken" "$L")" = 2 ] || fail "not two photos"
  if photo_window; then photo_files "$D/photos" 1920x1080 1920x1080; fi
  grep "\[ui-check\]" "$L" | grep -v " 0 issue" && fail "layout issues"
  no_errors_window "$L" || fail "errors in the photo run"
  rm -rf "$D/shots" "$D/photos"
}

# A home of its own, and stand-ins for the two programs of the desktop that are asked: where pictures go, and to
# open a folder.
stage_photo-folder() {
  local L="$D/folder.log" to file
  photo_window || { echo "  no window: skipped"; return 0; }
  mkdir -p "$D/bin" "$D/home/Bilder"
  printf '#!/bin/sh\n[ "$1" = PICTURES ] && echo "%s" || echo "%s"\n' "$D/home/Bilder" "$D/home" >"$D/bin/xdg-user-dir"
  printf '#!/bin/sh\necho "$1" >>"%s"\n' "$D/opened" >"$D/bin/xdg-open"
  chmod +x "$D/bin/"*
  (
    export HOME="$D/home" PATH="$D/bin:$PATH"
    unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME
    photo_gd -- --solo --zone=hub --name=Ash --profile=photo-folder --console="hud off" --speech-log \
      --input-script="$ROOT/scripts/input/photo_folder.txt" --input-shots="$D/shots" >"$L" 2>&1
  )
  grep -q "\[input\] done" "$L" || fail "the script did not finish"
  to="$D/home/Bilder/Lanterns Below"
  [ "$(grep -c "\[photo\] saved lanterns_below_.* in pictures" "$L")" = 2 ] || fail "not saved in the pictures folder: $(grep "\[photo\] .*saved" "$L")"
  photo_files "$to" 1920x1080 1920x1080
  for file in "$to"/*; do
    grep -qF "[photo] saved $(basename "$file") in" "$L" || fail "the log has another name than $file"
  done
  # (As a path or as an address of a file.)
  [ "$(python3 -c "import sys, urllib.parse; print(urllib.parse.unquote(sys.stdin.read()).strip().removeprefix('file://').rstrip('/'))" <"$D/opened")" = "$to" ] ||
    fail "opened: $(cat "$D/opened" 2>&1), not $to"
  grep -q "\[speech\] note | Saved in Pictures, Lanterns Below" "$L" || fail "not read aloud"
  grep -q "Bilder" "$L" && fail "the folder's name is in the log"
  photo_whole "$L" 1 still
  grep "\[photo\] after" "$L" | grep -q "hidden=\[.*UiLayer" || fail "the HUD came back: $(grep "\[photo\] after" "$L")"
  no_errors_window "$L" || fail "errors in the photo run"
}

stage_photo-coop() {
  start_server --allow-dev
  local L="$D/a.log" why
  gd --quit-after 200000 -- --connect="$URL" --world=photo --zone=hub --name=Bravo --bot --route= --duel-test=ask,with:Alpha,wait --go="$D/ask" \
    --profile=photo-b >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/b.log" "zone welcome: zone=hub" || fail "Bravo did not get in"
  gd --quit-after 200000 -- --connect="$URL" --world=photo --zone=hub --name=Alpha --profile=photo-a --photo-dir="$D/photos" \
    --companion=wickling:Pip --input-script="$ROOT/scripts/input/photo_coop.txt" >"$L" 2>&1 &
  local A=$!
  wait_log "$L" "\[input\] ask now" 400 || fail "Alpha never came to the question"
  touch "$D/ask"
  wait_log "$L" "\[input\] now" 400 || fail "Alpha never came to the end"
  kill "$SERVER_PID"
  wait_log "$L" "\[input\] done" 200 || fail "the script did not finish"
  stop_client "$A"; stop_client "$B"
  photo_whole "$L" 8
  why=$(grep -o "\[photo\] closed: .*" "$L" | sed 's/.*: //' | paste -sd' ')
  [ "$why" = "Left Left Hit Asked Zone Down Lost Left" ] || fail "closed by: $why"
  # While it was open the world went on, and stood still once Alpha was alone.
  local moved
  moved=$(paste <(grep "\[photo\] before" "$L" | grep -o " t=[0-9.]*") <(grep "\[photo\] after" "$L" | grep -o " t=[0-9.]*") | sed 's/t=//g' |
    awk '{ printf "%s", ($2 > $1 ? "on " : "still ") }')
  [ "$moved" = "on on on on on on on still " ] || fail "the clock: $moved"
  grep -q "\[photo\] Others: Hidden" "$L" || fail "Bravo was not hidden"
  at_x() { grep "\[input\] state $1:" "$L" | grep -o "pos=[-0-9]*"; }
  # No key of the game's did anything of the game's. (The weather turns by the clock on the wall.)
  local during
  during=$(sed -n '/\[input\] every key$/,/\[input\] every key was pressed/p' "$L")
  [ "$(echo "$during" | grep -c "\[input\] key ")" -ge 45 ] || fail "not every key was pressed"
  ! echo "$during" | grep -v "\[input\]\|\[photo\]\|\[status\]\|\[net\]\|\[perf\]\|\[zone\] in=\|\[combat-status\]\|\[audio\] music=\|\[fx\] \|\[weather\]\|^ *$" | grep . || fail "a key did something under photo mode"
  photo_state all-keys "$L" | grep -q "at=" && ! grep -q "SOMETHING UNDER IT" "$L" || fail "something opened under it: $(photo_state all-keys "$L")"
  ! grep -q "\[social\] sent" "$L" && ! grep -q "\[social\] emote from\|ping from" "$D/b.log" || fail "something was sent"
  grep "\[input\] state let-go" "$L" | grep -q "screen=none .*blank=false" || fail "the input is not back: $(grep "\[input\] state let-go" "$L")"
  [ "$(at_x let-go)" != "$(at_x at-once)" ] || fail "left, and the character does not move"
  [ "$(at_x left)" != "$(at_x ran-on)" ] || fail "a key held on leaving does not count"
  # Bravo noticed nothing but the pose.
  ! grep -q "\[photo\]" "$D/b.log" || fail "Bravo has a part in it"
  pos() { grep "\[input\] state $1:" "$L" | grep -o "pos=[^ ]*"; }
  [ "$(pos walks)" != "$(pos after-hit)" ] || fail "hit, and the input is not free"
  [ "$(pos walks-alone)" != "$(pos after-loss)" ] || fail "offline, and the input is not free"
  for why in after-hit after-question after-zone after-fall after-loss; do
    [ "$(photo_state $why "$L")" = "photo: none" ] || fail "$why: still open"
  done
  grep "\[ui-check\]" "$L" | grep -v " 0 issue" && fail "layout issues"
  no_errors "$L" || fail "errors in Alpha's log"
  no_errors "$D/b.log" || fail "errors in Bravo's log"
}

stage_dev-ui() {
  # scripts/input/dev_tools.txt logs the game's state (`[input] state <name>: ...`) around
  # everything it presses.
  local L="$D/dev.log"
  gd --quit-after 9000 -- --input-script="$ROOT/scripts/input/dev_tools.txt" --name=Ash --zone=hub --profile=dev-ui >"$L" 2>&1
  grep -q "\[input\] end" "$L" || fail "the script did not finish"
  st() { grep "\[input\] state $1:" "$L" | tail -1 | sed 's/.*: pos=/pos=/'; }
  place() { st "$1" | grep -oE "pos=[^ ]* facing=[^ ]* swings=[^ ]* screen=[^ ]*"; }
  has() { [[ "$(st "$1")" == *"$2"* ]] || fail "$1: expected $2, got: $(st "$1")"; }
  same() { [ -n "$(place "$1")" ] && [ "$(place "$1")" = "$(place "$2")" ] || fail "$3: $(st "$1") -> $(st "$2")"; }
  grep -q "\[dev\] title works" "$L" || fail "the console did not run a line on the title screen"
  grep -q "Session started (solo)" "$L" || fail "Enter did not reach the title screen after the console closed"
  has menu "tool=menu"
  grep -q "\[dev\] no aliases yet" "$L" || fail "a row of the dev menu did not run"
  same start menu "keys reached the game under the dev menu"
  has menu-closed "screen=none tool=none blank=false"
  has inventory "screen=menu tool=none blank=false"
  has console "tool=console"
  same console console-keys "input reached the game under the console"
  has console-keys "tool=console"
  [ "$(grep -c "\[dev\] one two" "$L")" = 2 ] || fail "Tab completion, Enter and history (Up) did not run 'echo one two' twice"
  same console console-closed "closing the console did something in the game (Esc must not pause)"
  has console-closed "tool=none"
  same console held "a key held since the console was open moved the player"
  has moved "screen=none"
  [ "$(st moved | grep -o "pos=[0-9-]*")" != "$(st held | grep -o "pos=[0-9-]*")" ] || fail "the game took no input after the console: $(st moved)"
  [ "$(st moved | grep -o "swings=[0-9]*")" != "$(st held | grep -o "swings=[0-9]*")" ] || fail "no swing after the console: $(st moved)"
  same run-stopped run-open "the player ran on under the console"
  same run-stopped run-closed "the held key came back with the game"
  grep -q "\[dev\] bound ran" "$L" || fail "a bound key did not run its command"
  has pad-menu "tool=menu"
  has pad-console "tool=console"
  has pad-closed "screen=none tool=none blank=false"
  [ "$(st pad-closed | grep -o "swings=[0-9]*")" = "$(st pad-menu | grep -o "swings=[0-9]*")" ] || fail "gamepad X reached the game"
  sed -n '/\[lodge\] edit mode on/,/\[input\] console gone/p' "$L" | grep -q "\[lodge\] picked up" && fail "a click on the console picked up furniture"
  sed -n '/\[input\] console gone/,$p' "$L" | grep -q "\[lodge\] picked up straw_cot" || fail "the lodging took no click after the console"
  has home-again "screen=none tool=none blank=false"
  has capture "tool=none"
  has old-key "tool=none"
  has new-key "tool=menu"
  grep -q "\[settings\] 'Developer menu' -> F6" "$L" || fail "the dev menu could not be rebound"
  grep -q "\[input\] focus: .*'Off'" "$L" || fail "Settings -> Gameplay -> Developer tools was not switched off"
  has off-menu "tool=none blank=false"
  has off-console "tool=none blank=false"
  same held-still still-held "pause / freecam let the player move"
  grep -q "\[dev\] switched off" "$L" || fail "switching the tools off cleared nothing"
  has off-moved "screen=none"
  [ "$(st off-moved | grep -o "pos=[0-9-]*")" != "$(st still-held | grep -o "pos=[0-9-]*")" ] || fail "the tools held the player after they were switched off: $(st off-moved)"
  grep -q "clickon 'Developer tools': nothing visible" "$L" || fail "the pause menu still has the entry with the tools off"
  grep "\[ui-check\]" "$L" | grep -v " 0 issue" && fail "layout issues"
  no_errors "$L" || fail "errors in the developer-tools run"
}

# Settings for one run: `look_settings <profile> <json>`.
look_settings() {
  local U="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  mkdir -p "$U" && echo "$2" >"$U/settings_$1.json"
}

stage_look() {
  command -v python3 >/dev/null && python3 -c "import numpy, PIL" 2>/dev/null &&
    { python3 "$ROOT/scripts/test_checks.py" >"$D/checks.log" 2>&1 || fail "the picture checks' own tests"; }
  look_settings look-no '{}'
  look_settings look-own '{"access": {"outline_me": "cyan", "outline_foes": "yellow", "outline_hazards": "green", "marker": true, "dim_background": 75, "flash_limit": true}}'
  look_settings look-hc '{"access": {"high_contrast": true, "calm": true}}'
  local F=(--solo --bot --fight --kit-bot --learn-all --kindle-full --invulnerable --zone=rootwound --all-elite --seed=7) p
  for p in no own hc; do
    gd --quit-after 1800 -- "${F[@]}" --profile=look-$p >"$D/$p.log" 2>&1 || true
    grep -q "\[fx\] first hit flash" "$D/$p.log" || fail "$p: nothing was hit"
    no_errors "$D/$p.log" || fail "errors in the $p run"
  done
  grep "\[look\]" "$D/no.log" && fail "the defaults changed the picture"
  grep -q "first hit flash: 1.00 asked, 1.00 shown" "$D/no.log" || fail "the default hit flash changed"
  local want
  for want in "outline 00e5ff around .*/LocalPlayer" "outline ffe000 around .*EnemyNode" "outline 5cff5c around .*_obj" "marker on" "elite named" "background dimmed by 75 %"; do
    grep -qE "\[look\] $want" "$D/own.log" || fail "chosen colours: no '$want'"
  done
  grep -q "\[fx\] flash limit: first flash held back" "$D/own.log" || fail "the flash limit held nothing back"
  for want in "outline ffffff around" "outline ff9500 around" "outline ff4dff around" "elite named" "background dimmed by 50 %"; do
    grep -qE "\[look\] $want" "$D/hc.log" || fail "high contrast: no '$want'"
  done
  grep -q "first hit flash: 1.00 asked, 0.00 shown" "$D/hc.log" || fail "the calm picture still flashes"
}

stage_look-flashes() {
  if ! command -v xvfb-run >/dev/null || ! python3 -c "import numpy, PIL" 2>/dev/null || [ -n "$EXPORTED" ]; then
    echo "look-flashes: skipped (needs xvfb, numpy, Pillow and the project)"
    return 0
  fi
  look_settings fl-no '{}'
  look_settings fl-limit '{"access": {"flash_limit": true}}'
  look_settings fl-calm '{"access": {"calm": true}}'
  local p limit
  for p in no:3 limit:2 calm:1; do
    limit=${p#*:} p=${p%:*}
    xvfb-run -a -s "-screen 0 1280x720x24" "$GODOT" --rendering-driver opengl3 --path "$ROOT/godot" --resolution 640x360 \
      --fixed-fps 30 --quit-after 1500 --write-movie "$D/$p.avi" -- --solo --bot --fight --kit-bot --learn-all --kindle-full \
      --invulnerable --zone=wraith_arena --seed=7 --profile=fl-$p >"$D/$p.log" 2>&1
    python3 "$ROOT/scripts/flash_check.py" "$D/$p.avi" --limit=$limit >"$D/$p.txt" 2>&1 || { cat "$D/$p.txt"; fail "$p: more than $limit flashes in a second"; }
    cat "$D/$p.txt"
    rm -f "$D/$p.avi"
  done
}

stage_contrast() {
  if ! command -v xvfb-run >/dev/null || ! python3 -c "import numpy, PIL" 2>/dev/null || [ -n "$EXPORTED" ]; then
    echo "contrast: skipped (needs xvfb, numpy, Pillow and the project)"
    return 0
  fi
  local zones=rootwound,glimmer_hall,crucible_hall,gale_stair,tidelocks,upside_row,rafter_walk,wraith_arena
  xvfb-run -a -s "-screen 0 1280x720x24" "$GODOT" --rendering-driver opengl3 --path "$ROOT/godot" --resolution 640x360 \
    --fixed-fps 60 --quit-after 20000 -- --solo --invulnerable --rare=off --elite-seed=0 --profile=contrast \
    --contrast-shots="$D/pictures" --contrast-zones=$zones >"$D/shots.log" 2>&1
  grep -q "\[contrast\] done" "$D/shots.log" || fail "the pictures were not all taken"
  grep -E "\[atmosphere\]|SHADER ERROR|Shader compilation failed" "$D/shots.log" && fail "a complaint about the atmosphere or a shader"
  python3 "$ROOT/scripts/contrast_check.py" "$D/pictures" --worst=15 >"$D/contrast.txt" 2>&1 || { cat "$D/contrast.txt"; fail "something is harder to see with the air on"; }
  local k
  for k in driplurk mosswink slagworm wicklure; do
    grep -q "^hiding foes looked at:.* $k" "$D/contrast.txt" || fail "no hiding $k was looked at"
  done
  for k in 1 3; do
    grep -qE "\[contrast\] wraith_arena phase $k after .*: [0-9]+ shots" "$D/shots.log" || fail "the fight's phase $k was not pictured"
  done
  tail -1 "$D/contrast.txt"
  rm -rf "$D/pictures"
  # The heaviest weather, in three of them (all: scripts/contrast_weather.sh).
  xvfb-run -a -s "-screen 0 1280x720x24" "$GODOT" --rendering-driver opengl3 --path "$ROOT/godot" --resolution 640x360 \
    --fixed-fps 60 --quit-after 20000 -- --solo --invulnerable --rare=off --elite-seed=0 --profile=contrast \
    --contrast-shots="$D/pictures" --contrast-zones=rootwound,gale_stair,upside_row --weather=mist >"$D/weather.log" 2>&1
  grep -q "\[contrast\] done" "$D/weather.log" || fail "the pictures in mist were not all taken"
  python3 "$ROOT/scripts/contrast_check.py" "$D/pictures" --worst=15 >"$D/mist.txt" 2>&1 || { cat "$D/mist.txt"; fail "something is harder to see in the mist"; }
  tail -1 "$D/mist.txt"
  rm -rf "$D/pictures"
}

stage_weather() {
  local A="$D/slots.log" l n
  gd --quit-after 6000 -- --solo --bot --route= --stay --zone=rootwound --weather-slot=5 --profile=weather >"$A" 2>&1
  n=$(grep -c "^\[weather\] zone=rootwound " "$A")
  [ "$n" -ge 10 ] || fail "only $n weathers in 20 slots"
  for l in rain spores mist clear; do grep -q "\[weather\] .* kind=$l " "$A" || fail "no $l in 20 slots"; done
  # (Clear twice running is one line; whatever else comes is what was announced.)
  sed -n 's/^\[weather\] zone=rootwound kind=\([a-z]*\) next=\([a-z]*\) .*/\1 \2/p' "$A" | awk '
    NR > 1 && $1 == was { print "twice running: " $1; bad = 1 }
    NR > 1 && next_ != "clear" && $1 != next_ { print "announced " next_ ", came " $1; bad = 1 }
    { was = $1; next_ = $2 } END { exit bad }' || fail "the schedule does not hold"
  for l in rain spores mist; do grep -q "weather_$l=" "$A" || fail "$l is not heard"; done
  # Where a boss is at home and in a trial it stays clear.
  gd --quit-after 2400 -- --solo --bot --route= --stay --zone=great_balance --weather-slot=5 --profile=weather >"$D/calm.log" 2>&1
  [ "$(grep "^\[weather\] zone=" "$D/calm.log" | grep -vc "kind=clear")" = 0 ] || fail "weather in a boss's arena"
  grep -q "\[weather\] zone=great_balance kind=clear" "$D/calm.log" || fail "the arena's weather is not logged"
  gd --quit-after 4000 -- --solo --zone=hub --trial-open=l --weather=rain --profile=weather-trial >"$D/trial.log" 2>&1
  grep -q "^\[weather\] zone=hub kind=rain .*as told" "$D/trial.log" || fail "the flag brings no rain to the hub"
  grep -q "^\[weather\] zone=trial-l-.* kind=clear" "$D/trial.log" || fail "no trial was entered, or it has weather"
  sed -n '/^\[weather\] zone=trial-/,$p' "$D/trial.log" | grep -E "^\[weather\] zone=trial-.* kind=rain|^\[weather\] now kind=rain" && fail "rain in a trial"
  sed -n '/^\[weather\] zone=trial-/,$p' "$D/trial.log" | grep -q "^\[weather\] now kind=clear show=Nothing strength=0.00 loops=\[\]$" || fail "the rain of the hub is still heard in the trial"
  # The option in play and in the pause menu, and what the second launch has.
  gd --quit-after 3000 -- --solo --stay --zone=rootwound --weather=rain --input-script="$ROOT/scripts/input/weather.txt" --profile=wset >"$D/set.log" 2>&1
  grep -q "\[input\] end" "$D/set.log" || fail "the options script did not finish"
  # What was shown and heard last before each mark of the script: "NAME|what", " paused" while the session stands still.
  local rain='kind=rain show=%s strength=1.00 loops=[rain]' none='kind=clear show=Nothing strength=0.00 loops=[]' at want was
  while IFS='|' read -r at want; do
    was=$(sed "/^\[input\] $at\$/q" "$D/set.log" | grep "^\[weather\] now " | tail -1)
    [ "$was" = "[weather] now $want" ] || fail "at '$at': '$was', not '$want'"
  done <<<"start|$(printf "$rain" Full)
off|$none
light|$(printf "$rain" Light)
full|$(printf "$rain" Full)
paused off|$none paused
paused light|$(printf "$rain" Light) paused
paused no atmosphere|$none paused
end|$(printf "$rain" Light) paused"
  gd --quit-after 200 -- --solo --stay --zone=rootwound --profile=wset >"$D/check.log" 2>&1
  grep -q "\[options\] in effect: .* weather=Light" "$D/check.log" || fail "Light did not last"
  # Off is silent; Low has none; a file from before the option has its preset's.
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  mkdir -p "$UD"
  echo '{"graphics":{"weather":"off"}}' >"$UD/settings_woff.json"
  echo '{"video":{"lighting":"low"},"graphics":{"preset":"medium","particles":0.5,"atmosphere":"reduced"}}' >"$UD/settings_wold.json"
  gd --quit-after 400 -- --solo --stay --zone=rootwound --weather=rain --profile=woff >"$D/off.log" 2>&1
  grep -q "\[options\] in effect: .* weather=Off" "$D/off.log" || fail "Off is not in effect"
  grep -q "weather_rain=" "$D/off.log" && fail "Off, and still heard"
  gd --quit-after 200 -- --solo --stay --zone=rootwound --profile=wold >"$D/old.log" 2>&1
  grep -q "\[options\] in effect: .* weather=Light" "$D/old.log" || fail "an old file does not have its preset's weather: $(grep "\[options\]" "$D/old.log")"
  # The console.
  gd --quit-after 400 -- --solo --stay --zone=wraith_arena --console="weather ash 0.5; weather setting" --profile=wcon >"$D/console.log" 2>&1
  grep -q "\[dev\].*weather: ash 0.50 (as told" "$D/console.log" || fail "the console did not change the weather"
  grep -q "\[dev\].*weather: clear 0.00 (the zone's own" "$D/console.log" || fail "the console did not give it back"
  for l in "$D"/*.log; do no_errors "$l" || fail "errors in $(basename "$l")"; done
  return 0
}

stage_weather-coop() {
  start_server
  local C=(--connect="$URL" --zone=rootwound --stay --weather-slot=7) l n
  gd --quit-after 200000 -- "${C[@]}" --world=drizzle --name=Alpha --profile=w-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "\[weather\] zone=" || fail "Alpha has no weather"
  sleep 10
  gd --quit-after 200000 -- "${C[@]}" --world=drizzle --name=Bravo --profile=w-b >"$D/b.log" 2>&1 &
  local B=$!
  gd --quit-after 200000 -- "${C[@]}" --world=downpour --name=Carol --profile=w-c >"$D/c.log" 2>&1 &
  local O=$!
  wait_log "$D/b.log" "\[weather\] zone=" || fail "Bravo has no weather"
  # As soon as one has a change the other has it too, over and over.
  local seen; seen=$(grep -c "^\[weather\] zone=" "$D/b.log"); n=0
  for _ in $(seq 400); do
    if [ "$(grep -c "^\[weather\] zone=" "$D/b.log")" -gt "$seen" ]; then
      seen=$(grep -c "^\[weather\] zone=" "$D/b.log")
      sleep 0.6
      kind() { grep "^\[weather\] zone=" "$1" | tail -1 | grep -o "kind=[a-z]* next=[a-z]*"; }
      [ "$(kind "$D/a.log")" = "$(kind "$D/b.log")" ] || fail "Alpha has $(kind "$D/a.log"), Bravo $(kind "$D/b.log")"
      n=$((n + 1))
      [ "$n" -ge 5 ] && break
    fi
    sleep 0.2
  done
  [ "$n" -ge 5 ] || fail "only $n changes seen"
  stop_client "$A"; stop_client "$B"; stop_client "$O"
  local all; all() { grep "^\[weather\] zone=" "$1" | grep -o "kind=[a-z]*" | tail -8 | tr '\n' ' '; }
  [ "$(all "$D/b.log")" != "$(all "$D/c.log")" ] || fail "another world has the very same weather"
  grep -hi "^\[weather\].*\(drizzle\|downpour\)" "$D"/[abc].log && fail "the world's code is in the log of the weather"
  for l in a b c; do no_errors "$D/$l.log" || fail "errors in $l"; done
  return 0
}

stage_options() {
  # Display, graphics, accessibility and gamepad options (docs/SETTINGS.md) set from the pause
  # menu's Settings, then a second launch logs what the engine has.
  local A="$D/set.log" B="$D/check.log"
  gd --quit-after 9000 -- --input-script="$ROOT/scripts/input/options.txt" --name=Ash --zone=hub --profile=options >"$A" 2>&1
  grep -q "\[input\] end" "$A" || fail "the options script did not finish"
  grep -q "\[settings\] Display settings kept" "$A" || fail "Keep did not keep the fit scaling"
  grep -q "\[settings\] no answer: reverting the display change" "$A" || fail "an unanswered window change was not reverted"
  grep "\[ui-check\]" "$A" | grep -qv " 0 issue" && fail "layout issues on the settings screens"
  gd --quit-after 6000 -- --input-script="$ROOT/scripts/input/options_check.txt" --zone=rootwound --profile=options >"$B" 2>&1
  grep -q "\[input\] end" "$B" || fail "the check script did not finish"
  local L
  L=$(grep "\[options\] in effect" "$B")
  for want in max_fps=60 ui_scale=1.50 integer=false filter=Nearest vsync=false large_font=true high_contrast=true captions=true reel=Toggle preset=Low lighting=Off particles=0.25 parallax=Simple ambient=false detail=false atmosphere=Off atmosphere_moves=false weather=Off; do
    [[ "$L" == *" $want"* ]] || fail "after the restart: $want not in effect: $L"
  done
  echo "$L" | grep -oE "deadzone=[0-9.]+ vibration=[0-9.]+" | awk -F'[= ]' '{ if ($2 >= 0.30 || $4 >= 0.60) exit 1 }' || fail "dead zone / vibration not changed: $L"
  grep -q "\[light\] zone rootwound: .* quality Off" "$B" || fail "the Low preset did not turn the lights off"
  grep -q "\[display\] .*(fit).* UI 150%" "$B" || fail "the display did not apply fit scaling and 150 % UI: $(grep "\[display\]" "$B")"
  grep "\[ui-check\]" "$B" | grep -qv " 0 issue" && fail "layout issues on the HUD with the options on"
  for l in "$A" "$B"; do no_errors "$l" || fail "errors in $(basename "$l")"; done
  return 0
}

stage_speech() {
  # What a player with Settings -> Access -> Read aloud hears, from `--speech-log`.
  local A="$D/front.log" B="$D/play.log" C="$D/rack.log" l
  gd --quit-after 9000 -- --speech-log --input-script="$ROOT/scripts/input/speech.txt" --profile=speech >"$A" 2>&1
  gd --quit-after 9000 -- --solo --zone=hub --speech-log --input-script="$ROOT/scripts/input/speech_play.txt" --profile=speech >"$B" 2>&1
  # Wick's rack, with the script of the stage "weapon-gift".
  gd --quit-after 9000 -- --solo --zone=hub --quest-at=22,24 --speech-log --console="quest first_light active 3" \
    --input-script="$ROOT/scripts/input/gift.txt" --profile=speech-rack >"$C" 2>&1
  for l in "$A" "$B" "$C"; do
    grep -q "\[input\] script done\|\[input\] quit" "$l" || fail "$(basename "$l"): the script did not finish"
    grep "unnamed focusable control" "$l" && fail "a control without a name (nodes/speech.rs: speech::name)"
    no_errors "$l" || fail "errors in $(basename "$l")"
  done
  heard() { grep -qE "\[speech\] $2" "$1" || fail "not said: $2"; }
  heard "$A" "focus \| (.*\. )?Play, button"
  heard "$A" "focus \| (.*\. )?Settings, button"
  heard "$A" "focus \| Settings\. Audio, tab, selected"
  heard "$A" "focus \| Master, [0-9]+%, slider"
  heard "$A" "value \| [0-9]+%"
  heard "$A" "focus \| Atmosphere, Full, button\. Mist, light and shade.* Off: the look without it"
  for l in Off Reduced Full; do heard "$A" "(focus|value) \| (Atmosphere, )?$l(, button.*)?$"; done
  heard "$A" "focus \| Seeing, selected"
  heard "$A" "focus \| High contrast, Off, button.* white text.* Default: Off"
  heard "$A" "focus \| High contrast, next, Off, button"
  heard "$A" "value \| On$"
  heard "$A" "value \| Off$"
  heard "$A" "focus \| Your first character\. Name, [A-Z][a-z]+, text field"
  heard "$A" "focus \| Another name, button"
  heard "$A" "value \| [A-Z][a-z]+$"
  heard "$A" "focus \| Another look, button"
  heard "$A" "focus \| Next, button"
  heard "$A" "focus \| Back, button"
  heard "$A" "focus \| Play as Wanderer .*Solo, button"
  heard "$A" "focus \| .*\. Server, .*text field"
  heard "$A" "status \| Connecting.*World code"
  [ "$(grep -c "\[speech\] status" "$A")" = 2 ] || fail "not said why the server can't be joined"
  heard "$A" "focus \| New character\. Name, [A-Z]"
  heard "$A" "focus \| Choose your character\. Wanderer"
  heard "$A" "focus \| .*text field"
  heard "$A" "focus \| .*Hair, tab"
  heard "$B" "focus \| (.*\. )?Inventory, tab, selected"
  heard "$B" "focus \| .*(Weapon:|Empty slot|Draught)"
  heard "$B" "focus \| Sort: Level, tab"
  heard "$B" "dialogue \| Wick Amberly: "
  heard "$B" "prompt \| talk to Wick Amberly: W key"
  heard "$B" "zone \| Lanternrest"
  heard "$B" "focus \| Paused\. Resume, button"
  heard "$C" "focus \| Wick's Training Rack\. Training Longblade"
  heard "$C" "focus \| .*Training Bow.*[Bb]ow"
  heard "$C" "focus \| .*Take"
  echo "   said: $(cat "$A" "$B" "$C" | grep -c "\[speech\] ") lines"
}

stage_sound-cues() {
  # scripts/input/sound_cues.txt spawns a Stonehorn beside the player, then walks away from a boss.
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg" A="$D/on.log" B="$D/off.log" l
  mkdir -p "$UD"
  echo '{"access":{"captions":true,"captions_all":true,"sound_cues":true}}' >"$UD/settings_cues.json"
  gd --quit-after 9000 -- --solo --invulnerable --exec="$ROOT/scripts/input/sound_cues.txt" --profile=cues >"$A" 2>&1
  gd --quit-after 9000 -- --solo --invulnerable --exec="$ROOT/scripts/input/sound_cues.txt" --profile=nocues >"$B" 2>&1
  for l in "$A" "$B"; do
    grep -q "\[dev\] finished" "$l" || fail "$(basename "$l"): the script did not finish"
    no_errors "$l" || fail "errors in $(basename "$l")"
  done
  grep -qE "\[caption\] \[Stonehorn: charge, (left|right)\]" "$A" || fail "no caption of an ordinary foe's wind-up with its direction"
  sed -n '/^\[dev\] foe/,/^\[dev\] boss$/p' "$A" | sed '/colossus/,$d' >"$D/foe.log"
  grep -q "boss roars" "$D/foe.log" && fail "a Stonehorn was told as a boss"
  sed -n '/^\[dev\] boss$/,$p' "$A" >"$D/boss.log"
  grep -qE "\[caption\] \[the Lantern Colossus roars, (left|right)" "$A" || fail "no caption of the boss's roar by name"
  grep -qE "\[caption\] \[Lantern Colossus winds up: [a-z ]+, right, far\]" "$D/boss.log" || fail "no caption of the boss's wind-up out of sight"
  grep -q "\[sign\] boss right" "$D/boss.log" || fail "no sign for a boss winding up out of sight"
  grep "\[caption\]" "$B" && fail "captions with the option off"
  # With the options off too: what strikes at us from out of view has its sign, and nothing else has.
  sed -n '/^\[dev\] boss$/,$p' "$B" | grep -q "\[sign\] boss right" || fail "no sign for a blow from out of view with the option off"
  grep "\[sign\]" "$B" | grep -vE "\[sign\] (boss|foe|shot) " && fail "other signs with the option off"
  return 0
}

stage_access-options() {
  local A="$D/set.log" B="$D/check.log"
  gd --quit-after 9000 -- --input-script="$ROOT/scripts/input/access_options.txt" --profile=access >"$A" 2>&1
  grep -q "\[input\] end" "$A" || fail "the access script did not finish"
  for p in see hear read speak hands time calm; do
    grep -q "\[access\] preset:$p=On" "$A" || fail "the preset '$p' was not turned on"
  done
  [ "$(grep -c "\[input\] focus: .*'Quick start'" "$A")" = 2 ] || fail "the page did not open on Quick start, or Left did not come back to it"
  grep -q "\[access\] shake=125%" "$A" || fail "the screen shake was not changed on the page"
  grep -q "\[access\] Motion, light: defaults restored" "$A" || fail "the page was not reset"
  grep "\[input\] focus" "$A" | tail -1 | grep -q "'Accessibility'" || fail "Back did not lead to the title's button"
  gd --quit-after 6000 -- --input-script="$ROOT/scripts/input/access_options_check.txt" --zone=hub --profile=access >"$B" 2>&1
  grep -q "\[input\] end" "$B" || fail "the check script did not finish"
  local L want
  L=$(grep "\[access\] in effect" "$B" | tail -1)
  # Every option of the table: what the presets set (the reset page's back at the defaults).
  for want in contrast=On large_text=Large ui_scale=100% colorblind=Blue_/_orange outline_me=White outline_foes=Orange outline_hazards=Magenta dim=50% atmosphere=Off weather=Off marker=On \
    captions=All sound_cues=On mono=On plain_font=On notice_time=200% speech=On speech_rate=100% \
    hold_attack=On auto_run=On jump=Always_full aim=Tap_to_toggle ability_mod=Tap_to_toggle wheel=Tap_to_toggle revive_toggle=Tap_to_toggle reel=Tap_to_toggle \
    damage=50% hazards=50% timing=200% windups=150% aim_assist=Strong \
    calm=Off flash_limit=Off shake=100% flashes=100% hitstop=100%; do
    [[ " ${L#*in effect: } " == *" $want "* ]] || fail "after the restart: $want not in effect: $L"
  done
  # The same setting in play, and the flag for one run (which saves nothing).
  grep -q "\[options\] in effect: .* preset=Custom lighting=High .* atmosphere=Off atmosphere_moves=false" "$B" || fail "the atmosphere is not off in play: $(grep "\[options\]" "$B")"
  local file="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/settings_access.json" was
  was=$(cat "$file")
  gd --quit-after 120 -- --solo --zone=hub --atmosphere=reduced --profile=access >"$D/flag.log" 2>&1
  grep -q "\[options\] in effect: .* atmosphere=Reduced atmosphere_moves=true" "$D/flag.log" || fail "--atmosphere=reduced is not in effect: $(grep "\[options\]" "$D/flag.log")"
  [ "$(cat "$file")" = "$was" ] || fail "--atmosphere changed the settings file"
  no_errors "$D/flag.log" || fail "errors in flag.log"
  grep -q "\[access\] preset:see=Off" "$B" || fail "the gamepad did not turn a preset off from the pause menu"
  sed -n '/back in the pause menu/,$p' "$B" | grep -q "\[input\] focus: .*PauseMenu.*'Accessibility'" || fail "B did not lead back to the pause menu's entry"
  grep -h "\[ui-check\]" "$A" "$B" | grep -v " 0 issue" && fail "layout issues"
  for l in "$A" "$B"; do no_errors "$l" || fail "errors in $(basename "$l")"; done
  return 0
}

stage_first-launch() {
  local A="$D/first.log" B="$D/again.log" P="$D/pad.log"
  ACCESS_STEP=1 gd --quit-after 6000 -- --input-script="$ROOT/scripts/input/first_launch.txt" --profile=first >"$A" 2>&1
  grep -q "\[input\] end" "$A" || fail "the script did not finish"
  grep "\[frontend\] screen" "$A" | head -1 | grep -q "screen Access" || fail "the step was not the first screen"
  grep "\[input\] focus" "$A" | head -1 | grep -q "'Continue'" || fail "Continue did not have the focus"
  grep -q "\[access\] preset:hands=On" "$A" && grep -q "\[access\] preset:see=On" "$A" || fail "the keys turned no preset on"
  grep -q "\[ui\] settings opened" "$A" || fail "More options did not open the settings"
  grep "\[frontend\] screen" "$A" | tail -1 | grep -q "screen Title" || fail "Continue did not lead to the title"
  grep "\[ui-check\]" "$A" | grep -v " 0 issue" && fail "layout issues"
  ACCESS_STEP=1 gd --quit-after 3000 -- --input-script="$ROOT/scripts/input/first_launch_again.txt" --profile=first >"$B" 2>&1
  grep -q "\[input\] end" "$B" || fail "the second script did not finish"
  grep -q "screen Access" "$B" && fail "the step came again"
  grep -q "\[frontend\] screen Title" "$B" || fail "no title on the second start"
  [ "$(grep -c "\[frontend\] screen NewCharacter" "$B")" = 2 ] || fail "Play and + New character did not both open the page of a new character"
  sed -n '/\[input\] dialog$/,/dialog done/p' "$B" | grep "focus:" | grep -vE "LineEdit|'Another name'|'Another look'|'Next'|'Back'" && fail "the focus left the New character page"
  [ "$(sed -n '/\[input\] dialog$/,/dialog done/p' "$B" | grep -c "focus: /")" = 6 ] || fail "no focus on the New character page"
  ACCESS_STEP=1 gd --quit-after 3000 -- --input-script="$ROOT/scripts/input/first_launch_pad.txt" --profile=firstpad >"$P" 2>&1
  grep -q "\[access\] first launch step done" "$P" || fail "one press of A did not leave the step"
  grep "\[input\] focus" "$P" | tail -1 | grep -q "'Play'" || fail "the gamepad did not reach the title"
  grep -q "\[access\] preset" "$P" && fail "the one press changed an option"
  for l in "$A" "$B" "$P"; do no_errors "$l" || fail "errors in $(basename "$l")"; done
  return 0
}

# settings_<profile>.json with these Access options, before the game starts.
access_settings() { # profile json
  local dir="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  mkdir -p "$dir" && echo "{\"access\":$2}" >"$dir/settings_$1.json"
}
# Seconds the wind-ups of log $1 (`--assist-log`) were set to with $2 others in the zone.
windups_of() { grep -oE "\[assist\] windup .* set=[0-9.]+ others=$2\$" "$1" | grep -oE "set=[0-9.]+" | cut -d= -f2; }
# And how long the whole ones really took.
windups_took() { grep -oE "\[assist\] windup e=[0-9]+ k=\S+ \S+ [0-9.]+s set=" "$1" | grep -oE "[0-9.]+s " | tr -d "s "; }

stage_assist() {
  # In the thorn pit, foes frozen: what the thorns take.
  thorns() { # name
    gd --quit-after 900 -- --solo --zone=rootwound --profile="$1" --console="freeze on; goto 600 430" >"$D/$1.log" 2>&1
    no_errors "$D/$1.log" || fail "errors in $1"
  }
  thorns th-usual
  access_settings th-half '{"hazards":50}'; thorns th-half
  access_settings th-none '{"hazards":0}'; thorns th-none
  local full half
  full=$(grep -m1 -oE "hurt by hazard dmg=[0-9]+" "$D/th-usual.log" | grep -oE "[0-9]+$")
  half=$(grep -m1 -oE "hurt by hazard dmg=[0-9]+" "$D/th-half.log" | grep -oE "[0-9]+$")
  [ "${full:-0}" -ge 2 ] || fail "the thorns took nothing (${full:-no hit})"
  [ "${half:-0}" = $(((full + 1) / 2)) ] || fail "half the thorns' $full is not ${half:-nothing}"
  grep -q "\[assist\] Hazard: $full -> 0" "$D/th-none.log" || fail "thorns at 0 % did not push back"
  grep -q "hurt by hazard" "$D/th-none.log" && fail "thorns at 0 % hurt"
  # One kind of foe: its blows and its wind-ups, with and without.
  local C=(--solo --bot --fight --zone=rootwound --enemies=stonehorn --respawn=12 --hit-mul=2 --seed=7 --assist-log)
  gd --quit-after 3000 -- "${C[@]}" --profile=usual >"$D/usual.log" 2>&1
  access_settings eased '{"damage_taken":50,"timing":200,"windups":150,"aim_assist":"strong"}'
  gd --quit-after 3000 -- "${C[@]}" --profile=eased >"$D/eased.log" 2>&1
  grep "\[assist\]" "$D/usual.log" | grep -qv "windup" && fail "something was eased without an option"
  local blow
  blow=$(grep -m1 -oE "\[assist\] Blow: [0-9]+ -> [0-9]+" "$D/eased.log") || fail "no blow was eased"
  echo "$blow" | awk '{ exit $5 != int(($3 + 1) / 2) }' || fail "not half: $blow"
  local w0 w1
  w0=$(windups_took "$D/usual.log" | sort -n | head -1); w1=$(windups_took "$D/eased.log" | sort -n | head -1)
  echo "   thorns $full -> $half -> 0, $blow, shortest wind-up ${w0}s -> ${w1}s"
  # (0.7 s and 1.05 s: enemies.json, stonehorn.)
  awk -v a="$w0" -v b="$w1" 'BEGIN { exit !(a >= 0.66 && a <= 0.74 && b >= 1.01 && b <= 1.10) }' || fail "wind-ups are not 0.70 s and 1.05 s"
  for l in usual eased; do
    poses_held "$D/$l.log" || fail "$l: a foe rests while winding up"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
}

stage_assist-coop() {
  SIM="--enemies=stonehorn --respawn=6" start_server
  # Ann has every assist on and simulates the zone; Bob, who has none, comes in later.
  access_settings asc-a '{"damage_taken":50,"hazards":0,"timing":300,"windups":150,"aim_assist":"strong"}'
  local C=(--connect="$URL" --world=asc --zone=rootwound --bot --stay --fight --enemies=stonehorn --respawn=6 --hit-mul=4 --assist-log)
  # (Ann cannot die: gone before the first kill, there would be none both are paid for.)
  gd -- "${C[@]}" --name=Ann --invulnerable --profile=asc-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "\[assist\] windup .* others=0" 300 || fail "no wind-up while Ann was alone"
  gd -- "${C[@]}" --name=Bob --profile=asc-b >"$D/b.log" 2>&1 &
  local B=$!
  # (A full charge, 17 or more: merely touching one is less.)
  wait_log "$D/b.log" "hurt by e=[0-9]* dmg=\(1[7-9]\|[2-9][0-9]\)" 900 ||
    fail "Bob's blows are not the full ones ($(grep -oE "hurt by e=[0-9]+ dmg=[0-9]+" "$D/b.log" | grep -oE "[0-9]+$" | sort -nu | paste -sd' '))"
  wait_log "$D/b.log" "XP from a kill" 400 || fail "Bob got nothing for a kill"
  # Three wind-ups on Bob's screen.
  local k
  for k in $(seq 300); do [ "$(windups_of "$D/b.log" 1 | wc -l)" -ge 3 ] && break; sleep 0.2; done
  stop_client "$B"; stop_client "$A"
  local alone both seen
  alone=$(windups_of "$D/a.log" 0 | sort -u | paste -sd' ')
  both=$(windups_of "$D/a.log" 1 | sort -u | paste -sd' ')
  # (Bob's screen may still see the end of one that began before he came: from the second on.)
  seen=$(windups_of "$D/b.log" 1 | tail -n +2 | sort -n | tail -1)
  echo "   wind-ups: Ann alone ${alone}s, with Bob ${both:-?}s; the longest on Bob's screen ${seen:-?}s"
  [ "$alone" = 1.05 ] && [ "$both" = 0.70 ] && awk -v s="${seen:-9}" 'BEGIN { exit !(s <= 0.71) }' || fail "the wind-ups did not go back to the usual length for Bob"
  # Full blows for Bob: none eased, and as hard as Ann's were before her option.
  grep "\[assist\]" "$D/b.log" | grep -qv "windup" && fail "Ann's options eased something for Bob"
  local hers his
  hers=$(sed -n '/player joined: Bob/,$p' "$D/a.log" | grep -m1 -oE "Blow: [0-9]+" | grep -oE "[0-9]+")
  his=$(grep -oE "hurt by e=[0-9]+ dmg=[0-9]+" "$D/b.log" | grep -oE "[0-9]+$" | sort -n | tail -1)
  # (Two players: a stonehorn's charge is 17 raw for level 1 without armour, 14 alone.)
  echo "   a blow: Ann ${hers:-?} before her option, Bob ${his:-?}"
  [ "${his:-0}" -ge 17 ] || fail "Bob's blows are not the full ones (${his:-none})"
  # Same kills, same XP.
  xps() { grep -E "\[combat\] kill e=|XP from a kill" "$1" | awk '/kill e=/ { k=$3 " " $4; next } k { print k, $2; k="" }' | sort -u; }
  xps "$D/a.log" >"$D/a.xp"; xps "$D/b.log" >"$D/b.xp"
  local n
  n=$(join -j1 <(tr ' ' _ <"$D/a.xp" | sed 's/_+/ /' | sort) <(tr ' ' _ <"$D/b.xp" | sed 's/_+/ /' | sort) | tee "$D/both.xp" | wc -l)
  [ "$n" -ge 1 ] || fail "no kill both were paid for"
  awk '$2 != $3 { exit 1 }' "$D/both.xp" || fail "different XP for the same kill: $(cat "$D/both.xp")"
  echo "   $n shared kill(s), same XP: $(paste -sd';' "$D/both.xp")"
  for l in a b; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_trials-pilot-lantern() {
  start_server
  local Z=trial-l-b0b-5-0
  # (Roles reversed: Bravo, who came second, carries the lantern.)
  local C=(--connect="$URL" --world=trpl --zone=$Z --pilot --pilot-level=5 --pilot-wait=2 --pilot-solo-minded --pilot-roles-reversed)
  gd -- "${C[@]}" --name=Alpha --pilot-seed=3 --profile=trpl-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "zone welcome: zone=$Z" 300 || fail "Alpha did not get in"
  gd -- "${C[@]}" --name=Bravo --pilot-seed=4 --profile=trpl-b >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/server.log" "\[trial\] started: Gloam Crossing with 2 player(s)" 600 || fail "the pilots never rang the bell together"
  wait_log "$D/server.log" "\[trial\] lantern taken by #$(wid "$D/b.log")" 600 || fail "Bravo never took the lantern"
  local bites=0
  for _ in $(seq 1500); do
    grep -q "\[trial\] the gloom bites" "$D/a.log" "$D/b.log" 2>/dev/null && grep -q "\[trial\] the bearer was hit: flame" "$D/server.log" 2>/dev/null && { bites=1; break; }
    sleep 0.2
  done
  [ $bites = 1 ] || { grep "\[pilot\] at\|\[trial\] status" "$D/a.log" | tail -4; fail "no gloom damage and bearer hit within the run"; }
  # The dimmed flame reaches the other client through the run's state.
  local F
  F=$(grep -o "the bearer was hit: flame [0-9]*" "$D/server.log" | head -1 | grep -oE "[0-9]+$")
  wait_log "$D/b.log" "\[trial\] status Running .* flame=$F " 300 || wait_log "$D/b.log" "\[trial\] status Running .* flame=[0-8][0-9]\? " 60 || fail "Bravo never saw the flame dim ($F)"
  # The bell and the lantern were heard on both clients (the other one from the run's state).
  wait_log "$D/b.log" "\[audio\] .*played: .*trial_bell=" 300 || fail "Bravo never heard the bell"
  wait_log "$D/b.log" "\[audio\] .*played: .*trial_lantern=" 300 || fail "Bravo never heard the lantern taken"
  for l in a b; do
    wait_log "$D/$l.log" "\[trial\] result $Z " 900 || { grep "\[pilot\] at\|\[trial\] status" "$D/$l.log" | tail -4; fail "$l: the run never came to its result"; }
  done
  stop_client "$A"; stop_client "$B"
  for l in a b; do
    # The run, from its start (the other client hears of it) to its result: trading is fine after.
    sed -n '/\[trial\] phase Running (heard)/,/\[trial\] result /p' "$D/$l.log" >"$D/$l.run"
    head -1 "$D/$l.run" | grep -q "\[trial\]" && tail -1 "$D/$l.run" | grep -q "\[trial\] result " || fail "$l: no whole run in the log"
    ! grep -q "\[coop\] prompt: Up: trade" "$D/$l.run" || fail "$l: a trade prompt showed mid-run"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
  echo "   gloom bites: $(cat "$D/a.log" "$D/b.log" | grep -c "gloom bites"), bearer hits: $(grep -c "the bearer was hit" "$D/server.log")"
}

stage_critical-path() {
  # zone:level (crates/sim/data/zone_levels.json), the story's order; arenas end at the boss's fall.
  local Z="mossgate_walk:3 rootwound:5 sunken_belfry:8 hollow_drop:14 prism_chimney:18 echo_pools:22 glimmer_hall:26 shardcrown_arena:30 cinder_gate:32 slag_galleries:34 bellows_shaft:36 crucible_hall:38 cinder_lift:40 wraith_arena:42 gale_stair:44 windbreak_gallery:45 chime_spires:46 banner_bridges:47 breathing_hall:48 sough_arena:50 weeping_steps:51 tidelocks:53 wreckers_row:54 bell_deeps:56 false_harbour:58 loose_stair:59 upside_row:61 slack_lines:62 long_plumb:64 great_balance:66 long_rope:67 covered_rooms:69 rafter_walk:70 clock_case:72 last_shutter:74"
  local zl z lv secs L bad=0
  echo "   zone level downs hits kills result"
  for zl in $Z; do
    z="${zl%%:*}"; lv="${zl##*:}"; L="$D/$z.log"
    # A boss gets 25 minutes: about six attempts of 3-5 minutes (the bosses' target: a
    # mediocre player wins within 3-6 attempts; docs/GAMEPLAY.md "Bosses, measured"). The bot dodges
    # by dice and never learns, so now and then it loses them all, with a few per cent left. Then it
    # does what a player does: it goes to the forge, and gets 25 minutes more. No god mode either way.
    # (CRITICAL_SECS=60: the first 25 minutes as one, to see the second part.)
    secs=240; case "$z" in *arena | false_harbour | great_balance | last_shutter) secs="${CRITICAL_SECS:-1500}" ;; esac
    gd --quit-after 120000 -- --solo --zone="$z" --pilot --pilot-sweep=$secs --pilot-level="$lv" --pilot-seed="$lv" --profile="cp-$z" >"$L" 2>&1
    local over res
    over=$(grep -a "\[pilot\] sweep over" "$L" | tail -1)
    res=ok
    case "$z $over" in
      *"arena "*boss_down=false* | false_harbour*boss_down=false* | great_balance*boss_down=false* | last_shutter*boss_down=false*)
        no_errors "$L" >/dev/null || { echo "   $z $lv errors in the first fight"; bad=$((bad + 1)); }
        echo "   $z $lv $(echo "$over" | grep -o "downs=[0-9]*" | cut -d= -f2) downs in the gear one finds, not beaten: to the forge"
        L="$D/$z-forged.log"
        gd --quit-after 120000 -- --solo --zone="$z" --pilot --pilot-gear=forged --pilot-sweep=1500 --pilot-level="$lv" --pilot-seed="$lv" --profile="cpf-$z" >"$L" 2>&1
        grep -q "\[pilot\] wears " "$L" && ! grep -q "wears no forged gear" "$L" || fail "$z: no forged gear for level $lv"
        over=$(grep -a "\[pilot\] sweep over" "$L" | tail -1)
        ;;
    esac
    [ -n "$over" ] || res="no sweep (crash or hang)"
    # (A zone without foes, like the Cinder Lift's shaft, reports left=0 at once.)
    [ "$(grep -c "\[combat\] kill" "$L")" -ge 1 ] || echo "$over" | grep -q "left=0 " || res="${res/ok/}no kills"
    case "$z" in *arena | false_harbour | great_balance | last_shutter) echo "$over" | grep -q "boss_down=true" || res="${res/ok/}boss not beaten, in forged gear either" ;; esac
    no_errors "$L" >/dev/null || res="${res/ok/}errors"
    echo "   $z $lv $(echo "$over" | grep -o "downs=[0-9]*" | cut -d= -f2) $(echo "$over" | grep -o "hits=[0-9]*" | cut -d= -f2) $(grep -c "\[combat\] kill" "$L") $res"
    [ "$res" = ok ] || bad=$((bad + 1))
  done
  [ $bad = 0 ] || fail "$bad zone(s) of the main path failed (see the table)"
}

stage_trials-week() {
  local L="$D/w.log"
  gd --quit-after 16000 -- --solo --zone=hub --trial-open=f --trial-bot --trial-leave --trial-quit --trial-week-turns --bot --fight --invulnerable --hit-mul=20 --profile=trial-week >"$L" 2>&1
  grep -q "\[trial\] test: the week turns mid-run" "$L" || fail "the week never turned mid-run"
  grep -qE "\[trial\] counted in week ([0-9]+) \(now ([0-9]+)\)" "$L" || fail "no week on the result"
  local W N
  W=$(grep -oE "counted in week [0-9]+" "$L" | grep -oE "[0-9]+$")
  N=$(grep -oE "\(now [0-9]+\)" "$L" | grep -oE "[0-9]+")
  [ "$N" -eq $((W + 1)) ] || fail "the run was not counted in the week it began ($W, now $N)"
  grep -qE "\[trial\] reward .*featured=true" "$L" || { grep "\[trial\] reward" "$L"; fail "the featured bonus was lost across the week's end"; }
  no_errors "$L" || fail "errors in the week-turn run"
}

stage_trials-abandon() {
  start_server
  local Z=trial-l-a11-5-0
  local C=(--connect="$URL" --world=trab --bot --fight --invulnerable --hit-mul=20 --trial-bot)
  # Alpha starts a run, fights in, then leaves mid-run: the zone is empty, the server keeps its
  # memory (the open start gate, the felled foes).
  gd --quit-after 20000 -- "${C[@]}" --zone=$Z --name=Alpha --trial-abandon=12 --profile=trab-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/server.log" "\[trial\] started: " 300 || fail "Alpha's run never started"
  wait_log "$D/a.log" "\[trial\] bot abandons the run" 600 || fail "Alpha never left mid-run"
  wait_log "$D/a.log" "\[zone\] entered hub" 300 || fail "Alpha did not get back to the hub"
  # Bravo comes in by the same run id (as a stale link or a reconnect would).
  gd --quit-after 3000 -- "${C[@]}" --zone=$Z --name=Bravo --profile=trab-b >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/b.log" "\[trial\] abandoned run $Z" 300 || { grep "\[trial\]\|zone welcome" "$D/b.log" | tail -5; fail "Bravo was let into the abandoned run"; }
  wait_log "$D/b.log" "\[zone\] entered hub" 300 || fail "Bravo was not sent back to the Trial Gate"
  stop_client "$A"; stop_client "$B"
  ! grep -q "\[trial\] bell rung" "$D/b.log" || fail "Bravo rang the bell of an abandoned run"
  for l in a b; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

# ---- Lodgings (docs/LODGINGS.md) --------------------------------------------------------------
# Hash of the room a log last showed (`hash=XXXXXXXX` of the last matching line).
lodge_hash() { grep -o "$2.*hash=[0-9a-f]*" "$1" | tail -1 | sed 's/.*hash=//'; }

stage_lodge-solo() {
  local L1="$D/decorate.log" L2="$D/check.log"
  # Odile's quest is active: going home and placing a piece are its first two objectives.
  gd --quit-after 3000 -- --solo --zone=hub --lodge-decorate=sparse --lodge-quit --quest-done=first_light,moss_and_teeth,kindred_flames --quest-start=a_place_of_your_own --profile=lodge-solo >"$L1" 2>&1
  grep -q "\[quest\] progress a_place_of_your_own #1 1/1" "$L1" || fail "placing a furnishing did not count for Odile's quest"
  grep -q "\[lodge\] entered lodge-0 (owner #0, mine" "$L1" || fail "never entered the own lodging"
  grep -qE "\[lodge\] decorated sparse: bought=[0-9]+ placed=6 refused=0" "$L1" || { grep "\[lodge\]" "$L1" | tail -5; fail "the sparse plan was not placed"; }
  grep -q "\[lodge\] bot done" "$L1" || fail "the decorating bot did not finish"
  local H
  H=$(lodge_hash "$L1" "\[lodge\] decorated")
  [ -n "$H" ] || fail "no layout hash"
  gd --quit-after 1500 -- --solo --zone=hub --lodge-check --profile=lodge-solo >"$L2" 2>&1
  grep -qE "\[lodge\] room check: items=6 wall=0 floor=0 .* hash=$H" "$L2" || { grep "\[lodge\]" "$L2" | tail -3; fail "the room changed after a restart (want hash $H)"; }
  # Tell Odile: the quest completes and its five furnishings are earned.
  local L3="$D/odile.log"
  gd --quit-after 1500 -- --solo --zone=hub --bot --route= --quest-talk=odile@2 --profile=lodge-solo >"$L3" 2>&1
  grep -q "\[quest\] complete a_place_of_your_own" "$L3" || fail "Odile's quest did not complete"
  [ "$(grep -c "\[lodge\] earned furnishing" "$L3")" -eq 5 ] || fail "the quest's five furnishings were not earned"
  for l in "$L1" "$L2" "$L3"; do no_errors "$l" || fail "errors in $(basename "$l")"; done
  echo "   room hash $H after a restart; Odile's quest done"
}

# Alpha owns the room and edits it live; visitors knock at the hub door.
lodge_owner() { # tag log extra-flags...
  local T="$1" LOG="$2"; shift 2
  gd --quit-after 40000 -- --connect="$URL" --world="lodge$T" --zone=hub --name=Alpha --bot --route= --invulnerable "$@" --profile="lodge$T-a" >"$LOG" 2>&1 &
  LODGE_A=$!
}
lodge_visitor() { # tag name log extra-flags...
  local T="$1" N="$2" LOG="$3"; shift 3
  gd --quit-after 40000 -- --connect="$URL" --world="lodge$T" --zone=hub --name="$N" --bot --route= --invulnerable "$@" --profile="lodge$T-$N" >"$LOG" 2>&1 &
  LODGE_V=$!
}

# -- instruments (docs/INSTRUMENTS.md) --

stage_music-input() {
  local L="$D/music.log"
  gd --quit-after 9000 -- --solo --zone=hub --music-give=whistle --profile=music-in --input-script="$ROOT/scripts/input/music.txt" >"$L" 2>&1
  grep -q "\[input\] end" "$L" || fail "the script did not finish"
  st() { grep "\[input\] state $1:" "$L" | tail -1; }
  has() { [[ "$(st "$1")" == *"$2"* ]] || fail "$1: expected $2, got: $(st "$1")"; }
  at() { st "$1" | grep -oE "pos=[^ ]* facing=[^ ]* swings=[^ ]*"; }
  has start "blank=false music: out=- "
  has out "blank=true music: out=whistle notes=0 "
  # (I is no note key: it does nothing.)
  has played "out=whistle notes=5 held=0"
  has two-held "notes=7 held=2"
  has one-held "held=1"
  has none-held "held=0"
  has beat "beat=2"
  has no-beat "beat=0"
  has chatting "blank=false music: out=whistle notes=9 held=0"
  has after-chat "blank=true music: out=whistle notes=10 held=0"
  grep -q "\[music\] recorded .* notes=3 " "$L" || fail "nothing was recorded"
  has book "blank=false music: out=whistle notes=14 held=0"
  has book-closed "blank=true music: out=whistle"
  has away "screen=none tool=none blank=false music: out=- "
  [ "$(at start)" = "$(at away)" ] || fail "keys reached the game: $(at start) -> $(at away)"
  [ "$(at moved)" != "$(at away)" ] || fail "the game took no input after"
  has pad-out "blank=true music: out=whistle notes=0 "
  has pad-played "notes=8 held=0"
  has pad-held "held=1"
  has pad-let-go "held=0"
  has pad-away "screen=none tool=none blank=false music: out=- "
  [ "$(at pad-out)" = "$(at pad-away)" ] || fail "the gamepad reached the game"
  [ "$(at pad-moved)" != "$(at pad-away)" ] || fail "the stick did nothing after"
  no_errors "$L" || fail "errors in the instruments script"
}

stage_music-one-hand() {
  local h L want
  st() { grep "\[input\] state $1:" "$L" | tail -1; }
  has() { [[ "$(st "$1")" == *"$2"* ]] || fail "$h $1: expected $2, got: $(st "$1")"; }
  at() { st "$1" | grep -oE "pos=[^ ]* facing=[^ ]* swings=[^ ]*"; }
  for h in left_keys right_keys left_pad right_pad; do
    L="$D/$h.log"
    settings_for "mu1-$h" '{"access":{"asked":true,"speech":true}}'
    gd --quit-after 9000 -- --solo --zone=hub --music-give=whistle --music-log --speech-log --profile="mu1-$h" --input-script="$ROOT/scripts/input/one_hand_music_$h.txt" >"$L" 2>&1
    grep -q "\[input\] quit" "$L" || fail "$h: the script did not finish"
    [ "$(at start)" != "$(at running)" ] || fail "$h: a tap did not run on"
    has out "blank=true music: out=whistle notes=0 "
    [ "$(at out)" = "$(at standing)" ] || fail "$h: runs on with an instrument out"
    # Middle C D E G A (then the lowest C on the keys) and the C above, the same C with the octave
    # or the sharp tapped, and without.
    case "$h" in
      *_keys) want="12 14 16 19 21 0 24 13 12"
        has latched "sharp=true"; has unlatched "sharp=false" ;;
      *) want="12 14 16 19 21 24 24 0 12"
        has latched "octave=1 "; has other "octave=-1 "; has unlatched "octave=0 " ;;
    esac
    [ "$(grep -oE "\[music-test\] play .*note=[0-9]+" "$L" | grep -oE "[0-9]+$" | head -9 | xargs)" = "$want" ] ||
      fail "$h: other notes than $want: $(grep -oE "\[music-test\] play .*note=[0-9]+" "$L" | grep -oE "[0-9]+$" | xargs)"
    ! sed -n '/\[input\] the notes/,/state played/p' "$L" | grep "\[speech\]" || fail "$h: the voice reads the notes"
    has played "held=0"
    has full "full=true"
    has beat "beat=2"; has beat "full=false"
    has no-beat "beat=0"
    has book "blank=false music: out=whistle"
    has book-closed "blank=true music: out=whistle"
    has away "screen=none tool=none blank=false music: out=- "
    # (Two frames of a jump or a swing would show in the place or the count.)
    [ "$(at standing)" = "$(at away)" ] && [ "$(at away)" = "$(at after)" ] || fail "$h: a key reached the game: $(at standing) -> $(at away) -> $(at after)"
    [ "$(at moved)" != "$(at after)" ] || fail "$h: the game took no input after"
    no_errors "$L" || fail "$h: errors in the run"
  done
}

music_client() { # name flags... -> MUSIC_PID, $D/name.log
  local n=$1; shift
  gd -- --connect="$URL" --world=band --name="$n" --profile="mu-$n" --zone=hub --music-log "$@" >"$D/$n.log" 2>&1 &
  MUSIC_PID=$!
}

# How long after they were played notes were heard: `music_timing player listener ms spread least`
# fails unless the median is within 30 ms of ms and 9 of 10 notes within `spread` of the median.
# (Both processes read the same machine's clock. A busy machine draws frames late, and a note sounds in the
# first frame after its time: how far into that frame it was is no lateness of the game's, what comes on top
# of it (a message that arrived too late, a wrong clock) is. docs/INSTRUMENTS.md has the measured spread.)
music_timing() {
  python3 - "$D/$1.log" "$D/$2.log" "$3" "$4" "$5" <<'PY' || fail "$2 did not hear $1 in time"
import re, statistics, sys
def notes(f, what):
    return [(int(m[1]), float(m[2])) for m in
            re.finditer(r"\[music-test\] %s.*?note=(\d+) unix=([\d.]+)" % what, open(f).read())]
want, spread, least = map(float, sys.argv[3:6])
me = re.search(r"welcome: id=(\d+)", open(sys.argv[1]).read())[1]
played = notes(sys.argv[1], "play")
heard = [(int(m[1]), float(m[2]) - max(0, min(float(m[3]), float(m[4]) - 17)))
         for m in re.finditer(rf"\[music-test\] hear from=#{me} note=(\d+) unix=([\d.]+) off_ms=(-?[\d.]+) "
                              r"frame_ms=([\d.]+)", open(sys.argv[2]).read())]
off = []
for note, at in heard:
    # The press of this note nearest to when it should have been (a late joiner misses the first).
    near = min((at - t for n, t in played if n == note), key=lambda d: abs(d - want), default=None)
    if near is not None and abs(near - want) < 1000:
        off.append(near)
if len(off) < least:
    sys.exit(f"   only {len(off)} of {len(played)} notes heard")
mid = statistics.median(off)
wide = sorted(abs(o - mid) for o in off)[int(0.9 * (len(off) - 1))]
print(f"   {len(off)} of {len(played)} notes, {mid:.0f} ms after they were played (wanted {want:.0f}), 9 of 10 within {wide:.1f} ms")
sys.exit(0 if abs(mid - want) <= 30 and wide <= spread else 1)
PY
}

stage_music-duet() {
  start_server
  # (Captions: Ann has all of them, Bob the important ones.)
  settings_for mu-Ann '{"access":{"asked":true,"captions":true,"captions_all":true}}'
  settings_for mu-Bob '{"access":{"asked":true,"captions":true}}'
  music_client Ann --music-bot=lute --music-notes=30
  local A=$MUSIC_PID
  music_client Bob --music-bot=fiddle --music-notes=30
  local B=$MUSIC_PID
  wait_log "$D/Ann.log" "\[music\] took out lute" 200 || fail "Ann never played"
  for _ in $(seq 150); do [ "$(grep -c "music-test\] hear" "$D/Ann.log")" -ge 30 ] && [ "$(grep -c "music-test\] hear" "$D/Bob.log")" -ge 30 ] && break; sleep 0.2; done
  stop_client "$A"; stop_client "$B"
  music_timing Ann Bob 250 35 28; music_timing Bob Ann 250 35 28
  [ "$(grep -c "\[caption\] \[music: a fiddle" "$D/Ann.log")" = 1 ] || fail "not one caption when Bob begins to play"
  [ "$(grep -c "\[caption\] \[music" "$D/Ann.log")" = 1 ] || fail "Ann's own notes have captions"
  ! grep "\[caption\] \[music" "$D/Bob.log" || fail "music is not an important caption"
  # To a beat, one of them behind a network with 60 ms and up to 80 ms more each way.
  music_client Cid --music-bot=drum --music-beat=3 --music-notes=60
  local C=$MUSIC_PID
  music_client Dora --music-bot=bars --music-beat=3 --music-notes=60 --netsim=60,80
  local E=$MUSIC_PID
  wait_log "$D/Dora.log" "music-test\] hear" 250 || fail "Dora heard nothing"
  music_client Late
  local F=$MUSIC_PID
  # One whose first tick comes so late that everybody's answers are read in it.
  music_client Slow --slow-start=2000
  local G=$MUSIC_PID
  wait_log "$D/Late.log" "\[music\] beat tempo=3" 150 || fail "the late joiner does not know the beat"
  wait_log "$D/Late.log" "\[music\] Cid took out drum" 150 || fail "the late joiner does not know who plays"
  for l in Late Slow; do
    wait_log "$D/$l.log" "music-test\] hear" 150 || fail "the late joiner $l hears nothing"
  done
  for _ in $(seq 100); do [ "$(grep -c "music-test\] hear" "$D/Cid.log")" -ge 58 ] && break; sleep 0.2; done
  # A bar at 120 beats a minute is 2000 ms.
  music_timing Cid Dora 2000 40 50; music_timing Dora Cid 2000 40 50; music_timing Cid Late 2000 40 5
  # Both newcomers hear both players.
  music_timing Dora Late 2000 40 5; music_timing Cid Slow 2000 40 5; music_timing Dora Slow 2000 40 5
  grep -q "\[music\] played together with" "$D/Cid.log" || fail "playing together was not noticed"
  stop_client "$C"; stop_client "$E"; stop_client "$F"; stop_client "$G"
  for l in Ann Bob Cid Dora Late Slow; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_music-leave() {
  start_server
  settings_for mu-Eve '{"access":{"asked":true,"captions":true,"captions_all":true}}'
  music_client Ann --music-bot=fiddle --music-notes=6 --music-hold
  local A=$MUSIC_PID
  music_client Bob --music-watch
  local B=$MUSIC_PID
  music_client Eve --music-watch --music-mute=Ann
  local E=$MUSIC_PID
  wait_log "$D/Bob.log" "music-test\] now .*held=1 .*others=1" 250 || fail "Bob never heard Ann's held note"
  stop_client "$A" KILL
  wait_log "$D/Bob.log" "\[music\] #[0-9]* is gone, silenced" 100 || fail "Ann's note was not ended"
  sleep 1
  grep "music-test\] now" "$D/Bob.log" | tail -1 | grep -q "held=0 .*others=0" || fail "a note hangs: $(grep "music-test\] now" "$D/Bob.log" | tail -1)"
  grep -q "music-test\] hear" "$D/Eve.log" && fail "Eve hears a player she muted"
  ! grep "\[caption\] \[music" "$D/Eve.log" || fail "a muted player has a caption"
  grep -q "\[music\] Ann took out fiddle" "$D/Eve.log" || fail "Eve never saw Ann play"
  stop_client "$E"
  # Ann comes back, plays, and changes to another instrument; Rover walks to the next zone and home
  # again meanwhile. Bob hears every note, Rover hears Ann again.
  mv "$D/Ann.log" "$D/Ann1.log"
  local HEARD
  HEARD=$(grep -c "music-test\] hear" "$D/Bob.log")
  gd -- --connect="$URL" --world=band --name=Rover --profile=mu-Rover --zone=hub --music-log --bot --route=2,1 >"$D/Rover.log" 2>&1 &
  local R=$!
  wait_log "$D/Rover.log" "\[net\] zone welcome: zone=hub" 200 || fail "Rover never got in"
  music_client Ann --music-bot=fiddle --music-then=drum --music-notes=200
  A=$MUSIC_PID
  wait_log "$D/Bob.log" "\[music\] Ann took out drum" 400 || fail "Bob never saw Ann change instrument"
  local N
  N=$(grep -c "music-test\] hear" "$D/Bob.log")
  [ $((N - HEARD)) -ge 95 ] || fail "Bob heard only $((N - HEARD)) of Ann's first 100 notes"
  wait_log "$D/Rover.log" "entered hub from" 300 || fail "Rover never came home"
  wait_log "$D/Ann.log" "music-test\] played all" 300 || fail "Ann did not finish"
  sleep 1
  N=$(grep -c "music-test\] hear" "$D/Bob.log")
  [ $((N - HEARD)) -ge 190 ] || fail "Bob heard only $((N - HEARD)) of Ann's 200 notes"
  N=$(sed -n '/entered hub from/,$p' "$D/Rover.log" | grep -c "music-test\] hear")
  [ "$N" -ge 5 ] || fail "Rover is deaf to Ann after coming home ($N notes)"
  stop_client "$A"; stop_client "$B"; stop_client "$R"
  # A blow puts it away.
  gd --quit-after 2400 -- --solo --zone=hub --profile=mu-hurt --music-bot=drum --music-notes=200 --hurt-self=6 >"$D/hurt.log" 2>&1
  grep -q "\[music\] put away drum .*fight" "$D/hurt.log" || fail "a blow did not put the drum away"
  for l in Ann Bob Eve Rover hurt; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_music-tunes() {
  start_server
  music_client Bob --music-watch
  local B=$MUSIC_PID
  music_client Ann --music-bot=whistle --music-notes=12 --music-give-tune --music-quit=2
  local A=$MUSIC_PID
  # (Meanwhile: a sheet to the beat, alone.)
  gd -- --solo --zone=hub --profile=mu-tune --music-bot=bars --music-beat=3 --music-give --music-tune=brans_second_hammer --music-notes=60 --challenge-day=20812 --challenge-set=tunes:1 >"$D/tune.log" 2>&1 &
  local T=$!
  wait_log "$D/Bob.log" "\[music\] Ann gave '" 250 || fail "Bob got no tune"
  wait "$A"
  stop_client "$B"
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  grep -q '"own": *\[ *{' "$UD"/characters_mu-Ann/*.json || grep -Pzq '"own":\s*\[\s*\{' "$UD"/characters_mu-Ann/*.json || fail "Ann's recording is not in her save"
  grep -Pzq '"waiting":\s*\[\s*\{' "$UD"/characters_mu-Bob/*.json || fail "the tune is not in Bob's save"
  wait_log "$D/tune.log" "\[music\] finished brans_second_hammer hits=[0-9]* of=[0-9]*" 300 || fail "the tune never ended"
  grep -q "by heart" "$D/tune.log" || fail "playing it well did not count: $(grep "\[music\] finished" "$D/tune.log")"
  wait_log "$D/tune.log" "\[challenge\] paid daily 20812/0 " 60 || fail "the tune did not count for the challenge"
  stop_client "$T"
  for l in Ann Bob tune; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_lodge-visit() {
  start_server
  lodge_owner v "$D/a.log" --lodge-home --lodge-wait=2 --lodge-edits=6
  local A=$LODGE_A
  wait_log "$D/a.log" "\[lodge\] entered lodge-" 300 || fail "Alpha never went home"
  lodge_visitor v Bravo "$D/b.log" --lodge-visit=Alpha
  local B=$LODGE_V
  wait_log "$D/b.log" "\[lodge\] knocking on Alpha's door" 300 || fail "Bravo never knocked"
  wait_log "$D/b.log" "\[lodge\] Alpha opened the door" 300 || fail "Alpha never let Bravo in"
  wait_log "$D/b.log" "\[lodge\] entered lodge-.*(owner #" 300 || fail "Bravo never entered the room"
  wait_log "$D/a.log" "\[lodge\] edits done" 600 || fail "Alpha's edits did not finish"
  local H
  H=$(lodge_hash "$D/a.log" "\[lodge\] edits done")
  wait_log "$D/b.log" "\[lodge\] layout from #[0-9]*: .*hash=$H" 300 || { grep "\[lodge\] layout from" "$D/b.log" | tail -3; fail "Bravo never saw Alpha's last edit ($H)"; }
  local N
  N=$(grep -c "\[lodge\] layout from #" "$D/b.log")
  [ "$N" -ge 4 ] || fail "Bravo saw only $N layouts (live edits not followed)"
  stop_client "$A"; stop_client "$B"
  for l in a b; do no_errors "$D/$l.log" || fail "errors in $l"; done
  echo "   Bravo followed $N layouts to hash $H"
}

stage_lodge-owner-leaves() {
  start_server
  lodge_owner l "$D/a.log" --lodge-home --lodge-wait=2 --lodge-edits=2 --lodge-leave-after=2
  local A=$LODGE_A
  wait_log "$D/a.log" "\[lodge\] entered lodge-" 300 || fail "Alpha never went home"
  lodge_visitor l Bravo "$D/b.log" --lodge-visit=Alpha
  local B=$LODGE_V
  wait_log "$D/a.log" "\[lodge\] edits done" 600 || fail "Alpha's edits did not finish"
  local H
  H=$(lodge_hash "$D/a.log" "\[lodge\] edits done")
  wait_log "$D/a.log" "\[lodge\] owner walks out" 300 || fail "Alpha never walked out"
  wait_log "$D/b.log" "\[lodge\] the owner #[0-9]* is not in the room (elsewhere): keeping layout rev=[0-9]* hash=$H" 300 || { grep "\[lodge\]" "$D/b.log" | tail -4; fail "Bravo did not keep the last layout ($H) when Alpha walked out"; }
  wait_log "$D/a.log" "\[zone\] entered hub" 300 || fail "Alpha never got back to the hub"
  # Then Alpha's client drops: Bravo stays, read-only, without errors.
  stop_client "$A" KILL
  wait_log "$D/server.log" "left.*player.*1" 300 || fail "the relay never saw Alpha drop"
  # Bravo keeps running in the room (two more status lines, no zone change).
  local Z S
  Z=$(grep -c "\[zone\] entered" "$D/b.log")
  S=$(grep -c "\[status\]" "$D/b.log")
  for _ in $(seq 100); do [ "$(grep -c "\[status\]" "$D/b.log")" -ge $((S + 2)) ] && break; sleep 0.2; done
  [ "$(grep -c "\[status\]" "$D/b.log")" -ge $((S + 2)) ] || fail "Bravo stopped running after Alpha dropped"
  [ "$(grep -c "\[zone\] entered" "$D/b.log")" -eq "$Z" ] || fail "Bravo was moved out of the room"
  # Alpha comes back: a new player id, but the same room. Bravo, still in it, notices, asks
  # Alpha for the room and gets the same layout; then Alpha walks in.
  local ROOM
  ROOM=$(lodge_room "$D/b.log")
  case "$ROOM" in lodge-p*) ;; *) fail "the room $ROOM is not named after who Alpha is" ;; esac
  lodge_owner l "$D/a2.log" --lodge-home
  A=$LODGE_A
  wait_log "$D/a2.log" "welcome: id=" 300 || fail "Alpha never came back"
  local NEW
  NEW=$(wid "$D/a2.log")
  wait_log "$D/b.log" "\[lodge\] the owner Alpha is back as #$NEW: asking them for the room" 300 || { grep "\[lodge\]" "$D/b.log" | tail -4; fail "Bravo did not notice Alpha's return"; }
  wait_log "$D/b.log" "\[lodge\] layout from #$NEW: .*hash=$H" 300 || { grep "\[lodge\]" "$D/b.log" | tail -4; fail "Bravo did not get Alpha's room ($H) from the new id"; }
  wait_log "$D/a2.log" "\[lodge\] entered $ROOM (owner #$NEW, mine" 300 || { grep "\[lodge\] entered" "$D/a2.log"; fail "Alpha's door did not lead to the room Bravo is in ($ROOM)"; }
  wait_log "$D/a2.log" "\[lodge\] layout sent .*hash=$H visitors=1" 300 || fail "Alpha, home again, did not find Bravo there"
  [ "$(grep -c "\[zone\] entered" "$D/b.log")" -eq "$Z" ] || fail "Bravo was moved out of the room when Alpha came back"
  stop_client "$A"
  stop_client "$B"
  no_errors "$D/b.log" || fail "errors in b"
  no_errors "$D/a2.log" || fail "errors in a2"
  echo "   Bravo kept hash $H after Alpha walked out and dropped, and met Alpha (#$NEW) in the same room $ROOM"
}

# The room a client entered last.
lodge_room() { grep -o "\[lodge\] entered lodge-[0-9a-z]*" "$1" | tail -1 | sed 's/.*entered //'; }

stage_lodge-away() {
  start_server
  local SRV=$!
  # Alpha decorates and leaves the game: what the server hasn't got by then goes out on leaving.
  gd --quit-after 6000 -- --connect="$URL" --world=lodgeaw --zone=hub --name=Alpha --bot --route= --invulnerable --lodge-decorate=sparse --lodge-quit --profile=lodgeaw-a >"$D/a.log" 2>&1
  local H
  H=$(lodge_hash "$D/a.log" "\[lodge\] decorated")
  [ -n "$H" ] || fail "no layout hash"
  grep -q "\[lodge\] room given to the server: .*hash=$H" "$D/a.log" || { grep "\[lodge\]" "$D/a.log" | tail -5; fail "Alpha's room ($H) was not given to the server"; }
  wait_log "$D/server.log" "left.*player.*1" 100 || fail "the server never saw Alpha leave"
  # The server restarts with nobody there.
  sleep 1
  stop_client "$SRV"
  start_server
  # Bravo and Charlie choose Alpha's door from the list, and meet in the room.
  lodge_visitor aw Charlie "$D/c.log" --lodge-visit-away=Alpha
  local C=$LODGE_V
  lodge_visitor aw Bravo "$D/b.log" --lodge-visit-away=Alpha "--lodge-sign=Lovely room, Alpha!" --lodge-admire --lodge-leave-after=2
  local B=$LODGE_V l
  for l in b c; do
    wait_log "$D/$l.log" "\[lodge\] Alpha is away, the door is open" 300 || { grep "\[lodge\]" "$D/$l.log" | tail -4; fail "$l was not let in while Alpha is away"; }
    wait_log "$D/$l.log" "\[lodge\] layout from the server: .*dropped=0 hash=$H" 300 || { grep "\[lodge\]" "$D/$l.log" | tail -4; fail "$l did not see Alpha's room ($H)"; }
  done
  local ROOM
  ROOM=$(lodge_room "$D/c.log")
  [ "$(lodge_room "$D/b.log")" = "$ROOM" ] || fail "Bravo and Charlie are not in the same room"
  wait_log "$D/b.log" "\[lodge\] the note waits for Alpha" 300 || { grep "\[lodge\]" "$D/b.log" | tail -4; fail "Bravo's note was not left with the server"; }
  wait_log "$D/b.log" "\[lodge\] kinship for an admire (visitor, the owner is away)" 300 || fail "no Kinship for the visitor"
  wait_log "$D/b.log" "\[lodge\] leaving to Lanternrest" 300 || fail "Bravo did not leave"
  stop_client "$B"
  # The same day again: refused before anything is sent.
  lodge_visitor aw Bravo "$D/b2.log" --lodge-visit-away=Alpha --lodge-admire
  B=$LODGE_V
  wait_log "$D/b2.log" "\[lodge\] already admired Alpha's room today" 300 || fail "a second admire the same day was not refused"
  stop_client "$B"
  # Alpha comes home, into the room Charlie is in, and finds what Bravo left.
  lodge_owner aw "$D/a2.log" --lodge-home
  local A=$LODGE_A
  wait_log "$D/a2.log" "\[lodge\] entered $ROOM (owner #[0-9]*, mine" 300 || fail "Alpha's own door does not lead to $ROOM"
  wait_log "$D/a2.log" "\[lodge\] note from Bravo, left while we were away: Lovely room, Alpha!" 300 || { grep "\[store\]\|\[lodge\]" "$D/a2.log" | tail -8; fail "Alpha did not get Bravo's note"; }
  wait_log "$D/a2.log" "\[lodge\] admired by Bravo while we were away (counted)" 300 || fail "Alpha did not hear of the admire"
  wait_log "$D/a2.log" "While you were away: Bravo signed your guest book; Bravo admired your lodging" 300 || fail "Alpha was not told"
  wait_log "$D/c.log" "\[lodge\] layout from #$(wid "$D/a2.log"): .*hash=$H" 300 || { grep "\[lodge\]" "$D/c.log" | tail -4; fail "Alpha's live room did not take over for Charlie"; }
  stop_client "$A"; stop_client "$C"
  # Once: not again on the next visit. Alpha closes the door and leaves at once.
  gd --quit-after 3000 -- --connect="$URL" --world=lodgeaw --zone=hub --name=Alpha --bot --route= --lodge-door=closed --lodge-check --profile=lodgeaw-a >"$D/a3.log" 2>&1
  grep -qE "\[lodge\] room check: .* book=1 hash=$H" "$D/a3.log" || { grep "room check" "$D/a3.log"; fail "the guest book does not hold the one note"; }
  for l in "note from Bravo" "admired by Bravo" "kinship for an admire (owner)"; do
    [ "$(cat "$D/a2.log" "$D/a3.log" | grep -c "\[lodge\] $l")" -eq 1 ] || fail "'$l' came more than once"
  done
  grep -q "\[lodge\] room given to the server: .*door=2" "$D/a3.log" || fail "the closed door did not reach the server"
  lodge_visitor aw Bravo "$D/b3.log" --lodge-visit-away=Alpha
  B=$LODGE_V
  wait_log "$D/b3.log" "\[lodge\] refused by Alpha (away): The door is closed" 300 || { grep "\[lodge\]" "$D/b3.log" | tail -4; fail "Bravo was not refused by the closed door"; }
  grep -q "\[lodge\] entered lodge-" "$D/b3.log" && fail "Bravo got in through a closed door"
  stop_client "$B"
  for l in a a2 a3 b b2 b3 c; do no_errors "$D/$l.log" || fail "errors in $l"; done
  echo "   the room $ROOM (hash $H) outlived Alpha's visit and the server; one note, one admire"
}

stage_lodge-door() {
  start_server
  # Alpha (party only) waits in the hub for Charlie, then goes home; Echo's door is closed.
  lodge_owner d "$D/a.log" --lodge-home --lodge-home-wait=2 --lodge-door=party
  local A=$LODGE_A
  lodge_visitor d Charlie "$D/c.log" --lodge-visit=Alpha
  local C=$LODGE_V
  wait_log "$D/c.log" "\[lodge\] Alpha opened the door" 300 || { grep "\[lodge\]" "$D/c.log" | tail -3; fail "Charlie (met Alpha) was not let in"; }
  wait_log "$D/a.log" "\[lodge\] door set to Party only" 300 || fail "Alpha's door was not set"
  gd --quit-after 40000 -- --connect="$URL" --world=lodged --zone=hub --name=Echo --bot --route= --invulnerable --lodge-home --lodge-door=closed --profile=lodged-e >"$D/e.log" 2>&1 &
  local E=$!
  wait_log "$D/e.log" "\[lodge\] door set to Closed" 300 || fail "Echo's door was not closed"
  # Bravo never shared a zone with Alpha: refused by the party-only door.
  lodge_visitor d Bravo "$D/b.log" --lodge-visit=Alpha
  local B=$LODGE_V
  wait_log "$D/b.log" "\[lodge\] refused by Alpha: The door is open to party members only" 300 || { grep "\[lodge\]" "$D/b.log" | tail -3; fail "Bravo was not refused by the party-only door"; }
  lodge_visitor d Foxtrot "$D/f.log" --lodge-visit=Echo
  local F=$LODGE_V
  wait_log "$D/f.log" "\[lodge\] refused by Echo: The door is closed" 300 || fail "Foxtrot was not refused by the closed door"
  grep -q "\[lodge\] entered lodge-" "$D/b.log" && fail "Bravo got into Alpha's room"
  grep -q "\[lodge\] entered lodge-" "$D/f.log" && fail "Foxtrot got into Echo's room"
  stop_client "$A"; stop_client "$B"; stop_client "$C"; stop_client "$E"; stop_client "$F"
  for l in a b c e f; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_lodge-guestbook() {
  start_server
  lodge_owner g "$D/a.log" --lodge-home
  local A=$LODGE_A
  wait_log "$D/a.log" "\[lodge\] entered lodge-" 300 || fail "Alpha never went home"
  lodge_visitor g Bravo "$D/b.log" --lodge-visit=Alpha "--lodge-sign=Lovely room, Alpha!" --lodge-admire
  local B=$LODGE_V
  wait_log "$D/a.log" "\[lodge\] note from Bravo: Lovely room, Alpha!" 300 || fail "Alpha never got Bravo's note"
  wait_log "$D/a.log" "\[lodge\] admired by Bravo (counted)" 300 || fail "Alpha's room was not admired"
  wait_log "$D/a.log" "\[lodge\] kinship for an admire (owner)" 50 || fail "no Kinship for the owner"
  wait_log "$D/b.log" "\[lodge\] kinship for an admire (visitor)" 300 || fail "no Kinship for the visitor"
  stop_client "$B"
  # Bravo comes back the same day: a second admire is refused before anything is sent.
  lodge_visitor g Bravo "$D/b2.log" --lodge-visit=Alpha --lodge-admire
  local B2=$LODGE_V
  wait_log "$D/b2.log" "\[lodge\] already admired Alpha's room today" 300 || fail "a second admire the same day was not refused"
  stop_client "$B2"
  stop_client "$A"
  [ "$(grep -c "\[lodge\] admired by Bravo" "$D/a.log")" -eq 1 ] || fail "Alpha counted more than one admire"
  # The note is in Alpha's save.
  gd --quit-after 2000 -- --connect="$URL" --world=lodgeg --zone=hub --name=Alpha --bot --route= --lodge-check --profile=lodgeg-a >"$D/a2.log" 2>&1
  grep -qE "\[lodge\] room check: .* book=1 " "$D/a2.log" || { grep "room check" "$D/a2.log"; fail "the guest book note was not saved"; }
  for l in a b b2 a2; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_lodge-deaf() {
  start_server
  lodge_owner d "$D/a.log" --lodge-home
  local A=$LODGE_A
  wait_log "$D/a.log" "\[lodge\] entered lodge-" 300 || fail "Alpha never went home"
  lodge_visitor d Bravo "$D/b.log" --lodge-visit=Alpha
  local B=$LODGE_V
  wait_log "$D/b.log" "\[lodge\] layout from #" 300 || fail "Bravo never saw the room"
  stop_client "$B"
  # Bravo comes again and signs; by then Alpha hears nothing more, and never hangs up.
  lodge_visitor d Bravo "$D/b2.log" --lodge-visit=Alpha "--lodge-sign=Are you there?" --lodge-sign-after=10
  B=$LODGE_V
  wait_log "$D/b2.log" "\[lodge\] layout from #" 300 || fail "Bravo never got in again"
  pkill -STOP -P "$A"; kill -STOP "$A"
  wait_log "$D/b2.log" "\[lodge\] signed the guest book: Are you there" 300 || fail "Bravo did not sign with Alpha still in the list"
  wait_log "$D/b2.log" "\[lodge\] the note is on its way" 100 || fail "the server did not take the note"
  grep -q "note from Bravo" "$D/a.log" && fail "the test is not one: Alpha got the note before hanging"
  stop_client "$A" KILL
  lodge_owner d "$D/a2.log" --lodge-home
  A=$LODGE_A
  wait_log "$D/a2.log" "\[lodge\] note from Bravo.*: Are you there?" 300 || { grep "\[store\]\|\[lodge\]" "$D/a2.log" | tail -6; fail "the note was lost"; }
  stop_client "$A"; stop_client "$B"
  for l in b b2 a2; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_lodge-eight() {
  start_server
  lodge_owner 8 "$D/a.log" --lodge-home --lodge-wait=8 --lodge-edits=3
  local A=$LODGE_A pids=() i
  wait_log "$D/a.log" "\[lodge\] entered lodge-" 300 || fail "Alpha never went home"
  # Five knock at the hub door; two follow Alpha in from the Party window (travel to player,
  # knocking on arrival).
  for i in 2 3 4 5 6; do
    lodge_visitor 8 "V$i" "$D/v$i.log" --lodge-visit=Alpha
    pids+=("$LODGE_V")
  done
  for i in 7 8; do
    lodge_visitor 8 "V$i" "$D/v$i.log" --travel-to-player=6
    pids+=("$LODGE_V")
  done
  for i in 2 3 4 5 6 7 8; do
    wait_log "$D/v$i.log" "\[lodge\] entered lodge-" 600 || fail "V$i never got in"
  done
  for i in 7 8; do
    grep -q "\[party\] travel channel to Alpha" "$D/v$i.log" || fail "V$i did not come by the Party window"
  done
  wait_log "$D/a.log" "\[lodge\] edits done: rev=[0-9]* visitors=7" 900 || { grep "\[lodge\]" "$D/a.log" | tail -3; fail "Alpha's edits with seven visitors did not finish"; }
  local H
  H=$(lodge_hash "$D/a.log" "\[lodge\] edits done")
  for i in 2 3 4 5 6 7 8; do
    wait_log "$D/v$i.log" "\[lodge\] layout from #[0-9]*: .*hash=$H" 300 || fail "V$i did not end on Alpha's layout ($H)"
  done
  stop_client "$A"
  for i in "${pids[@]}"; do stop_client "$i"; done
  no_errors "$D/a.log" || fail "errors in a"
  for i in 2 3 4 5 6 7 8; do no_errors "$D/v$i.log" || fail "errors in V$i"; done
  echo "   eight in one room, all on hash $H"
}

stage_lodge-input() {
  local K="$D/kb.log" P="$D/pad.log"
  local G=(--zone=lodge-0 --lodge-give=oak_table:1,cushioned_chair:1)
  gd --quit-after 9000 -- --input-script="$ROOT/scripts/input/lodge_edit.txt" --name=Ash "${G[@]}" --profile=lin >"$K" 2>&1
  grep -q "\[input\] script done" "$K" || fail "keyboard: the script did not finish"
  grep -q "\[lodge\] edit mode on" "$K" || fail "keyboard: the ledger's Decorate did not open edit mode"
  grep -q "\[lodge\] edit view: hud=false quest_tracker=false skill_toasts=false" "$K" || { grep "edit view" "$K"; fail "keyboard: something covers the room while decorating"; }
  grep -q "\[lodge\] palette 2 of 2 (+1)" "$K" || fail "keyboard: Shift did not turn the palette"
  grep -q "\[lodge\] palette 1 of 2 (-1)" "$K" || fail "keyboard: G did not turn the palette back"
  [ "$(grep -c "\[lodge\] palette 2 of 2 (+1)" "$K")" -ge 2 ] && [ "$(grep -c "\[lodge\] palette 1 of 2 (-1)" "$K")" -ge 2 ] || fail "keyboard: the mouse wheel did not turn the palette"
  grep -qE "\[lodge\] placed oak_table at [0-9]+,0$" "$K" || { grep "\[lodge\]" "$K" | tail -8; fail "keyboard: the table was not placed"; }
  grep -q "\[lodge\] flipped oak_table" "$K" || fail "keyboard: J did not flip the table"
  grep -q "\[lodge\] picked up oak_table" "$K" || fail "keyboard: Space did not pick the table up"
  grep -qE "\[lodge\] placed oak_table at [0-9]+,0 \(moved\)" "$K" || fail "keyboard: the table was not moved"
  grep -q "\[lodge\] stored oak_table" "$K" || fail "keyboard: Q did not store the table"
  grep -qE "\[lodge\] edit mode off: 5 pieces" "$K" || { grep "edit mode off" "$K"; fail "keyboard: Esc did not end edit mode with the table placed again"; }
  gd --quit-after 9000 -- --input-script="$ROOT/scripts/input/lodge_edit_pad.txt" --name=Ash "${G[@]}" --profile=lin-pad >"$P" 2>&1
  grep -q "\[input\] script done" "$P" || fail "pad: the script did not finish"
  grep -q "\[lodge\] palette 2 of 2 (+1)" "$P" && grep -q "\[lodge\] palette 1 of 2 (-1)" "$P" || fail "pad: RB / LB did not turn the palette"
  for w in "placed oak_table at" "flipped oak_table" "picked up oak_table" "stored oak_table"; do
    grep -q "\[lodge\] $w" "$P" || { grep "\[lodge\]" "$P" | tail -8; fail "pad: no '$w'"; }
  done
  [ "$(grep -c "\[lodge\] edit mode off" "$P")" -eq 2 ] || fail "pad: B / Start did not end edit mode"
  # The guest book through real input: a visitor types a note (keyboard), another picks a
  # ready-made one (gamepad).
  start_server
  gd --quit-after 40000 -- --connect="$URL" --world=lodgei --zone=hub --name=Alpha --bot --route= --invulnerable --lodge-home --profile=lodgei-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "\[lodge\] entered lodge-" 300 || fail "Alpha never went home"
  local Z
  Z=$(lodge_room "$D/a.log")
  gd --quit-after 9000 -- --connect="$URL" --world=lodgei --zone="$Z" --name=Bravo --input-script="$ROOT/scripts/input/lodge_sign.txt" --profile=lodgei-b >"$D/b.log" 2>&1
  grep -q "\[input\] script done" "$D/b.log" || fail "keyboard visitor: the script did not finish"
  wait_log "$D/a.log" "\[lodge\] note from Bravo: Lovely lanterns" 100 || { grep "\[lodge\]" "$D/b.log" | tail -5; fail "the typed note did not reach Alpha's guest book"; }
  gd --quit-after 9000 -- --connect="$URL" --world=lodgei --zone="$Z" --name=Charlie --input-script="$ROOT/scripts/input/lodge_sign_pad.txt" --profile=lodgei-c >"$D/c.log" 2>&1
  grep -q "\[input\] script done" "$D/c.log" || fail "pad visitor: the script did not finish"
  wait_log "$D/a.log" "\[lodge\] note from Charlie: What a lovely room!" 100 || { grep "\[lodge\]" "$D/c.log" | tail -5; fail "the gamepad's ready-made note did not reach Alpha's guest book"; }
  # Alpha leaves; the hub door lists them as away: chosen by keyboard, gamepad and mouse.
  wait_log "$D/a.log" "\[lodge\] room given to the server" 100 || fail "Alpha's room was not given to the server"
  stop_client "$A"
  wait_log "$D/server.log" "left.*player.*1" 100 || fail "the server never saw Alpha leave"
  sleep 1
  local w
  for w in doors doors_pad doors_mouse; do
    gd --quit-after 9000 -- --connect="$URL" --world=lodgei --zone=hub --quest-at=66,19 --name="V_$w" --input-script="$ROOT/scripts/input/lodge_$w.txt" --profile="lodgei-$w" >"$D/$w.log" 2>&1
    grep -q "\[lodge\] window Doors" "$D/$w.log" || fail "$w: Up at the lodging door opened no list"
    grep -q "\[lodge\] Alpha is away, the door is open: travelling to $Z" "$D/$w.log" || { grep "\[lodge\]\|\[input\]" "$D/$w.log" | tail -8; fail "$w: choosing Alpha's door did not lead into the room"; }
    grep -q "\[lodge\] layout from the server" "$D/$w.log" || fail "$w: no room was shown"
    no_errors "$D/$w.log" || fail "errors in $w"
  done
  for l in "$K" "$P" "$D/a.log" "$D/b.log" "$D/c.log"; do no_errors "$l" || fail "errors in $(basename "$l")"; done
}

stage_lodge-hostile() {
  start_server
  lodge_owner h "$D/a.log" --lodge-home --lodge-wait=2 --lodge-hostile --lodge-edits=1
  local A=$LODGE_A
  wait_log "$D/a.log" "\[lodge\] entered lodge-" 300 || fail "Alpha never went home"
  lodge_visitor h Bravo "$D/b.log" --lodge-visit=Alpha
  local B=$LODGE_V
  wait_log "$D/a.log" "\[lodge\] hostile layout 3 sent" 600 || fail "the hostile layouts were not sent"
  wait_log "$D/b.log" "\[lodge\] layout from #[0-9]*: rev=[0-9]*000 items=[0-9]* dropped=[0-9][0-9][0-9][0-9]" 300 || { grep "\[lodge\]" "$D/b.log" | tail -4; fail "Bravo did not clamp a hostile layout"; }
  grep -E "\[lodge\] layout from #[0-9]*: rev=[0-9]*000 items=([0-9]+)" "$D/b.log" | grep -qE "items=([0-9]|[1-5][0-9]|6[0-4]) " || fail "a hostile layout kept too many pieces"
  wait_log "$D/a.log" "\[lodge\] edits done" 600 || fail "Alpha's edit after the hostile layouts did not happen"
  local H
  H=$(lodge_hash "$D/a.log" "\[lodge\] edits done")
  wait_log "$D/b.log" "\[lodge\] layout from #[0-9]*: .*hash=$H" 300 || fail "Bravo did not follow the real edit after the hostile layouts ($H)"
  grep -q "\[lodge\] layout from #[0-9]*: rev=[0-9]*3000 " "$D/b.log" && fail "a layout too big to be one got through"
  grep -q "\[lodge\] note from Alpha: xxxx" "$D/b.log" || fail "the oversized note was not cut and kept"
  grep -qE "\[lodge\] note from Alpha: x{81}" "$D/b.log" && fail "an oversized note was kept whole"
  # Last, a layout over the relay's message limit: the relay drops Alpha, Bravo carries on.
  wait_log "$D/a.log" "\[lodge\] hostile layout 4 sent .*over" 300 || fail "the oversized layout was not sent"
  wait_log "$D/b.log" "\[lodge\] the owner #[0-9]* is not in the room (offline)" 300 || fail "Bravo did not notice the relay dropping Alpha"
  local S
  S=$(grep -c "\[status\]" "$D/b.log")
  for _ in $(seq 100); do [ "$(grep -c "\[status\]" "$D/b.log")" -ge $((S + 2)) ] && break; sleep 0.2; done
  [ "$(grep -c "\[status\]" "$D/b.log")" -ge $((S + 2)) ] || fail "Bravo stopped running"
  grep -q "\[lodge\] layout from #[0-9]*: rev=[0-9]*4000 " "$D/b.log" && fail "the oversized layout got through"
  stop_client "$A"; stop_client "$B"
  no_errors "$D/b.log" || fail "errors in b"
  grep -q "panicked" "$D/a.log" && fail "Alpha panicked"
  echo "   $(grep -o "layout from #[0-9]*: rev=[0-9]*000 items=[0-9]* dropped=[0-9]*" "$D/b.log" | head -1)"
}

stage_kit-coop() {
  start_server
  gd --quit-after 200000 -- --connect="$URL" --world=kit --zone=hub --name=Alpha --bot --stay --kit-bot --kindle-full --bar=lantern_pulse,quickening_chime --profile=kit-a >"$D/ka.log" 2>&1 &
  local A=$!
  wait_log "$D/ka.log" "zone welcome: zone=hub" || fail "Alpha did not get in"
  gd --quit-after 200000 -- --connect="$URL" --world=kit --zone=hub --name=Bravo --bot --stay --beside=Alpha --kit-bot --kindle-full --bar=barkward --hurt-self=6 --profile=kit-b >"$D/kb.log" 2>&1 &
  local B=$!
  wait_log "$D/kb.log" "zone welcome: zone=hub" || fail "Bravo did not get in"
  local AID BID TWO=("$D/ka.log=Alpha" "$D/kb.log=Bravo")
  AID=$(wid "$D/ka.log"); BID=$(wid "$D/kb.log")
  wait_count "$D/kb.log" "\[ability\] remote cast by #$AID Alpha: Quickening Chime" 1 || fail "$(apart "Bravo did not see Alpha's chime" "${TWO[@]}")"
  wait_count "$D/kb.log" "\[effect\] me \+haste from #$AID" 1 || fail "$(apart "Alpha's party haste did not reach Bravo" "${TWO[@]}")"
  wait_count "$D/ka.log" "\[effect\] remote Bravo#$BID \+shielded" 1 || fail "$(apart "Alpha did not see Bravo's shell" "${TWO[@]}")"
  wait_count "$D/kb.log" "\[ability\] remote cast by #$AID Alpha: Lantern Pulse" 1 || fail "$(apart "Bravo did not see Alpha's pulse" "${TWO[@]}")"
  wait_count "$D/kb.log" "\[ability\] healed by #$AID Alpha \+[1-9]" 1 || fail "$(apart "the party heal did not land on Bravo" "${TWO[@]}")"
  wait_count "$D/ka.log" "\[ability\] #$BID healed \+[1-9][0-9]* by me" 1 || fail "$(apart "Alpha did not see its heal land" "${TWO[@]}")"
  stop_client "$B"; stop_client "$A"
  for l in ka kb; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_exits() {
  gd --quit-after 40000 -- --solo --bot --route= --invulnerable --exit-tour --profile=smoke-exits >"$D/exits.log" 2>&1
  grep -q "\[tour\] exits ok: [0-9]* links walked, \([0-9]*\) zones reached, \1 zones in the world" "$D/exits.log" || fail "exit walk-through incomplete"
  [ "$(grep -c "\[tour\] .* ok$" "$D/exits.log")" -ge 40 ] || fail "fewer exit links than expected"
  no_errors "$D/exits.log" || fail "errors walking the exits"
  echo "   $(grep -o "exits ok: .*" "$D/exits.log")"
}

stage_waypoints() {
  gd --quit-after 3000 -- --solo --bot --route= --invulnerable --zone=cinder_gate --waypoint-tour=hub,cinder_gate --profile=smoke-wp >"$D/wp1.log" 2>&1
  grep -q "\[zone\] waypoint unlocked: cinder_gate" "$D/wp1.log" || fail "waypoint not lit"
  grep -q "\[zone\] waypoint travel -> hub" "$D/wp1.log" || fail "no fast travel to the hub"
  grep -q "entered hub from cinder_gate" "$D/wp1.log" || fail "fast travel did not arrive in the hub"
  grep -q "entered cinder_gate from hub" "$D/wp1.log" || fail "fast travel back did not arrive"
  gd --quit-after 2000 -- --solo --bot --route= --invulnerable --zone=hub --waypoint-tour=cinder_gate --profile=smoke-wp >"$D/wp2.log" 2>&1
  grep -q "travel to cinder_gate (lit=true)" "$D/wp2.log" || fail "lit waypoint not remembered by the character"
  grep -q "entered cinder_gate from hub" "$D/wp2.log" || fail "second-session fast travel"
  for l in wp1 wp2; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_conveyor() {
  # The belts are static bodies with a constant velocity: a player standing on one with no
  # input must be carried at about the belt's speed (slag_galleries' belt: 50 px/s left).
  gd --quit-after 1500 -- --solo --zone=slag_galleries --invulnerable --conveyor-test --profile=smoke-conv >"$D/conveyor.log" 2>&1
  local moved
  moved=$(grep -oE "conveyor test: carried -?[0-9]+ px" "$D/conveyor.log" | grep -oE "\-?[0-9]+" | head -1)
  [ -n "$moved" ] || fail "conveyor test did not run"
  [ "$moved" -le -60 ] || fail "the belt carried the player ${moved} px in 2 s (expected ~ -100)"
  no_errors "$D/conveyor.log" || fail "errors in the conveyor run"
}

stage_join-fails() {
  # `$L.log`: a launch that asks for a server at once (in real time: the network is).
  local L SP TP MUTE SRV
  direct() { # log script url flags...
    local l="$1" f="$2" u="$3"
    shift 3
    URL=x gd --quit-after 9000 -- --connect="$u" --world=lamps --name=Ann "$@" --input-script="$ROOT/scripts/input/$f.txt" --profile="jf-$l" >"$D/$l.log" 2>&1
  }
  direct refused join_solo ws://127.0.0.1:1 &
  direct name join_solo nobody.invalid:7777 &
  direct pad join_pad ws://127.0.0.1:1 &
  wait
  grep -q "\[ui\] connect screen: Can't reach the server at 127.0.0.1:1\." "$D/refused.log" || fail "refused: no clear message"
  grep -q "\[ui\] connect screen: There is no server called nobody.invalid:7777\." "$D/name.log" || fail "unknown name: no clear message"
  [ "$(grep -c "\[ui\] connect screen: Can't reach" "$D/pad.log")" = 2 ] || fail "gamepad: Join world did not try again"
  for L in refused name pad; do
    grep -q "focus: .*'Play solo instead'" "$D/$L.log" || fail "$L: no way to 'Play solo instead'"
    # The first game there is, and the same character.
    [ "$(grep -c "Session started" "$D/$L.log")" = 1 ] && grep -q "Session started (solo) as Ann" "$D/$L.log" || fail "$L: 'Play solo instead' did not start one solo game as Ann"
    [ "$(find "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_jf-$L" -name "*.json" | wc -l)" = 1 ] || fail "$L: more than one character"
  done
  # Something takes the connection and never says a word (the kernel accepts for it).
  MUTE=$((PORT + 1))
  python3 -c "import socket, time; s = socket.create_server(('127.0.0.1', $MUTE)); time.sleep(100)" &
  SP=$!
  start_server
  SRV=$!
  sed "s/@PORT@/$PORT/" "$ROOT/scripts/input/join_fails.txt" >"$D/join_fails.txt"
  gd --quit-after 9000 -- --name=Ann --input-script="$D/join_fails.txt" --profile=jf-typed >"$D/typed.log" 2>&1 &
  TP=$!
  direct mute join_mute "127.0.0.1:$MUTE"
  wait "$TP"
  kill "$SP" 2>/dev/null
  grep -q "\[ui\] connect screen: \"my friend's\" is not a server address" "$D/typed.log" || fail "garbage: no clear message"
  grep -q "focus: .*(LineEdit) 'my friend's'" "$D/typed.log" || fail "the address was not kept"
  grep -q "\[net\] connecting to ws://127.0.0.1:$PORT world 'lamps'" "$D/typed.log" || fail "the address put right was not tried with the world code kept"
  grep -q "\[net\] zone welcome" "$D/typed.log" || fail "the address put right did not lead in"
  [ "$(grep -c "Session started" "$D/typed.log")" = 1 ] || fail "not one game"
  grep -q "focus: .*'Cancel'" "$D/mute.log" && grep -q "\[net\] joining cancelled" "$D/mute.log" || fail "no way out while connecting"
  grep -q "\[ui\] connect screen: 127.0.0.1:$MUTE did not answer within 10 seconds" "$D/mute.log" || fail "a silent server was waited for without end"
  ! grep -q "Session started" "$D/mute.log" || fail "a game started without the server"
  # A server lost in play, and a Reconnect that fails: the player was playing, so the game goes on.
  gd -- --connect="$URL" --world=jf --name=Ann --profile=jf-lost --input-script="$ROOT/scripts/input/reconnect.txt" >"$D/lost.log" 2>&1 &
  TP=$!
  for _ in $(seq 100); do grep -q "zone welcome" "$D/lost.log" 2>/dev/null && break; sleep 0.1; done
  kill "$SRV"
  wait "$TP"
  sed -n '/\[ui\] reconnect to/,$p' "$D/lost.log" >"$D/lost.after"
  grep -q "\[net\] disconnected: connect to .* failed" "$D/lost.after" || fail "lost: the Reconnect did not fail"
  grep -q "\[status\] .* online=false" "$D/lost.after" || fail "lost: the game did not go on solo"
  ! grep -q "\[ui\] connect screen" "$D/lost.log" || fail "lost: thrown out of the game"
  for L in refused name pad typed mute lost; do
    ! grep "\[ui-check\]" "$D/$L.log" | grep -v " 0 issue" || fail "$L: layout"
    no_errors "$D/$L.log" || fail "errors in $L"
  done
}

# ---------------------------------------------------------------------------------------------
# Hosting online (docs/HOST_ONLINE.md)
# ---------------------------------------------------------------------------------------------
# An online server on this computer; again after stopping it: the same address.
start_lily() {
  local bin="$ROOT/target/debug/examples/lily_server"
  [ -x "$bin" ] || fail "no lily_server (cargo build -p coop-client --example lily_server)"
  rm -f "$D/lily/address"
  "$bin" "$D/lily" "$((PORT + 3))" >>"$D/lily.log" 2>&1 &
  LILY_PID=$!
  for _ in $(seq 100); do [ -s "$D/lily/address" ] && break; sleep 0.1; done
  LILYPAD_SERVER=$(cat "$D/lily/address") || fail "the online server did not start"
  export LILYPAD_SERVER
}
stop_lily() { kill "$LILY_PID" 2>/dev/null; wait "$LILY_PID" 2>/dev/null; return 0; }
# A player in real time (the network is); `$D/NAME.log`, profile and first character by that name.
friend() { # name flags... -> FRIEND_PID
  local n="$1"; shift
  : >"$D/$n.log" # (Here: until the background has got to it, the last run's lines would still count.)
  URL=x gd -- --name="$n" --profile="on-$n" --invulnerable "$@" >"$D/$n.log" 2>&1 &
  FRIEND_PID=$!
}
steps() { # an input script, `\n` between its lines -> its file
  local f; f=$(mktemp "$D/steps.XXXXXX")
  printf '%b' "$1" >"$f"
  echo "$f"
}
script_with() { # script code-file -> $D/script
  sed "s#@CODE@#$2#" "$ROOT/scripts/input/$1" >"$D/$1"
}
# What a player got to read, and the way the codes and the tunnels' addresses must not go.
wait_code() { # file [not this one]
  for _ in $(seq 300); do
    [ -s "$1" ] && [ "$(cat "$1")" != "${2:-}" ] && return 0
    sleep 0.2
  done
  fail "no code in $(basename "$1")"
}
online_logs_ok() { # names; codes in $D/code*
  local n c
  for n in "$@"; do
    no_errors "$D/$n.log" || fail "errors in $n"
    ! grep "\[ui-check\]" "$D/$n.log" | grep -v " 0 issue" || fail "$n: layout"
    ! grep -n "127\.0\.0\.1" "$D/$n.log" || fail "$n: the address of a tunnel or of our own server is in the log"
    for c in "$D"/code*; do
      [ -s "$c" ] || continue
      ! grep -niF "$(cat "$c")" "$D/$n.log" || fail "$n: the code is in the log"
    done
  done
}

stage_host-online() {
  local A B W N
  start_lily
  friend Ada --host-code-file="$D/code" --input-script="$ROOT/scripts/input/host_online.txt"
  A=$FRIEND_PID
  wait_code "$D/code"
  wait_log "$D/Ada.log" "\[input\] the window is open" || fail "the host did not get to the window"
  script_with join_code.txt "$D/code"
  friend Bryn --input-script="$D/join_code.txt"
  B=$FRIEND_PID
  wait "$A" "$B"
  grep -q "\[input\] quit" "$D/Ada.log" && grep -q "\[input\] quit" "$D/Bryn.log" || fail "a script did not finish"
  ! grep "never came\|nothing visible" "$D/Ada.log" "$D/Bryn.log" || fail "something was not on the screen"
  # The chooser, the window's row in the Party window, the window.
  grep -q "focus: .*'Host online'" "$D/Ada.log" && grep -q "focus: .*'Join with code'" "$D/Bryn.log" || fail "the ways are not where they were"
  grep -q "\[online\] window opened" "$D/Ada.log" || fail "no window"
  grep -q "\[game\] Bryn joined your world" "$D/Ada.log" || fail "the host was not told of the guest"
  ! grep -q "Bryn dropped in" "$D/Ada.log" || fail "told twice"
  grep -q "focus: .*'Start hosting'" "$D/Ada.log" || fail "the page to start hosting does not begin with it"
  online_logs_ok Ada Bryn
  # Again: the same world, another code; both fight.
  mv "$D/Ada.log" "$D/Ada1.log"; mv "$D/Bryn.log" "$D/Bryn1.log"
  W=$(grep -o "\[net\] welcome: .*world='h-[a-z0-9]*'" "$D/Ada1.log" | grep -o "'h-.*'")
  [ -n "$W" ] || fail "no world of our own"
  N="--bot --stay --fight --zone=rootwound --route= --hit-mul=3 --respawn=12"
  friend Ada --host-online --host-code-file="$D/code2" $N; A=$FRIEND_PID
  friend Bryn --join-code-file="$D/code2" $N; B=$FRIEND_PID
  # (Not one foe three times: the bot may stand under one on a ledge while the other does the killing.)
  wait_log "$D/Bryn.log" "\[combat\] hit e=.* by=#2:" 400 && wait_count "$D/Bryn.log" "\[combat\] kill e=" 4 400 || fail "no fight in the friend's world"
  wait_log "$D/Ada.log" "\[combat\] kill e=" || fail "the host did not see it"
  stop_client "$B"; stop_client "$A"
  grep -qF "world=$W" "$D/Ada.log" && grep -qF "world=$W" "$D/Bryn.log" || fail "not the same world as before"
  ! cmp -s "$D/code" "$D/code2" || fail "the code is the old one"
  kills_consistent "$D/Ada.log" && kills_consistent "$D/Bryn.log" || fail "kills lost or counted twice"
  online_logs_ok Ada Bryn
}

stage_join-code-fails() {
  local A
  start_lily
  friend Ann --input-script="$ROOT/scripts/input/join_code_fails.txt"
  wait "$FRIEND_PID"
  grep -q "\[input\] quit" "$D/Ann.log" || fail "the script did not finish"
  ! grep "never came\|nothing visible" "$D/Ann.log" || fail "something was not on the screen"
  grep -q "focus: .*(LineEdit) '.*play.example:7777'" "$D/Ann.log" || fail "the address did not go to its page"
  [ "$(grep -c "a friend's world by code" "$D/Ann.log")" = 1 ] || fail "asked for something that is no code"
  grep -q "Session started (solo) as Ann" "$D/Ann.log" || fail "no solo game instead"
  # One seat, and it is taken.
  settings_for on-Ada '{"access":{"asked":true},"online":{"seats":1}}'
  friend Ada --host-online --host-code-file="$D/code" --bot --route=; A=$FRIEND_PID
  friend Bryn --join-code-file="$D/code" --bot --route=
  wait_log "$D/Bryn.log" "\[net\] welcome: " || fail "Bryn did not get in"
  friend Cass --join-code-file="$D/code"
  wait_log "$D/Cass.log" "\[ui\] connect screen: Ada's world is full\." || fail "a full world: not said"
  # Nobody at the online server's address.
  stop_lily
  friend Dee --join-code-file="$D/code"
  wait_log "$D/Dee.log" "\[ui\] connect screen: The online server can't be reached\." || fail "no online server: not said"
  ! grep -q "Session started" "$D/Cass.log" "$D/Dee.log" || fail "a game started all the same"
  echo -n 7K3M-QX9D >"$D/code_typed"
  online_logs_ok Ann Ada Bryn Cass Dee
  # (What Ann typed, as they typed it, stands in the log of the script alone.)
  stop_client "$A"
}

stage_online-unset() {
  local L="$D/off.log" t
  gd --quit-after 9000 -- --name=Ann --profile=off --input-script="$ROOT/scripts/input/online_unset.txt" >"$L" 2>&1
  grep -q "\[input\] quit" "$L" || fail "the script did not finish"
  for t in "Host online" "Join with code" "Hide code" "With friends"; do
    grep -q "clickon '$t': nothing visible" "$L" || fail "'$t' is there"
  done
  # (The way to have one, and what was there before.)
  for t in "Online server" "Together"; do
    ! grep -q "clickon '$t': nothing visible" "$L" || fail "'$t' is not there"
  done
  grep "\[ui-check\]" "$L" | grep -qv " 0 issue" && fail "layout"
  no_errors "$L" || fail "errors"
}

stage_remove-guest() {
  local A B C
  start_lily
  friend Ada --host-online --host-code-file="$D/code_now" --input-script="$ROOT/scripts/input/remove_guest.txt"; A=$FRIEND_PID
  wait_code "$D/code_now"; cp "$D/code_now" "$D/code1"
  friend Bryn --join-code-file="$D/code1" --bot --route=; B=$FRIEND_PID
  wait_log "$D/Bryn.log" "\[net\] zone welcome" || fail "Bryn did not get in"
  friend Cass --join-code-file="$D/code1" --bot --route=; C=$FRIEND_PID
  wait_log "$D/Ada.log" "\[input\] removed Bryn" || fail "Bryn was not removed: $(grep "never came" "$D/Ada.log")"
  wait_log "$D/Bryn.log" "\[game\] Ada has removed you from this world. You play on alone" || fail "Bryn was not told why"
  ! grep "has removed you" "$D/Bryn.log" | grep -q "Join again\|Reconnect" || fail "Bryn is asked to come again"
  wait_log "$D/Bryn.log" "\[status\] .* online=false" || fail "Bryn does not play on"
  wait_code "$D/code_now" "$(cat "$D/code1")"; cp "$D/code_now" "$D/code2"
  stop_client "$B"
  # The old code, and the new one with the same key.
  friend Bryn --join-code-file="$D/code1"; B=$FRIEND_PID
  wait_log "$D/Bryn.log" "\[ui\] connect screen: No game with that code is online" || fail "the old code still works"
  stop_client "$B"
  friend Bryn --join-code-file="$D/code2"; B=$FRIEND_PID
  wait_log "$D/Bryn.log" "\[ui\] connect screen: Ada has removed you from this world" || fail "their key is not refused"
  stop_client "$B"
  friend Dee --join-code-file="$D/code2" --bot --route=
  wait_log "$D/Dee.log" "\[net\] welcome: " || fail "the new code does not work"
  wait_log "$D/Ada.log" "\[input\] closed" || fail "the world was not closed"
  friend Eli --join-code-file="$D/code2"
  wait_log "$D/Eli.log" "\[ui\] connect screen: .* world is not letting anybody new in at the moment" || fail "a closed world: not said"
  # Cass has been in all the while.
  grep "\[status\]" "$D/Cass.log" | tail -1 | grep -q "online=true" || fail "Cass lost the world"
  [ "$(grep -c "\[net\] welcome: " "$D/Cass.log")" = 1 ] || fail "Cass had to come in again"
  ! grep "never came" "$D/Ada.log" || fail "something was not on the host's screen"
  rm "$D/code_now"
  online_logs_ok Ada Bryn Cass Dee Eli
  stop_client "$A"
}

stage_host-quits() {
  local A B G
  # As the player would: stopped in the window; hosted again from the title; the game quit.
  start_lily
  friend Ada --host-online --host-code-file="$D/code_now" --input-script="$ROOT/scripts/input/host_quits.txt"; A=$FRIEND_PID
  wait_code "$D/code_now"; cp "$D/code_now" "$D/code1"
  friend Bryn --join-code-file="$D/code1" --bot --route=; B=$FRIEND_PID
  wait_log "$D/Ada.log" "\[input\] stopped" || fail "the host did not stop hosting: $(grep "never came" "$D/Ada.log")"
  closed() { wait_log "$D/$1.log" "\[game\] Ada has closed the world. You play on alone\. .* -> Join again" "$2"; }
  closed Bryn 50 || fail "stopped: the guest was not told"
  wait_log "$D/Bryn.log" "\[status\] .* online=false" || fail "stopped: the guest does not play on"
  stop_client "$B"
  wait_code "$D/code_now" "$(cat "$D/code1")"; cp "$D/code_now" "$D/code2"
  friend Bryn --join-code-file="$D/code2" --bot --route=; B=$FRIEND_PID
  wait "$A"
  grep -q "\[input\] quit" "$D/Ada.log" || fail "the host's script did not finish"
  ! grep "never came\|nothing visible" "$D/Ada.log" || fail "something was not on the host's screen"
  closed Bryn 25 || fail "quit: the guest was not told at once"
  stop_client "$B"
  # Killed: nobody says goodbye, so it takes Bryn's side half a minute.
  friend Kim --host-online --host-code-file="$D/code3" --bot --route=; A=$FRIEND_PID
  friend Bryn --join-code-file="$D/code3" --bot --route=; B=$FRIEND_PID
  wait_log "$D/Bryn.log" "\[net\] zone welcome" || fail "Bryn did not get into the third world"
  G=$(pgrep -P "$A"); kill -9 "$G"
  wait_log "$D/Bryn.log" "\[online\] the host is silent: true" 60 || fail "killed: the silence was not told"
  wait_log "$D/Bryn.log" "\[game\] Kim has closed the world. You play on alone" 300 || fail "killed: the guest was not told"
  sleep 3
  grep "\[status\]" "$D/Bryn.log" | tail -1 | grep -q "online=false" || fail "killed: the guest does not play on"
  # The developer command `title` ends hosting as the menu's entry does.
  friend Lou --host-online --host-dev=host --host-code-file="$D/code4" --console="waitfor welcome; wait 3; title"; A=$FRIEND_PID
  wait_log "$D/Lou.log" "\[dev\] back on the title screen" || fail "title: not there"
  wait_log "$D/Lou.log" "\[online\] our server stops" 50 || fail "title: the world stays online"
  stop_client "$A"
  rm "$D/code_now"
  online_logs_ok Ada Bryn Lou
}

stage_relayed() {
  local A
  # (The host with a gamepad: world map, Y, the last row, the first Remove and back.)
  start_lily
  settings_for on-Bryn '{"access":{"asked":true},"online":{"hide_joining":true}}'
  friend Ada --host-online --host-code-file="$D/code" --input-script="$(steps 'waitfor Friends can join with\npad 8\nwait 0.6\npad 3\nwaitfor Friends join with\npad 12\npad 12\nwait 0.2\nfocus\npad 0\nwaitfor Hosting online\nwaitfor relayed\npad 12\nwait 0.2\nfocus\npad 0\nwaitfor Remove Bryn?\nwait 0.3\ncheck question\npad 1\nwaitfor Close to new guests\nlog sees it\nwait 600\n')"; A=$FRIEND_PID
  friend Bryn --join-code-file="$D/code" --input-script="$(steps 'waitfor , relayed\nwait 1.5\ncheck relayed\nlog sees it\nwait 600\n')"
  wait_log "$D/Bryn.log" "\[input\] sees it" || fail "the guest does not see that it is relayed"
  wait_log "$D/Ada.log" "\[input\] sees it" || fail "the host does not see that Bryn is relayed"
  online_logs_ok Ada Bryn
  stop_client "$A"
}

stage_hide-address() {
  local A B C D1 F
  start_lily
  friend Ada --host-online --host-code-file="$D/code" --bot --route=; A=$FRIEND_PID
  wait_code "$D/code"
  script_with hide_guest_hosts.txt "$D/code"
  friend Bryn --speech-log --host-code-file="$D/code_bryn" --input-script="$D/hide_guest_hosts.txt"; B=$FRIEND_PID
  wait_log "$D/Bryn.log" "\[input\] relayed" || fail "Bryn, who hides, is not relayed: $(grep "never came" "$D/Bryn.log")"
  wait_code "$D/code_bryn"
  friend Cass --join-code-file="$D/code_bryn" --bot --route=; C=$FRIEND_PID
  wait_log "$D/Bryn.log" "\[input\] direct" || fail "Bryn's own world is not reached directly: $(grep "never came" "$D/Bryn.log")"
  [ "$(grep -c "focus: .*(CheckBox) 'Hide my IP address (slower)'" "$D/Bryn.log")" = 1 ] || fail "keys: the box was not reached"
  grep -q "our address is hidden from the host: true" "$D/Bryn.log" || fail "Bryn did not hide as a guest"
  # (Read aloud too, without going to the box.)
  grep -q "\[speech\] note | The host can see your IP address" "$D/Bryn.log" && grep -q "\[speech\] note | Only the online server can see" "$D/Bryn.log" || fail "who can see the address was not read aloud"
  grep -q "going online (our address is hidden: false)" "$D/Bryn.log" || fail "hiding as a guest changed how Bryn hosts"
  F="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/settings_on-Bryn.json"
  grep -q '"hide_joining": true' "$F" && grep -q '"hide_hosting": false' "$F" || fail "the two choices were not kept"
  stop_client "$C"; stop_client "$B"; stop_client "$A"
  mv "$D/Cass.log" "$D/Cass1.log"
  # The other way round, with a gamepad, and room for one.
  settings_for on-Dee '{"access":{"asked":true},"online":{"seats":1}}'
  friend Dee --host-code-file="$D/code_dee" --input-script="$ROOT/scripts/input/hide_host_pad.txt"; D1=$FRIEND_PID
  wait_code "$D/code_dee"
  friend Cass --join-code-file="$D/code_dee" --input-script="$(steps 'waitfor , relayed\nlog relayed\nwait 600\n')"; C=$FRIEND_PID
  wait_log "$D/Cass.log" "\[input\] relayed" || fail "Cass is not relayed by a host who hides"
  grep -q "our address is hidden from the host: false" "$D/Cass.log" || fail "the test is not one: Cass hides too"
  grep -q "going online (our address is hidden: true)" "$D/Dee.log" || fail "Dee does not hide as the host"
  grep -q "focus: .*(CheckBox) 'Hide my IP address (slower)'" "$D/Dee.log" || fail "gamepad: the box was not reached"
  wait_log "$D/Cass.log" "\[game\] This host hides everyone's IP address" || fail "Cass was not told that the host hides everyone"
  F="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/settings_on-Cass.json"
  ! grep -q '"hide_joining": true' "$F" 2>/dev/null || fail "the host's choice was taken for Cass's own"
  script_with hide_locked.txt "$D/code_dee"
  friend Eli --join-code-file="$D/code_dee" --input-script="$D/hide_locked.txt"
  wait_log "$D/Eli.log" "\[input\] free again" || fail "Eli's box was not locked for this code, or for others too: $(grep "never came" "$D/Eli.log")"
  grep -q "focus: .*(CheckBox) 'Hide my IP address (slower)'" "$D/Eli.log" || fail "Eli did not get to the locked box"
  ! grep -q "hide our address" "$D/Eli.log" || fail "the locked box could be changed"
  ! grep "never came\|nothing visible" "$D/Bryn.log" "$D/Dee.log" "$D/Cass.log" "$D/Eli.log" || fail "something was not on the screen"
  online_logs_ok Ada Bryn Cass1 Cass Dee Eli
  stop_client "$C"; stop_client "$D1"
}

stage_hide-rejoin() {
  local A B
  start_lily
  settings_for on-Bryn '{"access":{"asked":true},"online":{"hide_address":true,"address_explained":true}}'
  friend Ada --host-online --host-code-file="$D/code" --bot --route=; A=$FRIEND_PID
  sed "s#@BACK@#$D/back#" "$ROOT/scripts/input/hide_rejoin.txt" >"$D/hide_rejoin.txt"
  friend Bryn --join-code-file="$D/code" --input-script="$D/hide_rejoin.txt"; B=$FRIEND_PID
  wait_log "$D/Bryn.log" "\[input\] relayed" || fail "Bryn, who hid in both ways before, is not relayed"
  stop_lily
  wait_log "$D/Bryn.log" "\[game\] .* -> Join again" 400 || fail "Bryn did not lose the way"
  wait_log "$D/Ada.log" "\[online\] Retrying" || fail "Ada's world did not lose the online server"
  start_lily
  # (The second time that it is online.)
  for _ in $(seq 500); do [ "$(grep -c "\[online\] Online" "$D/Ada.log")" -ge 2 ] && break; sleep 0.2; done
  [ "$(grep -c "\[online\] Online" "$D/Ada.log")" -ge 2 ] || fail "the world did not come back online"
  : >"$D/back"
  wait_log "$D/Bryn.log" "\[input\] relayed again" || fail "Bryn is not relayed after joining again: $(grep "never came" "$D/Bryn.log")"
  [ "$(grep -c "our address is hidden from the host: true" "$D/Bryn.log")" = 2 ] || fail "not hidden both times"
  ! grep -q "our address is hidden from the host: false" "$D/Bryn.log" || fail "shown once"
  [ "$(grep -c "\[net\] welcome: " "$D/Bryn.log")" = 2 ] || fail "Bryn did not come in twice"
  ! grep "never came\|nothing visible" "$D/Bryn.log" || fail "something was not on the screen"
  online_logs_ok Ada Bryn
  stop_client "$B"; stop_client "$A"
}

stage_hide-dusk() {
  local A B
  start_lily
  friend Ada --host-online --host-code-file="$D/code" --stay --zone=hub --dusk-ask=2@2; A=$FRIEND_PID
  wait_log "$D/Ada.log" "\[dusk\] step 2 now" || fail "Ada's world did not get dark"
  settings_for on-Bryn '{"access":{"asked":true},"online":{"hide_joining":true}}'
  friend Bryn --join-code-file="$D/code" --input-script="$(steps 'waitfor This world is dark now\nwaitfor Only the online server can see your IP address.\nwait 0.5\ncheck dark\nkey Enter\nwaitfor , relayed\nlog relayed\nwait 600\n')"; B=$FRIEND_PID
  wait_log "$D/Bryn.log" "\[input\] relayed" || fail "Bryn did not get in, or not relayed: $(grep "never came\|connect screen" "$D/Bryn.log")"
  [ "$(grep -c "rejected: Darker { step: 2 }" "$D/Bryn.log")" = 1 ] || fail "Bryn was not told once that it is dark"
  [ "$(grep -c "our address is hidden from the host: true" "$D/Bryn.log")" = 2 ] || fail "not hidden both times"
  ! grep -q "our address is hidden from the host: false" "$D/Bryn.log" || fail "shown once"
  ! grep "never came" "$D/Bryn.log" || fail "something was not on the screen"
  online_logs_ok Ada Bryn
  stop_client "$B"; stop_client "$A"
}

stage_lily-away() {
  local A B
  start_lily
  friend Ada --host-online --host-code-file="$D/code" --input-script="$(steps 'waitfor Friends can join with\nkey P\nwaitfor Friends join with\nkey Down\nkey Down\nwait 0.2\nkey Enter\nwaitfor Hosting online\nwaitfor Bryn\nlog ready\nwaitfor Trying again...\nwait 0.3\ncheck away\nlog away\nkey Escape\nwaitfor Hosting: friends can'"'"'t join now\nlog the row says it\nwaitfor Friends join with\nkey Down\nkey Down\nwait 0.2\nkey Enter\nwaitfor Friends can join with this code.\nlog back\nwait 600\n')"; A=$FRIEND_PID
  friend Bryn --join-code-file="$D/code" --bot --route=; B=$FRIEND_PID
  wait_log "$D/Ada.log" "\[input\] ready" || fail "Bryn is not in the window"
  stop_lily
  wait_log "$D/Ada.log" "\[input\] away" || fail "the host was not told"
  # The Party window's row goes with it while that is open, there and back.
  wait_log "$D/Ada.log" "\[input\] the row says it" || fail "the Party window does not say it"
  sleep 5
  start_lily
  wait_log "$D/Ada.log" "\[input\] back" 500 || fail "the world did not come back online"
  friend Cass --join-code-file="$D/code" --bot --route=
  wait_log "$D/Cass.log" "\[net\] welcome: " || fail "the old code does not work again"
  grep "\[status\]" "$D/Bryn.log" | tail -1 | grep -q "online=true" || fail "Bryn, connected directly, lost the world"
  [ "$(grep -c "\[net\] welcome: " "$D/Bryn.log")" = 1 ] || fail "Bryn had to come in again"
  ! grep "never came" "$D/Ada.log" || fail "something was not on the host's screen"
  online_logs_ok Ada Bryn Cass
  stop_client "$B"; stop_client "$A"
}

stage_host-retry() {
  local A UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg" good
  # A file where the folder of the worlds would be.
  start_lily
  mkdir -p "$UD"; : >"$UD/hosted_worlds_on-Kim"
  friend Kim --host-online --host-code-file="$D/code_kim" --input-script="$(steps "waitfor Your world can't be saved\nwait 0.3\ncheck cant_keep\nfocus\nkey Down\nwait 0.2\nfocus\nkey Enter\nwaitfor Friends can join with\nlog hosts\nwait 600\n")"; A=$FRIEND_PID
  wait_log "$D/Kim.log" "\[input\] hosts" || fail "no hosting without keeping it: $(grep "never came" "$D/Kim.log")"
  grep -q "our server runs (kept: false)" "$D/Kim.log" || fail "kept all the same"
  friend Bryn --join-code-file="$D/code_kim" --bot --route=
  wait_log "$D/Bryn.log" "\[net\] welcome: " || fail "nobody gets into the world that is not kept"
  stop_client "$A"
  # The wrong key, in the settings this time.
  good=$(cat "$D/lily/address")
  export LILYPAD_SERVER=
  "$ROOT/target/debug/examples/lily_server" "$D/other" "$((PORT + 4))" >"$D/other.log" 2>&1 &
  for _ in $(seq 100); do [ -s "$D/other/address" ] && break; sleep 0.1; done
  settings_for on-Ada "{\"access\":{\"asked\":true},\"online\":{\"server\":\"${good%%/*}/$(sed 's#.*/##' "$D/other/address")\"}}"
  sed "s#@ADDRESS@#$D/lily/address#" "$ROOT/scripts/input/host_retry.txt" >"$D/host_retry.txt"
  friend Ada --host-online --host-code-file="$D/code_now" --input-script="$D/host_retry.txt"; A=$FRIEND_PID
  wait_code "$D/code_now"; cp "$D/code_now" "$D/code1"
  wait_code "$D/code_now" "$(cat "$D/code1")"; cp "$D/code_now" "$D/code2"
  wait "$A"
  grep -q "\[input\] quit" "$D/Ada.log" || fail "the host's script did not finish"
  ! grep "never came\|nothing visible" "$D/Ada.log" || fail "something was not on the host's screen"
  grep -q "\[online\] Failed(NotTrusted)" "$D/Ada.log" || fail "the test is not one: the wrong key was taken"
  # (Three presses, then one.)
  [ "$(grep -c "friends at most: .*set: true" "$D/Ada.log")" = 2 ] || fail "every press asked for a code"
  grep -q "friends at most: 10 (set: true, new code: true)" "$D/Ada.log" || fail "not ten friends"
  rm "$D/code_now"
  # (The address in the settings is that of this computer.)
  ! grep -v "LineEdit\|online server" "$D/Ada.log" | grep "127\.0\.0\.1" || fail "an address in the log"
  sed -i '/LineEdit/d' "$D/Ada.log"
  online_logs_ok Ada Bryn Kim
}

stage_code-many-worlds() {
  local S i code
  start_lily
  "$SERVER_BIN" --help | grep -q lilypad-server || fail "coop-server is built without its feature \`lilypad\`"
  "$SERVER_BIN" --bind 127.0.0.1 --port "$PORT" --data "$D/worlds" >"$D/server.log" 2>&1 &
  S=$!
  wait_log "$D/server.log" "friends can join with the code" || fail "the server has no code"
  code=$(grep -oE "join with the code [0-9A-Z]{4}-[0-9A-Z]{4}" "$D/server.log" | head -1 | grep -oE "[0-9A-Z]{4}-[0-9A-Z]{4}")
  echo -n "$code" >"$D/code"
  # Bryn makes the world, with a password. Cass is asked which, and forgets that first.
  friend Bryn --join-code-file="$D/code" --world="moth#hush-7" --bot --route=
  wait_log "$D/Bryn.log" "\[net\] welcome: .*world='moth'" || fail "the world named at once: not in"
  settings_for on-Cass '{"access":{"asked":true}}'
  friend Cass --join-code-file="$D/code" --speech-log --input-script="$ROOT/scripts/input/many_worlds.txt"
  wait "$FRIEND_PID"
  grep -q "\[input\] quit" "$D/Cass.log" || fail "the script did not finish"
  ! grep "never came\|nothing visible" "$D/Cass.log" || fail "something was not on the screen"
  grep -q "\[net\] welcome: .*world='moth'" "$D/Cass.log" || fail "Cass did not get in"
  ! grep "hush" "$D/Cass.log" "$D/Bryn.log" | grep -v "\[input\] type" || fail "the password is in a log"
  # Another server under the same code, as far as Dee's game remembers: said before anything is told it, and
  # joining once more goes on, over the questions for world and password.
  settings_for on-Dee "{\"access\":{\"asked\":true},\"online\":{\"servers\":[{\"code\":\"$code\",\"key\":\"$(printf 'ab%.0s' $(seq 32))\"}]}}"
  friend Dee --join-code-file="$D/code" --input-script="$ROOT/scripts/input/other_server.txt"
  wait "$FRIEND_PID"
  grep -q "\[input\] quit" "$D/Dee.log" || fail "another server: the script did not finish"
  ! grep "never came\|nothing visible" "$D/Dee.log" || fail "another server: something was not on the screen"
  [ "$(grep -c "leads to another server than before" "$D/Dee.log")" = 1 ] || fail "another server: not said once"
  grep -q "\[net\] welcome: .*world='moth'" "$D/Dee.log" || fail "another server: Dee did not get in"
  online_logs_ok Bryn Cass Dee
  kill "$S"; wait "$S" 2>/dev/null; return 0
}

stage_lily-hangs() {
  local A S T0
  start_lily; stop_lily
  # Something at its address takes the connection and says nothing, by TCP and by UDP.
  python3 - "$((PORT + 3))" <<'PY' &
import socket, sys, time
port = int(sys.argv[1])
t = socket.create_server(("127.0.0.1", port), backlog=64)
u = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
u.bind(("127.0.0.1", port))
time.sleep(300)
PY
  S=$!
  friend Ada --host-online --bot --route=; A=$FRIEND_PID
  wait_log "$D/Ada.log" "\[status\] t=[3-9].*online=true" || fail "the host does not play"
  stop_client "$A"
  friend Ada --host-online --input-script="$(steps 'waitfor Your world\nwait 1\nlog quits\nquit\n')"; A=$FRIEND_PID
  wait_log "$D/Ada.log" "\[input\] quits" || fail "the host does not play the second time"
  T0=$SECONDS
  wait "$A"; local rc=$?
  [ "$rc" = 0 ] || fail "quitting ended with $rc"
  [ $((SECONDS - T0)) -le 10 ] || fail "quitting took $((SECONDS - T0)) s"
  friend Bryn --join-code=7K3M-QX9D
  wait_log "$D/Bryn.log" "\[ui\] connect screen: The online server can't be reached" 200 || fail "joining: no end to it"
  kill "$S" 2>/dev/null
  online_logs_ok Ada Bryn
}

stage_full-party() {
  local A B G
  start_lily
  settings_for on-Ada '{"access":{"asked":true},"online":{"seats":2}}'
  friend Ada --host-online --host-code-file="$D/code" --bot --route=; A=$FRIEND_PID
  friend Bryn --join-code-file="$D/code" --bot --route=; B=$FRIEND_PID
  friend Cass --join-code-file="$D/code" --bot --route= --zone=rootwound
  wait_log "$D/Bryn.log" "\[net\] zone welcome" && wait_log "$D/Cass.log" "\[net\] zone welcome" || fail "the two did not get in"
  # Said in every zone, to host and guests, and only once.
  wait_log "$D/Ada.log" "\[game\] Cass joined your world" || fail "the host in the hub was not told of Cass in Rootwound"
  G=$(pgrep -P "$B"); kill -9 "$G"; wait "$B" 2>/dev/null
  mv "$D/Bryn.log" "$D/Bryn1.log"
  friend Bryn --join-code-file="$D/code" --bot --route=
  wait_log "$D/Bryn.log" "\[net\] welcome: " 60 || fail "Bryn did not get back in: $(grep "connect screen" "$D/Bryn.log")"
  friend Dee --join-code-file="$D/code"
  wait_log "$D/Dee.log" "\[ui\] connect screen: Ada's world is full" || fail "a stranger got in, or was not told"
  wait_log "$D/Cass.log" "\[game\] Bryn joined Ada's world" || fail "Cass in Rootwound was not told of Bryn"
  [ "$(grep -c "Cass joined\|Cass dropped in" "$D/Ada.log")" = 1 ] || fail "told more than once"
  online_logs_ok Ada Bryn Cass Dee
  stop_client "$A"
}

stage_panic-kept() {
  start_server
  gd --quit-after 200000 -- --connect="$URL" --world=pk --name=Ann --profile=pk --bot --stay --test-panic=3,14 >"$D/online.log" 2>&1 &
  local G=$!
  # Somebody who comes is something to say to Ann.
  wait_log "$D/online.log" "\[status\] t=4" || fail "Ann never got in"
  gd --quit-after 200000 -- --connect="$URL" --world=pk --name=Bea --profile=pkb --bot --stay >"$D/other.log" 2>&1 &
  local B=$!
  wait_log "$D/online.log" "\[ui\] connect screen: Something went wrong" 300 || fail "no way back to the menu"
  # Still running, and with a menu it can be quit from.
  sleep 1
  kill -0 "$G" 2>/dev/null || fail "the game ended"
  stop_client "$G"; stop_client "$B"
  no_errors "$D/other.log" || fail "errors at the friend's"
  grep -q "a message stopped the game: skipped (1)" "$D/online.log" || fail "the message was not skipped"
  awk '/skipped \(1\)/ { s = 1 } /\[status\]/ && s { ok = 1 } END { exit !ok }' "$D/online.log" || fail "the game did not go on after the message"
  grep -q "\[game\] session ended" "$D/online.log" || fail "the session was not ended properly"
  [ "$(grep -c "panicked\|--test-panic" "$D/online.log")" -ge 2 ] || fail "the test hook did nothing"
  find "$D" -path "*characters_pk/ann.json" | grep -q . || fail "no character saved"
  URL="" gd --quit-after 900 -- --solo --bot --profile=pk2 --test-panic=9999,3 >"$D/solo.log" 2>&1
  grep -q "\[ui\] connect screen: Something went wrong" "$D/solo.log" || fail "solo: no way back to the menu"
  # In the middle of photo mode: nothing of it stays, and the page that comes can be used.
  URL="" gd --quit-after 3000 -- --solo --zone=hub --name=Ann --profile=pk3 --test-panic=9999,9999,3 --input-script="$ROOT/scripts/input/photo_panic.txt" >"$D/photo.log" 2>&1
  grep -q "\[photo\] open" "$D/photo.log" && grep -q "\[ui\] connect screen: Something went wrong" "$D/photo.log" || fail "photo mode: no panic, or no way back"
  grep "\[input\] state broken" "$D/photo.log" | grep -q "blank=false .*photo: none" || fail "photo mode: the input or the page stayed"
  grep -q "\[ui-check\] photo_broken: 0 issue" "$D/photo.log" && grep -q "clickon 'Back': /root/Main/UiLayer" "$D/photo.log" || fail "photo mode: the page that came cannot be used"
}

stage_reconnect() {
  # Never connected: the connect screen says why, and no game starts by itself (more: join-fails).
  gd --quit-after 400 -- --connect="ws://127.0.0.1:1" --world=rc --name=Ann --profile=rc0 >"$D/unreachable.log" 2>&1
  grep -q "Can't reach the server" "$D/unreachable.log" || fail "no clear message for an unreachable server"
  grep -q "\[ui\] connect screen: Can't reach the server" "$D/unreachable.log" || fail "not back on the connect screen"
  ! grep -q "Session started" "$D/unreachable.log" || fail "a game started without the server"
  # The server goes away mid-session and comes back: Esc -> Reconnect joins again.
  start_server
  local S1=$! G
  gd -- --connect="$URL" --world=rc --name=Ann --profile=rc --input-script="$ROOT/scripts/input/reconnect.txt" >"$D/client.log" 2>&1 &
  G=$!
  for _ in $(seq 100); do grep -q "zone welcome" "$D/client.log" 2>/dev/null && break; sleep 0.1; done
  kill "$S1"; wait "$S1" 2>/dev/null
  sleep 2
  start_server
  wait "$G"
  grep -q "connection to the server was lost" "$D/client.log" || fail "no message when the server dropped"
  grep -q "\[ui\] reconnect to" "$D/client.log" || fail "the pause menu offered no Reconnect"
  [ "$(grep -c "\[net\] zone welcome" "$D/client.log")" -ge 2 ] || fail "reconnect did not rejoin the world"
  no_errors "$D/client.log" || fail "errors in the reconnect run"
}

stage_world-page() {
  start_server
  local S=$! A B
  world() { gd --quit-after "$1" -- --connect="$URL" --zone=hub --invulnerable --profile="wp-$2" --name="$2" "${@:3}"; }
  # Bravo comes and goes; Alpha's page, open all the while, follows.
  world 9000 Alpha --world=keep --bot --route= --world-page >"$D/alpha.log" 2>&1 &
  A=$!
  wait_log "$D/alpha.log" "\[world\] Kept: 1 player belongs here, 1 here now | Since " || fail "Alpha's page does not say that the world is kept"
  world 9000 Bravo --world=keep --bot --route= >"$D/bravo.log" 2>&1 &
  B=$!
  wait_log "$D/alpha.log" "\[world\] row 'Bravo': here now" || fail "Bravo is not on Alpha's page"
  stop_client "$B"
  wait_log "$D/alpha.log" "\[world\] row 'Bravo': today" || fail "Bravo, who left, is not listed with when they were last here"
  stop_client "$A"
  # The server starts anew: it still knows both.
  kill "$S"; wait "$S" 2>/dev/null
  start_server
  S=$!
  world 9000 Alpha --world=keep --input-script="$ROOT/scripts/input/world_page.txt" >"$D/again.log" 2>&1
  grep -q "\[input\] script done\|\[input\] quit" "$D/again.log" || fail "the input script did not finish"
  grep -q "\[world\] Kept: 2 players belong here, 1 here now" "$D/again.log" || fail "the restarted server does not know both"
  grep -q "\[world\] row 'Alpha': you" "$D/again.log" && grep -q "\[world\] row 'Bravo': today" "$D/again.log" || fail "the restarted server's page misses somebody"
  [ "$(grep -c "\[world\] page opened" "$D/again.log")" -eq 2 ] || fail "the page did not open from the pause menu and from the Party window"
  [ "$(grep -c "\[party\] window opened" "$D/again.log")" -eq 2 ] || fail "closing the page did not lead back to the Party window"
  [ "$(grep -c "\[ui-check\] world.* 0 issue" "$D/again.log")" -eq 2 ] || { grep "ui-check" "$D/again.log"; fail "layout issues on the page"; }
  # A world with a password: its maker sets it, then everybody needs it. Carol has none, then a
  # wrong one, and types the right one on the connect screen.
  world 400 Alpha --world="lock#hush-7" --bot --route= --world-page=0 >"$D/maker.log" 2>&1
  grep -q "\[world\] Kept: .*Has a password" "$D/maker.log" || fail "the maker's password did not lock the world"
  world 600 Carol --world=lock >"$D/none.log" 2>&1
  grep -q "\[ui\] connect screen: This world has a password" "$D/none.log" || fail "no password: the connect screen does not say why"
  world 9000 Carol --world="lock#hush-" --speech-log --input-script="$ROOT/scripts/input/world_password.txt" >"$D/carol.log" 2>&1
  grep -q "\[speech\] focus .*lock, with a password" "$D/carol.log" || fail "read aloud: the world field is not said, or not that it has a password"
  grep -q "\[ui\] connect screen: That isn't this world's password" "$D/carol.log" || fail "wrong password: the connect screen does not say why"
  grep -q "\[net\] welcome: .*world='lock'" "$D/carol.log" || fail "the right password, typed after the wrong one, did not let Carol in"
  ! grep -h "hush" "$D/maker.log" "$D/carol.log" "$D/server.log" | grep -v "^\[input\]" | grep . || fail "a password is in a log"
  ! grep -q "hush" "$D/server.log" || fail "the password is in the server's log"
  # Back in after the connection broke, without typing it again.
  world 9000 Carol --world="lock#hush-7" --input-script="$ROOT/scripts/input/reconnect.txt" >"$D/back.log" 2>&1 &
  A=$!
  wait_log "$D/back.log" "zone welcome" || fail "Carol did not get in with the password"
  kill "$S"; wait "$S" 2>/dev/null
  sleep 1
  start_server
  S=$!
  wait "$A"
  [ "$(grep -c "\[net\] zone welcome" "$D/back.log")" -ge 2 ] || fail "Reconnect did not send the password"
  ! grep -q "hush" "$D/back.log" || fail "the password is in the log of a reconnect"
  kill "$S"; wait "$S" 2>/dev/null
  # The founder of an open world types a password later: that alone sets none, the page offers it.
  # With the keys, and in another world with a gamepad.
  start_server
  S=$!
  for w in keys pad; do
    world 400 Alpha --world="late-$w" --bot --route= --world-page=0 >"$D/open-$w.log" 2>&1
    grep -q "\[world\] Kept: " "$D/open-$w.log" && ! grep -q "\[world\] offered" "$D/open-$w.log" || fail "$w: a founder who typed no password is offered to set one"
    world 9000 Alpha --world="late-$w#hush-9" --speech-log --input-script="$ROOT/scripts/input/world_lock_$w.txt" >"$D/lock-$w.log" 2>&1
    grep -q "\[world\] Kept: .*Has no password" "$D/lock-$w.log" || fail "$w: joining with a password set it by itself"
    grep -q "\[speech\] focus .*Set the password you typed" "$D/lock-$w.log" || fail "$w: the button is not read aloud"
    grep -q "\[ui-check\] world_lock.* 0 issue" "$D/lock-$w.log" || { grep "ui-check" "$D/lock-$w.log"; fail "$w: layout issues with the button"; }
    sed -n "/asked to set the password/,\$p" "$D/lock-$w.log" | grep -q "\[world\] Kept: .*Has a password" || fail "$w: the founder could not lock the world"
    sed -n "/asked to set the password/,\$p" "$D/lock-$w.log" | grep -q "\[speech\] focus .*Close" || fail "$w: the focus did not go back to Close"
    grep -q "\[world\] page closed" "$D/lock-$w.log" || fail "$w: the page did not close afterwards"
    ! grep -h "hush" "$D/lock-$w.log" "$D/server.log" | grep -v "^\[input\]" | grep . || fail "$w: the password is in a log"
    world 600 Dora --world="late-$w" >"$D/dora-$w.log" 2>&1
    grep -q "\[ui\] connect screen: This world has a password" "$D/dora-$w.log" || fail "$w: the world is still open"
    no_errors "$D/lock-$w.log" || fail "errors in lock-$w"
  done
  kill "$S"; wait "$S" 2>/dev/null
  # A server that keeps nothing says so.
  "$SERVER_BIN" --bind 127.0.0.1 --port "$PORT" --no-store >"$D/plain.log" 2>&1 &
  for _ in $(seq 50); do (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null && break; sleep 0.1; done
  world 400 Alpha --world=keep --bot --route= --world-page >"$D/off.log" 2>&1
  grep -q "\[world\] Off: 1 here now" "$D/off.log" || fail "a server without a store: the page does not say so"
  # Many players (made up): the list scrolls with everything one plays with.
  URL="" gd --quit-after 6000 -- --solo --zone=hub --world-page=sample --profile=wp-scroll --speech-log --input-script="$ROOT/scripts/input/world_scroll.txt" >"$D/scroll.log" 2>&1
  grep -q "\[speech\] choice .*Odessa.*\. " "$D/scroll.log" || fail "read aloud: the rows are not said when the list scrolls"
  for r in 2 9 54 1; do
    sed -n "/ keys$/,/ held$/p" "$D/scroll.log" | grep -q "\\[world\\] from row $r of 60" || fail "keys: the list never stood at row $r"
  done
  sed -n "/ held$/,/ gamepad$/p" "$D/scroll.log" | grep -q "\\[world\\] from row 8 of 60" || fail "a held key does not go on scrolling"
  for r in 2 9; do
    sed -n "/ gamepad$/,/ wheel$/p" "$D/scroll.log" | grep -q "\\[world\\] from row $r of 60" || fail "gamepad: the list never stood at row $r"
  done
  sed -n "/ wheel$/,/ scroll bar$/p" "$D/scroll.log" | grep -q "\\[world\\] from row 4 of 60" || fail "the mouse wheel does not scroll"
  grep -q "\\[world\\] scroll bar: from row " "$D/scroll.log" || fail "the scroll bar does not scroll"
  grep -q "\\[world\\] page closed" "$D/scroll.log" || fail "B did not close the page"
  for l in alpha bravo again maker none carol back off scroll; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_version-mismatch() {
  local v
  for v in older newer; do
    local PV=$(( $(grep -oE "PROTOCOL_VERSION: u16 = [0-9]+" "$ROOT/crates/protocol/src/lib.rs" | grep -oE "[0-9]+$") + $([ $v = older ] && echo -1 || echo 1) ))
    "$SERVER_BIN" --bind 127.0.0.1 --port "$PORT" --test-protocol-version="$PV" >"$D/server-$v.log" 2>&1 &
    local S=$!
    for _ in $(seq 50); do (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null && break; sleep 0.1; done
    gd --quit-after 600 -- --connect="ws://127.0.0.1:$PORT" --world=vm --name=Ann --profile=vm-$v >"$D/$v.log" 2>&1
    kill "$S"; wait "$S" 2>/dev/null
    grep -q "\[net\] rejected: VersionMismatch { server: $PV }" "$D/$v.log" || fail "$v: the client was not refused"
    if [ $v = older ]; then
      grep -q "\[ui\] connect screen: This server runs an older version .*host needs to update the server" "$D/$v.log" || fail "older server: no clear message on the connect screen"
    else
      grep -q "\[ui\] connect screen: This server runs a newer version .*Update your game" "$D/$v.log" || fail "newer server: no clear message on the connect screen"
    fi
    ! grep -q "Playing offline" "$D/$v.log" || fail "$v: the refusal was buried under a connection-lost toast"
    no_errors "$D/$v.log" || fail "errors in the $v run"
  done
}

stage_memory() {
  start_server --allow-dev
  # Bravo waits in the hub (keeping the world alive). Alpha clears part of rootwound and leaves
  # the world; rootwound is now empty. Bravo walks in: the zone is as Alpha left it (the dead stay
  # dead), then rests: the fallen come back.
  gd --quit-after 200000 -- --connect="$URL" --world=memory --zone=hub --name=Bravo --bot --route= --invulnerable --profile=mem-b --go="$D/go" \
    --console="waitfor go 400; tp rootwound; wait 5; rest" >"$D/memb.log" 2>&1 &
  local B=$!
  wait_log "$D/memb.log" "zone welcome: zone=hub" || fail "Bravo did not get in"
  gd --quit-after 200000 -- --connect="$URL" --world=memory --zone=rootwound --name=Alpha --bot --stay --fight --hit-mul=24 --invulnerable --profile=mem-a >"$D/mema.log" 2>&1 &
  local A=$!
  wait_count "$D/mema.log" "\[combat\] kill e=" 1 || fail "Alpha killed nothing in rootwound"
  stop_client "$A"
  wait_log "$D/server.log" "left.*player.*2" || fail "the server never saw Alpha leave"
  touch "$D/go"
  wait_count "$D/server.log" "\[zone\] [1-9][0-9]* fallen enemies return in rootwound" 1 || fail "the rest did not bring rootwound's dead back"
  stop_client "$B"
  grep -q "\[combat\] kill e=" "$D/mema.log" || fail "Alpha killed nothing in rootwound"
  grep -q "zone welcome: zone=rootwound present=\[\]" "$D/memb.log" || fail "Bravo is not alone in the zone"
  grep -qE "\[zone\] memory: [0-9]+ enemies, [1-9][0-9]* still down" "$D/server.log" || fail "the dead did not stay dead"
  grep -q "\[zone\] rested: the world's enemies return" "$D/memb.log" || fail "Bravo did not rest"
  grep -qE "\[zone\] [1-9][0-9]* fallen enemies return in rootwound" "$D/server.log" || fail "the rest did not bring rootwound's dead back"
  for l in mema memb; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

# Foes still down when the server last took up a zone nobody had been in.
still_down() { grep -oE "\[zone\] memory: [0-9]+ enemies, [0-9]+ still down" "$D/server.log" | tail -1 | grep -oE "[0-9]+ still" | grep -oE "[0-9]+" || echo 0; }

# The zone's own foes all stand when this player first looks.
all_stand() { # log
  local l; l=$(grep -m1 "\[combat-status\]" "$1")
  echo "$l" | grep -qE "[[ ]e[0-9]:[1-9]" && ! echo "$l" | grep -E "[[ ]e[0-9]{1,2}:0/"
}

stage_kept-world() {
  local C=(--world=kept --bot --invulnerable) A N Z=mossgate_walk
  start_server
  # Alpha pulls the lever and fells some foes; the server is stopped politely and started again.
  gd --quit-after 40000 -- --connect="$URL" "${C[@]}" --zone=$Z --name=Alpha --fight --hit-mul=30 --pull-levers-after=3 --profile=kept-a >"$D/a1.log" 2>&1 &
  A=$!
  wait_log "$D/a1.log" "gate opened: $Z/gate" 300 || fail "the gate never opened"
  wait_log "$D/a1.log" "\[combat\] kill e=[0-9]* n=1" 300 || fail "Alpha felled nothing"
  sleep 3
  kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  wait_log "$D/a1.log" "connection to the server was lost" 100 || fail "Alpha did not notice the server going"
  stop_client "$A"
  start_server
  gd --quit-after 40000 -- --connect="$URL" "${C[@]}" --zone=$Z --name=Alpha --fight --hit-mul=30 --profile=kept-a >"$D/a2.log" 2>&1 &
  A=$!
  wait_log "$D/a2.log" "\[store\] world [0-9a-f]* on server [0-9a-f]*: Kept" 300 || fail "the world isn't kept"
  wait_log "$D/server.log" "\[zone\] memory: " 300 || fail "no zone memory after the restart"
  N=$(still_down)
  [ "$N" -ge 1 ] || fail "the fallen came back with the restart"
  wait_log "$D/a2.log" "gate opened: $Z/gate" 100 || fail "the gate is shut after the restart"
  [ "$(grep -o "\[store\] world.*" "$D/a1.log" | head -1)" = "$(grep -o "\[store\] world.*" "$D/a2.log" | head -1)" ] || fail "not the same world and player"
  # More fall; two seconds later the server dies without a word.
  wait_log "$D/a2.log" "\[combat\] kill e=[0-9]* n=" 300 || fail "nothing more fell"
  sleep 3
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  stop_client "$A"
  local K
  K=$(grep -c "\[combat\] kill e=" "$D/a2.log")
  start_server
  gd --quit-after 900 -- --connect="$URL" "${C[@]}" --zone=$Z --name=Bravo --route= --profile=kept-b >"$D/b1.log" 2>&1
  local M
  M=$(still_down)
  # (Foes felled in the last moment may be missing; Alpha went on fighting offline too.)
  [ "$M" -gt "$N" ] || fail "after kill -9 $M foes are down, $N were before the last fight ($K kills)"
  grep -q "gate opened: $Z/gate" "$D/b1.log" || fail "the gate is shut after kill -9"
  # Nobody is here for a while. Then Charlie rests in the hub and walks over.
  sleep 4
  gd --quit-after 900 -- --connect="$URL" "${C[@]}" --zone=$Z --name=Charlie --route= --profile=kept-c >"$D/c1.log" 2>&1
  [ "$(still_down)" = "$M" ] || fail "an empty world changed: $(still_down) down, not $M"
  gd --quit-after 1500 -- --connect="$URL" "${C[@]}" --zone=hub --name=Charlie --route= --rest-after=3 --profile=kept-c >"$D/c2.log" 2>&1
  grep -q "\[zone\] rested: the world's enemies return" "$D/c2.log" || fail "Charlie did not rest"
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  start_server
  gd --quit-after 900 -- --connect="$URL" "${C[@]}" --zone=$Z --name=Bravo --route= --profile=kept-b >"$D/b2.log" 2>&1
  all_stand "$D/b2.log" || fail "the rest did not last"
  grep -q "zone welcome: zone=$Z .* props=[1-9]" "$D/b2.log" || fail "the lever did not last"
  grep -q "gate opened: $Z/gate" "$D/b2.log" || fail "the rest shut the gate"
  for l in a1 a2 b1 b2 c1 c2; do no_errors "$D/$l.log" || fail "errors in $l"; done
  ! grep -q " ERROR \|panicked" "$D/server.log" || fail "errors in the server's log"
  echo "   $N down after the restart, $M after kill -9 and an empty world; a rest brought them back"
}

stage_kept-boss() {
  local Z=shardcrown_arena
  start_server
  gd --quit-after 40000 -- --connect="$URL" --world=kb --zone=$Z --name=Alpha --bot --fight --hit-mul=20 --invulnerable --profile=kb-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "\[boss\] arena gate sealed" 300 || fail "the fight never began"
  wait_log "$D/a.log" "\[boss\] phase 2" 400 || fail "the boss was never wounded"
  sleep 3
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  stop_client "$A"
  sleep 4
  start_server
  # Bravo only stands at the door.
  gd --quit-after 1200 -- --connect="$URL" --world=kb --zone=$Z --name=Bravo --bot --route= --invulnerable --profile=kb-b >"$D/b.log" 2>&1
  grep -q "zone welcome: zone=$Z .*entities=[1-9][0-9]* props=[1-9]" "$D/b.log" || fail "the arena was not kept"
  grep -q "\[boss\] the fight nobody was left in is over" "$D/server.log" || fail "the boss is still half-fought"
  ! grep -q "\[boss\] pulled into the arena" "$D/b.log" || fail "Bravo was pulled into a fight long over"
  ! grep -q "\[boss\] arena gate sealed" "$D/b.log" || grep -q "\[boss\] intro 1" "$D/b.log" || fail "the arena is sealed without a fight"
  no_errors "$D/b.log" || fail "errors in b"
}

stage_kept-off() {
  start_server --no-store
  local C=(--world=off --zone=rootwound --bot --invulnerable)
  gd --quit-after 3000 -- --connect="$URL" "${C[@]}" --name=Alpha --fight --hit-mul=30 --profile=off-a >"$D/a.log" 2>&1
  grep -q "\[combat\] kill e=" "$D/a.log" || fail "Alpha felled nothing"
  grep -q "\[store\] world 0* on server 0*: Off" "$D/a.log" || fail "the server claims to keep the world"
  gd --quit-after 600 -- --connect="$URL" "${C[@]}" --name=Bravo --route= --profile=off-b >"$D/b.log" 2>&1
  all_stand "$D/b.log" && grep -q "zone welcome: zone=rootwound .* props=0" "$D/b.log" && ! grep "\[zone\] memory: " "$D/server.log" || fail "something was left of the world"
  [ ! -e "$D/worlds" ] || fail "--no-store wrote to the disk"
  for l in a b; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_old-client() {
  start_server
  local PV
  PV=$(grep -oE "PROTOCOL_VERSION: u16 = [0-9]+" "$ROOT/crates/protocol/src/lib.rs" | grep -oE "[0-9]+$")
  python3 - "$PORT" "$PV" <<'PY' || fail "a client of another version got no answer it understands"
import os, socket, struct, sys
port, ours = int(sys.argv[1]), int(sys.argv[2])

def ask(version, rest):
    s = socket.create_connection(("127.0.0.1", port), 5)
    s.settimeout(5)
    s.sendall(b"GET / HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
              b"Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n")
    head = b""
    while not head.endswith(b"\r\n\r\n"):
        head += s.recv(1)
    # Hello { version, name: "Old", world: "w", and as much as that version had after it }
    body = bytes([0, version]) + b"\x03Old\x01w" + rest
    mask = os.urandom(4)
    s.sendall(bytes([0x82, 0x80 | len(body)]) + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(body)))
    _, n = s.recv(1), s.recv(1)[0]
    return s.recv(n)

# ServerMsg::Rejected(VersionMismatch { server }): pinned bytes every version reads.
want = bytes([1, 0, ours])
for name, got in [("older", ask(ours - 1, b"")), ("much older", ask(14, b"\x00")),
                  ("newer", ask(ours + 1, b"\xff" * 40))]:
    print(f"   {name} client: {list(got)}")
    if got != want:
        sys.exit(f"{name}: expected {list(want)}")
PY
  ! grep -q "joined" "$D/server.log" || fail "somebody got in"
}

# How many of a zone's enemies the last [combat-status] line before `[dev] MARK` shows standing.
standing_at() { # log mark
  sed "/^\[dev\] $2\$/q" "$1" | grep "\[combat-status\]" | tail -1 | grep -oE "e[0-9]+:[1-9][0-9]*/" | wc -l
}

stage_rest-rule() {
  local L="$D/rest.log" m n
  cat >"$D/rest.dev" <<'DEV'
waitfor alive
quest grub_cull active
wait 6
echo START
kill all
waitfor clear
wait 200
echo WAITED
tp rootwound
wait 200
tp mossgate_walk
wait 8
echo BACK
die
wait 12
tp mossgate_walk
wait 8
echo DIED
rest
wait 8
echo RESTED
DEV
  gd --quit-after 36000 -- --solo --zone=mossgate_walk --exec="$D/rest.dev" --profile=rest-rule >"$L" 2>&1
  grep -q "^\[dev\] RESTED" "$L" || { grep "\[dev\]" "$L" | tail -5; fail "the script did not finish"; }
  n=$(standing_at "$L" START)
  [ "$n" -ge 5 ] || fail "only $n enemies at the start"
  for m in WAITED BACK DIED; do
    [ "$(standing_at "$L" $m)" = 0 ] || fail "$m: $(standing_at "$L" $m) enemies came back without a rest"
  done
  grep -qE "\[zone\] memory: [0-9]+ enemies, $n still down, 0 back from a rest \(empty (19|2[0-9])[0-9]s\)" "$L" || fail "the cleared zone was not remembered over 200 s"
  grep -q "\[combat\] respawned" "$L" || fail "the player never died"
  grep -q "\[quest\] none left here: shellgrub" "$L" || fail "the quest that wants more did not say how"
  grep -q "\[zone\] $n fallen enemies return in mossgate_walk: $n now, 0 once out of sight" "$L" || fail "the rest did not bring all $n back"
  [ "$(standing_at "$L" RESTED)" = "$n" ] || fail "after the rest $(standing_at "$L" RESTED) of $n stand"
  no_errors "$L" || fail "errors in the log"
}

stage_fallen-coins() {
  local L="$D/fell.log" K="$D/again.log" at
  gd --quit-after 3600 -- --solo --zone=hub --profile=fallen-coins \
    --console="wait 1; coins 1000; shrine hub; rest; wait 1; tp mossgate_walk; goto 1000 336; spawn shellgrub 3 elite here; waitfor noboss; wait 12; kill all; tp mossgate_walk; wait 1; quit" >"$L" 2>&1
  grep -q "^\[combat\] died" "$L" || fail "the foes killed nobody"
  grep -q "^\[zone\] entered hub from mossgate_walk" "$L" || fail "the rest point was not in the hub"
  grep -q "^\[loot\] 100 coins of ours lie in mossgate_walk" "$L" || fail "the coins did not wait in the zone"
  at=$(grep -oE "lie in mossgate_walk at [0-9]+ [0-9]+" "$L" | head -1 | grep -oE "[0-9]+ [0-9]+$")
  gd --quit-after 2400 -- --solo --zone=mossgate_walk --profile=fallen-coins \
    --console="wait 1; god; kill all; goto $at; wait 1.5; tp hub; tp mossgate_walk; wait 1; quit" >"$K" 2>&1
  [ "$(grep -c "^\[loot\] 100 coins you had lost are yours again" "$K")" = 1 ] || fail "the coins were not fetched, in full and once, after a restart"
  [ "$(grep -c "coins of ours lie in mossgate_walk" "$K")" = 1 ] || fail "fetched coins lie there again"
  no_errors "$L" && no_errors "$K" || fail "errors in the log"
}

stage_rest-moment() {
  local L="$D/moment.log" from
  gd --quit-after 2400 -- --solo --zone=hub --quest-at=26,24 --hurt-self=4 \
    --console="wait 2; spawn shellgrub 1 normal here 440 400; wait 4.6; kill all; goto 424 400" --input-script="$ROOT/scripts/input/rest.txt" --profile=rest-moment >"$L" 2>&1
  grep -q "\[rest\] refused: fighting" "$L" || fail "a rest right after a hit was not refused"
  from=$(grep -oE "\[rest\] sits down at .* shrine=true hp=[0-9]+/[0-9]+" "$L" | grep -oE "[0-9]+/[0-9]+$")
  [ -n "$from" ] || fail "no rest at the shrine"
  [ "${from%/*}" -lt "${from#*/}" ] || fail "nothing to refill ($from): asking healed"
  grep -qE "\[rest\] done hp=${from#*/}/${from#*/} kindle=[1-9]" "$L" || fail "health or kindle did not fill"
  grep -q "\[game\] Rested: healed, checkpoint set, the fallen return" "$L" || fail "no line on the HUD"
  grep -qE "\[audio\].*world_rested=1" "$L" || fail "no sound"
  grep -qE "\[fx\].* rest=1" "$L" || fail "no light"
  grep -E "\[ui-check\]" "$L"
  no_errors "$L" || fail "errors in the log"
}

goods_in_bag() { python3 - "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$1" <<'PY'
import glob, json, sys
c = json.load(open(glob.glob(sys.argv[1] + "/*.json")[0]))["character"]
print(c["coins"], sum(i.get("count", 1) for i in c["bag"] if i), sum(f["coins"] for f in c.get("fallen", [])))
PY
}
stage_loot-along() {
  local L="$D/boss.log" n had got A B
  local BOSS="god; kill all; wait 0.2"
  brought() { grep -oE "^\[loot\] Brought along: .*" "$1"; }
  items_of() { brought "$1" | grep -oE "[0-9]+ items?" | grep -oE "[0-9]+" | paste -sd+ | bc; }
  # A new character, closed at once: what it has without any of this.
  gd --quit-after 900 -- --solo --zone=hub --profile=loot-along --console="wait 1; quit" >"$D/start.log" 2>&1
  had=$(goods_in_bag loot-along)
  # A boss falls out of the magnet's reach, and we are off before anything comes.
  gd --quit-after 2400 -- --solo --zone=shardcrown_arena --profile=loot-along \
    --console="wait 2; $BOSS; tp hub; wait 2; quit" >"$L" 2>&1
  grep -q "^\[boss\] victory over colossus" "$L" || fail "the boss did not fall"
  [ "$(brought "$L" | wc -l)" = 1 ] || fail "not one line: $(brought "$L")"
  n=$(items_of "$L"); [ "${n:-0}" -ge 1 ] || fail "nothing came along"
  got=$(goods_in_bag loot-along)
  # (Now and then the boss leaves named gear, which goes straight into the bag.)
  n=$((n + $(echo "$had" | cut -d' ' -f2) + $(grep -cE "^\[loot\] picked up|^\[named\] found" "$L")))
  [ "$(echo "$got" | cut -d' ' -f2)" = "$n" ] || fail "in the bag: $got, expected $n things (had $had)"
  # Once: after a restart, back where it lay, and away again.
  gd --quit-after 2400 -- --solo --zone=hub --profile=loot-along --console="wait 1; god; tp shardcrown_approach; wait 1; tp hub; wait 1; quit" >"$D/again.log" 2>&1
  [ -z "$(brought "$D/again.log")" ] || fail "came along again: $(brought "$D/again.log")"
  [ "$(goods_in_bag loot-along)" = "$got" ] || fail "after a restart: $(goods_in_bag loot-along), before: $got"
  # A death that ends in another area: 30 coins lay there, 100 fell. Only the 30 come along.
  gd --quit-after 3600 -- --solo --zone=hub --profile=loot-death \
    --console="wait 1; coins 1000; shrine hub; rest; wait 1; tp mossgate_walk; goto 1000 336; drop_coins 30 300; spawn shellgrub 3 elite here; wait 12; quit" >"$D/death.log" 2>&1
  grep -q "^\[zone\] entered hub from mossgate_walk" "$D/death.log" || fail "the rest point was not in the hub"
  [ "$(brought "$D/death.log" | grep -oE "[0-9]+ coins \(")" = "30 coins (" ] || fail "after a death: $(brought "$D/death.log")"
  echo "$(goods_in_bag loot-death)" | grep -qE "^930 [0-9]+ 100$" || fail "after a death: $(goods_in_bag loot-death)"
  # The game is closed with something on the floor; the next start has it, and no second time.
  for n in 1 2; do
    gd --quit-after 1200 -- --solo --zone=hub --profile=loot-quit --console="$([ "$n" = 1 ] && echo "wait 1; coins 100; drop_coins 30 300; wait 0.5; quit" || echo "wait 2; quit")" >"$D/quit$n.log" 2>&1
    goods_in_bag loot-quit | grep -q "^130 " || fail "start $n: $(goods_in_bag loot-quit)"
  done
  # Of two at a boss one leaves before the spoils are picked up: the friend hears of each rare find, once.
  start_server --allow-dev
  gd --quit-after 60000 -- --connect="$URL" --world=told --name=Stays --profile=loot-stays --zone=shardcrown_arena \
    --console="waitfor welcome 60; god; waitfor friend 60; wait 300" >"$D/stays.log" 2>&1 &
  B=$!
  wait_log "$D/stays.log" "zone welcome: zone=shardcrown_arena" || fail "nobody at the boss"
  gd --quit-after 60000 -- --connect="$URL" --world=told --name=Goes --profile=loot-goes --zone=shardcrown_arena \
    --console="waitfor welcome 60; waitfor friend 60; wait 1; god; kill all; waitfor noboss 30; wait 0.1; tp hub; wait 3; quit" >"$D/goes.log" 2>&1
  n=$(grep -cE "^\[loot\] friends hear of|^\[named\] found|^\[loot\] picked up .*\((Rare|Epic|Legendary)\)" "$D/goes.log")
  grep -q "^\[loot\] friends hear of" "$D/goes.log" || fail "no rare find came along: $(brought "$D/goes.log")"
  for _ in $(seq 25); do [ "$(grep -c "^\[game\] Goes found " "$D/stays.log")" -ge "$n" ] && break; sleep 0.2; done
  [ "$(grep -c "^\[game\] Goes found " "$D/stays.log")" = "$n" ] || fail "the friend heard of $(grep -c "^\[game\] Goes found " "$D/stays.log") finds, not $n"
  stop_client "$B"
  # Two in one zone with coins on the floor each; the server goes, then both leave.
  for n in "A 30" "B 50"; do
    set -- $n
    gd --quit-after 60000 -- --connect="$URL" --world=along --name="Loot$1" --profile="loot-$1" --zone=hub --go="$D/go" \
      --console="waitfor welcome 60; waitfor friend 60; coins 100; drop_coins $2 300; wait 1; echo LAID; waitfor go 120; tp mossgate_walk; wait 1; quit" >"$D/$1.log" 2>&1 &
    [ "$1" = A ] && A=$! || B=$!
  done
  for n in A B; do wait_log "$D/$n.log" "^\[dev\] LAID" || fail "$n laid nothing down"; done
  stop_client "$SERVER_PID"
  for n in A B; do wait_log "$D/$n.log" "\[net\] disconnected" || fail "$n did not lose the server"; done
  touch "$D/go"
  wait "$A" "$B"
  for n in "A 130" "B 150"; do
    set -- $n
    [ "$(brought "$D/$1.log" | wc -l)" = 1 ] || fail "$1: $(brought "$D/$1.log")"
    goods_in_bag "loot-$1" | grep -q "^$2 " || fail "$1 has $(goods_in_bag "loot-$1") coins, things, fallen; not $2"
  done
  for n in start boss again death quit1 quit2 goes stays A B; do no_errors "$D/$n.log" || fail "errors in $n"; done
}
stage_second-look() {
  local L="$D/second.log"
  part() { sed -n "/^\[input\] $1\$/,/^\[input\] $2\$/p" "$L"; }
  gd --quit-after 7200 -- --solo --zone=hub --console="wait 1; level 20; coins 500; give riveted_helm; give red_tonic 2" \
    --input-script="$ROOT/scripts/input/second_look.txt" --profile=second-look >"$L" 2>&1
  grep -q "^\[input\] finished" "$L" || fail "the script did not finish"
  part "an empty slot" "the dressing room" | grep -qF "Nothing on [1] yet" || fail "an empty ability slot says nothing"
  part "the dressing room" "a helmet under a look" | grep -q "focus: .*'Head'" || fail "PgDn does not turn the dressing room's tabs"
  grep -q "\[ui\] Equipped Riveted Helm. It doesn't show: your wardrobe has [A-Z][a-z]* there" "$L" || fail "a covered helmet does not say why"
  grep -qE "\[ui\] Shows only Weapons: [0-9]+ more in your bag" "$L" || fail "a kept filter does not say what it hides"
  part "a tab from a picked row" "an event" | grep -q "focus: .*'Sell'" || fail "PgDn is dead with a row of the shop picked"
  part "an event" "a fall" | grep -q "\[words\] [0-9,]* Glowfall " || fail "no box of the event"
  part "a fall" "up again" | grep -q "\[words\].* You fell" || fail "no word of the fall"
  part "a fall" "up again" | grep -q "\[words\] [0-9,]* Glowfall " && fail "the event's box lies over the word of the fall"
  part "up again" "finished" | grep -q "\[words\] [0-9,]* Glowfall " || fail "the event's box did not come back"
  grep -E "\[ui-check\]" "$L"
  no_errors "$L" || fail "errors in the log"
}

stage_where-to() {
  local L="$D/keys.log" P="$D/pad.log"
  part() { sed -n "/^\[input\] $2\$/,/^\[input\] $3\$/p" "$1"; }
  gd --quit-after 9000 -- --solo --zone=hub --speech-log --input-script="$ROOT/scripts/input/where_to.txt" --profile=where-to \
    --console="wait 1; god; level 3; quest down_the_hollow active; tp mossgate_walk; wait 1; tp hollow_drop; wait 1; tp hub waypoint; wait 1" >"$L" 2>&1 &
  local keys=$!
  look_settings where-to-pad '{"access": {"largest_text": true}, "video": {"large_text": true}}'
  gd --quit-after 3000 -- --solo --zone=hub --speech-log --input-script="$ROOT/scripts/input/where_to_pad.txt" --profile=where-to-pad \
    --console="wait 1; level 3; unlock map; quest down_the_hollow active; tp hub waypoint" >"$P" 2>&1 &
  wait "$keys" $! || true
  for n in "$L" "$P"; do
    grep -q "^\[input\] done" "$n" || fail "$n: the script did not finish"
    ! grep -E "\[ui-check\] .*: [1-9][0-9]* issue" "$n" || fail "$n: layout issues"
    no_errors "$n" || fail "$n: errors in the log"
  done
  part "$L" "the tracker" "the map" | grep -q "\[words\].*On the way there: .*, a quest of Warden Hask" || fail "nothing on the way there"
  [ "$(grep -c "\[speech\].*On the way there: " "$L")" -le 3 ] || fail "it is said again and again"
  part "$L" "the map" "the quest log" | grep -q "\[words\] [0-9,]* 3$" || fail "no level on the map"
  part "$L" "the map" "the quest log" | grep -q "\[words\] [0-9,]* 14!$" || fail "no warning on the map"
  grep -q "\[speech\].*Your quest leads to .*, foes level [0-9]*, far above your 3" "$L" || fail "the map read aloud says no level"
  part "$L" "the quest log" "Pell" | grep -q "log: down_the_hollow: Leads to .*, foes level [0-9]*, far above your 3" || fail "no level in the quest log"
  grep -q "\[quest\] pell in passing: " "$L" || fail "Pell says nothing in passing"
  [ "$(part "$L" "Pell" "a fall" | grep -c "\[dialogue\] pell: pell_greet")" = 2 ] || fail "Pell does not talk again once met"
  part "$L" "a fall" "done" | grep -q "\[words\].* Felled by: Shellgrub[,.] " || fail "not said what felled us"
  grep -q "\[speech\].*Felled by: Shellgrub" "$L" || fail "what felled us is not read aloud"
  part "$P" "the waypoint" "the quest log" | grep -q "\[words\].*Travel: [A-Za-z ]* (foes [0-9]*!)" || fail "no level in the waypoint's list"
  grep -q "\[speech\].*Travel: .*foes level [0-9]*, far above you" "$P" || fail "the list read aloud says no level"
  part "$P" "the quest log" "done" | grep -q "log: .*: Leads to .*, foes level [0-9]*, far above your 3" || fail "no level in the quest log (pad)"
}

# From cell $3,$4 of zone $2 to zone $5, by an input script ($6) or the route bot ($6 = its exit);
# $7: frames it may take (3000).
way_out() {
  local n="$1" zone="$2" x=$(($3 * 16 + 8)) y=$((($4 + 1) * 16)) how
  if [[ "$6" == *.txt ]]; then how=(--input-script="$ROOT/scripts/input/$6"); else how=(--bot --route-planned --route="$6"); fi
  # (By way of the hub: a bot that starts in the zone is out before the console puts it there.)
  gd --quit-after "${7:-3000}" -- --solo --zone=hub --profile="out-$n" "${how[@]}" \
    --console="god; tp $zone; goto $x $y; kill all; wait 0.5; kill all; goto $x $y" >"$D/$n.log" 2>&1
  no_errors "$D/$n.log" || fail "$n: errors in the log"
  [ "$(grep -c "\[dev\] moved to $x $y" "$D/$n.log")" = 2 ] || fail "$n: never stood at $3,$4 of $zone"
  [ -z "$5" ] || grep -q "\[zone\] entered $5 from $zone" "$D/$n.log" || fail "$n: no way out of $zone from $3,$4"
}

stage_way-out() {
  way_out hollow hollow_drop 12 59 hub climb_hollow.txt &
  local jobs=($!)
  way_out prism prism_chimney 21 23 rootwound climb_prism_high.txt &
  jobs+=($!)
  # (To the lift's foot; no exit there.)
  way_out prism-low prism_chimney 14 55 "" climb_prism_low.txt &
  jobs+=($!)
  local j
  for j in "${jobs[@]}"; do wait "$j" || fail "a climb failed"; done
  grep "\[input\] state end" "$D/prism-low.log" | grep -q "pos=[0-9]*,480 " || fail "not up at the lift"
  jobs=()
  way_out ivy-right ivy_cistern 38 21 sunken_belfry 1 &
  jobs+=($!)
  way_out ivy-pit ivy_cistern 22 21 sunken_belfry 1 &
  jobs+=($!)
  way_out ivy-floor ivy_cistern 15 17 sunken_belfry 1 &
  jobs+=($!)
  for j in "${jobs[@]}"; do wait "$j" || fail "a way out failed"; done
  jobs=()
  way_out bells bell_deeps 74 19 wreckers_row 1 &
  jobs+=($!)
  way_out bellows bellows_shaft 14 3 slag_galleries 2 &
  jobs+=($!)
  way_out glimmer glimmer_hall 72 24 hollow_drop 1 &
  jobs+=($!)
  for j in "${jobs[@]}"; do wait "$j" || fail "a way out failed"; done
  jobs=()
  # (Both in the nets, 28 tiles under the way: up through a turning hollow, and a light one. The bot
  # now and then misses the turning one a few times.)
  way_out nets-turning slack_lines 28 51 upside_row 1 10800 &
  jobs+=($!)
  way_out nets-light slack_lines 98 51 long_plumb 2 &
  jobs+=($!)
  for j in "${jobs[@]}"; do wait "$j" || fail "a way out failed"; done
}

stage_stuck() {
  local L="$D/stuck.log" hp xp
  # (The hub's shrine is at x 424, its spawn at x 360.)
  gd --quit-after 3000 -- --solo --zone=hub --quest-at=22,24 \
    --console="wait 1; goto 440 400; wait 1; tp rootwound; wait 1; spawn shellgrub 2 normal here 110 368; wait 2.5; kill all" \
    --input-script="$ROOT/scripts/input/stuck.txt" --input-shots="$D/shots" --profile=stuck >"$L" 2>&1
  [ "$(grep -c "focus: .*'I'm stuck'" "$L")" = 2 ] || fail "the row is not where the script looks"
  grep -q "\[stuck\] row: Err(\"Too soon after a fight\")" "$L" || fail "not refused right after a blow"
  grep "\[input\] state refused" "$L" | grep -q "screen=pause" || fail "a refused row did something"
  grep -q "\[stuck\] row: Ok(\"Back to your last rest point: Lanternrest\")" "$L" || fail "no way back when calm"
  grep "\[input\] state back" "$L" | grep -q "pos=424,400 .*screen=none" || fail "not back at the shrine"
  grep -q "\[zone\] entered hub from rootwound" "$L" || fail "not through the zone change"
  grep "\[input\] state home" "$L" | grep -q "pos=360,400" || fail "from the rest point: not home"
  grep "\[input\] state again" "$L" | grep -q "pos=360,400" || fail "by mouse: not home"
  hp=$(grep -oE "me=[0-9]+/[0-9]+" "$L" | tail -1)
  [ "${hp%/*}" != "me=${hp#*/}" ] || fail "it healed ($hp)"
  # (But for the loot that was left lying and came along: that is picked up.)
  xp=$(sed -n '/\[stuck\] RestPoint/,/\[input\] state back/p' "$L" | grep "\[skills\] xp" | sed -E 's/gleaning\+[0-9]+ ?//' | grep -E "xp [a-z]")
  [ -z "$xp" ] || fail "it paid XP: $xp"
  ! grep -E "\[ui-check\]" "$L" | grep -v " 0 issue" || fail "layout issues"
  no_errors "$L" || fail "errors in the log"
  L="$D/boss.log"
  gd --quit-after 2400 -- --solo --zone=shardcrown_arena --profile=stuck-boss \
    --console="god; wait 1; boss colossus; waitfor boss; freeze on; goto 640 368" \
    --input-script="$ROOT/scripts/input/stuck_boss.txt" --input-shots="$D/shots" >"$L" 2>&1
  grep -q "arena gate sealed" "$L" || fail "the arena never sealed"
  grep -q "focus: .*'I'm stuck'" "$L" || fail "boss: the row is not where the script looks"
  grep -q "\[stuck\] row: Err(\"Not during a boss fight\")" "$L" || fail "not refused in the arena"
  grep "\[input\] state sealed" "$L" | grep -q "screen=pause" || fail "the refused row did something in the arena"
  no_errors "$L" || fail "errors in the arena"
}

stage_stuck-coop() {
  start_server --allow-dev
  local L="$D/a.log" C=(--connect="$URL" --world=stuckc)
  gd --quit-after 9000 -- "${C[@]}" --zone=rootwound --name=Bravo --bot --route= --invulnerable --profile=stuck-b >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/b.log" "zone welcome: zone=rootwound" || fail "Bravo did not get in"
  gd --quit-after 9000 -- "${C[@]}" --zone=hub --quest-at=22,24 --name=Pat --profile=stuck-a \
    --console="waitfor welcome; goto 440 400; wait 1; tp rootwound; wait 1; goto 240 368; spawn shellgrub 2 normal here 246 368; wait 2.5; kill all" \
    --input-script="$ROOT/scripts/input/stuck_coop.txt" >"$L" 2>&1
  stop_client "$B"
  grep -q "\[input\] done" "$L" || fail "the script did not finish"
  grep -qE "zone welcome: zone=rootwound .*present=\[Bravo" "$L" || fail "Pat never met Bravo"
  sed -n '/Err("Too soon after a fight")/,$p' "$L" | grep -q "row: Ok(\"Back to your last rest point: Lanternrest\")" || fail "refused after a blow, then free: not seen"
  grep "\[input\] state back" "$L" | grep -q "pos=424,400" || fail "not back at the shrine"
  [ "$(grep -c "zone welcome: zone=hub" "$L")" = 2 ] || fail "the server should have moved Pat to the hub once"
  grep "\[input\] state home" "$L" | grep -q "pos=360,400" || fail "from the rest point: not home"
  grep -q "\[party\] Pat is in hub" "$D/b.log" || fail "Bravo did not hear of it"
  ! grep -E "\[ui-check\]" "$L" | grep -v " 0 issue" || fail "layout issues"
  no_errors "$L" || fail "errors in Pat's log"
  no_errors "$D/b.log" || fail "errors in Bravo's log"
}

stage_rest-coop() {
  start_server --allow-dev
  # Slag Galleries, 1664 px wide. Alpha clears it and stands at its east end,
  # Bravo at the west end; Bravo rests. Foes in the middle return at once, those near either of
  # them don't; when Alpha has left, Bravo's side still waits for Bravo to look away.
  local C=(--connect="$URL" --world=restc --zone=slag_galleries --invulnerable) W
  cat >"$D/a.dev" <<'DEV'
waitfor welcome
wait 3
kill all
waitfor clear 60
goto 1600 460
echo CLEARED
wait 30
echo LEAVING
tp hub
wait 30
DEV
  cat >"$D/b.dev" <<'DEV'
waitfor welcome
goto 60 460
wait 6
echo RESTING
rest
wait 34
echo WATCHED
goto 1600 460
wait 8
echo AWAY
DEV
  gd --quit-after 90000 -- "${C[@]}" --name=Alpha --exec="$D/a.dev" --profile=restc-a >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/a.log" "^\[dev\] CLEARED" 400 || fail "Alpha did not clear the zone"
  gd --quit-after 90000 -- "${C[@]}" --name=Bravo --exec="$D/b.dev" --profile=restc-b >"$D/b.log" 2>&1 &
  local B=$!
  wait_log "$D/b.log" "^\[dev\] AWAY" 500 || fail "Bravo's script did not finish"
  stop_client "$A"; stop_client "$B"
  W=$(grep -oE "\[zone\] [0-9]+ fallen enemies return in slag_galleries: [0-9]+ now, [0-9]+ once out of sight" "$D/server.log" | head -1)
  echo "   $W"
  grep -qE "\[rest\] Bravo rested (near us|far away)" "$D/a.log" || fail "Alpha was not told of the rest"
  local all now later
  read -r all now later <<<"$(echo "$W" | sed -E 's/.* ([0-9]+) fallen .*: ([0-9]+) now, ([0-9]+) once.*/\1 \2 \3/')"
  [ "${now:-0}" -ge 1 ] || fail "nobody off screen came back at once"
  [ "${later:-0}" -ge 1 ] || fail "nobody in sight waited"
  # While Bravo watches, also with Alpha gone, someone still waits.
  [ "$(standing_at "$D/b.log" WATCHED)" -ge "$now" ] || fail "Bravo never saw the ones that returned"
  [ "$(standing_at "$D/b.log" WATCHED)" -lt "$all" ] || fail "an enemy came back in Bravo's sight"
  grep -q "returns out of sight" "$D/server.log" || fail "the waiting ones did not return when Bravo walked off"
  [ "$(standing_at "$D/b.log" AWAY)" = "$all" ] || fail "only $(standing_at "$D/b.log" AWAY) of $all came back in the end"
  # Nobody returned on a screen: 180 px up or down plus the margin is the nearest that can be.
  for W in $(cat "$D/server.log" | grep -oE "nearest player [0-9]+" | grep -oE "[0-9]+"); do
    [ "$W" -ge 276 ] || fail "an enemy returned $W px from a player"
  done
  for l in a b; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_boss2() {
  gd --quit-after 12000 -- --solo --bot --fight --zone=wraith_arena --hit-mul=327 --invulnerable --profile=boss2-solo >"$D/boss2-solo.log" 2>&1
  for want in "\[boss\] intro 1 e=[0-9]* (Kilnwraith)" "\[boss\] arena gate sealed" "\[boss\] phase 2" "\[boss\] phase 3" "\[boss\] victory over kilnwraith e=[0-9]* first=" "\[boss\] arena gate opened" "music -> Some(Boss2)"; do
    grep -q -- "$want" "$D/boss2-solo.log" || fail "solo Kilnwraith: missing '$want'"
  done
  no_errors "$D/boss2-solo.log" || fail "errors in the solo Kilnwraith fight"
}

stage_quest-open() {
  # A new character: Wick's dialogue, the tutorial's jumps / dashes / slashes (the fight bot's),
  # breaking a pot, the Mossgate shellgrubs, the Skills tab, meeting the station keepers through
  # their stations, resting, until the main story starts.
  local L="$D/quest-open.log"
  gd --quit-after 40000 -- --solo --bot --fight --quest-bot --zone=hub --enemies=shellgrub --hit-mul=3 --respawn=8 --profile=smoke-qbot >"$L" 2>&1
  for want in "\[quest\] bootstrap: new character -> active=\[first_light\]" "\[dialogue\] end wick_intro (finished)" \
      "\[quest\] complete first_light" "\[quest\] complete moss_and_teeth" "\[quest\] complete kindred_flames" \
      "\[ui\] station opened: Pell's Wares" "\[quest\] started the_dimming" "\[quest-test\] opening done"; do
    grep -q -- "$want" "$L" || { grep -E "quest" "$L" | tail -15; fail "quest opening: missing '$want'"; }
  done
  no_errors "$L" || fail "errors in the quest opening"
}

stage_dev-debug() {
  # The console cannot save its settings here (a folder has its file's name): two warnings.
  # (A user folder each: the engine's log file is in it.)
  local U="$D/xdg/hub/godot/app_userdata/coop-action-rpg" z L
  mkdir -p "$U/dev_console.json"
  local ALL="view all on; waitfor reach 600; view net off; view net on; wait 3"
  local OFF="view all off; freecam off; hud on; wait 0.2; view; echo stage done"
  XDG_DATA_HOME="$D/xdg/hub" gd --quit-after 60000 -- --solo --zone=hub --perf-soak=5 --profile=dbg-hub --console="where; alias a echo; alias a echo; wait 1.2; log; $ALL; shot x; freecam on; hud off; wait 2; $OFF" >"$D/hub.log" 2>&1 &
  local pids=($!)
  XDG_DATA_HOME="$D/xdg/fight" gd --quit-after 40000 -- --solo --zone=rootwound --bot --fight --profile=dbg-fight --console="$ALL; wait 10; $OFF" >"$D/fight.log" 2>&1 &
  pids+=($!)
  XDG_DATA_HOME="$D/xdg/boss" gd --quit-after 40000 -- --solo --zone=shardcrown_arena --bot --fight --invulnerable --profile=dbg-boss --console="$ALL; waitfor boss 60; wait 15; $OFF" >"$D/boss.log" 2>&1 &
  pids+=($!)
  XDG_DATA_HOME="$D/xdg/trial" gd --quit-after 40000 -- --solo --zone=trial-l-1-5-0 --profile=dbg-trial --console="$ALL; $OFF" >"$D/trial.log" 2>&1 &
  pids+=($!)
  for z in hub fight boss trial; do
    L="$D/$z.log"
    for _ in $(seq 2000); do grep -q "^\[dev\] stage done" "$L" 2>/dev/null && break; sleep 0.1; done
    grep -q "^\[dev\] stage done" "$L" || { grep "\[dev\]" "$L" | tail; fail "$z: the script did not finish"; }
  done
  sleep 1
  kill "${pids[@]}" 2>/dev/null; wait "${pids[@]}" 2>/dev/null
  for z in hub fight boss trial; do
    L="$D/$z.log"
    grep -q "\[dev\] reach of .*in reach" "$L" || fail "$z: no reach check"
    grep -q "\[dev\] nothing is on (0 nodes left)" "$L" || fail "$z: nodes of the debug view stayed behind"
    no_errors "$L" || fail "errors in $z"
  done
  L="$D/hub.log"
  grep -q "\[dev\] error: shot: there is no picture without a window" "$L" || fail "shot without a window: no clear message"
  grep -q "\[dev\] WARNING: .*could not save the console's settings.* (x2)" "$L" || { grep "\[dev\]" "$L" | head -20; fail "the engine's warnings did not reach the console (once, counted)"; }
  grep "\[perf-soak\]" "$L" | tail -1 | grep -q "orphans=0 " || fail "orphan nodes"
  for z in fight boss trial; do ! grep "\[dev\] error" "$D/$z.log" || fail "$z: a command failed"; done
}

stage_dev-net() {
  SIM="--respawn=6" start_server --allow-dev
  local A="$D/ada.log" B="$D/bea.log" EV=--world-event=vigil@hub:100000:60 p i
  gd -- --connect="$URL" --world=dev --zone=rootwound --name=Ada --bot --stay --fight --hit-mul=9 --invulnerable --respawn=6 "$EV" --profile=dev-a >"$A" 2>&1 &
  local PA=$!
  wait_log "$A" "\[net\] zone welcome" || fail "Ada did not get in"
  # Bea's hits and everyone's kills cross the bad connection.
  gd -- --connect="$URL" --world=dev --zone=rootwound --name=Bea --bot --stay --fight --hit-mul=9 --invulnerable --respawn=6 "$EV" --profile=dev-b \
    --console="netsim 150 30 5; view net on; echo fight" >"$B" 2>&1 &
  local PB=$!
  wait_count "$B" "\[combat\] kill e=.*auth=zone" 4 450 || fail "$(apart "too few shared kills" "$A=Ada" "$B=Bea")"
  sleep 2 # (what is still on its way)
  kill "$PA"; wait "$PA" 2>/dev/null
  grep -q "\[dev\] netsim: 150 ms +0-30, 5 % loss each way" "$B" || fail "netsim did not start"
  # Every kill Bea saw was the zone's, and she saw it once.
  grep -oE "\[combat\] kill e=.*auth=zone" "$B" | sort >"$D/b.kills"
  grep -oE "\[combat\] kill e=.*auth=zone" "$A" | sort >"$D/a.kills"
  echo "   kills: Ada $(wc -l <"$D/a.kills"), Bea $(wc -l <"$D/b.kills")"
  [ -z "$(uniq -d "$D/b.kills")" ] || fail "Bea saw a kill twice"
  as_the_zone_says "$A" "$B" || fail "a player saw another fight than the zone's"
  kills_consistent "$A" && kills_consistent "$B" || fail "kill numbering"
  kill "$PB"; wait "$PB" 2>/dev/null

  # Reconnect, then bots.
  local C="$D/cyd.log"
  gd -- --connect="$URL" --world=dev2 --zone=hub --name=Cyd --profile=dev-c \
    --console="waitfor welcome; reconnect; where; bots 2 wander; waitfor bots 120; echo bots in; wait 2; bots 0; wait 2; where; disconnect; wait 0.5; bots 1; echo stage done" >"$C" 2>&1 &
  local PC=$!
  for _ in $(seq 1500); do grep -q "^\[dev\] stage done" "$C" && break; sleep 0.1; done
  grep -q "^\[dev\] stage done" "$C" || { grep "\[dev\]" "$C" | tail; fail "the script did not finish"; }
  for p in $(grep -o "starts (process [0-9]*" "$C" | grep -o "[0-9]*$"); do
    i=$((${i:-0} + 1))
    ! kill -0 "$p" 2>/dev/null || fail "bot process $p still runs"
  done
  [ "${i:-0}" -eq 2 ] || fail "two bots should have started, not ${i:-0}"
  kill "$PC"; wait "$PC" 2>/dev/null
  [ "$(grep -c "\[net\] zone welcome" "$C")" -eq 2 ] || fail "reconnect did not join again"
  grep -q "\[dev\] bots: yes" "$C" || fail "the bots never showed up as players"
  for p in 1 2; do
    grep -q "\[net\] player joined: Devbot$p#" "$C" || fail "Devbot$p did not join"
    grep -q "\[net\] player left: Devbot$p#" "$C" || fail "Devbot$p did not leave"
  done
  [ -z "$(ls "$D/xdg/data/godot/app_userdata/coop-action-rpg/devbots" 2>/dev/null)" ] || fail "the bots' files stayed behind"
  grep -q "\[dev\] error: bots: the connection is gone" "$C" || fail "bots without a connection: no clear message"
  no_errors "$A" && no_errors "$B" && no_errors "$C" || fail "errors in the logs"
}

# A saved character: which training weapon it took ("None": can still choose), what it holds ("any")
# and that it has the one it took once.
gift_saved() { # data-dir characters-folder/name taken held (the name may be *)
  python3 - "$1/godot/app_userdata/coop-action-rpg/$2.json" "$3" "$4" <<'PY'
import glob, json, sys
files = glob.glob(sys.argv[1])
assert len(files) == 1, files
c = json.load(open(files[0]))["character"]
taken, held = c["quests"].get("training_weapon"), c["equipment"]["Weapon"]["def"]
have = [it["def"] for it in list(c["equipment"].values()) + [s for s in c["bag"] if s]]
print("  ", files[0].rsplit("/", 1)[1], "took", taken, "holds", held)
assert str(taken) == sys.argv[2], taken
assert sys.argv[3] in ("any", str(held)), held
assert taken is None or have.count(taken) == 1, have
PY
}

stage_weapon-gift() {
  local I="$ROOT/scripts/input" H=(--solo --zone=hub --quest-at=22,24) L UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  # Keys: handed in and declined, the rack looked at, then the bow.
  L="$D/keys.log"
  gd --quit-after 9000 -- "${H[@]}" --profile=gift --console="quest first_light active 3" --input-script="$I/gift.txt" >"$L" 2>&1
  grep -q "\[input\] quit" "$L" || fail "the keyboard script did not finish"
  sed '/\[input\] left early/q' "$L" | grep -q "end wick_first_done (left)" || fail "the first talk was not left before its end"
  sed '/\[input\] declined/q' "$L" >"$D/declined.part"
  grep -q "\[dialogue\] chose: Let me think" "$D/declined.part" || fail "Wick did not offer, or was not declined"
  grep -q "\[quest\] started moss_and_teeth" "$D/declined.part" || fail "declining held up the next quest"
  ! grep -q "Training Rack" "$D/declined.part" || fail "the rack opened although declined, or before the quest was handed in"
  sed '/\[input\] state looked/q' "$L" | grep -q "\[ui\] station closed: Wick's Training Rack" || fail "the rack did not open from the second talk, or not close"
  ! sed '/\[input\] state looked/q' "$L" | grep -q "^\[gift\]" || fail "looking took a weapon"
  grep -q "\[input\] focus: .*'Take the Training Bow'" "$L" || fail "the bow could not be chosen with the keys"
  [ "$(grep -c "^\[gift\] took" "$L")" = 1 ] && grep -q "^\[gift\] took Training Bow (134) in_hand=true" "$L" || fail "not the bow, once, into the hand"
  ! sed '1,/\[input\] state taken/d' "$L" | grep -q "chose:" || fail "still offered after the choice"
  grep "\[ui-check\]" "$L" | grep -v " 0 issue" && fail "layout issues"
  gift_saved "$XDG_DATA_HOME" "characters_gift/*" 134 134 || fail "item and choice are not both saved"
  # Asked for, the rack is there at once, and the rest of the talk after it; the quest counts once.
  gd --quit-after 3000 -- "${H[@]}" --profile=gift-first --console="quest first_light active 3" --input-script="$I/gift_first.txt" >"$D/first.log" 2>&1
  in_order "$D/first.log" "chose: Show me the rack" "[ui] station opened: Wick's Training Rack" "[input] state rack" \
    "[ui] station closed: Wick's Training Rack" "[dialogue] wick: wick_first_done goes on" "[dialogue] wick: Take these tonics" "[input] state end"
  sed '/\[input\] state rack/q' "$D/first.log" | grep -q "Take these tonics" && fail "the tonics came before the rack"
  [ "$(grep -c "\[quest\] started moss_and_teeth" "$D/first.log")" = 1 ] || fail "the quest was not handed in once"
  grep "\[ui-check\]" "$D/first.log" | grep -v " 0 issue" && fail "layout issues after the rack"
  # The same character after a restart, with a gamepad: Wick has nothing to choose.
  gd --quit-after 3000 -- "${H[@]}" --profile=gift --input-script="$I/gift_pad.txt" >"$D/again.log" 2>&1
  grep -q "\[dialogue\] wick: wick_moss_hint" "$D/again.log" || fail "the gamepad did not talk to Wick"
  ! grep -qE "chose:|Training Rack|^\[gift\]" "$D/again.log" || fail "offered again after a restart"
  gift_saved "$XDG_DATA_HOME" "characters_gift/*" 134 134 || fail "the restart lost the weapon or the choice"
  # Skips the tutorial, picks with the mouse.
  gd --quit-after 6000 -- "${H[@]}" --profile=gift-skip --input-script="$I/gift_skip.txt" >"$D/skip.log" 2>&1
  grep -q "\[quest\] tutorial skipped" "$D/skip.log" || fail "the tutorial was not skipped"
  grep -q "^\[gift\] took Training Sling (136) in_hand=true" "$D/skip.log" || fail "a skipper got no sling with the mouse"
  gift_saved "$XDG_DATA_HOME" "characters_gift-skip/*" 136 136 || fail "the skipper's weapon is not saved"
  in_order "$D/skip.log" "[gift] took Training Sling" "[dialogue] wick: wick_intro goes on" "(finished)"
  # The same for the last of the rack's Magic section, below the fold.
  sed 's/^clickon Training Sling/mouse 150 200\nwheel 12\nwait 0.4\nclickon Training Censer/; s/Training Sling/Training Censer/' "$I/gift_skip.txt" >"$D/gift_magic.txt"
  gd --quit-after 6000 -- "${H[@]}" --profile=gift-magic --input-script="$D/gift_magic.txt" >"$D/magic.log" 2>&1
  grep -q "^\[gift\] took Training Censer (146) in_hand=true" "$D/magic.log" || fail "no focus off the rack with the mouse"
  gift_saved "$XDG_DATA_HOME" "characters_gift-magic/*" 146 146 || fail "the caster's weapon is not saved"
  # An old save from before the rack (and before quests), with a gamepad: its own weapon stays in hand.
  mkdir -p "$UD/characters_gift-old"
  cp "$ROOT/crates/client/tests/fixtures/saves/4d460b1/character.json" "$UD/characters_gift-old/golden-hand.json"
  gd --quit-after 3000 -- "${H[@]}" --profile=gift-old --input-script="$I/gift_pad.txt" >"$D/old.log" 2>&1
  grep -q "\[quest\] bootstrap: returning character" "$D/old.log" || fail "the old save did not load as a returning character"
  grep -q "\[dialogue\] chose: About that training weapon" "$D/old.log" || fail "an old character was offered nothing"
  grep -q "^\[gift\] took Training Maul (113) in_hand=false" "$D/old.log" || fail "an old character got no maul with the gamepad, or lost the weapon in its hand"
  gift_saved "$XDG_DATA_HOME" "characters_gift-old/*" 113 102 || fail "the old character's weapon is not saved"
  for L in keys first again skip magic old; do no_errors "$D/$L.log" || fail "errors in $L"; done
  # Two friends at Wick's: Ann takes hers, Bea's is still there afterwards.
  start_server --allow-dev
  local C=(--connect="$URL" --world=gift --zone=hub --quest-at=22,24 --quest-done=first_light) A B
  gd --quit-after 60000 -- "${C[@]}" --name=Bea --profile=gift-b >"$D/bea.log" 2>&1 &
  B=$!
  wait_log "$D/bea.log" "zone welcome: zone=hub" || fail "Bea did not get in"
  gd --quit-after 60000 -- "${C[@]}" --name=Ann --profile=gift-a --input-script="$I/gift_pad.txt" >"$D/ann.log" 2>&1 &
  A=$!
  wait_log "$D/ann.log" "^\[gift\] took" || fail "Ann got no weapon: $(tail -3 "$D/ann.log")"
  wait "$A"
  grep -q "\[quest\] #$(wid "$D/ann.log") is talking" "$D/bea.log" || fail "Bea was not there when Ann chose"
  stop_client "$B"
  ! grep -q "^\[gift\]" "$D/bea.log" || fail "Ann's choice gave Bea a weapon"
  gift_saved "$XDG_DATA_HOME" "characters_gift-a/*" 113 113 || fail "Ann's weapon is not saved"
  gift_saved "$XDG_DATA_HOME" "characters_gift-b/*" None 101 || fail "Ann's choice used up Bea's"
  gd --quit-after 60000 -- "${C[@]}" --name=Bea --profile=gift-b --input-script="$I/gift_pad.txt" >"$D/bea2.log" 2>&1
  grep -q "^\[gift\] took" "$D/bea2.log" || fail "Bea could not take her own"
  gift_saved "$XDG_DATA_HOME" "characters_gift-b/*" 113 113 || fail "Bea's weapon is not saved"
  for L in ann bea bea2; do no_errors "$D/$L.log" || fail "errors in $L"; done
}

stage_first-play() {
  # The menus of a fresh install (docs/PLAYING.md#menus), each run in a user folder of its own.
  local i UD=godot/app_userdata/coop-action-rpg
  at() { # folder script flags... -> $D/<folder>.log
    local d="$1" f="$2"
    shift 2
    (
      export XDG_DATA_HOME="$D/$d" XDG_CONFIG_HOME="$D/$d" XDG_CACHE_HOME="$D/$d"
      gd --quit-after 6000 -- "$@" --input-script="$ROOT/scripts/input/$f.txt" >"$D/$d.$f.log" 2>&1
    )
    no_errors "$D/$d.$f.log" || fail "errors in $d.$f"
  }
  at one first_play &
  at two first_play &
  wait
  at pad first_play_pad
  for i in one.first_play two.first_play pad.first_play_pad; do
    [ "$(grep -c "\[game\] created character" "$D/$i.log")" = 1 ] || fail "$i: not one character made"
    [ "$(find "$D/${i%%.*}/$UD/characters" -name "*.json" | wc -l)" = 1 ] || fail "$i: not one save"
    grep -q "Session started (solo) as " "$D/$i.log" || fail "$i: did not lead into the game"
  done
  # An older install: the ready-made one, never played (a launch flag still makes it).
  at old first_play --customise
  at old first_play
  grep -q "Session started (solo) as Wanderer" "$D/old.first_play.log" || fail "an older install's Wanderer does not play"
  ! grep -q "created character" "$D/old.first_play.log" || fail "an older install got another character"
  python3 - "$D" "$UD" <<'PY' || fail "the characters are not each of their own"
import glob, json, sys
d, ud = sys.argv[1:]
who = {}
for i in ("one", "two", "pad", "old"):
    c = json.load(open(glob.glob(f"{d}/{i}/{ud}/characters/*.json")[0]))["character"]
    who[i] = (c["name"], json.dumps([c["appearance"], c["dyes"]], sort_keys=True))
print("   " + ", ".join(n for n, _ in who.values()))
assert who["old"][0] == "Wanderer"
assert len({look for _, look in who.values()}) == 4, "two look the same"
assert all(who[i][0] not in ("", "Wanderer") for i in ("one", "two", "pad")), who
PY
  # Out of it again from either page.
  at back first_play_back
  [ "$(grep -c "\[creator\] left: nothing saved" "$D/back.first_play_back.log")" = 2 ] || fail "backing out did not lead back to the title"
  grep -q "\[input\] focus: .*(LineEdit) 'Nobody'" "$D/back.first_play_back.log" || fail "one step back lost the name"
  grep -q "\[input\] focus: .*(LineEdit) 'Nemo'" "$D/back.first_play_back.log" || fail "typing did not replace the name"
  [ "$(grep "\[frontend\] screen" "$D/back.first_play_back.log" | tail -1)" = "[frontend] screen Title" ] || fail "backing out ended elsewhere"
  [ -z "$(find "$D/back/$UD/characters" -name "*.json" 2>/dev/null)" ] || fail "backing out left a save"
  # The second launch: the character select, and another character typed over the name offered.
  at one first_play_again
  sed -n '/screen Title/,$p' "$D/one.first_play_again.log" | grep "\[frontend\] screen" | sed -n 2p | grep -q Characters || fail "the second launch did not open the character select"
  grep -q "Session started (solo) as Bramble" "$D/one.first_play_again.log" || fail "the name typed after a click is not the character's"
  [ "$(find "$D/one/$UD/characters" -name "*.json" | wc -l)" = 2 ] || fail "not two characters now"
}

stage_first-minutes() {
  # What a new player sees and is told (docs/FIRST_HOUR.md). The menus with a script's keys, the
  # play by the pilot following the quest tracker (--pilot-story), also with real key events.
  local w L bad=""
  for w in blade bow; do
    (
      export XDG_DATA_HOME="$D/$w" XDG_CONFIG_HOME="$D/$w" XDG_CACHE_HOME="$D/$w"
      gd --quit-after 48000 -- --input-script="$ROOT/scripts/input/first_minutes.txt" --pilot-story=600 --seed=7 \
        $([ $w = bow ] && echo --story-gift=bow) >"$D/$w.log" 2>&1
    ) &
  done
  wait
  for w in blade bow; do
    L="$D/$w.log"
    grep -q "Session started (solo) as Ash" "$L" || fail "$w: the menus did not lead to a character called Ash"
    grep -q "^\[story\] over: time is up" "$L" || fail "$w: $(grep "^\[story\]" "$L" | tail -2)"
    for q in first_light moss_and_teeth kindred_flames candle_ends the_dimming; do
      grep -q "^\[story\] [0-9]* done: $q " "$L" || fail "$w: $q not done in ten minutes: $(grep "^\[story\]" "$L" | tail -3)"
    done
    awk '/^\[story\] [0-9]+ goal: moss_and_teeth #0 Defeat/ && !a { a = $2 } /^\[story\] [0-9]+ goal: moss_and_teeth #1/ && !b { b = $2 }
         END { exit !(a && b && b - a <= 120) }' "$L" || fail "$w: the first kill quest took longer than two minutes"
    # Challenges wait until the story's first hour is over.
    # (Unless the pilot got to Combat 5 in these ten minutes, where they open.)
    grep -q "^\[story\] over:.* combat=\([5-9]\|[1-9][0-9]\)" "$L" || ! grep -q "\[challenge\] \(rolled\|paid\)" "$L" || fail "$w: challenges in the first ten minutes"
    [ "$(grep -c "\[pilot\] down" "$L")" -le 4 ] || fail "$w: fell $(grep -c "\[pilot\] down" "$L") times in ten minutes"
    # Wick offers a training weapon with the first quest; the next one starts either way.
    grep -q "^\[dialogue\] wick: Now. I keep a rack of training weapons" "$L" || fail "$w: Wick offered no training weapon"
    if [ $w = bow ]; then
      sed '/\[quest\] started moss_and_teeth/q' "$L" | grep -q "\[dialogue\] chose: Show me the rack" || fail "bow: the pilot did not ask for the rack"
      sed '/goal: moss_and_teeth #0 Defeat/q' "$L" | grep -q "^\[gift\] took Training Bow (134) in_hand=true" || fail "bow: no bow in hand before the first fight"
      [ "$(grep -c "^\[gift\] took" "$L")" = 1 ] || fail "bow: not exactly one weapon taken"
      gift_saved "$D/bow" characters/ash 134 134 || fail "bow: the save does not hold the bow and the choice"
    else
      grep -q "^\[dialogue\] chose: Let me think" "$L" || fail "blade: the pilot did not decline"
      ! grep -q "^\[gift\] took" "$L" || fail "blade: took a weapon it declined"
      gift_saved "$D/blade" characters/ash None any || fail "blade: declining used up the choice"
    fi
    python3 "$ROOT/scripts/first_hour_report.py" "$L" --check >"$D/$w.report" || { cat "$D/$w.report"; bad="$bad $w"; }
    no_errors "$L" || fail "$w: errors in the run"
  done
  [ -z "$bad" ] || fail "a new player is told too much, or wrongly:$bad"
}

stage_quest-ff() {
  local L="$D/quest-ff.log"
  gd --quit-after 200000 -- --solo --quest-ff --zone=hub --invulnerable --profile=smoke-qff >"$L" 2>&1
  grep -q "\[quest-test\] main chain done" "$L" || { grep -E "quest-test" "$L" | tail -10; fail "main chain did not finish"; }
  [ "$(grep -c "\[quest\] complete " "$L")" -ge 14 ] || fail "main chain: too few quests completed"
  grep -q "\[quest\] main chain complete" "$L" || fail "the last main quest did not report the end"
  no_errors "$L" || fail "errors in the main chain run"
  echo "   $(grep -c "\[dialogue\] end" "$L") dialogues"
}

stage_quest-eaves() {
  local L q done6 done7 list
  # Main quests in their order, up to the end of act six and of act seven.
  list=$(python3 - "$ROOT/godot/data/quests.json" <<'PY'
import json, sys
q = json.load(open(sys.argv[1]))["quests"]
main = sorted((v["order"], k) for k, v in q.items() if v["kind"] == "main")
print(",".join(k for o, k in main if o <= 37))
print(",".join(k for o, k in main))
PY
)
  done6=$(sed -n 1p <<<"$list"); done7=$(sed -n 2p <<<"$list")
  for q in spring_cleaning odd_buttons beeswax good_timber on_the_stroke the_lumber_room; do
    L="$D/$q.log"
    gd --quit-after 30000 -- --solo --zone=hub --name=Wren --invulnerable --quest-done="$done7,first_light" --quest-play=$q --profile=smoke-qe >"$L" 2>&1
    grep -q "\[quest\] complete $q" "$L" || { grep -E "quest|dialogue" "$L" | tail -10; fail "$q did not finish"; }
    grep -q "\[quest-test\] $q done" "$L" || fail "$q: the driver did not see its end"
    no_errors "$L" || fail "$q: errors in the run"
  done
  grep -q "\[companion\] met tuffet" "$D/odd_buttons.log" || fail "nobody met the footstool"
  # (All six ran in one save: the last one is only offered once the other five are done.)
  L="$D/after6.log"
  gd --quit-after 900 -- --solo --zone=great_balance --stay --profile=smoke-qe6 --quest-done="$done6" >"$L" 2>&1
  gd --quit-after 900 -- --solo --zone=hub --stay --profile=smoke-qe6 >"$L" 2>&1
  grep -q "\[quest\] chain continues: dust_on_the_lamps" "$L" || { grep "\[quest" "$L" | tail; fail "act seven did not start for a save from act six"; }
  ! grep -q "\[light\] morning" "$L" || fail "a morning before the shutter was opened"
  gd --quit-after 900 -- --solo --zone=hub --stay --profile=smoke-qe7 --quest-flags=whisk_home,shutter_two >"$D/morning.log" 2>&1
  no_errors "$D/morning.log" || fail "errors with the morning"
}

stage_quest-coop() {
  SIM="--enemies=shellgrub --respawn=10" start_server
  local QC=(--connect="$URL" --world=quests --zone=rootwound --enemies=shellgrub --respawn=10 --invulnerable --quest-start=grub_cull,jorys_pack)
  # Under load a fixed run length left Ann too few kills (scale-2 shellgrubs at hit-mul 3): hit
  # harder, and run until both conditions are seen (or the stage times out), not a frame count.
  gd --quit-after 60000 -- "${QC[@]}" --name=Ann --profile=smoke-qa --bot --stay --fight --hit-mul=9 --wait-for-party=2 --quest-give=961:2 --quest-talk=jory@20 >"$D/quest-a.log" 2>&1 &
  local A=$!
  sleep 2
  gd --quit-after 60000 -- "${QC[@]}" --name=Bea --profile=smoke-qb >"$D/quest-b.log" 2>&1 &
  local B=$!
  local t
  for t in $(seq 120); do
    grep -qE "\[quest\] progress grub_cull #0 [2-8]/8" "$D/quest-b.log" &&
      grep -q "\[quest\] complete jorys_pack" "$D/quest-a.log" &&
      grep -q "\[quest\] #[0-9]* is talking" "$D/quest-b.log" && break
    sleep 1
  done
  sleep 1
  # (`gd &` is a subshell running Godot: stop the Godot processes it started.)
  pkill -P "$A" 2>/dev/null; pkill -P "$B" 2>/dev/null
  wait "$A" "$B" 2>/dev/null
  grep -qE "\[quest\] progress grub_cull #0 [2-8]/8" "$D/quest-b.log" || fail "Bea's kill objective did not count Ann's kills"
  ! grep -q "\[combat\] kill e=.* by=#$(wid "$D/quest-b.log") " "$D/quest-b.log" || fail "Bea was not supposed to fight"
  grep -q "\[quest\] delivered 961x2 to jory" "$D/quest-a.log" || fail "Ann's hand-in to Jory"
  grep -q "\[quest\] complete jorys_pack" "$D/quest-a.log" || fail "Ann's hand-in quest did not complete"
  ! grep -qE "\[quest\] (progress|complete) jorys_pack" "$D/quest-b.log" || fail "Ann's hand-in advanced Bea's quest"
  grep -q "\[quest\] #[0-9]* is talking" "$D/quest-b.log" || fail "Bea did not see Ann talking"
  for l in quest-a quest-b; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

# ---------------------------------------------------------------------------------------------
# Co-op (docs/COOP.md)
# ---------------------------------------------------------------------------------------------
# Stops a client started with `gd ... &` ($! is the subshell running the `gd` function; the
# game is its child): signal both, by PID (never by name).
# CROWD = the crowd benchmark: a build no older than what it is made of (one of another protocol version is
# refused by the server, and the stage then fails for no reason one can see).
crowd_bin() {
  local c old=""
  for c in "$ROOT"/target/{release,debug}/examples/crowd; do
    [ -x "$c" ] || continue
    if [ -z "$(find "$ROOT/crates/protocol/src" "$ROOT/crates/server/examples/crowd.rs" -name '*.rs' -newer "$c" -print -quit)" ]; then
      CROWD=$c; return
    fi
    old="$old ${c#"$ROOT/"}"
  done
  fail "no crowd benchmark binary${old:+ of this source (older than it:$old)}: cargo build -p coop-server --example crowd"
}

stop_client() { # pid [signal]
  local c
  for c in $(pgrep -P "$1" 2>/dev/null); do kill "-${2:-TERM}" "$c" 2>/dev/null; done
  kill "-${2:-TERM}" "$1" 2>/dev/null
  wait "$1" 2>/dev/null
  return 0
}
freeze_client() { # pid: it stands still, its connection stays open (end it with KILL)
  local c
  for c in $(pgrep -P "$1" 2>/dev/null); do kill -STOP "$c" 2>/dev/null; done
}
wait_log() { # file pattern tries(0.2 s each)
  for _ in $(seq "${3:-300}"); do grep -q -- "$2" "$1" 2>/dev/null && return 0; sleep 0.2; done
  return 1
}
# The same, for the N-th line that matches.
wait_count() { # file pattern n tries(0.2 s each)
  for _ in $(seq "${4:-300}"); do [ "$(grep -cE -- "$2" "$1" 2>/dev/null)" -ge "$3" ] && return 0; sleep 0.2; done
  return 1
}
# A co-op stage failed while its bots run: "$1", and whether they were apart. Then log=Name of
# everyone who should be in one zone.
apart() {
  local what=$1 p q
  shift
  for p; do
    [ "$(grep -c "\[zone\] entered" "${p%=*}")" -eq 1 ] || { echo "the bots are not in one zone (${p##*=}): $what"; return; }
  done
  for p; do
    for q; do
      [ "$p" = "$q" ] || grep "^\[status\]" "${p%=*}" | tail -1 | grep -q "[[ ,]${q##*=}@" ||
        { echo "${p##*=} does not see ${q##*=}: $what"; return; }
    done
  done
  echo "$what"
}

stage_coop-party() {
  start_server
  # Alpha opens a dialogue with Wick before Bravo arrives, and stays in it until then: Bravo must
  # still see the bubble.
  gd --quit-after 200000 -- --connect="$URL" --world=party --zone=hub --name=Alpha --bot --route= --invulnerable --trade-test --ping-test --quest-talk=wick@1 --wait-for-party=2 --profile=party-a >"$D/pa.log" 2>&1 &
  local A=$!
  wait_log "$D/pa.log" "\[dialogue\] wick" || fail "Alpha never opened a dialogue"
  gd --quit-after 200000 -- --connect="$URL" --world=party --zone=hub --name=Bravo --bot --route= --invulnerable --trade-test --ping-test --profile=party-b >"$D/pb.log" 2>&1 &
  local B=$!
  wait_log "$D/pb.log" "zone welcome: zone=hub" || fail "Bravo did not get in"
  local AID BID TWO=("$D/pa.log=Alpha" "$D/pb.log=Bravo")
  AID=$(wid "$D/pa.log"); BID=$(wid "$D/pb.log")
  wait_log "$D/pb.log" "\[quest\] #$AID is talking" || fail "$(apart "the late joiner did not see Alpha's dialogue in progress" "${TWO[@]}")"
  wait_log "$D/pa.log" "\[trade\] done with #$BID: " || fail "$(apart "the trade did not complete for Alpha" "${TWO[@]}")"
  wait_log "$D/pb.log" "\[trade\] done with #$AID: " || fail "$(apart "the trade did not complete for Bravo" "${TWO[@]}")"
  wait_log "$D/pa.log" "\[party\] ping from Bravo kind=Danger" || fail "$(apart "Alpha did not get Bravo's pings" "${TWO[@]}")"
  wait_log "$D/pb.log" "\[party\] ping from Alpha kind=Danger" || fail "$(apart "Bravo did not get Alpha's pings" "${TWO[@]}")"
  sleep 2
  stop_client "$B"; stop_client "$A"
  for k in Here "Help!" Loot Danger; do
    grep -q "\[party\] ping from Alpha kind=$k" "$D/pb.log" || fail "Bravo did not get Alpha's $k ping"
    grep -q "\[party\] ping from Bravo kind=$k" "$D/pa.log" || fail "Alpha did not get Bravo's $k ping"
  done
  grep -q "\[trade\] asking Bravo#$BID" "$D/pa.log" || fail "Alpha did not ask Bravo to trade"
  grep -q "\[trade\] Alpha#$AID asks to trade" "$D/pb.log" || fail "Bravo did not get the request"
  local TA TB
  TA=$(grep -o "\[trade\] done with #$BID: .*" "$D/pa.log" | head -1)
  TB=$(grep -o "\[trade\] done with #$AID: .*" "$D/pb.log" | head -1)
  [ -n "$TA" ] && [ -n "$TB" ] || fail "the trade did not complete on both sides"
  echo "   Alpha: ${TA#*: }"
  echo "   Bravo: ${TB#*: }"
  # What one gave, the other got (items and coins).
  [ "$(echo "$TA" | sed 's/.*gave=\(\[[^]]*\]+[0-9]*c\).*/\1/')" = "$(echo "$TB" | sed 's/.*got=\(\[[^]]*\]+[0-9]*c\).*/\1/')" ] || fail "Alpha's offer is not what Bravo got"
  echo "$TA" | grep -q "+25c got=" || fail "Alpha's coins were not in the trade"
  echo "$TB" | grep -q "+25c coins 100->125" || fail "Bravo did not get Alpha's coins"
  # Saved right away: the characters on disk hold the new coin counts.
  local CA
  CA=$(echo "$TA" | grep -o "coins [0-9]*->[0-9]*" | cut -d'>' -f2)
  [ "$(coins_of party-a)" = "$CA" ] || fail "Alpha's save does not hold the traded coins ($CA, not $(coins_of party-a))"
  for l in pa pb; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

# --- Friendly duels (docs/DUELS.md) ---------------------------------------------------------------
# What a duel must not change is logged before and after it in the same words.
duel_whole() { # log name
  local n b a
  n=$(grep -c "\[duel\] before: " "$1")
  [ "$n" -ge 1 ] || fail "$2 was never in a duel"
  [ "$(grep -c "\[duel\] after: " "$1")" = "$n" ] || fail "$2 was not given everything back"
  b=$(grep -o "\[duel\] before: .*" "$1" | sed 's/.*before: //')
  a=$(grep -o "\[duel\] after: .*" "$1" | sed 's/.*after: //')
  [ "$a" = "$b" ] || fail "the duel changed $2: before [$b], after [$a]"
}
duel_client() { # log name world duel-test flags...
  local log=$1 name=$2 world=$3 words=$4
  shift 4
  gd --quit-after 200000 -- --connect="$URL" --world="$world" --zone=hub --name="$name" --bot --route= --duel-test="$words" --profile="$world-$name" "$@" >"$log" 2>&1 &
}

stage_duel() {
  start_server
  duel_client "$D/a.log" Alpha duel ask,with:Bravo,light,three
  local A=$!
  wait_log "$D/a.log" "zone welcome: zone=hub" || fail "Alpha did not get in"
  gd --quit-after 200000 -- --connect="$URL" --world=duel --zone=hub --name=Charlie --bot --route= --profile=duel-c >"$D/c.log" 2>&1 &
  local C=$!
  wait_log "$D/c.log" "zone welcome: zone=hub" || fail "Charlie did not get in"
  duel_client "$D/b.log" Bravo duel accept
  local B=$!
  for l in a b; do
    wait_log "$D/$l.log" "\[duel\] over: " 1200 || fail "the duel never ended for $l: $(grep "\[duel\]" "$D/$l.log" | tail -2)"
  done
  wait_log "$D/c.log" "\[duel\] news: .* \(beat\|are even\)" 50 || fail "Charlie did not read how it ended"
  sleep 1
  stop_client "$A"; stop_client "$B"; stop_client "$C"
  grep -q "\[duel\] asking " "$D/a.log" || fail "Alpha did not ask"
  grep -q "\[duel\] accepted #" "$D/b.log" || fail "Bravo did not accept"
  grep -q "\[duel\] news: .* fight a duel" "$D/c.log" || fail "Charlie did not read that it began"
  # Both say the same, the other way round.
  local EA EB
  EA=$(grep -o "\[duel\] over: .*" "$D/a.log" | awk '{print $3, $4}')
  EB=$(grep -o "\[duel\] over: .*" "$D/b.log" | awk '{print $3, $4}')
  echo "   Alpha: $EA, Bravo: $EB; $(grep -c "\[duel\] round over" "$D/a.log") rounds; Charlie: $(grep -o "news: .*" "$D/c.log" | tail -1)"
  local S=${EA#* }
  case "$EA/$EB" in
    "Won $S/Lost ${S#*-}-${S%-*}" | "Lost $S/Won ${S#*-}-${S%-*}" | "Drawn $S/Drawn $S") ;;
    *) fail "they don't agree how it ended" ;;
  esac
  duel_whole "$D/a.log" Alpha
  duel_whole "$D/b.log" Bravo
  # It left a tally, and counts for the two deeds of duels alone (the ledger has the others).
  for l in a b; do
    grep -q "\[deed\] count no_hard_feelings 1" "$D/$l.log" || fail "$l: a duel to the end is no deed"
    grep -q "\[deed\] count nothing_personal/[0-9a-f]* 1" "$D/$l.log" || fail "$l: the friend is not noted"
    grep -q "\[deed\] done no_hard_feelings/1 coins=40" "$D/$l.log" || fail "$l: the deed is not paid"
    awk '/\[duel\] before: /{d=1} /\[duel\] over: /{d=0} d && /\[deed\] count/' "$D/$l.log" | grep . && fail "$l: something counted during the duel"
  done
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  for n in Alpha Bravo; do
    grep -rqs '"fought": 1' "$UD/characters_duel-$n/" || fail "$n's save has no tally"
  done
  ! grep -q "\[combat\] hurt\|\[skills\] kill\|\[combat\] downed" "$D/a.log" "$D/b.log" || fail "somebody was really hurt"
  for l in a b c; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_duel-styles() {
  start_server
  local w flags words n rounds
  # (Each against a blade: "how the other one fights|what the first one wields".)
  for w in "bow|accept,one,deflect|--weapon=bow" "wisplamp|accept,one,dodge|--weapon=wisplamp" "censer|accept,one|--weapon=censer" \
           "arts|accept,one|--weapon=hammer --learn-all --bar=cinder_bolt,rootquake,gyre_cut"; do
    n=${w%%|*}; words=${w#*|}; flags=${words#*|}; words=${words%%|*}
    # (An ability needs the time to come round and hit.)
    rounds=one; [ "$n" = arts ] && rounds=three
    # shellcheck disable=SC2086
    duel_client "$D/$n-a.log" Alpha "st-$n" ask,light,$rounds $flags
    local A=$!
    wait_log "$D/$n-a.log" "zone welcome: zone=hub" || fail "$n: Alpha did not get in"
    duel_client "$D/$n-b.log" Bravo "st-$n" "$words" --weapon=short_blade
    local B=$!
    for l in a b; do
      wait_log "$D/$n-$l.log" "\[duel\] over: " 900 || fail "$n: no end for $l: $(grep "\[duel\]" "$D/$n-$l.log" | tail -2)"
    done
    sleep 1
    stop_client "$A"; stop_client "$B"
    duel_whole "$D/$n-a.log" "$n: Alpha"
    duel_whole "$D/$n-b.log" "$n: Bravo"
    no_errors "$D/$n-a.log" && no_errors "$D/$n-b.log" || fail "errors with $n"
    # What the one who was struck said is what the other heard.
    [ "$(grep -oE "their blow seq=[0-9]+ .*: (Taken|Dodged|Deflected) cost=[0-9]+ light=[0-9]+" "$D/$n-b.log" | sed 's/their blow \(seq=[0-9]*\) .*: /\1 /')" = \
      "$(grep -oE "our blow seq=[0-9]+: (Taken|Dodged|Deflected) cost=[0-9]+ light=[0-9]+" "$D/$n-a.log" | sed 's/our blow \(seq=[0-9]*\): /\1 /')" ] || fail "$n: the two don't agree on the blows"
    echo "   $n: $(grep -o "\[duel\] over: .*" "$D/$n-a.log"), $(grep -c "their blow" "$D/$n-b.log") blows by Alpha, $(grep -c "their blow" "$D/$n-a.log") by Bravo"
  done
  grep -q "their blow seq=.* shot: Taken" "$D/bow-b.log" || fail "no arrow hit"
  grep -q "their blow seq=.* shot: Deflected" "$D/bow-b.log" || fail "no arrow was deflected"
  grep -q "their blow seq=.* cast: Taken" "$D/wisplamp-b.log" || fail "no wisp struck"
  grep -q "their blow seq=.*: Dodged" "$D/wisplamp-b.log" || fail "nothing was dodged"
  grep -q "their blow seq=.* burning ground: Taken" "$D/censer-b.log" || fail "burning ground bit nobody"
  grep -q "their blow seq=.* ability: Taken" "$D/arts-b.log" || fail "no ability hit"
  grep -q "their blow seq=.* heavy: Taken\|their blow seq=.* special: Taken" "$D/arts-b.log" || echo "   (no heavy blow landed)"
}

stage_duel-refused() {
  start_server
  settings_for ref-off-Bravo '{"access":{"asked":true},"gameplay":{"duel_requests":false}}'
  duel_client "$D/off-a.log" Alpha ref-off ask
  local A=$!
  wait_log "$D/off-a.log" "zone welcome: zone=hub" || fail "Alpha did not get in"
  duel_client "$D/off-b.log" Bravo ref-off accept
  local B=$!
  wait_log "$D/off-a.log" "Bravo doesn't take duels just now" || fail "Alpha did not read that Bravo takes no duels"
  stop_client "$A"; stop_client "$B"
  ! grep -q "\[duel\] card up" "$D/off-b.log" || fail "a card came up although requests are off"
  # Declined; and once more while the other one is in a duel.
  duel_client "$D/no-a.log" Alpha ref-no ask,times:2
  A=$!
  wait_log "$D/no-a.log" "zone welcome: zone=hub" || fail "Alpha did not get in again"
  duel_client "$D/no-b.log" Bravo ref-no no
  B=$!
  wait_log "$D/no-a.log" "Bravo doesn't want to duel now" || fail "Alpha did not read the no"
  wait_log "$D/no-a.log" "Bravo said no just now" || fail "Alpha could ask again at once"
  [ "$(grep -c "\[duel\] no to #.*: Declined" "$D/no-b.log")" = 1 ] || fail "a second card came up within the minute"
  grep -q "\[duel\] card up" "$D/no-b.log" || fail "no card came up"
  stop_client "$A"; stop_client "$B"
  duel_client "$D/busy-b.log" Bravo ref-busy accept,meek
  B=$!
  wait_log "$D/busy-b.log" "zone welcome: zone=hub" || fail "Bravo did not get in"
  duel_client "$D/busy-a.log" Alpha ref-busy ask,meek
  A=$!
  wait_log "$D/busy-a.log" "\[duel\] with Bravo#" || fail "no duel to disturb"
  duel_client "$D/busy-c.log" Charlie ref-busy ask,with:Bravo
  local C=$!
  wait_log "$D/busy-c.log" "is in a duel already" || fail "Charlie could ask somebody who fights"
  stop_client "$A"; stop_client "$B"; stop_client "$C"
  # Where there are none.
  local z why
  for z in "trial-l-1-5-0|No duels in a trial" "shardcrown_arena|Not under the eyes of a boss"; do
    why=${z#*|}; z=${z%%|*}
    duel_client "$D/$z-a.log" Alpha "ref-$z" ask "--zone=$z" --invulnerable
    A=$!
    wait_log "$D/$z-a.log" "zone welcome: zone=$z" || fail "Alpha did not get to $z"
    duel_client "$D/$z-b.log" Bravo "ref-$z" accept "--zone=$z" --invulnerable
    B=$!
    wait_log "$D/$z-a.log" "\[duel\] test: not here: $why" || fail "$z: nothing kept them from it"
    stop_client "$A"; stop_client "$B"
    ! grep -q "\[duel\] asking" "$D/$z-a.log" || fail "a duel was asked for in $z"
  done
  for l in "$D"/*.log; do [ "$l" = "$D/server.log" ] || no_errors "$l" || fail "errors in $l"; done
}

stage_duel-leaves() {
  start_server
  local A B n
  pair() { # world, words for Alpha, for Bravo
    n=$1
    duel_client "$D/$n-a.log" Alpha "lv-$n" "$2"
    A=$!
    wait_log "$D/$n-a.log" "zone welcome: zone=hub" || fail "$n: Alpha did not get in"
    duel_client "$D/$n-b.log" Bravo "lv-$n" "$3"
    B=$!
  }
  ended() { # log what: how it ended there
    wait_log "$1" "\[duel\] over: $2" "${3:-600}" || fail "$n: not \"$2\" but $(grep "\[duel\] over" "$1" || echo nothing)"
  }
  pair walk ask,meek accept,meek,leave:2
  ended "$D/walk-b.log" Lost; ended "$D/walk-a.log" Won 50
  wait_log "$D/walk-b.log" "entered mossgate_walk" || fail "Bravo did not get out"
  stop_client "$A"; stop_client "$B"
  duel_whole "$D/walk-a.log" Alpha; duel_whole "$D/walk-b.log" "Bravo, who left"
  pair up ask,meek,giveup:2 accept,meek
  ended "$D/up-a.log" Lost; ended "$D/up-b.log" Won 50
  stop_client "$A"; stop_client "$B"
  duel_whole "$D/up-a.log" "Alpha, who gave up"; duel_whole "$D/up-b.log" Bravo
  # Killed in the middle of it.
  pair kill ask accept
  wait_log "$D/kill-b.log" "\[duel\] their blow seq=.*Taken" 600 || fail "no blow landed"
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  stop_client "$B" KILL
  ended "$D/kill-a.log" "Off(Gone)" 100
  duel_whole "$D/kill-a.log" "Alpha, whose friend was gone"
  grep -rqs '"fought"' "$UD/characters_lv-kill-Alpha/" && fail "a duel that was broken off counts"
  stop_client "$A"
  # What was killed comes back as it was: the same as before the duel, by its own words.
  duel_client "$D/kill-b2.log" Bravo lv-kill accept
  B=$!
  duel_client "$D/kill-a2.log" Alpha lv-kill ask,meek
  A=$!
  wait_log "$D/kill-b2.log" "\[duel\] before: " 600 || fail "Bravo did not come back"
  stop_client "$A"; stop_client "$B"
  # (But for the XP: what the last seconds before any crash taught is not on disk yet.)
  [ "$(grep -o "before: .*" "$D/kill-b.log" | sed 's/ xp=.*//')" = "$(grep -o "before: .*" "$D/kill-b2.log" | head -1 | sed 's/ xp=.*//')" ] ||
    fail "the killed one's character changed: $(grep -o "before: .*" "$D/kill-b.log") / $(grep -o "before: .*" "$D/kill-b2.log" | head -1)"
  # Frozen, then the server gone.
  pair ice ask accept,meek
  wait_log "$D/ice-b.log" "\[duel\] begin" 600 || fail "no duel to freeze"
  local c P
  P=$(pgrep -P "$B" | head -1)
  for c in "$B" $P; do kill -STOP "$c"; done
  ended "$D/ice-a.log" "Off(Silent)" 100
  for c in "$B" $P; do kill -CONT "$c"; done
  ended "$D/ice-b.log" "Off" 100
  duel_whole "$D/ice-a.log" Alpha; duel_whole "$D/ice-b.log" "Bravo, who froze"
  stop_client "$A"; stop_client "$B"
  pair cut ask,meek accept,meek
  wait_log "$D/cut-b.log" "\[duel\] begin" 600 || fail "no duel to cut"
  wait_log "$D/cut-a.log" "\[duel\] begin" 50 || fail "no duel to cut"
  kill -KILL "$SERVER_PID"
  ended "$D/cut-a.log" "Off(Gone)" 200; ended "$D/cut-b.log" "Off(Gone)" 200
  stop_client "$A"; stop_client "$B"
  duel_whole "$D/cut-a.log" Alpha; duel_whole "$D/cut-b.log" Bravo
  for n in walk-a walk-b up-a up-b kill-a kill-b2 ice-a ice-b; do no_errors "$D/$n.log" || fail "errors in $n"; done
}

stage_duel-goes-on() {
  start_server
  gd --quit-after 200000 -- --connect="$URL" --world=au --zone=hub --name=Charlie --bot --route= --profile=au-c >"$D/c.log" 2>&1 &
  local C=$!
  wait_log "$D/c.log" "zone welcome: zone=hub" || fail "Charlie did not get in"
  duel_client "$D/a.log" Alpha au ask,with:Bravo,light,three
  local A=$!
  wait_log "$D/a.log" "zone welcome: zone=hub" || fail "Alpha did not get in"
  duel_client "$D/b.log" Bravo au accept
  local B=$!
  # The first round is over, the second one on.
  wait_log "$D/a.log" "\[duel\] round over" 900 || fail "no round was finished"
  wait_log "$D/a.log" "\[duel\] begin round=1" 100 || fail "no second round"
  stop_client "$C"
  wait_log "$D/a.log" "player left: Charlie" 100 || fail "Charlie did not go"
  gd --quit-after 200000 -- --connect="$URL" --world=au --zone=hub --name=Delta --bot --route= --profile=au-d >"$D/d.log" 2>&1 &
  local E=$!
  wait_log "$D/d.log" "\[duel\] seen: .* ring=[0-9]*\.\.[0-9]* .*score=\(1-0\|0-1\|0-0\)" 200 || fail "Delta does not know the ring and the score"
  for l in a b; do
    wait_log "$D/$l.log" "\[duel\] over: \(Won\|Lost\|Drawn\)" 1200 || fail "$l: the duel did not go on to its end: $(grep "\[duel\] over" "$D/$l.log")"
  done
  wait_log "$D/d.log" "\[duel\] news: .* \(beat\|are even\)" 50 || fail "Delta did not read how it ended"
  sleep 1
  stop_client "$A"; stop_client "$B"; stop_client "$E"
  echo "   $(grep -o "seen: .*" "$D/d.log" | head -1); $(grep -o "news: .*" "$D/d.log" | tail -1)"
  duel_whole "$D/a.log" Alpha; duel_whole "$D/b.log" Bravo
  for l in a b c d; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_duel-input() {
  start_server --allow-dev
  # (Between the still and the camp-fire: nothing else there wants Up.)
  local L="$D/keys.log" A B AT=("--console=waitfor welcome; goto 1000 400")
  gd --quit-after 30000 -- --connect="$URL" --world=di --zone=hub --name=Pat "${AT[@]}" --speech-log --input-script="$ROOT/scripts/input/duel_keys.txt" --profile=di-a >"$L" 2>&1 &
  A=$!
  wait_log "$L" "zone welcome: zone=hub" || fail "Pat did not get in"
  duel_client "$D/b.log" Bravo di accept,meek "${AT[@]}"
  B=$!
  wait_log "$L" "\[input\] done" 600 || fail "the keyboard's script did not finish"
  wait "$A"
  stop_client "$B"
  grep -q "\[interact\] Player" "$L" || fail "Up beside Bravo did nothing"
  grep -q "\[input\] focus: .*'Trade'" "$L" || fail "Trade was not in focus first"
  grep -q "\[input\] focus: .*Friendly duel" "$L" || fail "S did not move the focus"
  grep -q "\[duel\] rules: first to 12 hits" "$L" || fail "the goal did not change"
  grep -q "\[duel\] asking Bravo#[0-9]*: first to 12 hits, best of 3, even footing" "$L" || fail "not asked by the rules as they were left: $(grep "\[duel\] asking" "$L")"
  grep -q "No rummaging in a duel\|No tonics in a duel" "$L" || fail "the bag or a tonic was to be had in a duel"
  ! grep -q "\[ui\] menu opened" "$L" || fail "the bag opened in a duel"
  grep -q "\[duel\] over: Lost" "$L" || fail "giving up in the pause menu did not lose it"
  grep -q "\[speech\] .*Even footing" "$L" || fail "the rules were not read aloud"
  ! grep "unnamed focusable control" "$L" || fail "a control without a name"
  no_errors "$L" || fail "errors in Pat's keyboard run"
  L="$D/pad.log"
  gd --quit-after 30000 -- --connect="$URL" --world=di --zone=hub --name=Pat "${AT[@]}" --input-script="$ROOT/scripts/input/duel_pad.txt" --profile=di-a >"$L" 2>&1 &
  A=$!
  wait_log "$L" "zone welcome: zone=hub" || fail "Pat did not get in again"
  duel_client "$D/b2.log" Bravo di ask,hits,one,meek "${AT[@]}"
  B=$!
  wait_log "$L" "\[input\] done" 600 || fail "the gamepad's script did not finish"
  wait "$A"
  stop_client "$B"
  grep -q "\[duel\] card up (keys=true)" "$L" || fail "the card never took keys"
  answers_nothing "$L" mashing mashed "\[duel\] \(accepted\|no to\) "
  grep -q "\[duel\] accepted #" "$L" || fail "(A) held did not accept"
  grep -q "\[duel\] over: Lost" "$L" || fail "the gamepad did not give up"
  grep -q "\[duel\] rules: " "$L" || fail "the D-pad changed no rule"
  no_errors "$L" || fail "errors in Pat's gamepad run"
  no_errors "$D/b.log" && no_errors "$D/b2.log" || fail "errors in Bravo"
}

stage_coop-travel() {
  start_server
  gd --quit-after 200000 -- --connect="$URL" --world=trav --zone=hub --name=Alpha --bot --route=2 --invulnerable --profile=trav-a >"$D/ta.log" 2>&1 &
  local A=$!
  wait_log "$D/ta.log" "\[net\] zone welcome: zone=rootwound" || fail "Alpha did not get to Rootwound"
  gd --quit-after 200000 -- --connect="$URL" --world=trav --zone=hub --name=Bravo --bot --route= --invulnerable --travel-to-player=5 --profile=trav-b >"$D/tb.log" 2>&1 &
  local B=$!
  wait_log "$D/tb.log" "\[zone\] joined ally #" || fail "Bravo did not land next to Alpha: $(grep "\[party\]\|\[zone\]" "$D/tb.log" | tail -2)"
  stop_client "$B"; stop_client "$A"
  grep -q "\[party\] window opened" "$D/tb.log" || fail "the party window did not open"
  grep -q "\[party\] travel channel to Alpha in rootwound" "$D/tb.log" || fail "no travel channel to Alpha"
  ! grep -q "\[party\] travel channel broken" "$D/tb.log" || fail "the channel broke"
  grep -q "\[zone\] entered rootwound from hub" "$D/tb.log" || fail "Bravo did not travel"
  grep -q "\[zone\] joined ally #$(wid "$D/ta.log") in rootwound" "$D/tb.log" || fail "Bravo did not land next to Alpha"
  for l in ta tb; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

ev_ok() { # log kind: the event reached its goal, the player was paid, no errors
  grep -qE "\[event\] finished slot=[0-9]+ kind=$2 why=goal done=true" "$1" || return 1
  grep -qE "\[event\] reward coins=[1-9][0-9]* " "$1" || return 1
  no_errors "$1"
}
rewards() { grep -c "\[event\] reward coins=" "$@" 2>/dev/null | awk -F: '{s+=$NF} END {print s+0}'; }

stage_world-event() {
  SIM="--world-event=vigil@mossgate_walk:130:120" start_server
  # A vigil in Mossgate Walk every 130 s, lasting 120. Alpha is there first, Bravo and Charlie
  # join mid-event. Charlie is killed mid-event and restarts (resumes its contribution, paid
  # once); Bravo restarts after being paid (not paid again). Waits on log events, not time.
  # (The window was 80 s: under heavy load the vigil ran out of time, or Bravo's restart came
  # after the window had closed and so never saw the event it was paid for.)
  local EV=--world-event=vigil@mossgate_walk:130:120
  local C=(--connect="$URL" --world=event --zone=mossgate_walk --bot --stay --fight --hit-mul=9 --invulnerable "$EV")
  gd --quit-after 90000 -- "${C[@]}" --name=Alpha --profile=ev-a >"$D/ea.log" 2>&1 &
  local A=$!
  # An event Alpha is in from its first seconds (not the tail of one already running).
  wait_log "$D/ea.log" "\\[event\\] joined slot=[0-9]* kind=vigil zone=mossgate_walk players=1 t+[0-9]s" 800 || fail "the event never started for Alpha"
  local SLOT
  SLOT=$(grep -o "joined slot=[0-9]* kind=vigil zone=mossgate_walk players=1 t+[0-9]s" "$D/ea.log" | tail -1 | grep -o "slot=[0-9]*")
  # Some progress in that event before the others come, and a few seconds of it: a join
  # within the event's first second reads t+0s (whole seconds, each client's clock offset to
  # the relay), which is not late.
  wait_log "$D/ea.log" "\\[event\\] status $SLOT [1-9].* present=\\([3-9]\\|[1-9][0-9]\\+\\)s" 300 || fail "Alpha made no progress in $SLOT"
  gd --quit-after 90000 -- "${C[@]}" --name=Bravo --profile=ev-b >"$D/eb.log" 2>&1 &
  local B=$!
  wait_log "$D/eb.log" "\\[event\\] state: " 300 || fail "Bravo never got the event state"
  gd --quit-after 90000 -- "${C[@]}" --name=Charlie --profile=ev-c >"$D/ec.log" 2>&1 &
  local CC=$!
  # Charlie fights a little (its contribution is saved), then is killed and comes back.
  wait_log "$D/ec.log" "\\[event\\] kill e=9[0-9]* mine=true" 300 || fail "Charlie never landed an event kill"
  wait_log "$D/ec.log" "\\[event\\] status slot=.* points=[1-9]" 100 || fail "Charlie's contribution was never saved"
  stop_client "$CC" KILL
  gd --quit-after 90000 -- "${C[@]}" --name=Charlie --profile=ev-c >"$D/ec2.log" 2>&1 &
  CC=$!
  for l in ea eb ec2; do
    wait_log "$D/$l.log" "\\[event\\] finished slot=" 600 || fail "the event never finished for $l"
  done
  # Bravo was paid: restarted in the same event, it must not be paid again.
  stop_client "$B"
  gd --quit-after 90000 -- "${C[@]}" --name=Bravo --profile=ev-b >"$D/eb2.log" 2>&1 &
  local B2=$!
  # (Said on its first tick in the zone: with every foe felled the fight bot wanders out to
  # Lanternrest within two seconds, so a check on a 5 s log cadence missed it; defect 21.)
  wait_log "$D/eb2.log" "\\[event\\] slot=[0-9]* already paid" 300 || fail "Bravo's restart did not know the event was paid"
  # A few seconds of its session (time to be paid twice, if it were going to be).
  wait_log "$D/eb2.log" "\\[status\\] t=[4-9]\\." 100 || fail "Bravo's restart stalled"
  grep -q "\\[event\\] joined $SLOT" "$D/eb2.log" && fail "Bravo's restart took part in an event it was paid for"
  kill "$A" "$CC" "$B2" 2>/dev/null
  wait "$A" "$CC" "$B2" 2>/dev/null
  grep -q "\[event\] announce slot=[0-9]* kind=vigil zone=mossgate_walk" "$D/eb.log" || fail "Bravo saw no announcement"
  for l in eb ec; do
    # (Late: seconds into the event; the player count at that moment races the roster.)
    grep -qE "\[event\] joined $SLOT kind=vigil zone=mossgate_walk players=[0-9]+ t\+[1-9]" "$D/$l.log" || fail "$l did not join the running event late"
    grep -qE "\[event\] state: [0-9]+/[0-9]+ participants=" "$D/$l.log" || fail "$l got no state from the zone"
  done
  grep -qE "\[event\] joined slot=[0-9]+ kind=vigil .* resumed points=[1-9]" "$D/ec2.log" || fail "Charlie's restart did not resume its contribution"
  # Scaling: the goal grew with the party.
  grep -qE "\[event\] status slot=[0-9]+ [0-9]+/(1[5-9]|2[0-9]) participants=[2-9]" "$D/ea.log" || fail "the goal did not grow with the party"
  grep -q "\[event\] kill e=9[0-9][0-9] mine=true" "$D/ea.log" || fail "Alpha killed no event creature"
  # Everyone reached the goal together and was paid exactly once.
  for l in ea eb ec2; do
    ev_ok "$D/$l.log" vigil || fail "$l: the vigil did not reach its goal / pay ($(grep "\[event\] finished" "$D/$l.log" | tail -1))"
    grep -qE "\[event\] reward .* allies=true" "$D/$l.log" || fail "$l: no allies in its reward"
  done
  [ "$(rewards "$D/eb.log" "$D/eb2.log")" = 1 ] || fail "Bravo was paid $(rewards "$D/eb.log" "$D/eb2.log") times"
  [ "$(rewards "$D/ec.log" "$D/ec2.log")" = 1 ] || fail "Charlie was paid $(rewards "$D/ec.log" "$D/ec2.log") times"
  grep "\[event\] reward" "$D/ea.log" "$D/eb.log" "$D/ec2.log" | sed 's/^.*\/\(e[a-c]2*\).log:/   \1: /'
  for l in ea eb ec ec2 eb2; do
    kills_consistent "$D/$l.log" || fail "kill numbering in $l"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
}

# A schedule's events start at whole multiples of its period (unix time): the period, a little
# over the window plus the 10 s between events, that has one start `lead` seconds from now.
# (Waiting for a fixed period's next event took up to all of it.)
event_period() { # window lead
  local at=$(($(date +%s) + $2)) p
  # (Each try hits with a chance of about 11 / period.)
  for p in $(seq $(($1 + 10)) $(($1 * 4))); do
    [ $((at % p)) -le 10 ] && { echo "$p"; return; }
  done
  echo $(($1 + 10))
}

stage_world-event-left() {
  # Out to town and back while the quarry stands: its zone comes back from memory (this game's own,
  # then the server's). It is on Rootwound's floor (y 368) again, and at once.
  local n k HOP="god; waitfor event 600; wait 3; tp hub; wait 2; tp rootwound; wait 1; echo done" L EV
  EV="--world-event=hunt@rootwound:$(event_period 300 5):300"
  SIM="$EV" start_server --allow-dev
  gd -- --solo --zone=rootwound --bot --route= "$EV" --profile=el-a --console="$HOP" >"$D/solo.log" 2>&1 &
  local A=$!
  gd -- --connect="$URL" --world=left --zone=rootwound --bot --route= "$EV" --profile=el-b --name=Ada --console="waitfor welcome; $HOP" >"$D/online.log" 2>&1 &
  local B=$!
  for L in solo online; do wait_log "$D/$L.log" "\\[dev\\].*done" 600 || fail "$L: the script did not finish: $(tail -2 "$D/$L.log")"; done
  # (Then until its zone has told of it three times, however long that takes.)
  for _ in $(seq 150); do
    n=99
    for L in solo online; do
      k=$(sed '1,/entered rootwound from hub/d' "$D/$L.log" | grep -c "e900:[1-9]"); [ "$k" -lt "$n" ] && n=$k
    done
    [ "$n" -ge 3 ] && break; sleep 0.2
  done
  stop_client "$A"; stop_client "$B"
  for L in solo online; do
    k="$D/$L.log"; [ "$L" = online ] && k="$D/server.log"
    grep -q "\[event\] hunt quarry e=900" "$k" || fail "$L: no quarry"
    grep -qE "\[zone\] event creature e=900 where it was left: \([0-9]+,3[56][0-9]\)" "$k" || fail "$L: the quarry is not remembered on the floor"
    sed '1,/entered rootwound from hub/d' "$D/$L.log" | grep -oE "e900:[1-9][0-9]*/[0-9]+:[A-Za-z]+@[0-9]+,[0-9]+" >"$D/$L.after"
    [ -s "$D/$L.after" ] || fail "$L: the quarry was not seen after"
    ! grep -qvE ",3[56][0-9]$" "$D/$L.after" || fail "$L: the quarry left its floor: $(tail -1 "$D/$L.after")"
    no_errors "$D/$L.log" || fail "errors in $L"
  done
}

stage_world-event-hunt() {
  # An elite hunt in Rootwound: Alpha and Bravo hunt the roaming quarry, Charlie and Delta join late;
  # Alpha, who was there first, quits mid-hunt, then Delta freezes.
  # Its window is far longer than the fight (about 40 s on an idle machine): the event follows
  # the wall clock while the fight slows down with the machine, and the escort, which never
  # stops coming, draws the bots' blows (728 of 1029 damage in the 150 s it once had).
  local EV="--world-event=hunt@rootwound:$(event_period 600 15):600"
  SIM="$EV" start_server
  # (Plain damage: the hunt must last a few of the quarry's 18 s roam legs.)
  local C=(--connect="$URL" --world=hunt --zone=rootwound --bot --stay --fight --invulnerable "$EV")
  gd --quit-after 200000 -- "${C[@]}" --name=Alpha --profile=eh-a >"$D/ha.log" 2>&1 &
  local A=$!
  wait_log "$D/ha.log" "\\[event\\] joined slot=[0-9]* kind=hunt zone=rootwound players=1 t+[0-9]\{1,2\}s" 450 || fail "the hunt never started for Alpha"
  gd --quit-after 200000 -- "${C[@]}" --name=Bravo --interp-log --profile=eh-b >"$D/hb.log" 2>&1 &
  local B=$!
  wait_log "$D/server.log" "\\[event\\] hunt quarry e=900" 200 || fail "no quarry"
  wait_log "$D/hb.log" "\\[event\\] state: " 300 || fail "Bravo never got the hunt state"
  gd --quit-after 200000 -- "${C[@]}" --name=Charlie --profile=eh-c >"$D/hc.log" 2>&1 &
  local CC=$!
  wait_log "$D/hc.log" "\\[event\\] state: " 300 || fail "Charlie never got the hunt state"
  gd --quit-after 200000 -- "${C[@]}" --name=Delta --profile=eh-d >"$D/hd.log" 2>&1 &
  local DD=$!
  wait_log "$D/hd.log" "\\[event\\] state: " 300 || fail "Delta never got the hunt state"
  # Some damage on the quarry, then Alpha quits.
  wait_log "$D/hb.log" "\\[combat\\] hit e=900 by=" 300 || fail "Bravo never hit the quarry"
  stop_client "$A"
  wait_log "$D/hb.log" "player left: Alpha" 100 || fail "Alpha did not go"
  freeze_client "$DD"
  # (Until its window ends: 600 s.)
  for l in hb hc; do
    wait_log "$D/$l.log" "\\[event\\] finished slot=" 3100 || fail "the hunt never finished for $l"
  done
  sleep 1
  kill "$B" "$CC" 2>/dev/null; wait "$B" "$CC" 2>/dev/null
  stop_client "$DD" KILL
  # (One quarry, whose HP only went down.)
  nothing_happened "$D/hb.log" 900 || fail "Bravo noticed"
  for l in hb hc; do
    ev_ok "$D/$l.log" hunt || fail "$l: the hunt did not reach its goal / pay ($(grep "\[event\] finished" "$D/$l.log" | tail -1))"
  done
  [ "$(grep -c "\[event\] spawned e=900 " "$D/server.log")" = 1 ] || fail "there was a second quarry"
  for l in hb hc; do [ "$(rewards "$D/$l.log")" = 1 ] || fail "$l was paid $(rewards "$D/$l.log") times"; done
  grep "\[event\] reward" "$D/hb.log" "$D/hc.log" | sed 's/^.*\/\(h[bc]\).log:/   \1: /'
  # The quarry roams its ground (not parked at the beacon): the zone sets it new roam
  # targets on the server clock, and it moved (positions seen by all three clients: one
  # client's samples could all fall in one leg when it ran slowly on a loaded machine).
  [ "$(cat "$D/server.log" | grep -o "\[event\] quarry roams leg=[0-9]* to x=[0-9]*" | awk '{print $NF}' | sort -u | wc -l)" -ge 2 ] || fail "the quarry was never sent roaming"
  cat "$D/ha.log" "$D/hb.log" "$D/hc.log" | grep -o "e900:[0-9]*/[0-9]*:[A-Za-z]*@[0-9]*" | awk -F@ '{print $2}' | sort -n | awk 'NR==1{lo=$1} {hi=$1} END {if (hi - lo < 120) {print "quarry stayed within " lo ".." hi; exit 1}}' || fail "the quarry did not roam"
  for l in ha hb hc hd; do
    kills_consistent "$D/$l.log" || fail "kill numbering in $l"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
}

stage_world-event-rush() {
  SIM="--world-event=rush@ivy_cistern:120:110" start_server
  # Glowfall in Ivy Cistern: Alpha and Bravo gather from their own (replenished, rich) node
  # copies; Bravo's items reach the zone as points; Charlie joins late.
  local EV=--world-event=rush@ivy_cistern:120:110
  local C=(--connect="$URL" --world=glow --zone=ivy_cistern --bot --stay --prof-test=gather --prof-bot --invulnerable "$EV"
    --skill-xp=delving:40000,foraging:40000,angling:40000,scrounging:40000)
  gd --quit-after 90000 -- "${C[@]}" --name=Alpha --profile=er-a >"$D/ra.log" 2>&1 &
  local A=$!
  wait_log "$D/ra.log" "\\[event\\] joined slot=[0-9]* kind=rush zone=ivy_cistern players=1 t+[0-9]s" 700 || fail "glowfall never started for Alpha"
  gd --quit-after 90000 -- "${C[@]}" --name=Bravo --profile=er-b >"$D/rb.log" 2>&1 &
  local B=$!
  wait_log "$D/rb.log" "\\[event\\] glowfall: nodes replenished" 300 || fail "Bravo's nodes were not replenished"
  gd --quit-after 90000 -- "${C[@]}" --name=Charlie --profile=er-c >"$D/rc.log" 2>&1 &
  local CC=$!
  for l in ra rb rc; do
    wait_log "$D/$l.log" "\\[event\\] finished slot=" 900 || fail "glowfall never finished for $l"
  done
  sleep 1
  kill "$A" "$B" "$CC" 2>/dev/null; wait "$A" "$B" "$CC" 2>/dev/null
  grep -qE "\[event\] \+[0-9]+ from #$(wid "$D/rb.log")" "$D/server.log" || fail "Bravo's gathering never reached the zone"
  for l in ra rb rc; do
    ev_ok "$D/$l.log" rush || fail "$l: glowfall did not reach its goal / pay ($(grep "\[event\] finished" "$D/$l.log" | tail -1))"
  done
  grep -qE "\[event\] finished .* participants=[3-9]" "$D/ra.log" || fail "the goal did not grow to three gatherers"
  grep "\[event\] reward" "$D/ra.log" "$D/rb.log" "$D/rc.log" | sed 's/^.*\/\(r[a-c]\).log:/   \1: /'
}

stage_world-event-solo() {
  # Each kind alone (game time runs fast here; the schedule follows the wall clock).
  local VIGIL
  VIGIL=(--solo --bot --fight --zone=mossgate_walk --hit-mul=9 --invulnerable "--world-event=vigil@mossgate_walk:$(event_period 120 5):120" --profile=es-v)
  gd --quit-after 40000 -- "${VIGIL[@]}" >"$D/sv.log" 2>&1 &
  local V=$!
  gd --quit-after 40000 -- --solo --bot --fight --zone=rootwound --hit-mul=20 --invulnerable --world-event=hunt@rootwound:100:90 --profile=es-h >"$D/sh.log" 2>&1 &
  local H=$!
  gd --quit-after 40000 -- --solo --bot --prof-test=gather --prof-bot --zone=ivy_cistern --invulnerable --world-event=rush@ivy_cistern:70:60 --skill-xp=delving:40000,foraging:40000,angling:40000,scrounging:40000 --profile=es-r >"$D/sr.log" 2>&1 &
  local R=$!
  # Won and paid, and the game begun again before the vigil's time is up: it doesn't start over.
  wait_log "$D/sv.log" "\[event\] reward coins=" 700 || fail "solo vigil: no reward"
  sleep 1
  stop_client "$V"
  gd --quit-after 1200 -- "${VIGIL[@]}" >"$D/sv2.log" 2>&1
  local SLOT ok=0
  SLOT=$(grep -o "\[event\] finished slot=[0-9]*" "$D/sv.log" | grep -o "slot=[0-9]*" | head -1)
  grep -q "\[event\] $SLOT already paid" "$D/sv2.log" || fail "the vigil's time was up before the game began again"
  ! grep -q "\[event\] runs $SLOT " "$D/sv2.log" || fail "a vigil that was won and paid started over"
  no_errors "$D/sv2.log" || fail "errors in sv2"
  for _ in $(seq 900); do
    ok=0
    grep -q "why=goal done=true" "$D/sv.log" && ok=$((ok + 1))
    grep -q "why=goal done=true" "$D/sh.log" && ok=$((ok + 1))
    grep -q "why=goal done=true" "$D/sr.log" && ok=$((ok + 1))
    [ "$ok" = 3 ] && break
    sleep 0.2
  done
  sleep 1
  kill "$H" "$R" 2>/dev/null; wait "$H" "$R" 2>/dev/null
  ev_ok "$D/sv.log" vigil || fail "solo vigil: $(grep "\[event\] finished" "$D/sv.log" | head -2 | tr '\n' ' ')"
  ev_ok "$D/sh.log" hunt || fail "solo hunt: $(grep "\[event\] finished" "$D/sh.log" | head -2 | tr '\n' ' ')"
  ev_ok "$D/sr.log" rush || fail "solo glowfall: $(grep "\[event\] finished" "$D/sr.log" | head -2 | tr '\n' ' ')"
  for l in sv sh sr; do
    grep "\[event\] reward" "$D/$l.log" | head -1 | sed "s/^/   $l: /"
    # One pay-out per event (slot).
    [ "$(grep -o "\[event\] finished slot=[0-9]*" "$D/$l.log" | sort | uniq -d | wc -l)" = 0 ] || fail "$l: an event paid twice"
  done
}

# Dead enemies in the last "[combat-status]" line of a log (ids), sorted.
dead_in_status() { # log [line-pattern]
  grep "\[combat-status\]" "$1" | tail -1 | grep -o "e[0-9]*:0/" | tr -d 'e:/' | sort -n | tr '\n' ' '
}

stage_net-interest() {
  start_server
  # Slag Galleries is 1600 px wide: Alpha fights all over it, Bravo stays at the entrance,
  # so Alpha crosses the near / far boundary (720 px) again and again.
  local C=(--connect="$URL" --world=far --zone=slag_galleries --invulnerable)
  gd --quit-after 90000 -- "${C[@]}" --name=Alpha --bot --stay --fight --hit-mul=9 --walk-to=30:120 --zone-hop-after=60 --profile=ni-a >"$D/na.log" 2>&1 &
  local A=$!
  wait_log "$D/na.log" "zone welcome: zone=slag_galleries" || fail "Alpha did not get in"
  # Bravo waits at the far (west) end; Alpha comes in at the east end and fights westwards.
  gd --quit-after 90000 -- "${C[@]}" --name=Bravo --bot --route= --interp-log --quest-at=3,28 --profile=ni-b >"$D/nb.log" 2>&1 &
  local B=$!
  wait_log "$D/nb.log" "zone welcome: zone=slag_galleries" || fail "Bravo did not get in"
  # Alpha kills its way through the zone, then walks out: Bravo, far away, stays.
  wait_log "$D/nb.log" "player left the zone: Alpha" 600 || fail "Alpha never walked out"
  # A late joiner gets the whole zone (dead ones included) at once.
  gd --quit-after 90000 -- "${C[@]}" --name=Charlie --bot --route= --profile=ni-c >"$D/nc.log" 2>&1 &
  local CC=$!
  wait_log "$D/nc.log" "\\[combat-status\\]" 300 || fail "Charlie never reported"
  sleep 3
  stop_client "$A"; stop_client "$B"; stop_client "$CC"
  local AID
  AID=$(wid "$D/na.log")
  # Motion: Bravo saw Alpha far (5 Hz) and near (20 Hz), and never jump.
  grep -q "\[interp\] #$AID .* far=true frames=[1-9]" "$D/nb.log" || fail "Alpha never moved far from Bravo"
  grep -q "\[interp\] #$AID .* far=false frames=[1-9]" "$D/nb.log" || fail "Alpha never came near Bravo"
  local J
  J=$(grep "\[interp\] #$AID " "$D/nb.log" | grep -o "jumps=[0-9]*" | cut -d= -f2 | awk '{s+=$1} END {print s+0}')
  echo "   Bravo watching Alpha: $(grep -c "\[interp\] #$AID .*far=true" "$D/nb.log") far / $(grep -c "\[interp\] #$AID .*far=false" "$D/nb.log") near windows, $J jumps, worst $(grep "\[interp\] #$AID " "$D/nb.log" | grep -o "max=[0-9]*" | cut -d= -f2 | sort -n | tail -1) px/s, delay $(grep "\[interp\] #$AID .*far=true" "$D/nb.log" | grep -o "delay=[0-9.]*" | tail -1)"
  local F
  F=$(grep "\[interp\] #$AID " "$D/nb.log" | grep -o "frames=[0-9]*" | cut -d= -f2 | awk '{s+=$1} END {print s+0}')
  # (A single frame now and then under a loaded machine; the old fixed delay made dozens.)
  [ "$((J * 1000))" -le "$((F * 2))" ] || fail "Alpha jumped $J times in $F frames on Bravo's screen"
  # Every enemy dead in Alpha's last view is dead for Bravo, who was far from it.
  local e
  for e in $(dead_in_status "$D/na.log"); do
    echo " $(dead_in_status "$D/nb.log") " | grep -q " $e " || fail "enemy e$e was dead for Alpha but alive for Bravo (stale far snapshot)"
  done
  echo "   Alpha killed $(grep -o "\[combat\] kill e=[0-9]*" "$D/na.log" | sort -u | wc -l) enemies; dead for Bravo: $(dead_in_status "$D/nb.log")"
  # The late joiner's first view agrees with Bravo's.
  local CD BD
  CD=$(grep "\[combat-status\]" "$D/nc.log" | head -1 | grep -o "e[0-9]*:0/" | tr -d 'e:/' | sort -n | tr '\n' ' ')
  BD=$(grep "\[combat-status\]" "$D/nb.log" | tail -1 | grep -o "e[0-9]*:0/" | tr -d 'e:/' | sort -n | tr '\n' ' ')
  for e in $BD; do
    echo " $CD " | grep -q " $e " || fail "late joiner Charlie saw e$e alive (dead for Bravo)"
  done
  for l in na nb nc; do
    kills_consistent "$D/$l.log" || fail "kill numbering in $l"
    no_errors "$D/$l.log" || fail "errors in $l"
  done
}

stage_coop-eight() {
  SIM="--respawn=12" start_server
  local pids=() i
  local C=(--connect="$URL" --world=eight --zone=rootwound --bot --fight --hit-mul=9 --invulnerable --respawn=12 --perf-log)
  for i in 1 2 3 4 5 6 7 8; do
    local extra=()
    [ "$i" = 8 ] && extra=(--interp-log)
    gd --quit-after 90000 -- "${C[@]}" "${extra[@]}" --name="P$i" --profile="e8-$i" >"$D/p$i.log" 2>&1 &
    pids+=($!)
    wait_log "$D/p$i.log" "zone welcome: zone=rootwound" 300 || fail "P$i did not get in"
  done
  # Everyone sees the seven others, then fights on for a while.
  for i in 1 2 3 4 5 6 7 8; do
    wait_log "$D/p$i.log" "remotes=\[[^]]*,[^]]*,[^]]*,[^]]*,[^]]*,[^]]*,[^]]*\]" 300 || fail "P$i never saw all seven others"
  done
  wait_log "$D/p8.log" "\\[net\\] traffic" 300 || fail "no traffic report"
  wait_log "$D/p1.log" "\\[combat\\] kill e=" 300 || fail "nobody killed anything"
  sleep 20
  for i in "${pids[@]}"; do stop_client "$i"; done
  local J
  J=$(grep "\[interp\]" "$D/p8.log" | grep -o "jumps=[0-9]*" | cut -d= -f2 | awk '{s+=$1} END {print s+0}')
  echo "   P8 watching 7 players: $(grep -c "\[interp\]" "$D/p8.log") windows, $J jumps; traffic in $(grep "\[net\] traffic" "$D/p8.log" | tail -3 | grep -o "in=[0-9]*" | cut -d= -f2 | awk '{s+=$1; n++} END {printf "%.1f KB/s", s/n/1000}')"
  # Under a loaded machine (8 clients plus other stages) a few frames still step faster than
  # real movement (hitches on the sending side); a fixed 0.1 s delay showed about 1 in 300.
  local F
  F=$(grep "\[interp\]" "$D/p8.log" | grep -o "frames=[0-9]*" | cut -d= -f2 | awk '{s+=$1} END {print s+0}')
  echo "   ($F frames watched)"
  [ "$((J * 1000))" -le "$((F * 2))" ] || fail "remote players jumped $J times in $F frames on P8's screen"
  for i in 1 2 3 4 5 6 7 8; do
    kills_consistent "$D/p$i.log" || fail "kill numbering in P$i"
    no_errors "$D/p$i.log" || fail "errors in P$i"
  done
}

stage_coop-input() {
  start_server
  local C=(--connect="$URL" --world=ci --zone=hub --invulnerable)
  gd --quit-after 9000 -- "${C[@]}" --name=Pat --speech-log --input-script="$ROOT/scripts/input/coop.txt" --profile=ci-a >"$D/ia.log" 2>&1 &
  local A=$!
  wait_log "$D/ia.log" "zone welcome: zone=hub" || fail "Pat did not get in"
  gd --quit-after 9000 -- "${C[@]}" --name=Bravo --bot --route= --trade-test --profile=ci-b >"$D/ib.log" 2>&1 &
  local B=$!
  wait_log "$D/ia.log" "\\[input\\] done" 600 || fail "the input script did not finish"
  wait "$A"
  stop_client "$B"
  local L="$D/ia.log"
  [ "$(grep -c "\[party\] window opened" "$L")" -ge 3 ] || fail "the Party window did not open from P, the gamepad and P again"
  grep -q "\[input\] focus: .*Bravo" "$L" || fail "the Party window's member button never had focus"
  grep -q "\[zone\] world map opened" "$L" || fail "R3 did not open the world map"
  grep -q "\[trade\] asking Bravo" "$L" || fail "clicking Bravo did not ask to trade"
  sed -n '/trade window: keyboard/,/trade window: mouse/p' "$L" | grep -q "\[speech\] value | .* times, offered" || fail "what the keys put into the offer was not read aloud"
  grep -q "\[speech\] trade | Bravo gives: .* times" "$L" || fail "what Bravo offers was not read aloud"
  [ "$(grep -c "\[speech\] trade | Bravo gives: " "$L")" = 1 ] || fail "Bravo's one offer was read aloud more than once"
  ! grep "unnamed focusable control" "$L" || fail "a control without a name"
  grep -q "\[trade\] done with" "$L" || fail "the trade by mouse did not complete"
  grep -q "gave=\[Red Tonic x3\]+0c" "$L" || fail "the mouse offer (the tonics; no coins to give) is not what was traded"
  grep -q "\[party\] ping sent kind=Loot" "$L" || fail "the ping wheel did not send Loot"
  no_errors "$L" || fail "errors in the scripted client"
  no_errors "$D/ib.log" || fail "errors in Bravo"
}

# Between two marks of input script log $1 a tap of Jump was a jump and nothing ($4) was answered.
answers_nothing() { # log from to pattern
  local part
  part=$(sed -n "/\[input\] $2/,/\[input\] $3/p" "$1")
  [ "$(echo "$part" | wc -l)" -gt 5 ] || fail "nobody mashed"
  ! echo "$part" | grep "$4" || fail "taps of Jump and Dash answered the card"
  echo "$part" | grep "state jumped:" | grep -qv "pos=[0-9]*,400 " || fail "a tap of Jump was no jump while the card was up"
}

stage_trade-music() {
  start_server
  local C=(--connect="$URL" --world=ci --zone=hub --invulnerable) L="$D/pat.log"
  # Bravo comes first: the lower id asks.
  gd --quit-after 9000 -- "${C[@]}" --name=Bravo --bot --route= --trade-test --profile=tm-b >"$D/bravo.log" 2>&1 &
  local B=$!
  wait_log "$D/bravo.log" "zone welcome: zone=hub" || fail "Bravo did not get in"
  gd --quit-after 9000 -- "${C[@]}" --name=Pat --music-give=whistle --speech-log --input-script="$ROOT/scripts/input/trade_music.txt" --profile=tm-a >"$L" 2>&1 &
  local A=$!
  wait_log "$L" "\\[input\\] done" 300 || fail "the input script did not finish"
  wait "$A"
  stop_client "$B"
  line() { grep -n "$1" "$L" | head -1 | cut -d: -f1; }
  local ASKED PLAYED AWAY YES
  ASKED=$(line "\[trade\] Bravo#[0-9]* asks to trade")
  PLAYED=$(line "\[input\] state played:.*out=whistle")
  AWAY=$(line "\[input\] state away:.*out=- ")
  YES=$(line "\[trade\] accepted #")
  echo "   asked at line ${ASKED:-?}, notes done ${PLAYED:-?}, away ${AWAY:-?}, yes ${YES:-?}"
  [ -n "$ASKED" ] && [ -n "$PLAYED" ] && [ -n "$AWAY" ] && [ -n "$YES" ] || fail "a step is missing"
  [ "$ASKED" -lt "$PLAYED" ] || fail "the invitation did not come before the notes"
  [ "$AWAY" -lt "$YES" ] || fail "a note accepted the trade"
  answers_nothing "$L" mashing "state mashed" "\[trade\] \(accepted\|declined\) "
  sed -n '1,/\[input\] mashing/p' "$L" | grep -q "\[trade\] declined" && fail "a note declined the trade"
  sed -n '/state mashed/,/\[input\] refused/p' "$L" | grep -q "\[trade\] declined #" || fail "Dash held did not decline"
  grep -q "\[speech\] trade | .*key open the trade" "$L" || fail "how to answer the invitation was not read aloud"
  no_errors "$L" || fail "errors in Pat"
  no_errors "$D/bravo.log" || fail "errors in Bravo"
  # The other way round: Pat asks, plays while waiting, and Bravo says yes.
  L="$D/pat2.log"
  gd --quit-after 9000 -- "${C[@]}" --name=Pat --music-give=whistle --market-coins=5000 --speech-log --input-script="$ROOT/scripts/input/trade_music_ask.txt" --profile=tm-a >"$L" 2>&1 &
  A=$!
  wait_log "$L" "zone welcome: zone=hub" || fail "Pat did not get in again"
  gd --quit-after 9000 -- "${C[@]}" --name=Bravo --bot --route= --trade-test --profile=tm-b >"$D/bravo2.log" 2>&1 &
  B=$!
  wait_log "$L" "\\[input\\] done" 300 || fail "the second input script did not finish"
  wait "$A"
  stop_client "$B"
  local OUT OPEN
  ASKED=$(line "\[trade\] asking Bravo")
  OUT=$(line "\[music\] took out whistle")
  AWAY=$(line "\[music\] put away whistle")
  OPEN=$(line "\[trade\] window open with")
  echo "   asked at line ${ASKED:-?}, playing ${OUT:-?}, away ${AWAY:-?}, window ${OPEN:-?}"
  [ -n "$ASKED" ] && [ -n "$OUT" ] && [ -n "$AWAY" ] && [ -n "$OPEN" ] || fail "a step of the second part is missing"
  [ "$ASKED" -lt "$OUT" ] && [ "$OUT" -lt "$AWAY" ] && [ "$AWAY" -lt "$OPEN" ] || fail "the steps are out of order"
  grep -q "\[trade\] stopped" "$L" && fail "the trade stopped by itself"
  grep -q "\[speech\] value | steps of 100$" "$L" || fail "a press on the coins did not make the step larger"
  grep -q "\[speech\] value | Give 100 coins" "$L" || fail "one tap did not add 100 coins"
  grep -q "\[speech\] trade | Bravo gives: " "$L" || fail "what Bravo offers was not read aloud"
  grep -q "\[speech\] trade | Bravo is ready" "$L" || fail "that Bravo is ready was not read aloud"
  grep -q "\[ui-check\] coins: 0 issue" "$L" || fail "layout issues in the trade window"
  no_errors "$L" || fail "errors in Pat (asking)"
  no_errors "$D/bravo2.log" || fail "errors in Bravo (accepting)"
}

coins_of() { # profile: the coins in its character's save, without what the deed "A Fair Swap" paid
  local U="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg" n
  n=$(cat "$U/characters_$1"/*.json | jq -r '.character.coins')
  if deed_marked "$1" fair_swap/1; then n=$((n - 40)); fi
  echo "$n"
}

stage_trade-crash() {
  # The way between the two players themselves, for servers without a store.
  start_server --no-store
  grep -q "worlds are not kept" "$D/server.log" || fail "the server keeps worlds: this would test the other way"
  local C=(--connect="$URL" --world=tc --zone=hub --bot --route= --invulnerable)
  # (Alpha has to be in first, here and in 2.: the lower id asks, and pays the 25 coins.)
  # 1. Alpha saves its escrow and dies before telling Bravo: on restart both abort.
  gd --quit-after 6000 -- "${C[@]}" --name=Alpha --trade-test --trade-crash=prepared --profile=tc-a >"$D/a1.log" 2>&1 &
  local A=$!
  wait_log "$D/a1.log" "zone welcome: zone=hub" || fail "Alpha did not get in"
  gd --quit-after 9000 -- "${C[@]}" --name=Bravo --trade-test --profile=tc-b >"$D/b1.log" 2>&1 &
  local B=$!
  wait "$A"
  grep -q "\[trade\] test: crashing after the escrow was saved" "$D/a1.log" || fail "Alpha never reached the crash point"
  wait_log "$D/b1.log" "\\[trade\\] prepared nonce=" 100 || fail "Bravo never prepared"
  gd --quit-after 6000 -- "${C[@]}" --name=Alpha --profile=tc-a >"$D/a2.log" 2>&1 &
  A=$!
  wait_log "$D/a2.log" "\\[trade\\] aborted nonce=" 300 || fail "Alpha's escrow did not come back"
  wait_log "$D/b1.log" "\\[trade\\] aborted nonce=" 300 || fail "Bravo's escrow did not come back"
  ! grep -q "\[trade\] done with" "$D/a2.log" "$D/b1.log" || fail "a half of the aborted trade happened"
  grep -q "\[trade\] journal: 0 unfinished" "$D/a2.log" || fail "Alpha's journal not cleared"
  kill "$A" "$B" 2>/dev/null; wait "$A" "$B" 2>/dev/null
  # 2. Alpha commits and dies before saying so: Bravo commits on Alpha's Prepared, and both
  # forget the trade once Alpha is back.
  gd --quit-after 6000 -- "${C[@]}" --world=tc2 --name=Alpha --trade-test --trade-crash=committed --profile=tc-c >"$D/a3.log" 2>&1 &
  A=$!
  wait_log "$D/a3.log" "zone welcome: zone=hub" || fail "Alpha did not get in"
  gd --quit-after 9000 -- "${C[@]}" --world=tc2 --name=Bravo --trade-test --profile=tc-d >"$D/b3.log" 2>&1 &
  B=$!
  wait "$A"
  grep -q "\[trade\] test: crashing after the commit was saved" "$D/a3.log" || fail "Alpha never reached the second crash point"
  wait_log "$D/b3.log" "\\[trade\\] done with" 100 || fail "Bravo did not commit"
  gd --quit-after 6000 -- "${C[@]}" --world=tc2 --name=Alpha --profile=tc-c >"$D/a4.log" 2>&1 &
  A=$!
  wait_log "$D/a4.log" "\\[trade\\] journal: 0 unfinished" 300 || fail "Alpha never finished the trade"
  wait_log "$D/b3.log" "\\[trade\\] journal: 0 unfinished" 300 || fail "Bravo never finished the trade"
  kill "$A" "$B" 2>/dev/null; wait "$A" "$B" 2>/dev/null
  # Alpha gave 25 coins (and its last item): exactly one side of every exchange.
  local CA CB
  CA=$(coins_of tc-c); CB=$(coins_of tc-d)
  echo "   after the crash and resolution: Alpha $CA coins, Bravo $CB coins"
  [ "$CA" = 75 ] && [ "$CB" = 125 ] || fail "coins not conserved (Alpha $CA, Bravo $CB)"
  # (a1 / a3 end in a hard exit: the engine's shutdown complaints there are expected.)
  for l in a2 a4 b1 b3; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

# Everything there is of an item, and all coins, over the saves of these profiles and the record
# of world $1 (stop the server first): "coins items" (requests and deliveries still open count
# once). Fails if anything is still open.
market_total() { # world item profile...
  python3 - "$D/worlds" "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg" "$@" <<'PY'
import glob, json, sys
data, users, world, item, *profiles = sys.argv[1:]
item, coins, n, open_ = int(item), 0, 0, 0
def add(i):
    global n
    i = json.loads(i) if isinstance(i, str) else i
    if i and i["def"] == item:
        n += i.get("count", 1)
for p in profiles:
    (f,) = glob.glob(f"{users}/characters_{p}/*.json")
    c = json.load(open(f))["character"]
    held = c["coop"]["custody"]
    coins += c["coins"]
    open_ += len(held["open"])
    for i in c["bag"] + held["owed"]:
        add(i)
(f,) = glob.glob(f"{data}/worlds/w-{world}*/core.json")
w = json.load(open(f))["data"]
coins += sum(t["coins"] for t in w["market"]["tills"].values())
for l in w["market"]["listings"]:
    add(l["item"])
for parcels in w["places"].values():
    for h in parcels:
        coins += h["goods"]["coins"]
        for i in h["goods"]["items"]:
            add(i)
for p in w["players"].values():
    open_ += len(p["deliveries"])
assert open_ == 0, f"{open_} open"
print(coins, n)
PY
}

stage_market() {
  start_server
  local C=(--world=mk --bot --route= --invulnerable) A B E
  # Alpha puts two things up and leaves; then the server dies without a word.
  gd --quit-after 9000 -- --connect="$URL" "${C[@]}" --zone=rootwound --name=Alpha --market-sell=963:1:200,964:5:80 --profile=mk-a >"$D/a.log" 2>&1 &
  A=$!
  wait_log "$D/a.log" "on offer 2 (ours 2)" 300 || fail "Alpha put nothing up"
  stop_client "$A"
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  start_server
  # Two of the same name reach for the cheapest thing at once, with coins for one.
  gd --quit-after 9000 -- --connect="$URL" "${C[@]}" --zone=hub --name=Bravo --market-coins=100 --market-buy=1 --profile=mk-b >"$D/b.log" 2>&1 &
  B=$!
  gd --quit-after 9000 -- --connect="$URL" "${C[@]}" --zone=hub --name=Bravo --market-coins=100 --market-buy=1 --profile=mk-c >"$D/c.log" 2>&1 &
  E=$!
  for _ in $(seq 300); do cat "$D/b.log" "$D/c.log" | grep -q "got \`market/bought\`" && break; sleep 0.2; done
  sleep 3
  [ "$(cat "$D/b.log" "$D/c.log" | grep -c "got \`market/bought\`: Starsteel Ore x5")" = 1 ] || fail "not exactly one buyer got it"
  echo "   $(cat "$D/b.log" "$D/c.log" | grep -c "Somebody was faster") buyer(s) came too late"
  # Alpha is told on coming back, and collects.
  gd --quit-after 9000 -- --connect="$URL" "${C[@]}" --zone=rootwound --name=Alpha --market-collect --profile=mk-a >"$D/a2.log" 2>&1 &
  A=$!
  wait_log "$D/a2.log" "Sold at the market: 1 thing. 80 coins wait for you there" 300 || fail "Alpha was not told"
  wait_log "$D/a2.log" "got \`market/coins\`: 80 coins, coins=80" 300 || fail "Alpha did not get the coins"
  wait_log "$D/a2.log" "on offer 1 (ours 1), 0 coins wait" 100 || fail "the rest is not on offer any more"
  sleep 1
  stop_client "$A"; stop_client "$B"; stop_client "$E"
  kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  local T L
  T=$(market_total mk 964 mk-a mk-b mk-c); L=$(market_total mk 963 mk-a mk-b mk-c)
  echo "   coins and starsteel: $T; lantern cores: ${L#* }"
  # (Whoever came too late still filled their purse.)
  [ "$T" = "200 5" ] && [ "${L#* }" = 1 ] || fail "the saves and the world do not add up"
  for l in a b c a2; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_market-crash() {
  start_server
  # who dies where: the seller after asking to put up, the buyer after asking / with the thing
  # saved, the seller after asking for the coins / with the coins saved. The server dies too,
  # every other time, while they are away.
  local n=0 step who at A L T
  for step in sell:asked buy:asked buy:saved collect:asked collect:saved; do
    n=$((n + 1)); who=${step%:*}; at=${step#*:}
    local W="mx$n" S=() B=() K=()
    case $who in sell) S=(--market-crash="$at") ;; buy) B=(--market-crash="$at") ;; collect) K=(--market-crash="$at") ;; esac
    local C=(--world="$W" --zone=hub --bot --route= --invulnerable)
    # One after another: each time alone, each time started again if it died.
    market_turn "s$n" "$at" "on offer 1 (ours 1)" "${S[*]}" --name=Sela --market-sell=964:5:80 --profile="mx-s$n"
    market_turn "b$n" "$at" "got \`market/bought\`" "${B[*]}" --name=Bram --market-coins=100 --market-buy=1 --profile="mx-b$n"
    market_turn "k$n" "$at" "got \`market/coins\`" "${K[*]}" --name=Sela --market-collect --profile="mx-s$n"
    kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
    T=$(market_total "$W" 964 "mx-s$n" "mx-b$n") || fail "$step: something is still open"
    echo "   $step: $T (coins, starsteel)"
    [ "$T" = "100 5" ] || fail "$step: the saves and the world do not add up"
    grep -q '"coins": 80' "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_mx-s$n/"*.json || fail "$step: the seller does not have the 80 coins"
    start_server
  done
}

stage_kept-full-disk() {
  start_server
  local C=(--world=fd --zone=hub --bot --route= --invulnerable --name=Sela --profile=fd-s) A T
  local W="$D/worlds/worlds/w-fd"
  # The world as it was before she asked for anything...
  gd --quit-after 400 -- --connect="$URL" "${C[@]}" >"$D/first.log" 2>&1
  kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  cp -a "$W" "$D/before"
  # ... is what the server has when she comes back with her request open.
  start_server
  gd --quit-after 9000 -- --connect="$URL" "${C[@]}" --market-sell=964:5:80 --market-crash=asked >"$D/asked.log" 2>&1
  grep -q "\[market\] test: crashing (asked)" "$D/asked.log" || fail "she asked for nothing"
  kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  rm -rf "$W"; mv "$D/before" "$W"
  # (A folder where the new version would be written: every write of the world's file fails.)
  mkdir "$W/core.json.tmp"
  start_server
  gd --quit-after 9000 -- --connect="$URL" "${C[@]}" >"$D/s.log" 2>&1 &
  A=$!
  wait_log "$D/s.log" "\[store\] Trouble" 300 || fail "she was not told of the disk"
  # (Longer than it takes the server to try again.)
  sleep 7
  ! grep -q "\[store\] request" "$D/s.log" || fail "promised without a disk"
  rmdir "$W/core.json.tmp"
  wait_log "$D/s.log" "\[store\] request [0-9a-f]*: Done" 150 || fail "her request got no answer after the disk was back"
  sed -n '/\[store\] Kept/,$p' "$D/s.log" | grep -q "asking again: 1 open" || echo "   (taken before the trouble showed)"
  sleep 1
  stop_client "$A"
  kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  T=$(market_total fd 964 fd-s) || fail "something is still open"
  [ "$T" = "0 5" ] || fail "the save and the world do not add up: $T"
  no_errors "$D/s.log" || fail "errors in the client"
}

# One player's turn at the market of stage market-crash ($C, $W): runs until the log says $3; with
# a crash flag ($4) first until it dies, then the server is killed as well and both come back.
market_turn() { # log at pattern "crash flag" client flags...
  local l=$1 at=$2 want=$3 crash=$4 A; shift 4
  if [ -n "$crash" ]; then
    gd --quit-after 9000 -- --connect="$URL" "${C[@]}" "$@" "$crash" >"$D/$l-dies.log" 2>&1 &
    A=$!
    wait_log "$D/$l-dies.log" "\\[market\\] test: crashing ($at)" 300 || fail "$l: never got to where it dies"
    wait "$A"
    kill -KILL "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
    start_server
    # (Back without wanting anything new: what it asked for is settled by itself.)
    local again=() a
    for a in "$@"; do case $a in --market-*) ;; *) again+=("$a") ;; esac; done
    gd --quit-after 9000 -- --connect="$URL" "${C[@]}" "${again[@]}" >"$D/$l.log" 2>&1 &
    A=$!
    wait_log "$D/$l.log" "\\[store\\] world" 300 || fail "$l: not back"
    sleep 4
  else
    gd --quit-after 9000 -- --connect="$URL" "${C[@]}" "$@" >"$D/$l.log" 2>&1 &
    A=$!
    wait_log "$D/$l.log" "$want" 300 || fail "$l: never saw '$want'"
    sleep 1
  fi
  stop_client "$A"
  no_errors "$D/$l.log" || fail "errors in $l"
}

# The saves of profile $1: line 1 all there is, line 2 how it is spread over the files.
stash_state() {
  python3 - "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$1" <<'PY'
import collections, glob, json, sys
total, coins, spread = collections.Counter(), 0, []
def load(f):  # as the game does: the backup if the file is torn
    try:
        return json.load(open(f))
    except ValueError:
        return json.load(open(f + ".bak"))
def add(name, n, items):
    global coins
    have = collections.Counter()
    for i in filter(None, items):
        have[f'{i["def"]}+{i.get("upgrades", 0)}'] += i.get("count", 1)
    total.update(have); coins += n
    spread.append(f"{name}: {n}c {sorted(have.items())}")
for f in sorted(glob.glob(sys.argv[1] + "/*.json")):
    c = load(f)["character"]
    away = c.get("kit", {}).get("relics", []) + c.get("coop", {}).get("custody", {}).get("owed", [])
    add(c["name"], c["coins"], c["bag"] + [*c["equipment"].values()] + away)
a = load(sys.argv[1] + ".account.json")["account"]
add("stash", a["stash_coins"], a["stash"])
print(f"{coins}c {sorted(total.items())}")
print(" | ".join(spread))
PY
}

# Two characters and a stash with a bit of everything, saved by a version without the log. The
# milestones that pay coins are claimed: they would pay meanwhile. (Not those that give a dye: enough
# dyes are a deed, and that pays coins, too.)
stash_fixture() { # profile
  python3 - "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$1" "$ROOT/crates/client/src/logic/compendium.rs" <<'PY'
import json, os, re, sys
d, src = sys.argv[1:]
os.makedirs(d)
for n, name in enumerate(["Ada", "Bo"]):
    bag = [{"def": 951, "count": 30}, {"def": 955, "count": 12}, {"def": 901, "count": 3},
           {"def": 102, "rarity": "Rare", "ilvl": 3, "upgrades": 1 + n}, {"def": 201}]
    c = {"name": name, "coins": 500, "bag": bag, "equipment": {"Weapon": {"def": 101}}}
    json.dump({"version": 5, "character": c}, open(f"{d}/{name.lower()}.json", "w"))
done = re.findall(r'\bms\("(\w+)", [^;]*?Coins\(', "\n".join(l + ";" for l in open(src)))
done += [f"row_paid/{m}" for m in done]
stash = [{"def": 951, "count": 7}, {"def": 955, "count": 7}, {"def": 963}]
json.dump({"version": 1, "account": {"stash": stash, "stash_coins": 700, "milestones": done}}, open(d + ".account.json", "w"))
open(d + "/last.txt", "w").write("ada")
PY
}

# Starts a client of profile $P for the stash and waits until it is there: by then the files are
# brought together. $PID, $L, $GO.
stash_open() { # log flags...
  L="$D/$1.log"; GO="$D/$1.go"; shift
  if [ -n "${URL:-}" ]; then
    gd --quit-after 90000 -- --connect="$URL" --world="$P" --zone=hub --invulnerable --profile="$P" --stash-go="$GO" "$@" >"$L" 2>&1 &
  else
    gd --quit-after 900000 -- --solo --zone=hub --invulnerable --profile="$P" --stash-go="$GO" "$@" >"$L" 2>&1 &
  fi
  PID=$!
}

# One move after another, each killed at $2; the next start is the check.
stash_steps() { # profile stop
  local P=$1 at=$2 n=0 was now all press PID L GO
  stash_fixture "$P"
  all=$(stash_state "$P" | sed -n 1p); was=""
  [ -n "$all" ] || fail "$P: no saves"
  for press in "0:Crawler Shell:Deposit half" "1:Crawler Shell:Withdraw 1" "0:Crawler Shell:Deposit all" \
    "1:Crawler Shell:Withdraw all" "0:Materials you already store:Put them away" "0:Coins:Deposit 100" \
    "1:Coins:Withdraw 100" ""; do
    n=$((n + 1))
    stash_open "$P-$n" --stash-stop="$at" --stash-do="${press:-9:nothing:}"
    wait_log "$L" "\\[stash\\] test: ready" 300 || fail "$P $n: not at the stash"
    now=$(stash_state "$P")
    [ "$(head -1 <<<"$now")" = "$all" ] || fail "$P: after move $((n - 1)) killed at '$at': $now, there was $all"
    if [ -n "$was" ]; then
      if [ "$at" = before ]; then
        [ "$now" = "$was" ] || fail "$P: move $((n - 1)) happened without a save: $now"
      else
        [ "$now" != "$was" ] || fail "$P: move $((n - 1)) was saved in one file and undone: $now"
      fi
    fi
    was=$now
    if [ -n "$press" ]; then
      touch "$GO"
      wait_log "$L" "\\[stash\\] test: waits to be killed ($at)" 100 || fail "$P $n: '$press' did not get to '$at'"
    fi
    stop_client "$PID" KILL
    no_errors "$L" || fail "errors in $L"
  done
}

# Two characters by turns, buttons at random without pause, killed at any moment, also while
# starting; now and then a file is torn and its backup has to do.
stash_churn() { # profile rounds
  local P=$1 r n now all f who PID L GO presses=0 caught=0 torn=0 early=0
  local dir="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$P"
  RANDOM=$(cksum <<<"$P" | cut -d' ' -f1)
  stash_fixture "$P"
  all=$(stash_state "$P" | sed -n 1p)
  [ -n "$all" ] || fail "$P: no saves"
  for r in $(seq "$2") last; do
    who=$([ $((RANDOM % 3)) = 0 ] && echo bo || echo ada)
    echo "$who" >"$dir/last.txt"
    stash_open "$P-$r" --stash-churn="$RANDOM"
    if [ "$r" != last ] && [ $((RANDOM % 6)) = 0 ]; then
      early=$((early + 1))
      for _ in $(seq 100); do grep -q "\[econ\] account loaded" "$L" 2>/dev/null && break; sleep 0.02; done
      sleep "0.0$((RANDOM % 10))"
      stop_client "$PID" KILL
      caught=$((caught + $(grep -c "catches up" "$L")))
      continue
    fi
    wait_log "$L" "\\[stash\\] test: ready" 300 || fail "$P $r: not at the stash"
    now=$(stash_state "$P")
    [ "$(head -1 <<<"$now")" = "$all" ] || fail "$P round $r: $now, there was $all ($(grep "\[stash\]" "$L" | head -5))"
    ! grep "\[stash\] told" "$L" | grep -v "bag is full" || fail "$P round $r: something is said to be lost"
    caught=$((caught + $(grep -c "catches up" "$L")))
    if [ "$r" != last ]; then
      touch "$GO"
      n=$((RANDOM % 700)); sleep "0.$(printf %03d "$n")"
    fi
    stop_client "$PID" KILL
    presses=$((presses + $(grep -c "\[ui\] Stash: \(Stored\|Took\)" "$L")))
    no_errors "$L" || fail "errors in $L"
    if [ $((RANDOM % 5)) = 0 ]; then
      f=$([ $((RANDOM % 2)) = 0 ] && echo "$dir.account.json" || echo "$dir/$who.json")
      python3 -c 'import json, sys; json.load(open(sys.argv[1]))' "$f.bak" 2>/dev/null && : >"$f" && torn=$((torn + 1))
    fi
  done
  [ "$presses" -gt 0 ] || fail "$P: nothing was moved in $2 rounds"
  echo "   $P: $2 kills ($early while starting), $presses moves, $caught caught up, $torn torn files: $all"
}

stage_stash-kill() {
  local at pids=() p n="${STASH_ROUNDS:-160}" secs=$SECONDS
  for at in before account character both; do
    stash_steps "sk-$at" "$at" & pids+=($!)
  done
  for p in "${pids[@]}"; do wait "$p" || exit 1; done
  start_server
  pids=()
  for at in before account character both; do
    stash_steps "sks-$at" "$at" & pids+=($!)
  done
  for p in "${pids[@]}"; do wait "$p" || exit 1; done
  echo "   56 moves killed at a known point ($((SECONDS - secs))s)"
  pids=()
  stash_churn sc-s1 $((n / 4)) & pids+=($!)
  stash_churn sc-s2 $((n / 4)) & pids+=($!)
  (URL=""; stash_churn sc-1 $((n / 4))) & pids+=($!)
  (URL=""; stash_churn sc-2 $((n - n / 4 * 3))) & pids+=($!)
  for p in "${pids[@]}"; do wait "$p" || exit 1; done
  URL=""
  stash_lost sk-character
}

# Stash, spread and glints of profile $1, for comparing with the same done without dying.
glint_state() {
  stash_state "$1"
  python3 - "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$1" <<'PY'
import json, sys
c = json.load(open(sys.argv[1] + "/ada.json"))["character"]
a = json.load(open(sys.argv[1] + ".account.json"))["account"]
own = {*a["dyes"], *a["titles"], *a["cosmetics"], *c["lodging"]["owned"]}
names = {"tallowlight", "day_keeper", "item/hip_18", "badge/tally", "jar_of_glints"}
s = [(x["progress"], x["settled"]) for d in c["challenges"]["daily"] for x in d["list"] if d["when"] == 20812]
print(a["challenges"]["glints"], "glints", sorted(own & names), "slots", s, a["challenges"]["daily"])
PY
}

# Three challenges are owed and paid, then things are bought. At $2 = none nobody dies and the
# states are written down; else each step is killed there and has to come to the same.
glint_steps() { # profile stop
  local P=$1 at=$2 n=0 k PID L GO D20=--challenge-day=20812 press now
  local dir="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$P" want="$D/state"
  stash_fixture "$P"
  stash_open "$P-0" "$D20" --stash-do="9:nothing:"
  wait_log "$L" "\\[stash\\] test: ready" 300 || fail "$P: did not start"
  stop_client "$PID" KILL
  python3 - "$dir" <<'PY'
import json, sys
f = sys.argv[1] + "/ada.json"
s = json.load(open(f))
one = lambda i: {"index": i, "goal": {"Elites": {"count": 2}}, "progress": 2, "with_friends": i, "material": [955, 2]}
s["character"]["challenges"] = {"daily": [{"when": 20812, "list": [one(i) for i in range(3)]}], "weekly": []}
json.dump(s, open(f, "w"))
f = sys.argv[1] + ".account.json"
s = json.load(open(f))
s["account"]["challenges"]["glints"] = 400
json.dump(s, open(f, "w"))
PY
  if [ "$at" != none ]; then
    for k in $([ "$at" = before ] && echo 1 || echo 1 2 3); do
      stash_open "$P-owed$k" "$D20" --stash-do=owed --stash-stop="$at"
      wait_log "$L" "\\[stash\\] test: waits to be killed ($at)" 300 || fail "$P: payment $k did not get to '$at'"
      stop_client "$PID" KILL
      no_errors "$L" || fail "errors in $L"
    done
  fi
  for press in "9:nothing:" "shelf:Tallowlight:Buy" "shelf:Title:Buy" "shelf:Pocket Almanac:Buy" "shelf:Jar of Glints:Buy" ""; do
    n=$((n + 1))
    stash_open "$P-$n" "$D20" --stash-stop="$at" --stash-do="${press:-9:nothing:}"
    wait_log "$L" "\\[stash\\] test: ready" 300 || fail "$P $n: not at the shelf"
    now=$(glint_state "$P")
    if [ "$at" = none ]; then
      echo "$now" >"$want$n"
    else
      k=$([ "$at" = before ] && echo 1 || echo "$n")
      [ "$now" = "$(cat "$want$k")" ] || fail "$P $n, killed at '$at': $now, and without dying: $(cat "$want$k")"
    fi
    if [ "${press%%:*}" = shelf ]; then
      touch "$GO"
      if [ "$at" = none ]; then
        wait_log "$L" "\\[stash\\] test: pressed (true)" 100 || fail "$P $n: '$press' was not bought"
      else
        wait_log "$L" "\\[stash\\] test: waits to be killed ($at)" 100 || fail "$P $n: '$press' did not get to '$at'"
      fi
    fi
    stop_client "$PID" KILL
    no_errors "$L" || fail "errors in $L"
  done
}

stage_glint-kill() {
  local at pids=() p
  glint_steps gk-none none || exit 1
  echo "   $(tail -1 "$D/state1")"
  echo "   $(tail -1 "$D/state6")"
  # (Three were paid, 10 and twice 15 with friends, and four things bought: without that this would prove nothing.)
  grep -q "^440 glints \[\] slots .*(2, True), (2, True), (2, True)" "$D/state1" || fail "not three payments"
  grep -q "day_keeper.*item/hip_18.*jar_of_glints.*tallowlight" "$D/state6" || fail "not everything was bought"
  for at in before account character both; do
    glint_steps "gk-$at" "$at" & pids+=($!)
  done
  for p in "${pids[@]}"; do wait "$p" || exit 1; done
}

# The stash file of profile $1 is lost, then there is one of a newer version of the game.
stash_lost() {
  local P=$1 PID L GO was now
  local dir="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$P"
  was=$(stash_state "$P" | sed -n 2p)
  rm -f "$dir.account.json" "$dir.account.json.bak"
  stash_open "$P-lost" --speech-log --stash-do="0:Crawler Shell:Deposit all"
  wait_log "$L" "\\[stash\\] test: ready" 300 || fail "lost: not at the stash"
  now=$(stash_state "$P" | sed -n 2p)
  [ "${now% | stash*}" = "${was% | stash*}" ] && [ "${now#* | stash}" = ": 0c []" ] || fail "a lost stash file changed something else: $now"
  touch "$GO"
  wait_log "$L" "\\[ui\\] Stash: Stored Crawler Shell" 100 || fail "the new stash takes nothing"
  grep -q "\[stash\] told: Your stash file is gone" "$L" || fail "nobody was told of the lost stash"
  grep -q "\[speech\] msg | Your stash file is gone" "$L" || fail "the lost stash was not read aloud"
  stop_client "$PID" KILL
  no_errors "$L" || fail "errors in $L"
  echo '{"version": 99, "account": {}}' >"$dir.account.json"
  was=$(cat "$dir/ada.json")
  stash_open "$P-newer" --speech-log --stash-do="0:Coins:Deposit all"
  touch "$GO"
  wait_log "$L" "\\[ui\\] Stash: Can't: your stash was saved by a newer version" 300 || fail "a stash that can't be saved took something"
  wait_log "$L" "\\[speech\\] station | Can't: your stash was saved" 20 || fail "the refusal was not read aloud"
  stop_client "$PID" KILL
  [ "$(cat "$dir.account.json")" = '{"version": 99, "account": {}}' ] || fail "a newer stash file was written over"
  grep -q "$(grep '"coins"' <<<"$was" | head -1)" "$dir/ada.json" || fail "coins went into a stash that can't be saved"
}

stage_second-window() {
  local A l again="\[game\] another running game has these characters"
  gd --quit-after 900000 -- --solo --zone=hub --name=Ann --profile=sw >"$D/first.log" 2>&1 &
  A=$!
  wait_log "$D/first.log" "Session started (solo) as Ann" 100 || fail "the first game did not start"
  ! grep -q "$again" "$D/first.log" || fail "the first game was warned"
  window() { # script [flags...]
    printf '%s\n' "wait 1" focus "check in_use" "$2" "wait 1" focus "clickon Quit" "wait 1" >"$D/$1.txt"
    gd --quit-after 4000 -- --speech-log --input-script="$D/$1.txt" --profile=sw >"$D/$1.log" 2>&1
    grep -q "$again" "$D/$1.log" && grep -q "\[frontend\] screen InUse" "$D/$1.log" || fail "$1: the second window was not warned"
    grep -m1 "\[input\] focus:" "$D/$1.log" | grep -q "'Quit'" || fail "$1: the safe choice is not in focus"
    ! grep "\[ui-check\]" "$D/$1.log" | grep -v " 0 issue" || fail "$1: layout issues"
    grep -q "\[speech\] focus | The game is already running\. Quit, button" "$D/$1.log" && grep -q "\[speech\] dialog | Another window is open" "$D/$1.log" || fail "$1: the warning was not read aloud"
    grep -q "\[frontend\] quit" "$D/$1.log" || fail "$1: did not quit by the button"
    no_errors "$D/$1.log" || fail "errors in $1"
  }
  window quit "key Enter"
  window back "key Escape"
  for l in quit back; do
    ! grep -q "\[frontend\] screen Title\|\[game\] character '\|\[econ\] account loaded" "$D/$l.log" || fail "$l: went on, or read the saves"
  done
  window keys "$(printf 'key Right\nkey Enter')"
  window pad "$(printf 'pad 14\npad 0')"
  window mouse "clickon Play anyway"
  for l in keys pad mouse; do
    grep -q "\[frontend\] plays anyway" "$D/$l.log" && grep -q "\[game\] character 'Ann'" "$D/$l.log" && grep -q "\[frontend\] screen Title" "$D/$l.log" || fail "$l: could not go on"
  done
  gd --quit-after 300 -- --solo --zone=hub --profile=sw >"$D/solo.log" 2>&1
  grep -q "$again" "$D/solo.log" && grep -q "Session started (solo) as Ann" "$D/solo.log" || fail "a launch without menus was held up or not logged"
  # One that went on beside the first has the characters once that one is gone.
  gd --quit-after 900000 -- --solo --zone=hub --profile=sw >"$D/second.log" 2>&1 &
  local B=$!
  wait_log "$D/second.log" "Session started (solo) as Ann" 100 || fail "the second game did not start"
  ! grep -q "the other game is gone" "$D/second.log" || fail "the second took the characters of a running game"
  stop_client "$A" KILL
  wait_log "$D/second.log" "\[game\] the other game is gone" 100 || fail "the second did not notice that the first is gone"
  window third "key Enter"
  stop_client "$B" KILL
  printf '%s\n' "wait 1" focus "clickon Quit" "wait 1" >"$D/after.txt"
  gd --quit-after 4000 -- --input-script="$D/after.txt" --profile=sw >"$D/after.log" 2>&1
  ! grep -q "$again" "$D/after.log" && grep -q "\[frontend\] screen Title" "$D/after.log" || fail "a killed game still counts as running"
  for l in solo second after; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_chest() {
  start_server
  local C=(--world=ch --bot --route= --invulnerable --zone=hub) A B
  # Bravo has been here once and is away. Alpha puts something in and leaves Bravo a gift.
  gd --quit-after 400 -- --connect="$URL" "${C[@]}" --name=Bravo --profile=ch-b >"$D/b0.log" 2>&1
  gd --quit-after 9000 -- --connect="$URL" "${C[@]}" --name=Alpha --chest-put=964:5 --chest-gift=Bravo:963:2 --profile=ch-a >"$D/a.log" 2>&1 &
  A=$!
  wait_log "$D/a.log" "Left for them" 300 || fail "no gift left"
  wait_log "$D/a.log" "It is in the chest" 300 || fail "nothing put in"
  stop_client "$A"
  gd --quit-after 9000 -- --connect="$URL" "${C[@]}" --name=Bravo --chest-take=1 --profile=ch-b >"$D/b.log" 2>&1 &
  B=$!
  wait_log "$D/b.log" "From Alpha: .*" 300 || fail "Bravo did not get the gift"
  wait_log "$D/b.log" "Took Starsteel Ore x5 from the chest" 300 || fail "Bravo took nothing"
  sleep 1
  stop_client "$B"
  kill "$SERVER_PID"; wait "$SERVER_PID" 2>/dev/null
  [ "$(market_total ch 964 ch-a ch-b)" = "0 5" ] && [ "$(market_total ch 963 ch-a ch-b)" = "0 2" ] || fail "the saves and the world do not add up"
  python3 - "$D"/worlds/worlds/w-ch*/core.json <<'PY' || fail "the log is wrong"
import json, sys
log = [(l["name"], l["act"], l["to"]) for l in json.load(open(sys.argv[1]))["data"]["chest_log"]]
assert log == [("Bravo", "Took", ""), ("Alpha", "Gift", "Bravo"), ("Alpha", "Put", "")] or \
       log == [("Bravo", "Took", ""), ("Alpha", "Put", ""), ("Alpha", "Gift", "Bravo")], log
PY
  # Without storage nothing leaves the bag.
  start_server --no-store
  gd --quit-after 900 -- --connect="$URL" "${C[@]}" --name=Alpha --chest-put=964:5 --market-sell=963:1:9 --profile=ch-c >"$D/off.log" 2>&1
  ! grep -q "\[store\] request" "$D/off.log" || fail "something was handed to a server that keeps nothing"
  for l in a b off; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_market-input() {
  start_server
  local C=(--connect="$URL" --world=mi --invulnerable) B
  gd --quit-after 9000 -- "${C[@]}" --zone=rootwound --name=Bea --bot --route= --market-sell=101:1:90,963:1:70,901:4:30 --chest-put=964:5 --profile=mi-b >"$D/mb.log" 2>&1 &
  B=$!
  wait_log "$D/mb.log" "It is in the chest" 300 || fail "Bea put nothing up or in"
  # (She needn't be there.)
  stop_client "$B"
  gd --quit-after 9000 -- "${C[@]}" --zone=hub --quest-at="$(hub_at market)" --name=Pat --quest-give=955:9 --market-coins=50 --speech-log --input-script="$ROOT/scripts/input/market.txt" --profile=mi-a >"$D/ma.log" 2>&1
  local L="$D/ma.log"
  grep -q "\[input\] done" "$L" || fail "the input script did not finish"
  grep -q "\[ui\] station opened: Market" "$L" || fail "Up at the stall did not open the market"
  grep -q "got \`market/bought\`: Red Tonic x4" "$L" || fail "the gamepad did not buy the tonics"
  grep -q "On offer now for " "$L" || fail "the keyboard put nothing up"
  grep -q "\[ui\] Market: Now for " "$L" || fail "the mouse did not change the price"
  grep -q "\[ui\] station closed: Market" "$L" || fail "the gamepad did not close the market"
  heard() { grep -qE "\[speech\] $1" "$L" || fail "not read aloud: $1"; }
  heard "focus \| .*, shows [0-9]+ of 3, button"
  heard "value \| [0-9]+ for [0-9]+ coins?$"
  heard "value \| [0-9]+ coins?$"
  heard "station \| Bought Red Tonic 4 times"
  heard "station \| Now for [0-9]+ coins"
  ! grep "unnamed focusable control" "$L" || fail "a control without a name"
  # The chest: Bea's things in it, a part of a stack put in, a gift for her while she is away.
  L="$D/mc.log"
  gd --quit-after 9000 -- "${C[@]}" --zone=hub --quest-at="$(hub_at friends_chest)" --name=Pat --speech-log --input-script="$ROOT/scripts/input/chest.txt" --profile=mi-a >"$L" 2>&1
  grep -q "\[input\] done" "$L" || fail "the chest's input script did not finish"
  grep -q "\[ui\] Market: Took Starsteel Ore x5 from the chest" "$L" || fail "the gamepad took nothing from the chest"
  grep -q "\[ui\] Market: It is in the chest" "$L" || fail "the keyboard put nothing in"
  grep -q "\[ui\] Market: Left for them" "$L" || fail "no gift was left"
  heard "value \| [0-9]+$"
  heard "station \| It is in the chest"
  ! grep "unnamed focusable control" "$L" || fail "a control without a name"
  ! grep "\[ui-check\]" "$L" | grep -v " 0 issue" || fail "layout issues at the chest"
  no_errors "$L" || fail "errors at the chest"
  L="$D/ma.log"
  ! grep "\[ui-check\]" "$L" | grep -v " 0 issue" || fail "layout issues"
  no_errors "$L" || fail "errors in the scripted client"
  no_errors "$D/mb.log" || fail "errors in Bea"
}

stage_market-one-hand() {
  start_server
  local C=(--connect="$URL" --invulnerable) h L K B
  for h in left_keys right_keys left_pad right_pad; do
    case "$h" in
      left_keys) K=("Left hand (keys)" "key W" "key S" "key D" "key W" "key Space" "key E" "key Escape") ;;
      right_keys) K=("Right hand (keys)" "key Up" "key Down" "key Right" "key Up" "key Enter" "key BracketRight" "key Backspace") ;;
      left_pad) K=("Left half (gamepad)" "axis 1 -1.0 0.1" "axis 1 1.0 0.1" "axis 0 1.0 0.1" "axis 1 -1.0 0.1" "pad 9" "axis 4 1.0 0.1" "pad 4") ;;
      right_pad) K=("Right half (gamepad)" "axis 3 -1.0 0.1" "axis 3 1.0 0.1" "axis 2 1.0 0.1" "axis 3 -1.0 0.1" "pad 0" "pad 10" "pad 1") ;;
    esac
    sed "s/@layout/${K[0]}/; s/^@open/${K[1]}/; s/^@down/${K[2]}/; s/^@right/${K[3]}/; s/^@up/${K[4]}/; s/^@ok/${K[5]}/; s/^@next/${K[6]}/; s/^@back/${K[7]}/" \
      "$ROOT/scripts/input/one_hand_market.txt" >"$D/$h.txt"
    settings_for "mo-$h" '{"access":{"asked":true}}'
    L="$D/$h.log"
    gd --quit-after 9000 -- "${C[@]}" --world="mo-$h" --zone=hub --quest-at="$(hub_at market)" --name=Pat --speech-log --input-script="$D/$h.txt" --profile="mo-$h" >"$L" 2>&1
    grep -q "\[input\] done" "$L" || fail "$h: the script did not finish"
    # 28 is the fair price of three tonics.
    grep -q "\[speech\] value | 56 coins" "$L" || fail "$h: one press did not double the price"
    grep -q "On offer now for 56 coins" "$L" || fail "$h: nothing was put up"
    grep -q "\[ui\] station closed: Market" "$L" || fail "$h: no way out of the market"
    ! grep "\[ui-check\]" "$L" | grep -v " 0 issue" || fail "$h: layout issues"
    no_errors "$L" || fail "$h: errors in the run"
  done
  gd --quit-after 9000 -- "${C[@]}" --world=mo-t --zone=hub --name=Bravo --bot --route= --trade-test --profile=mo-b >"$D/bravo.log" 2>&1 &
  B=$!
  wait_log "$D/bravo.log" "zone welcome: zone=hub" || fail "Bravo did not get in"
  L="$D/trade.log"
  settings_for mo-t '{"access":{"asked":true}}'
  gd --quit-after 9000 -- "${C[@]}" --world=mo-t --zone=hub --name=Pat --market-coins=5000 --speech-log --input-script="$ROOT/scripts/input/one_hand_trade.txt" --profile=mo-t >"$L" 2>&1
  stop_client "$B"
  grep -q "\[input\] done" "$L" || fail "the trade script did not finish"
  sed -n '/\[input\] no$/,/\[input\] yes$/p' "$L" | grep -q "\[trade\] declined" || fail "Dash did not decline"
  sed -n '/\[input\] yes$/,$p' "$L" | grep -q "\[trade\] accepted" || fail "Jump did not accept"
  grep -q "\[speech\] value | steps of 100$" "$L" || fail "no larger step of the coins"
  grep -q "\[speech\] value | Give 100 coins" "$L" || fail "one push did not add 100 coins"
  sed -n '/\[input\] coins$/,$p' "$L" | grep -q "\[trade\] cancelled" || fail "no way out of the window"
  no_errors "$L" || fail "errors in Pat"
}

# Where a thing of the hub's `place` lines stands, as --quest-at takes it.
hub_at() { awk -v k="$1" '$1=="place" && $4==k {print $2","$3; exit}' "$ROOT/godot/levels/hub.zone"; }

stage_trade-server() {
  start_server
  local C=(--connect="$URL" --zone=hub --bot --route= --invulnerable) A B l CA CB
  local OVER="\\[trade\\] \\(done with\\|aborted nonce=\\)"
  # Alpha asks and is ready first, so its word is out when it dies. 25 of its coins are in the trade.
  # (The lower id asks: Alpha has to be in first.)
  pair_up() { # world, Alpha's crash point, profile prefix, log suffix
    : >"$D/a$4.log"
    gd --quit-after 90000 -- "${C[@]}" --world="$1" --name=Alpha --trade-test --trade-crash="$2" --profile="$3-a" >"$D/a$4.log" 2>&1 &
    A=$!
    wait_log "$D/a$4.log" "zone welcome: zone=hub" || fail "Alpha did not get in"
    gd --quit-after 90000 -- "${C[@]}" --world="$1" --name=Bravo --trade-test --profile="$3-b" >"$D/b$4.log" 2>&1 &
    B=$!
    wait "$A"
    grep -q "\[trade\] test: crashing after" "$D/a$4.log" || fail "Alpha never reached the crash point '$2'"
    wait_log "$D/b$4.log" "\\[trade\\] settling with the server" 100 || fail "Bravo did not turn to the server"
    ! grep -q "\[trade\] prepared" "$D/a$4.log" "$D/b$4.log" || fail "a side used the journal between players"
  }
  back() { # world, name, profile, log: comes back and never trades again
    gd --quit-after 90000 -- "${C[@]}" --world="$1" --name="$2" --profile="$3" >"$D/$4.log" 2>&1 &
    BACK=$!
  }
  # The saves say what happened to the coins, and that nothing is open any more.
  settled() { # what, Alpha's profile, its coins, Bravo's profile, its coins
    local p
    for _ in $(seq 100); do
      CA=$(coins_of "$2"); CB=$(coins_of "$4")
      [ "$CA" = "$3" ] && [ "$CB" = "$5" ] && break
      sleep 0.2
    done
    echo "   $1: Alpha $CA coins, Bravo $CB coins"
    for p in "$2" "$4"; do
      for _ in $(seq 50); do grep -qs '"req":' "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$p/"*.json || break; sleep 0.2; done
      ! grep -qs '"req":' "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_$p/"*.json || fail "$1: $p still has an open request"
    done
    [ "$CA" = "$3" ] && [ "$CB" = "$5" ] || fail "$1: coins not as they should be (Alpha $CA, Bravo $CB)"
  }
  local BACK

  # 1. Alpha dies with its half in its save, not sent. The server gives up on it by itself:
  # Bravo has everything back while Alpha is gone.
  pair_up ts1 prepared t1 1
  wait_log "$D/b1.log" "$OVER" 400 || fail "Bravo's half did not come back while Alpha was gone"
  ! grep -q "\[trade\] done with" "$D/b1.log" || fail "Bravo traded with nobody"
  [ "$(coins_of t1-b)" = 100 ] || fail "Bravo has $(coins_of t1-b) coins after the trade was off"
  stop_client "$B"
  # Alpha's half reaches the server late, waits alone and comes back too.
  grep -q '"req":' "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_t1-a/"*.json || fail "no open request in Alpha's save"
  [ "$(coins_of t1-a)" = 75 ] || fail "Alpha's half was not in its journal"
  back ts1 Alpha t1-a a1r
  wait_log "$D/a1r.log" "$OVER" 500 || fail "Alpha's half did not come back"
  settled "off" t1-a 100 t1-b 100
  stop_client "$BACK"

  # 2. Alpha dies with what it got in its save, before anybody hears of that. Bravo is done.
  # The server repeats the goods to Alpha, who has them already.
  pair_up ts2 committed t2 2
  wait_log "$D/b2.log" "\\[trade\\] done with" 100 || fail "Bravo's trade did not go through while Alpha was gone"
  grep -q "\[trade\] done with .*+25c coins 100->125" "$D/b2.log" || fail "Bravo did not get Alpha's coins"
  back ts2 Alpha t2-a a2r
  wait_log "$D/a2r.log" "zone welcome: zone=hub" || fail "Alpha did not get back in"
  sleep 4
  settled "goods saved, then killed" t2-a 75 t2-b 125
  ! grep -q "\[store\] delivery" "$D/a2r.log" || fail "Alpha took the goods twice"
  stop_client "$BACK" ; stop_client "$B"

  # 3. Alpha dies before sending, Bravo is killed while its half waits at the server. Alpha
  # comes back alone and sends its half: it has its outcome without Bravo, and so has Bravo later.
  pair_up ts3 prepared t3 3
  sleep 0.5
  stop_client "$B" KILL
  ! grep -q "$OVER" "$D/b3.log" || fail "Bravo was not waiting any more"
  back ts3 Alpha t3-a a3r
  A=$BACK
  wait_log "$D/a3r.log" "$OVER" 500 || fail "Alpha has no outcome while Bravo is gone"
  # (On a very slow machine the server gave up on Bravo's half first: off for both, then.)
  local WA=75 WB=125
  if grep -q "\[trade\] aborted" "$D/a3r.log"; then WA=100 WB=100; fi
  back ts3 Bravo t3-b b3r
  wait_log "$D/b3r.log" "$OVER" 500 || fail "Bravo has no outcome after coming back"
  settled "one after the other" t3-a "$WA" t3-b "$WB"
  stop_client "$A"; stop_client "$BACK"

  # (a1 / a2 / a3 / b3 were cut off hard: the engine's complaints there are expected.)
  for l in b1 b2 a1r a2r a3r b3r; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_coop-crowd() {
  start_server
  local SP=$!
  local CROWD; crowd_bin
  # Two real game clients in the crowd's zone (Rootwound), the 30 fake players around them.
  local G=(--connect="$URL" --world=crowd --zone=rootwound --bot --stay --fight --hit-mul=9 --invulnerable --perf-log)
  gd --quit-after 200000 -- "${G[@]}" --name=Alpha --profile=crowd-a >"$D/ca.log" 2>&1 &
  local A=$!
  wait_log "$D/ca.log" "zone welcome: zone=rootwound" || fail "Alpha did not get in"
  gd --quit-after 200000 -- "${G[@]}" --name=Bravo --profile=crowd-b >"$D/cb.log" 2>&1 &
  local B=$!
  wait_log "$D/cb.log" "zone welcome: zone=rootwound" || fail "Bravo did not get in"
  "$CROWD" "$URL" 30 25 "$SP" >"$D/crowd.txt" 2>&1 || fail "crowd benchmark failed"
  wait_count "$D/ca.log" "\[net\] traffic .*remotes=3[0-9]" 1 || true
  stop_client "$B"; stop_client "$A"
  sed 's/^/   /' "$D/crowd.txt"
  grep -q "failures 0" "$D/crowd.txt" || fail "crowd players failed to connect / send"
  grep -qE "\[net\] traffic .*remotes=3[0-9]" "$D/ca.log" || fail "Alpha never saw the crowd"
  grep "\[net\] traffic" "$D/ca.log" | sort -t= -k2 -n | tail -1 | sed 's/^/   Alpha busiest: /'
  for l in ca cb; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

# Developer tools (docs/DEVTOOLS.md). Their scripts wait for zone changes and conditions
# themselves; every line they print is in the log as `[dev] ...`.
no_warnings() { # like no_errors, and no engine or game warning either
  ! grep -E "ERROR|WARNING|panicked|SCRIPT ERROR" "$1"
}
dev_done() { # log -> the script ran to its end without an error of its own
  grep -q "^\[dev\] finished" "$1" || { grep "^\[dev\]" "$1" | tail -5; return 1; }
  ! grep "^\[dev\] error" "$1"
}

stage_dev-zones() {
  local L="$D/zones.log"
  gd --quit-after 14000 -- --solo --invulnerable --exec="$ROOT/scripts/input/dev_zones.txt" --profile=dev-zones >"$L" 2>&1
  dev_done "$L" || fail "the travel script failed"
  local N
  N=$(grep -oE "^\[dev\] all [0-9]+ zones entered" "$L" | grep -oE "[0-9]+")
  [ "${N:-0}" -ge 26 ] || fail "not every zone was entered ($N)"
  [ "$(grep -cE "^\[dev\] zone [0-9]+/$N [a-z_]+ ok" "$L")" = "$N" ] || fail "a zone is missing from the list"
  [ "$(grep -c "\[trial\] entered trial-" "$L")" -ge 4 ] || fail "not every trial was entered"
  grep -q "\[trial\] started: Twinlock Vault - Thick Hide with 2 player(s)" "$L" || fail "the party rules did not hold alone"
  grep -q "\[trial\] started: Tethered Hall with 1 player(s)" "$L" || fail "the Tethered Hall did not start"
  for f in "fathom 1 (landing false)" "fathom 5 (landing true)" "fathom 21 (landing false)"; do
    grep -qF "[sounding] $f" "$L" || fail "the Sounding: no $f"
  done
  grep -qE "\[sounding\] built sounding-.*mods \[.+,.+,.+,.+\]" "$L" || fail "a deep dive carries no modifiers"
  grep -qE "\[lodge\] entered lodge-0 \(owner #0, mine" "$L" || fail "the own lodging was not entered"
  [ "$(grep -cE "\[lodge\] entered lodge-ffffff0[0-2] \(owner #[0-9]+, [1-9]" "$L")" = 3 ] || fail "a sample room is missing or bare"
  [ "$(grep -c "Session started (solo)" "$L")" = 2 ] || fail "'title; play' did not start a second session"
  no_warnings "$L" || fail "errors or warnings loading the areas"
  # The samples left the character's own room alone.
  local S="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  ls "$S"/characters_dev-zones/*.json >/dev/null || fail "no save to check"
  grep -qE '"(quilted_bed|ember_brazier)"' "$S"/characters_dev-zones/*.json && fail "a sample room got into the save"
  echo "   $N zones"
}

stage_dev-world() {
  local L="$D/world.log"
  gd --quit-after 60000 -- --solo --invulnerable --exec="$ROOT/scripts/input/dev_world.txt" --profile=dev-world >"$L" 2>&1
  dev_done "$L" || fail "the world script failed"
  local e c n still
  for e in 5000 5003 5005 5007; do
    grep -q "\[combat\] kill e=$e " "$L" || fail "spawned enemy $e was not killed"
  done
  grep -q "\[enemies\] elite e=5007 .* stonehorn" "$L" || fail "the elite is not one"
  # Frozen: the same place in every status line.
  still=$(sed -n '/^\[dev\] frozen/,/^\[dev\] thawed/p' "$L" | grep "\[combat-status\]" | grep -oE "e5000:[^ ]*@[0-9,-]*" | tail -n +2)
  [ "$(echo "$still" | wc -l)" -ge 2 ] || fail "no status lines while frozen"
  [ "$(echo "$still" | sort -u | wc -l)" = 1 ] || fail "a frozen enemy moved ($still)"
  sed -n '/^\[dev\] back/,$p' "$L" | grep -q "e5008:" || fail "spawned enemies were gone after leaving and coming back"
  for c in "intro 1 e=3 " "phase 2 e=3 " "phase 3 e=3 " "victory over colossus e=3 first=true" "victory over colossus e=3 first=false"; do
    grep -qF "[boss] $c" "$L" || fail "boss: no '$c'"
  done
  sed -n '/^\[dev\] outside/,/^\[dev\] inside/p' "$L" >"$D/outside.log"
  grep -q "\[boss\] fight state e=50" "$D/outside.log" || fail "the boss spawned outside the arena did not fight"
  grep -E "arena gate sealed|pulled into" "$D/outside.log" && fail "a spawned boss moved the arena's gate"
  grep -q "\[dev\] Kilnwraith: phase 2 of" "$L" || fail "phase: the living spawned boss was not found"
  grep -q "victory over kilnwraith" "$L" && fail "beating a spawned boss counted as beating the real one"
  grep -qE "\[event\] finished slot=[0-9]+ kind=vigil why=goal done=true" "$L" || fail "the vigil did not reach its goal"
  grep -qE "\[event\] finished slot=[0-9]+ kind=hunt why=goal done=true" "$L" || fail "the hunt did not reach its goal"
  grep -qE "\[event\] finished slot=[0-9]+ kind=rush why=time" "$L" || fail "the glowfall was not ended"
  [ "$(grep -c "\[event\] reward " "$L")" -ge 2 ] || fail "the events did not pay"
  [ -z "$(grep -oE "\[event\] finished slot=[0-9]+" "$L" | sort | uniq -d)" ] || fail "an event was paid twice"
  # Paused: no game time passes, but for the 300 frames stepped (5 s: 2 or 3 status lines).
  sed -n '/^\[dev\] stopped/,/^\[dev\] stepping/p' "$L" | grep -q "\[status\]" && fail "the paused game ran on"
  n=$(sed -n '/^\[dev\] stepping/,/^\[dev\] running/p' "$L" | grep -c "\[status\]")
  [ "$n" -ge 2 ] && [ "$n" -le 3 ] || fail "stepping 300 frames ran $n status periods"
  # Dev events leave no records behind.
  grep -rqE '"period": *1[,} ]' "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/" && fail "a dev event is still in the save"
  no_errors "$L" || fail "errors in the world run"
  # One line: an alias it defines itself, `title` and `play` in the same frame, a test save from
  # the title screen; `advance` refuses the event that isn't running.
  L="$D/line.log"
  gd --quit-after 30000 -- --solo --invulnerable --zone=rootwound --profile=dev-line \
    --console="alias shout \"echo heard\"; shout twice; event vigil start; waitfor event 600; event glowfall advance; event vigil advance; title; play; waitfor alive; title; testsave mid; waitfor alive; where; alias shout; echo finished; quit" >"$L" 2>&1
  grep -q "^\[dev\] finished" "$L" || { grep "^\[dev\]" "$L" | tail; fail "the line did not run to its end"; }
  grep -q "^\[dev\] heard twice" "$L" || fail "an alias could not be used in the line that defines it"
  grep -q "^\[dev\] error: event: the one running is vigil" "$L" || fail "another event's name advanced the vigil"
  grep -qE "^\[dev\] Lantern Vigil: [1-9][0-9]* of" "$L" || fail "the vigil did not advance"
  [ "$(grep -c "Session started (solo)" "$L")" = 3 ] || fail "title; play or testsave on the title screen started no game"
  grep -q "Session started (solo) as Dev Mid" "$L" || fail "testsave on the title screen played someone else"
  [ "$(grep -c "^\[dev\] error" "$L")" = 1 ] || { grep "^\[dev\] error" "$L"; fail "unexpected errors"; }
  no_errors "$L" || fail "errors in the one-line run"
}

dev_client() { # name log flags... -> DEV_PID
  local name="$1" log="$2"
  shift 2
  gd -- --connect="$URL" --world=dev --zone=rootwound --name="$name" --invulnerable --profile="dev-$name" "$@" >"$log" 2>&1 &
  DEV_PID=$!
}
stage_dev-coop() {
  start_server --allow-dev
  # Alpha is alone first: game speed is allowed, until somebody comes.
  dev_client Alpha "$D/a.log" --console="waitfor welcome; pause; timescale 2"
  local A=$DEV_PID
  wait_log "$D/a.log" "^\[dev\] time x2" 300 || fail "Alpha could not change the game speed alone"
  grep -q "^\[dev\] error: pause: only in a solo game" "$D/a.log" || fail "an online game was paused"
  # What Bravo spawns is there for both.
  dev_client Bravo "$D/b.log" --console="waitfor welcome; timescale 2; spawn shellgrub 3 elite; spawn anvilback 2; event vigil start; wait 600; echo waited"
  local B=$DEV_PID
  wait_log "$D/a.log" "^\[dev\] time x1: you are not alone" 300 || fail "Alpha's game speed did not go back when Bravo came"
  wait_log "$D/b.log" "^\[dev\] error: timescale: only while nobody else" 300 || fail "the game speed was changed in company"
  wait_log "$D/b.log" "^\[dev\] enemy e=5004 anvilback seen" 300 || fail "Bravo does not see the enemies Bravo asked for"
  wait_log "$D/a.log" "\[event\] joined slot=" 300 || fail "Bravo's event does not run for Alpha"
  # Charlie comes late, with the tools off: the enemies are there.
  dev_client Charlie "$D/c.log" --no-dev-tools
  local C=$DEV_PID
  wait_log "$D/c.log" "^\[dev\] enemy e=5004 anvilback seen" 300 || fail "a late joiner does not see the spawned enemies"
  stop_client "$A"
  # Delta joins (Bravo's own script still waits: Delta's lines don't), spawns, and kills everything there.
  dev_client Delta "$D/d.log" --console="waitfor welcome; waitfor event 20; spawn gloam_moth 2; wait 2; kill; waitfor clear 5; echo finished"
  local E=$DEV_PID
  wait_log "$D/d.log" "\[event\] joined slot=" 300 || fail "a late joiner was not told about the event"
  wait_log "$D/d.log" "^\[dev\] enemy e=5006 gloam_moth seen" 300 || fail "Delta's spawn is not there"
  wait_log "$D/d.log" "^\[dev\] finished" 300 || fail "Delta's script did not end"
  grep -q "^\[dev\] > wait 600" "$D/b.log" || fail "Bravo's own script was not waiting"
  [ "$(grep -oh "\[event\] joined slot=[0-9]*" "$D/a.log" "$D/b.log" "$D/d.log" | sort -u | wc -l)" = 1 ] || fail "the clients are in different events"
  local l e p
  for e in 5000 5001 5002 5003 5004 5005 5006; do
    for l in b c d; do
      wait_log "$D/$l.log" "\[combat\] kill e=$e n=1 " 25 || fail "$l did not see $e fall"
    done
  done
  for l in b c d; do
    grep -oE "^\[dev\] enemy e=500[0-4] [a-z_]+ seen" "$D/$l.log" | sort -u >"$D/$l.seen"
  done
  cmp -s "$D/b.seen" "$D/d.seen" && cmp -s "$D/b.seen" "$D/c.seen" || fail "Bravo, Charlie and Delta see different enemies"
  # Echo sends lines no honest client sends: nobody is harmed, whatever their settings.
  local spawned
  spawned=$(grep -c "\[dev\] spawned e=" "$D/server.log")
  dev_client Echo "$D/e.log" --dev-hostile
  local H=$DEV_PID
  wait_log "$D/e.log" "hostile lines sent" 300 || fail "Echo sent nothing"
  # (The last of them: more at once than anybody types.)
  wait_log "$D/server.log" "\[dev\] #$(wid "$D/e.log"): .*" 50 || fail "Echo's lines did not come to the zone"
  # (Two more status lines each: they still run, in the same zone.)
  for l in b c d; do
    e=$(grep -c "\[zone\] in=rootwound" "$D/$l.log")
    for _ in $(seq 100); do [ "$(grep -c "\[zone\] in=rootwound" "$D/$l.log")" -ge $((e + 2)) ] && break; sleep 0.2; done
    [ "$(grep -c "\[zone\] in=rootwound" "$D/$l.log")" -ge $((e + 2)) ] || fail "$l stopped or left after the hostile lines"
    grep -q "\[game\] session ended" "$D/$l.log" && fail "a hostile line ended $l's game"
  done
  grep "^\[dev\] Echo:" "$D/c.log" && fail "a client with the tools off took a line"
  [ "$(grep -c "\[dev\] spawned e=" "$D/server.log")" = "$spawned" ] || fail "a hostile spawn went through"
  for p in "$B" "$C" "$E" "$H"; do stop_client "$p"; done
  for l in a b c d e; do no_errors "$D/$l.log" || fail "errors in $l"; done
  ! grep "panicked\| ERROR " "$D/server.log" || fail "errors in the server's log"
  echo "   $(grep -c "\[dev\] #$(wid "$D/e.log"):" "$D/server.log") hostile lines heard by the zone"
}

# ---------------------------------------------------------------------------------------------
# Runner
# ---------------------------------------------------------------------------------------------
declare -A PGID STARTED
RUNNING=()
FAILED=()
PASSED=()

# Random input (`--monkey`, logic/monkey.rs): the referee logs "[monkey] BAD ..." for a stuck
# player or a bad number; afterwards the character must load again.
monkey_ok() { # log
  grep -q "\[monkey\] done: .* 0 problem(s)" "$1" || { grep "\[monkey\]" "$1" | tail -5; return 1; }
  no_errors "$1"
}
save_loads() { # profile log
  gd --quit-after 300 -- --solo --profile="$1" >"$2" 2>&1
  grep -q "Session started (solo)" "$2" && ! grep -q "unreadable" "$2" && no_errors "$2"
}

stage_monkey() {
  gd --quit-after 200000 -- --solo --monkey=1800 --monkey-seed=$((RANDOM % 1000)) --profile=mk >"$D/monkey.log" 2>&1
  grep -o "monkey-seed=[0-9]*\|seed [0-9]*" "$D/monkey.log" | head -1
  monkey_ok "$D/monkey.log" || fail "monkey run found problems (see [monkey] lines)"
  save_loads mk "$D/reload.log" || fail "the monkey's save did not load cleanly"
}

stage_perf() {
  # Timing budgets want a quiet machine: run this group on its own (`scripts/smoke.sh perf`).
  [ -n "$EXPORTED" ] && fail "the perf stage measures the project, not an exported build"
  GODOT="$GODOT" bash "$ROOT/scripts/perf.sh" --check --reps=3 --out="$D/perf" budget >"$D/perf.log" 2>&1
  local rc=$?
  grep -E "BUDGET|budgets:" "$D/perf.log" | sed 's/^/   /'
  [ "$rc" = 0 ] || { tail -60 "$D/perf.log"; fail "perf budgets (see $D/perf.log)"; }
}

stage_monkey-coop() {
  start_server
  local pids=() i
  for i in 1 2 3 4; do
    gd -- --connect="$URL" --world=monkeys --name="Monkey$i" --monkey=150 --monkey-seed=$((RANDOM % 1000 + i)) --profile="mk$i" >"$D/m$i.log" 2>&1 &
    pids+=($!)
    sleep 1
  done
  wait "${pids[@]}"
  for i in 1 2 3 4; do
    monkey_ok "$D/m$i.log" || fail "client $i: monkey run found problems"
  done
  grep -q "player joined: Monkey" "$D/m1.log" || fail "the clients never met"
  URL="" save_loads mk2 "$D/reload.log" || fail "a co-op monkey's save did not load cleanly"
}

stage_dev-character() {
  local UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg"
  local SAVE="$UD/characters_devc/dora.json" ACCT="$UD/characters_devc.account.json"
  # 1. Everything set by commands, kept in a snapshot, then changed again.
  cat >"$D/set.dev" <<'DEV'
kit 26
level 31
spend
skill stride 12
seals 77
equip gloamreap_scythe legendary 40
give copper_ore 30
relic ember_wick
unlock dye/void
unlock map
quest shardcrown active 2
quest hammer_proof done
wait 2 # (milestones reached by all that pay their coins)
coins 4321
snapshot save kept
level 3
coins 1
empty_bag
unlock all
quest shardcrown none
DEV
  gd --quit-after 900 -- --solo --zone=hub --name=Dora --profile=devc --exec="$D/set.dev" >"$D/set.log" 2>&1
  grep -q "\[dev\] your save is backed up: .snapshot load auto-" "$D/set.log" || fail "no automatic backup before the first cheat"
  for want in "Combat level 31" "wearing .*Gloamreap Scythe (item level 40)" "30 x Copper Ore" "shardcrown: step 2/" "hammer_proof: done" "saved .kept.: Dora, level 31, hub" "1 coins" "shardcrown: not started"; do
    grep -q "\[dev\] $want" "$D/set.log" || { grep "\[dev\]" "$D/set.log"; fail "set: no '$want'"; }
  done
  ! grep -q '"coins": 4321' "$SAVE" || fail "the changes after the snapshot were not saved"
  # 2. After a restart the snapshot brings all of it back, and quitting doesn't undo it.
  cat >"$D/load.dev" <<'DEV'
snapshot load kept
waitfor alive
export kept
import kept.snapshot.json copy
snapshot delete kept
snapshot list
DEV
  gd --quit-after 400 -- --solo --zone=hub --profile=devc --exec="$D/load.dev" >"$D/load.log" 2>&1
  grep -q "loaded .kept.: Dora, Combat 31" "$D/load.log" || { grep "\[dev\]" "$D/load.log"; fail "the snapshot did not load"; }
  grep -q "imported .copy.: Dora, level 31" "$D/load.log" || fail "export / import"
  [ -f "$UD/dev_snapshots/copy/character.json" ] && [ ! -e "$UD/dev_snapshots/kept" ] || fail "the snapshot folders are wrong"
  back() { # file what...
    local f="$1"; shift
    local w
    for w in "$@"; do grep -q -- "$w" "$f" || fail "not restored: $w ($f)"; done
  }
  back "$SAVE" '"coins": 4321' '"seals": 77' '"ilvl": 40' '"shardcrown"' '"hammer_proof"'
  # What only the later changes had must be gone, in the account too.
  ! grep -q "the_draught_below" "$SAVE" || fail "the later story survived the load"
  grep -q '"hoarder"' "$ACCT" && fail "the account kept what was unlocked after the snapshot"
  # 3. Another start: still there; the automatic backup is the character from before it all.
  gd --quit-after 300 -- --solo --zone=hub --profile=devc --console="quests; snapshot list; testsave veteran; waitfor alive; testsave fresh; waitfor alive; level 9; testsave fresh; waitfor alive; testsave mid; waitfor alive" >"$D/again.log" 2>&1
  grep -q "character 'Dora' (combat 31 " "$D/again.log" || fail "the loaded level was lost on a restart"
  grep -q "\[dev\] shardcrown: step 2/" "$D/again.log" || fail "the loaded quest state was lost on a restart"
  grep -qE "\[dev\] auto-[0-9-]+: Dora, level 1, hub" "$D/again.log" || fail "the automatic backup is not the character as it was"
  for w in "playing Dev Veteran" "playing Dev Fresh, Combat 1" "playing Dev Mid, Combat 20" "Session started (solo) as Dev Mid"; do
    grep -q "$w" "$D/again.log" || { grep "\[dev\]" "$D/again.log"; fail "test save: no '$w'"; }
  done
  sed '/playing Dev Veteran/q' "$D/again.log" | grep -q "\[dev\] your save is backed up" || fail "no backup of the real character before a test character"
  grep -l '"slot": "dora"' "$UD"/dev_snapshots/auto-*/meta.json | xargs grep -l '"level": 31' >/dev/null || fail "that backup is not Dora as they are now"
  grep -q '"coins": 4321' "$SAVE" || fail "a test character wrote over a real one"
  # `reset` keeps the character as it is right before, not only as it was before the first cheat;
  # without a backup nothing changes.
  gd --quit-after 600 -- --solo --zone=hub --name=Rhea --profile=devr --console="level 7; level 40; reset confirm; waitfor alive; level 5; snapshot list; echo finished" >"$D/reset.log" 2>&1
  dev_done "$D/reset.log" || fail "the reset script failed"
  [ "$(grep -c "\[dev\] your save is backed up" "$D/reset.log")" = 2 ] || fail "reset: not one backup before the first cheat and one before the reset"
  grep -qE "\[dev\] auto-[0-9-]+: Rhea, level 40, hub" "$D/reset.log" || fail "reset lost what came after the first cheat"
  mv "$UD/dev_snapshots" "$UD/kept_snapshots"; : >"$UD/dev_snapshots"
  gd --quit-after 300 -- --solo --zone=hub --profile=devr --console="level 60; reset confirm; testsave mid; echo finished" >"$D/nobackup.log" 2>&1
  rm "$UD/dev_snapshots"; mv "$UD/kept_snapshots" "$UD/dev_snapshots"
  [ "$(grep -c "\[dev\] error: nothing done, your save could not be backed up" "$D/nobackup.log")" = 3 ] || { grep "\[dev\]" "$D/nobackup.log"; fail "a command went on without its backup"; }
  grep -qE "\[dev\] (Combat level|Rhea starts over|playing Dev)" "$D/nobackup.log" && fail "something changed without a backup"
  # 4. God mode: four grubs at a player who stands still in a closed room, without it, with it,
  # and without it again (the same grubs still bite, so they did in between too). (It was a fight
  # bot's first 25 s against one grub: each blow staggers a foe, so it was bitten once, or never.)
  gd --quit-after 2900 -- --solo --zone=whisper_nook --profile=devg \
    --console="kit 30; tp whisper_nook chest_1; wait 1; spawn shellgrub 4; wait 10; echo GOD; god; heal; wait 15; echo MORTAL; god off; wait 10; echo END" >"$D/god.log" 2>&1
  grep -q "^\[dev\] END" "$D/god.log" || fail "the god mode run did not finish"
  bites() { grep -cE "\[combat\] (hurt by|died|downed)|\[effect\] me dot"; }
  local before during after
  before=$(sed '/^\[dev\] GOD$/q' "$D/god.log" | bites)
  during=$(sed -n '/^\[dev\] GOD$/,/^\[dev\] MORTAL$/p' "$D/god.log" | bites)
  after=$(sed -n '/^\[dev\] MORTAL$/,/^\[dev\] END$/p' "$D/god.log" | bites)
  echo "   bites before / in / after god mode: $before / $during / $after"
  [ "$before" -ge 2 ] || fail "nothing hit the player without god mode (no comparison)"
  [ "$during" = 0 ] || fail "god mode let something through"
  [ "$after" -ge 2 ] || fail "nothing hit the player after god mode (did anything attack during it?)"
  # A fight with it: every hit kills; tonics don't run out.
  gd --quit-after 2100 -- --solo --bot --fight --zone=rootwound --respawn=5 --profile=devf \
    --console="kit 30; god; infinite; onehit; nocooldown; spawn shellgrub 4; echo SAFE; wait 25; cheats off; echo END" >"$D/fight.log" 2>&1
  sed -n '/\[dev\] SAFE/,/\[dev\] END/p' "$D/fight.log" >"$D/safe.log"
  grep -q "\[dev\] END" "$D/safe.log" || fail "the fight did not finish"
  [ "$(bites <"$D/safe.log")" = 0 ] || fail "god mode let something through in a fight"
  [ "$(grep -c "\[combat\] kill e=" "$D/safe.log")" -ge 2 ] || fail "one-hit kills: too few kills"
  ! grep -E "\[combat\] hit e=[0-9]+ .* hp=[1-9]" "$D/safe.log" || fail "one-hit kills: something survived a hit"
  # 5. Noclip: the bot steers down into the ground; off, it stands somewhere free again.
  gd --quit-after 1200 -- --solo --bot --zone=hub --profile=devn --console="noclip; wait 12; noclip off; wait 1; echo OUT" >"$D/noclip.log" 2>&1
  grep -q "\[dev\] out of the wall at" "$D/noclip.log" || { grep -E "\[dev\]|\[status\]" "$D/noclip.log"; fail "noclip did not go through anything"; }
  grep -q "\[dev\] OUT" "$D/noclip.log" || fail "noclip run did not finish"
  for l in set load again reset nobackup god fight noclip; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_dev-character-coop() {
  start_server --allow-dev
  local C=(--connect="$URL" --world=devc --zone=hub)
  gd --quit-after 20000 -- "${C[@]}" --name=Watcher --profile=dcw >"$D/w.log" 2>&1 &
  local W=$!
  wait_log "$D/w.log" "\[net\] welcome" 200 || fail "the watcher never joined"
  cat >"$D/a.dev" <<'DEV'
waitfor welcome
level 26
wait 2 # (the level's milestones pay their coins)
coins 555
snapshot save online
wait 2
level 5
coins 1
wait 2
snapshot load online
waitfor welcome
echo BACK
DEV
  gd --quit-after 20000 -- "${C[@]}" --name=Changer --profile=dca --exec="$D/a.dev" >"$D/a.log" 2>&1 &
  local A=$!
  wait_log "$D/w.log" "ally Changer combat 26 " 300 || fail "the new level was not seen"
  wait_log "$D/w.log" "ally Changer combat 5 " 300 || fail "the second level was not seen"
  wait_log "$D/a.log" "\[dev\] BACK" 300 || { grep "\[dev\]" "$D/a.log"; fail "the snapshot did not load online"; }
  [ "$(grep -c "\[net\] welcome" "$D/a.log")" -eq 2 ] || fail "loading online did not reconnect"
  wait_log "$D/w.log" "player left: Changer" 100 || fail "the watcher did not see the reconnect"
  local n=0
  until [ "$(grep -c "ally Changer combat 26 " "$D/w.log")" -ge 2 ]; do
    sleep 0.2; n=$((n + 1))
    [ "$n" -lt 150 ] || fail "the restored level was not seen"
  done
  stop_client "$A"; stop_client "$W"
  grep -q '"coins": 555' "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_dca/changer.json" || fail "the restored coins were written over"
  for l in a w; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_ranged-pilot() {
  local L="$D/bow.log" loosed hits kills over
  gd --quit-after 12000 -- --solo --zone=rootwound --weapon=bow --pilot --pilot-level=5 --pilot-seed=1 --pilot-sweep=100 --respawn=20 --profile=ranged-pilot >"$L" 2>&1
  loosed=$(grep -c "\[ranged\] loosed" "$L"); hits=$(grep -c "\[ranged\] hit e=" "$L"); kills=$(grep -c "\[combat\] kill e=" "$L")
  over=$(grep "\[pilot\] sweep over" "$L" | tail -1)
  echo "   loosed $loosed, hits $hits, kills $kills; $(echo "$over" | grep -oE "(secs|downs|hits)=[0-9]+" | paste -sd' ')"
  [ -n "$over" ] || fail "the sweep never ended (crash or hang)"
  grep -q "\[pilot\] ranged: weapon=Bow" "$L" || fail "the pilot held no bow"
  [ "$loosed" -ge 25 ] || fail "only $loosed shots loosed"
  [ $((hits * 100)) -ge $((loosed * 35)) ] || fail "only $hits of $loosed shots hit"
  [ "$kills" -ge 2 ] || fail "only $kills kills"
  no_errors "$L" || fail "errors playing with a bow"
}

# ---------------------------------------------------------------------------------------------
# Companions (docs/COMPANIONS.md). `companion where` prints ours, then everyone else's as this client
# shows them: "mine: wickling name='Pip' colour=2 wears=bow bond=7 px=15 does=Idle shown=true fetched=0
# drops=0 zone=hub"; the same without the end is logged on arriving in a zone.
# ---------------------------------------------------------------------------------------------
beside() { # text of a `describe` line -> fails unless the companion is shown within 75 px of its owner
  # (keeping back from a fight, a flier is 57 px off)
  local px
  px=$(echo "$1" | grep -oE "px=[0-9]+" | cut -d= -f2)
  [ -n "$px" ] && [ "$px" -le 75 ] && echo "$1" | grep -q "shown=true"
}

stage_companion-quest() {
  local L="$D/quest.log" UD="$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg" want
  gd --quit-after 30000 -- --solo --zone=hub --name=Wren --invulnerable --quest-done=first_light --quest-play=candle_ends --profile=comp-q >"$L" 2>&1
  for want in "\[dialogue\] chose: You look worried" "\[dialogue\] chose: I'll follow it" "\[quest\] started candle_ends" \
      "\[zone\] entered mossgate_walk from hub" "\[companion\] met wickling" "\[companion\] out: 13 " \
      "\[zone\] entered hub from mossgate_walk" "\[dialogue\] end odile_candles_done (finished)" \
      "\[quest\] complete candle_ends" "\[quest-test\] candle_ends done"; do
    grep -q -- "$want" "$L" || { grep -E "quest|dialogue|companion" "$L" | tail -15; fail "missing '$want'"; }
  done
  # It is out before we leave the walk, and beside us back in the hub.
  sed '/entered hub from mossgate_walk/q' "$L" | grep -q "\[companion\] out: 13 " || fail "the wickling did not come along at once"
  no_errors "$L" || fail "errors in the quest"
  python3 - "$UD/characters_comp-q.account.json" "$UD/characters_comp-q/wren.json" <<'PY' || fail "the saves do not hold the wickling"
import json, sys
a = json.load(open(sys.argv[1])); a = a.get("account", a)
c = json.load(open(sys.argv[2]))["character"]
assert "companion/wickling" in a["cosmetics"], a["cosmetics"]
assert a["companions"]["wickling"]["xp"] >= 12, a["companions"]
assert c["appearance"]["style"]["companion"] == 13, c["appearance"]["style"]
assert "candle_ends" in str(c["quests"]["done"])
PY
  # Another start, without any of the test's help.
  gd --quit-after 900 -- --solo --zone=hub --profile=comp-q --console="wait 3; companion where; echo finished" >"$D/again.log" 2>&1
  dev_done "$D/again.log" || fail "the second session's script failed"
  want=$(grep "^\[dev\] mine: wickling " "$D/again.log")
  beside "$want" || fail "after a restart the wickling is not beside its owner: ${want:-nobody}"
  no_errors "$D/again.log" || fail "errors after the restart"
  # A second character of the same account, which knows the wickling already: it comes along too.
  rm -f "$UD/characters_comp-q/"*
  gd --quit-after 30000 -- --solo --zone=hub --name=Robin --invulnerable --quest-done=first_light --quest-play=candle_ends --profile=comp-q >"$D/second.log" 2>&1
  grep -q "\[quest-test\] candle_ends done" "$D/second.log" || fail "the second character did not finish the quest"
  sed '/entered hub from mossgate_walk/q' "$D/second.log" | grep -q "\[companion\] out: 13 " || fail "the wickling did not come along with the second character"
  ! grep -q "\[companion\] met " "$D/second.log" || fail "announced as new twice"
  no_errors "$D/second.log" || fail "errors with the second character"
}

stage_companion-travel() {
  local l n W
  # Through an exit on foot; then by waypoint, there and back.
  gd --quit-after 3600 -- --solo --bot --route=2 --invulnerable --zone=hub --companion=wickling --profile=comp-w >"$D/walk.log" 2>&1
  grep -q "\[zone\] entered rootwound from hub" "$D/walk.log" || fail "the bot did not walk to Rootwound"
  gd --quit-after 3000 -- --solo --bot --route= --invulnerable --zone=cinder_gate --waypoint-tour=hub,cinder_gate --companion=glow_moth --profile=comp-t >"$D/tour.log" 2>&1
  grep -q "\[zone\] entered cinder_gate from hub" "$D/tour.log" || fail "the waypoint tour did not finish"
  # (Zone, log, how many arrivals there.)
  while read -r l n; do
    W=$(grep "^\[companion\] in $n: " "$D/$l.log" | tail -1)
    beside "$W" || fail "$l: not beside its owner in $n: ${W:-no arrival logged}"
    echo "   $l, $n: $(echo "$W" | grep -oE "px=[0-9]+")"
  done <<'END'
walk hub
walk rootwound
tour hub
tour cinder_gate
END
  [ "$(grep -c "^\[companion\] in cinder_gate: " "$D/tour.log")" -ge 2 ] || fail "no arrival back in Cinder Gate"
  # A rest at the shrine with real keys, a petting, a death far from the checkpoint.
  local L="$D/rest.log"
  gd --quit-after 4200 -- --solo --zone=hub --quest-at=26,24 --companion=wickling:Pip:0:none:3 --input-script="$ROOT/scripts/input/companion.txt" --exec="$ROOT/scripts/input/companion.dev" --profile=comp-r >"$L" 2>&1
  dev_done "$L" || fail "the rest script failed"
  at() { sed -n "/^\[dev\] $1\$/,\$p" "$L" | grep "^\[dev\] mine: " | head -1; }
  grep -qE "\[rest\] sits down at .* shrine=true" "$L" || fail "no rest at the shrine"
  W=$(sed -n '/\[rest\] sits down/,/\[rest\] done/p' "$L" | grep "^\[companion\] lies down: " | head -1)
  beside "$W" && echo "$W" | grep -q "does=Sleep" || fail "not asleep during the rest: ${W:-it never lay down}"
  grep -q "\[interact\] Companion #0" "$L" && grep -q "^\[companion\] petted" "$L" || fail "Up did not pet it"
  ! sed '/^\[dev\] CALLED$/q' "$L" | grep -q "^\[companion\] prompt: pet" || fail "asked to be petted though it only stood beside us"
  sed -n '/^\[dev\] CALLED$/,/respawned/p' "$L" | grep -q "^\[companion\] prompt: pet Pip" || fail "called, and no prompt to pet it"
  W=$(at UP)
  ! echo "$W" | grep -q "does=Sleep" || fail "still asleep once its owner was up: $W"
  grep -q "\[combat\] respawned" "$L" || fail "no respawn"
  W=$(at RESPAWNED)
  beside "$W" || fail "not beside its owner after a respawn: $W"
  echo "   respawn: $(echo "$W" | grep -oE "px=[0-9]+")"
  for l in walk tour rest; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

comp_client() { # name log flags... -> COMP_PID
  local name="$1" log="$2"
  shift 2
  gd -- --connect="$URL" --world=comp --zone=hub --name="$name" --profile="comp-$name" "$@" >"$log" 2>&1 &
  COMP_PID=$!
}

stage_companion-coop() {
  start_server --allow-dev
  local a0="wickling name='Pip' colour=1 wears=bow bond=7" b0="potlid_crab name='Tub' colour=2 wears=bell bond=8"
  local a1="wickling name='Moss' colour=2 wears=bow bond=7" i l
  # Alpha changes its companion's look once both are known to be there, then pets and calls it now and then.
  { echo "waitfor friend 60"; echo "wait 3"; echo "companion name Moss"; echo "companion colour 2"
    for i in $(seq 40); do echo "wait 2"; echo "companion pet"; echo "wait 2"; echo "companion call"; done
  } >"$D/a.dev"
  comp_client Alpha "$D/a.log" --companion=wickling:Pip:1:bow:7 --exec="$D/a.dev"
  local A=$COMP_PID
  wait_log "$D/a.log" "\[net\] welcome" 300 || fail "Alpha never joined"
  comp_client Bravo "$D/b.log" --companion=potlid_crab:Tub:2:bell:8
  local B=$COMP_PID
  wait_log "$D/a.log" "^\[companion\] Bravo has out: $b0\$" 300 || fail "Alpha does not see Bravo's companion as it is"
  wait_log "$D/b.log" "^\[companion\] Alpha has out: $a0\$" 300 || fail "Bravo does not see Alpha's companion as it is"
  wait_log "$D/b.log" "^\[companion\] Alpha has out: $a1\$" 300 || fail "Bravo did not see the new name and colour"
  # Charlie comes late: both as they are now, in the first thing the server tells.
  comp_client Charlie "$D/c.log" --console="waitfor friend 60; wait 3; companion where; echo finished"
  local C=$COMP_PID
  wait_log "$D/c.log" "^\[dev\] finished" 300 || fail "Charlie's script did not end"
  dev_done "$D/c.log" || fail "Charlie's script failed"
  grep -q "^\[dev\] mine: nobody" "$D/c.log" || fail "Charlie has a companion from nowhere"
  for l in "Alpha: $a1" "Bravo: $b0"; do
    i=$(grep "^\[dev\] $l px=" "$D/c.log" | head -1)
    beside "$i" || { grep "companion\|^\[dev\]" "$D/c.log"; fail "the late joiner does not see $l beside its owner"; }
  done
  ! grep -q "name='Pip'" "$D/c.log" || fail "the late joiner was told an old name"
  for l in b c; do
    for i in Petted Called; do
      wait_log "$D/$l.log" "^\[companion\] Alpha's: $i" 100 || fail "$l did not see Alpha's companion: $i"
    done
  done
  ! grep -q "^\[companion\] Alpha's:" "$D/a.log" || fail "Alpha's own act came back"
  for i in "$A" "$B" "$C"; do stop_client "$i"; done
  for l in a b c; do no_errors "$D/$l.log" || fail "errors in $l"; done
}

stage_companion-fetch() {
  start_server --allow-dev
  # Both stand on the same spot of the hub's east floor. Everyone's coins lie 90 px off on both
  # sides, on the same spots as the other's; one drop each lies 200 px away, too far even for the companion.
  local l i got
  for l in "a 7 11 1" "b 13 17 2"; do
    set -- $l
    cat >"$D/$1.dev" <<DEV
goto 984 400
waitfor friend 60
wait 3
coins 0
wait 1
drop_coins $2 90
drop_coins $3 -90
drop_coins $4 -200
wait 1
companion where
echo LYING
wait 14
companion where
echo finished
DEV
  done
  comp_client Alpha "$D/a.log" --companion=crumb_mouse::::2 --exec="$D/a.dev"
  local A=$COMP_PID
  wait_log "$D/a.log" "\[net\] welcome" 300 || fail "Alpha never joined"
  comp_client Bravo "$D/b.log" --companion=potlid_crab::::5 --exec="$D/b.dev"
  local B=$COMP_PID
  for l in a b; do
    wait_log "$D/$l.log" "^\[dev\] finished" 300 || { tail -5 "$D/$l.log"; fail "$l: the script did not end"; }
  done
  stop_client "$A"; stop_client "$B"
  for l in "a 18 7 11" "b 30 13 17"; do
    set -- $l
    dev_done "$D/$1.log" || fail "$1: the script failed"
    # None of it was in the magnet's reach: whatever came, the companion sent.
    got=$(grep -oE "^\[loot\] \+[0-9]+ coins" "$D/$1.log" | grep -oE "[0-9]+" | sort -n | paste -sd' ')
    [ "$got" = "$3 $4" ] || fail "$1 picked up '$got' instead of its own $3 and $4"
    grep -q "^\[loot\] +.* now $2\$" "$D/$1.log" || fail "$1 does not have $2 coins"
    [ "$(grep -c "^\[companion\] fetched 1 drop(s)" "$D/$1.log")" = 2 ] || fail "$1: not two drops fetched, one each time"
    # The far drop is still there: the other's companion takes nothing from us.
    grep "^\[dev\] mine: " "$D/$1.log" | tail -1 | grep -q "fetched=2 drops=1 zone=hub" || { grep "^\[dev\] mine" "$D/$1.log"; fail "$1: the drop too far away is gone"; }
    grep -rqs "\"coins\": $2," "$XDG_DATA_HOME/godot/app_userdata/coop-action-rpg/characters_comp-$([ "$1" = a ] && echo Alpha || echo Bravo)/" || fail "$1: $2 coins are not in the save"
    no_errors "$D/$1.log" || fail "errors in $1"
  done
  echo "   Alpha 7+11, Bravo 13+17"
}

stage_companion-pilot() {
  local L="$D/pilot.log" over kills
  gd --quit-after 12000 -- --solo --zone=rootwound --pilot --pilot-level=5 --pilot-seed=1 --pilot-sweep=90 --respawn=20 --companion=crumb_mouse:Pip:1:scarf:10 --profile=comp-p >"$L" 2>&1
  kills=$(grep -c "\[combat\] kill e=" "$L")
  over=$(grep "\[pilot\] sweep over" "$L" | tail -1)
  echo "   kills $kills, fetched $(grep -c "\[companion\] fetched" "$L"); $(echo "$over" | grep -oE "(secs|downs|hits|slips)=[0-9]+" | paste -sd' ')"
  [ -n "$over" ] || fail "the sweep never ended (crash or hang)"
  # (Without a companion: 2 to 5 kills. The fights are not the same twice.)
  [ "$kills" -ge 1 ] || fail "no kills"
  [ "$(echo "$over" | grep -oE "swings=[0-9]+" | cut -d= -f2)" -ge 20 ] || fail "hardly fought"
  ! grep -q "\[interact\] Companion" "$L" || fail "the pilot petted its companion instead of going on"
  # Stuck: three status lines (20 s) on the same spot without a swing or a new plan in between.
  grep "\[pilot\] at " "$L" | sed -E 's/.*at (\([^)]*\)).* (swings [0-9]+) .* (replans [0-9]+) .*/\1 \2 \3/' | uniq -c | awk '$1 >= 3 { exit 1 }' || { grep "\[pilot\] at " "$L"; fail "the pilot stood stuck"; }
  no_errors "$L" || fail "errors playing with a companion"
}

cleanup() {
  for s in "${RUNNING[@]}"; do
    kill -TERM -- "-${PGID[$s]}" 2>/dev/null || true
  done
  sleep 0.5
  for s in "${RUNNING[@]}"; do
    kill -KILL -- "-${PGID[$s]}" 2>/dev/null || true
  done
}
trap cleanup EXIT
trap 'exit 130' INT TERM

run_stage() { # name index -> runs in the background in its own process group
  local s="$1" i="$2" d="$LOGS/$1"
  # A reused log directory must not carry an earlier run's verdict, logs or saves into this one.
  rm -rf "$d"
  mkdir -p "$d/xdg/data" "$d/xdg/config" "$d/xdg/cache"
  local t
  t=$(awk -v a="$(stage_field "$s" 2)" -v m="$TMUL" 'BEGIN{printf "%d", a*m}')
  # setsid: the stage and everything it starts share one process group we can signal.
  setsid bash -c '
    D="$1"; PORT="$2"; T="$3"; S="$4"
    export XDG_DATA_HOME="$D/xdg/data" XDG_CONFIG_HOME="$D/xdg/config" XDG_CACHE_HOME="$D/xdg/cache"
    source /dev/stdin
    # Watchdog: the whole group gets TERM, then KILL, when the stage overruns.
    ( sleep "$T"; echo "FAIL: timed out after ${T}s" >"$D/.fail"; kill -TERM -- -$$; sleep 5; kill -KILL -- -$$ ) &
    W=$!
    ( "stage_$S" ) >"$D/.out" 2>&1
    rc=$?
    kill "$W" 2>/dev/null
    # Stop anything the stage left running (its server, late clients): only our group.
    trap "" TERM
    kill -TERM -- -$$ 2>/dev/null
    # (A game that a stage froze and then failed before ending it hears that only once it goes on.)
    kill -CONT -- -$$ 2>/dev/null
    exit $rc
  ' _ "$d" "$((BASE_PORT + i * 7))" "$t" "$s" < <(
    declare -f
    declare -p GODOT PROJ SERVER_BIN ROOT 2>/dev/null
  ) &
  PGID[$s]=$!
  STARTED[$s]=$SECONDS
  RUNNING+=("$s")
}

report() { # name rc
  local s="$1" rc="$2" d="$LOGS/$1" took=$((SECONDS - STARTED[$1]))
  if [ "$rc" -eq 0 ] && [ ! -s "$d/.fail" ]; then
    echo "ok    $s (${took}s)"
    sed 's/^/      /' "$d/.out" 2>/dev/null | grep -v '^\s*$' || true
    PASSED+=("$s")
    [ "$KEEP" = 1 ] || rm -rf "$d"
  else
    echo "FAIL  $s (${took}s): $(cat "$d/.fail" 2>/dev/null || echo "exit $rc")"
    sed 's/^/      /' "$d/.out" 2>/dev/null | tail -20
    for f in "$d"/*.log; do
      [ -f "$f" ] || continue
      echo "      --- tail of $(basename "$f") ---"
      grep -v "^\[input\] \(key\|down\|up\) " "$f" | tail -25 | sed 's/^/      /'
    done
    echo "      (logs in $d)"
    FAILED+=("$s")
  fi
}

echo "== ${#SELECTED[@]} stage(s), $JOBS at a time, logs in $LOGS"
T0=$SECONDS
i=0
for s in "${SELECTED[@]}"; do
  while [ "${#RUNNING[@]}" -ge "$JOBS" ]; do
    wait -n 2>/dev/null || true
    NEXT=()
    for r in "${RUNNING[@]}"; do
      if kill -0 "${PGID[$r]}" 2>/dev/null; then NEXT+=("$r"); else wait "${PGID[$r]}"; report "$r" $?; fi
    done
    RUNNING=("${NEXT[@]}")
  done
  run_stage "$s" "$i"
  i=$((i + 1))
done
while [ "${#RUNNING[@]}" -gt 0 ]; do
  wait -n 2>/dev/null || true
  NEXT=()
  for r in "${RUNNING[@]}"; do
    if kill -0 "${PGID[$r]}" 2>/dev/null; then NEXT+=("$r"); else wait "${PGID[$r]}"; report "$r" $?; fi
  done
  RUNNING=("${NEXT[@]}")
done

echo "== ${#PASSED[@]} passed, ${#FAILED[@]} failed in $((SECONDS - T0))s"
if [ "${#FAILED[@]}" -gt 0 ]; then
  echo "failed: ${FAILED[*]}"
  exit 1
fi
[ "$KEEP" = 1 ] || rm -rf "$LOGS"
echo "OK"
