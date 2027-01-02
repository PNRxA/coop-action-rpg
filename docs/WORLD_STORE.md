# Kept worlds

A server keeps its worlds: who has been there, what every zone looked like, rooms, and goods it
holds for somebody. All of it survives restarts and an empty world. The server simulates the zones
([SIMULATION.md](SIMULATION.md)); a character, its quests and progress stay in the player's own save,
so it can go to any server or play alone.

Code: `crates/protocol/src/store.rs` (messages), `crates/server/src/store/` (`mod.rs` files and
writer, `disk.rs` one safe file, `core.rs` players and goods, `password.rs`), `hub.rs` (glue);
the handshake `crates/protocol/src/secure.rs`; client `logic/custody.rs`, `logic/identity.rs`, `nodes/game/custody.rs`.

## What is stored

Every row of the table in [ARCHITECTURE.md](ARCHITECTURE.md#who-decides-what):

| State | Stored by the server? |
| --- | --- |
| Enemies: which are dead or alive, health, elites, position, boss phase; whether a rest called them back | **yes**, per zone. Written when something but their walking changed, about a second later |
| When a zone emptied | **yes** (a boss's return counts on while the server is down) |
| The zone's seed (elites, rare foes) | **yes**. A rare foe that is out is one of the zone's enemies |
| Gates, levers, "zone cleared" | **yes**. For good: a rest shuts nothing |
| Boss arena gate | **yes, but never sealed**: it opens when nobody is left in the zone, and on loading. A boss left mid-fight is whole again after a few seconds alone |
| Rest | **yes**: what it did to the zones. Renews the foes and the seed of empty zones |
| Known players: name, look, level, title, first and last seen, whom they met | **yes** |
| Lodging: layout, door | **yes**, a copy for visitors while the owner is away. The owner's save is the original |
| Guest-book notes and admiring for an absent owner | **yes**, until the owner's save has them. The book itself is the owner's |
| Goods waiting for somebody, shared containers | **yes**, on the disk before anything is promised |
| The market: listings, coins waiting for sellers, their last sales; the log of the friends' chest | **yes** ([MARKET.md](MARKET.md)) |
| Lamps players built: parts, words, keepers, hands warmed; how far a dead post is mended | **yes**, the lamps in `Core::lamps`, the posts as props of their zone ([OWN_LAMPS.md](OWN_LAMPS.md)) |
| Trades | **yes**, from the moment a side hands its half over until both have what they get |
| World password | **yes**, salted and hashed |
| Characters: skills, items worn and carried, coins, kit, professions, records | no: the player's own save, so a character can go anywhere |
| Quests, story, first-kill rewards, lit waypoints, map, chests, checkpoints, own resource nodes | no: personal progress, stays with the character (chests: with the session, as before) |
| Who is where | no: a matter of who is connected |
| Damage, swings, shots, casts, statuses on players, downed and revives, pings, emotes, chat, talking, feasts, toasts | no: moments. (Statuses on enemies are part of the enemies) |
| World events | no: the schedule is the clock's; a running event's progress stays in memory while the world does, and for who comes back to the zone in time (players keep their own share) |
| Lantern Trial runs | no: a run ends when everybody leaves it |
| Rooms of a Sounding dive | foes for a day, for a party that comes back after a restart; votes not |
| Music: notes, the instrument in hand, the zone's beat | no: moments. (Tunes a player keeps are the character's) |
| Crumbling ledges, pots, vents, tides, platforms | no: they reset by themselves or follow the clock |
| Companions | no: part of the character's look |

With `--no-store` nothing is: a world is gone when its last player leaves.

## Who is who

- A player's machine makes one random 32-byte key on its first online join and keeps it in
  `player_key.json` (per `--profile`) next to the saves. It never leaves the machine and is never
  logged.
- From it comes a key pair for each world code (`PlayerKey::for_world`, ed25519). `Hello::who.key` is
  the public half; the server answers with `ServerMsg::Prove` and lets in as that player only who signs
  *this connection* (`ClientMsg::Proof`): every byte of the `Hello` and the `Prove`, one-time keys of
  both sides among them. After that every frame carries a tag made with keys only these two can work
  out. The handshake is specified, for whoever wants to check it, at the top of
  `crates/protocol/src/secure.rs`. So what a host learns about its visitors opens nothing anywhere
  else, not even while they are with it. The server stores only a hash of the public half.
- `Identity::binding` says by which way the player came: by address, through a tunnel that ends at
  the host with a certain key, or from the very game the server runs in, by a secret. An entrance takes only the way it is for
  ([ARCHITECTURE.md](ARCHITECTURE.md#entrances)).
- The founder is the first player with a key, except on a server for one world (`OnlyWorld`): there it is
  the host, named when the world is made, whoever comes first. A password in a `Hello` sets nothing there; the host does so
  with `ClientMsg::LockWorld`. The founder also sets how dark the world is (`Core::dusk`, [DUSK.md](DUSK.md)).
- **Server and world have keys too.** The server's comes from the secret in `server.json`; a world's is in its
  `core.json`, so it goes wherever the folder goes, also into backups. In `Welcome::proof` both sign the
  same connection. A client knows a world by that key, never by `world_id`, which every visitor knows.
- A world from before there were keys gets one on being opened, made from the server's secret and the
  world's id: an old copy put back into the same data folder gets the same again.
- Everybody else sees the `PublicId` made from the stored hash (`PartyMember::who`,
  `Welcome::who`): 64 bits, the same on every visit. `PlayerId` is still per connection.
- `Hello::who.character` is a random id made once per character and saved with it
  (`coop.id`). Goods on their way are bound to player *and* character: they end in one save.

| Case | What happens |
| --- | --- |
| The same character joins again | the older connection is closed (normally the ghost of a dropped one) |
| No key (a bot, a test, the key can't be saved) | playing works; nothing is kept for them, no custody |
| Lost or unreadable key | set aside, a new one is made, the player is told: servers take them for somebody new. What waited for the old identity stays on the server. Copying `player_key.json` back restores it |
| A character's save copied to a friend | the friend has another key: another player |
| The whole user folder copied | the same player on both machines; one at a time per character |
| A client of an older or newer version | refused before anything is read, with the message who must update |
| A world's folder renamed | its players are strangers there (their keys are made for the old code) |
| Somebody shows another player's public key | no proof, refused |
| A host passes its guest's `Hello` on to another server | refused if it changed anything; if not, the guest is there over a detour, and the host can only listen, wait or hang up |
| A server shows another world's `world_id` | another key: another world. What is under way to the real one is not sent, answered, given back or forgotten there |
| A server says that it keeps the world and proves nothing, or wrongly | the game goes on without custody (as on a server that keeps nothing), and says so once |
| A server doesn't ask who we are although we said so (somebody on the way took our key out of the `Hello`) | not joined, with a sentence that somebody may be in between |
| A host passes on a founder's `Hello` with a password typed for the host | sets nothing: only the join that founds a world gives it a password. Later its founder does so on the World page (`ClientMsg::LockWorld`) |
| A world's folder is copied and runs on two servers | both prove that they are this world, with one key. What was under way to one can be answered by the other, so something may exist twice, or be missing in one of them |
| Hosts of worlds with the same code compare notes | they see the same `PublicId` for the same player (the key is made from the code, not from the server), so they can tell that it is the same person. It opens nothing |

What a hostile server, or somebody on the way, **can** still do:

- On `ws://` whoever is on the way reads everything, the password too, and can hold back frames or end the
  connection. `wss://` is what hides it. They can't add, change or repeat anything, nor act as you.
- An address typed for the first time isn't checked against anything: a password typed with it goes to
  whoever answers there.
- In its own world a server says what it likes, and doesn't have to keep what it is given.
- Requests and deliveries saved **before there were keys** name their world only by its number. They go to the
  first server that shows this number (and for a request the same code) and proves any key, and belong to that key from
  then on. This gap closes for each world with the first visit.
- Whoever has a copy of a world's folder has its key, and can pass for it. The host of a world should give its folder
  only to who may be its host.

### Who is remembered

A world remembers 1024 players (`--max-known-players`): name, look, whom they met, their lodging. When
it is full and somebody new comes, whoever would be missed least is forgotten. A stranger can make up any
number of keys, and with each of them coins, gifts, letters and a lodging. The one thing that can't be made up in a
hurry is time, so that is what counts:

1. First go those who only looked in (all their visits within 10 minutes), then those who were here on
   one day only (all visits within 24 hours); of these the one away longest.
2. Then those who came back after a day or more, or who have something waiting from somebody who did
   (or from the world's founder): the one away longest for the time they were around, so friends of months
   go after visitors of two days.
3. Never: who is here, who has a trade open, and the founder.

Goods protect nobody's place, and need not: **forgetting somebody never touches what is theirs**.
Parcels, listings and coins stay under their id, unconfirmed deliveries and the last answers move to `Core::left`,
and when they come back they are known again and have it all, also when the world is full. What
they lose is what others see of them meanwhile; their look, name and lodging come with them again. (Nobody can
send them something while they are forgotten: that is refused, and stays with the sender.)

More than 500 new players within an hour (`--new-players-per-hour`): each further one takes the place of
one of those who only looked in. If there is none, they play without being known on this visit: nothing
is kept for them.

## Custody

The server can hold items (client-side item JSON) and coins in *places*: `Place::Player(id)`
(waiting for one player: anyone adds, only they take) and `Place::Shared(name)` (the whole
world's). Three rules make it safe:

1. **Out of the save first.** `custody::ask` moves what is given from the bag into the journal
   (`coop.custody.open`, with the keys of world and server), the game *saves*, then sends
   `ClientMsg::Store(StoreReq { id, give, op })`.
2. **Once.** The server carries out an id once and remembers the answer (`Done` / `Refused`) for
   repeats. Answers and deliveries leave only when the record they rest on is on the disk. A
   refused request's goods go back to the bag.
3. **Until it is saved.** Goods for a player come as a `ServerMsg::Delivery`. It stays on the
   server, and comes again on every join, until `ClientMsg::StoreConfirm`, sent after the
   character with the goods in it was saved. The save remembers the delivery's id, so a repeat is
   only confirmed.

Whatever a server says about these touches only the entries of the world it has proven to be
(`custody::Here`). 16 requests can be open per world, 256 in all; if a request for a parcel would
be one too many, the oldest such request to another world is dropped (it hands nothing over).

`logic/custody/tests.rs` runs two characters against the server's real record, with either
client, the server or a connection dying after every single step, in every order of messages, and
3000 random stories with several deaths each: nothing is lost, nothing doubled.

Operations (`StoreOp`): `Put`, `Take`, `Move`, `Trade` (both sides give, the server swaps), `TradeCancel`,
and the market's ([MARKET.md](MARKET.md)).

### What a client accepts

Another player's client, or a server, can say anything. A client takes only what the game can bring
about, so that nobody else can spoil a save. This is not about cheating: how somebody came by a thing
is not asked. Code: `logic/plausible.rs` (goods), `logic/inbound.rs` (everything else).

**Items and coins.** One judge, with bounds that come from the game's data, about twice what any drop,
bench, shop or console command reaches (a test makes tens of thousands of items by every road):

| | |
| --- | --- |
| Item | a definition this game has; 1 to a full stack; at most 1 KB of JSON |
| Item level, upgrades | 1 to 224 (console: 99, +10 by the forge); up to +20 |
| Affixes | on gear only, no stat twice, each from 1 to twice the best Legendary roll |
| Coins | 100,000,000 in one delivery or on one side of a trade |

- The same judge stands at the way out (market, chest, gifts, trades): what the other side would refuse
  never leaves the bag, with a sentence why. So nobody loses an item of their own to it. What comes back
  from one's own journal is not judged.
- A delivery with anything implausible in it is not taken, in no part, and **not confirmed**: it stays on
  the server. The player is told once. Everything else goes on. Such parcels aren't fetched; in the
  chest they show as "Something odd".
- What was thrown away is remembered like something saved, until the server says it has forgotten it.
- Deliveries that come together are saved together, at most four times a second.
- An absurd item that is in a save already stays there. The save loads, and what is reckoned from
  the item is bounded (`stats::STAT_LIMIT`). It just can't be passed on.

**The rest.** Every message goes through `inbound::tidy`: names, notes and titles are cut to length,
lists to 4096 entries (players: 16,384), XP of a kill to twice what the foe is worth (of a foe this
zone doesn't have: nothing), songs and feasts to twice what the best cook or singer manages. What others
only *say* we did for them ("you healed me") earns XP at a bounded rate. A trial run by another player
counts only if it took a believable time.

**Numbers with a fraction.** Places, speeds and times go straight into the engine, where one that is no
number spreads and stops the game. Each message is searched for them as a whole (`inbound/floats.rs`), so
one added later is judged too: whatever is not a number or beyond 100,000 (px, s) is put right where the
rest of its message matters (a knock becomes none, a foe that is nowhere is left out), else the message is
dropped.

**How much.** A zone settles at most 400 hits a second of one player (2000 at once), a door
answers one knock a second (20 at once), and 512 shots of one player's fly at a time. What is over that is
as if it hadn't come. Nobody plays near it; but answers go out in our name (the zone's go out in the name of who asked), and a stream of them
would make the server take *us* for the one who floods.

**Panics.** A message that still stops the game's code is skipped; if the game itself stops, the session
ends, saved, with a sentence on the menu (`nodes/game/broken.rs`).

**The connection.** A message of more than 16 MB ends it. When 256 MB wait because the game stands still,
the client stops reading until it has caught up; nothing is dropped.

What this leaves: a hostile server can still make its foes die again and again. Parcels
in a letter box that can't be right go back to whoever sent them, or away if the sender can't get them, so
they don't fill it.

### What players see

The World page (pause menu, Party window; `logic/world_page.rs`) says in words what `StoreInfo::state`
is, since when the world exists, whether it has a password, and lists `WorldPage::players`; who is
here now comes from the party. It asks (`AskWorld`) when it opens, when somebody comes or goes, and
every 10 s. On joining, only `Trouble`, `Full` and `Unreadable` are worth a line in the feed. The
password is typed after the code (`code#password`). Only the join that makes the world sets it. If its founder typed
one later and the world has none, the page offers "Set the password you typed". It is kept with it in the player's settings, as plain
text; Reconnect sends it again (`Session::world_typed`). Smoke stage: `world-page`.

### Building on it

- **Client**: `Game::store_ask(s, &[(slot, item)], coins, op)` does steps 1 and sends.
  `s.store.info.works()` says whether the world is kept right now; without it there is no
  custody. `ClientMsg::StoreLook { place, watch }` fills `s.store.shelves`. Hooks:
  `store_answered` (by operation) and `store_received` (by `tag`; runs before the save that
  confirms the delivery, so what you change on the character there is just as safe).
- **Server rules**: a new variant at the end of `StoreOp` and an arm in `Core::carry_out`
  (`store/core.rs`). It gets the goods the player gave; use `lift`, `lay` (a place), `deliver`
  (into a save). Check first, change after: an `Err` means nothing changed and the goods go
  back. State of your own is a field of `Core` with a default. `Core` is one file, so whatever
  one request changes is saved together. Add your operations to `custody/tests.rs`.
- **Zones**: `ZoneWelcome::seed` is a random number of the zone's current population (renewed by
  a rest nobody is there to see); elites and rare foes are rolled from it. What is written is
  `zone_sim::Kept`, put down when the last player leaves and once a second while somebody is there (`hub.rs`,
  `hub/live.rs`); the zone is made from it when somebody comes. Whatever else a zone has to know next time belongs into its
  foes' states or its props. (Files written up to 0.3.0 have a field `memos`, from when players' games ran the zones. It is ignored.)

## Files

```text
<data>/server.json                          this folder's id and its secret
<data>/worlds/w-<code>/core.json            players, goods, trades, password, the world's key
<data>/worlds/w-<code>/zones/z-<zone>.json  one zone
<data>/worlds/w-<code>/rooms/<player>.json  one lodging
```

- JSON: `{"format": 2, "data": {...}}` (zones and rooms: 1). Missing fields take defaults, so adding one needs no new
  format; a change of meaning does, with a step in `migrate` (`store/mod.rs`). A file of a newer format is
  left alone and its world is played but not kept.
- `server.json` and `core.json` hold private keys: on Unix only the server's user can read them (0600), where the
  file system stores modes (vfat and some network shares don't: the log says so, and the worlds are kept all the
  same). Neither key is ever sent or logged.
- One writer thread; the hub hands it a new version and goes on. Of versions of one file that
  pile up only the newest is written, at most every 50 ms. A write is: temporary file, flush to
  the disk, old version kept as `.prev` (and hourly in `.1`-`.3`), rename.
- Answers and deliveries (custody) wait in memory until the version they rest on is on the disk.
- A world is read when somebody comes and leaves memory when everyone has gone and all is written.
- If the disk refuses, the server goes on, tells the players (`StoreChanged`), takes no new
  goods, and tries again every 5 s. Requests that come meanwhile get no answer; the client asks
  again when it hears that the server saves again (and on every join, and every 20 s).
- Zones are looked at once a second and written if something but walking changed, so a crash
  costs about that much.
- Limits: 1024 known players and 500 new ones an hour ([below](#who-is-remembered)). The game's own
  levels always have a place; other zones (dives, made-up names) share 128 places and 4 MB. 1024
  props per zone. 4 MB of goods: parcels may use 3 MB of it, shared
  containers 2 MB, one container and one player 512 KB each, the rest is kept for trades. Bytes are
  counted as they may lie in the file at worst: 240 for a parcel or listing and two for each byte of its
  texts, since an item is JSON inside JSON. 32 containers of 500 parcels (100 from one player), 100 parcels per letter box
  and 20 of them from one sender, 16 items of 1 KB per parcel, 8 open trades, 16 requests per second
  and player.
- Answers are remembered for requests that come again: 256 for a character, 512 for a player, 20 000
  for a world. The longest lists give way, but the 16 newest of a character that is played stay (a client
  has no more open).
- So `core.json` has at most about 12 MB, whatever clients send (a test fills one); a group of
  friends has some 100 KB.
- A new level goes into `LEVELS` (`crates/protocol/src/lib.rs`); a test says so.
- A world the host deletes (or lets expire) takes with it what it held. If a trade there was
  settled and one side never heard, that side's client gives its goods back: they exist twice.

Hosting (where the folder is, backups, moving, deleting): [HOSTING.md](HOSTING.md#worlds-on-disk).

## Tests

- `cargo test -p coop-server`: files (torn, newer, backups, full disk, folder names from hostile codes),
  every custody rule, restarts, a copy of the disk taken in mid-game, ghosts, passwords, lodgings.
  `tests/hardening.rs`: floods, answers to somebody who doesn't read, made-up players, new worlds, silence, no file descriptors, a stop in
  the middle of handshakes. `tests/zones.rs`: zones left in a fight, after a restart, and worlds as the
  released 0.2.0 and 0.3.0 wrote them (`tests/fixtures/worlds/`): players, goods, lodgings, zones.
- `cargo test -p coop-client custody`: either side killed after every step (above); impostors of a world.
- `cargo test -p coop-protocol secure`: the handshake, with a test vector worked out by another
  implementation (`tools/handshake_vector.py`).
- `cargo test -p coop-client --test handshake`: the game's network client, a real server, and a hostile host
  between them. `--test versions`: older and newer builds. `--test old_worlds`: worlds, characters and
  a key as v23 and v24 wrote them (`tests/fixtures/worlds/`, and characters as 0.2.0 and 0.3.0 saved them
  (`tests/fixtures/characters/`).
- Smoke: `kept-world`, `kept-boss`, `kept-off`, `kept-full-disk`, `old-client`, `trade-server`, `lodge-away`, `world-page`.
