# Kept worlds

A server keeps its worlds: who has been there, what every zone looked like, rooms, and goods it
holds for somebody. All of it survives restarts and an empty world. Fights are still simulated by
the players' own machines, and a character, its quests and progress stay in the player's own save,
so it can go to any server or play alone.

Code: `crates/protocol/src/store.rs` (messages), `crates/server/src/store/` (`mod.rs` files and
writer, `disk.rs` one safe file, `core.rs` players and goods, `password.rs`), `hub.rs` (glue);
client `logic/custody.rs`, `logic/identity.rs`, `nodes/game/custody.rs`.

## Who is who

- A player's machine makes one random 32-byte key on its first online join and keeps it in
  `player_key.json` (per `--profile`) next to the saves. It is never logged.
- `Hello::who.key` carries `PlayerKey::for_world(code)`, a hash of the key and the world's code.
  So a host learns nothing that opens another world. The server stores only a hash of that.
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

## Custody

The server can hold items (client-side item JSON) and coins in *places*: `Place::Player(id)`
(waiting for one player: anyone adds, only they take) and `Place::Shared(name)` (the whole
world's). Three rules make it safe:

1. **Out of the save first.** `custody::ask` moves what is given from the bag into the journal
   (`coop.custody.open`), the game *saves*, then sends `ClientMsg::Store(StoreReq { id, give, op })`.
2. **Once.** The server carries out an id once and remembers the answer (`Done` / `Refused`) for
   repeats. Answers and deliveries leave only when the record they rest on is on the disk. A
   refused request's goods go back to the bag.
3. **Until it is saved.** Goods for a player come as a `ServerMsg::Delivery`. It stays on the
   server, and comes again on every join, until `ClientMsg::StoreConfirm`, sent after the
   character with the goods in it was saved. The save remembers the delivery's id, so a repeat is
   only confirmed.

`logic/custody/tests.rs` runs two characters against the server's real record, with either
client, the server or a connection dying after every single step, in every order of messages, and
3000 random stories with several deaths each: nothing is lost, nothing doubled.

Operations (`StoreOp`): `Put`, `Take`, `Move`, `Trade` (both sides give, the server swaps), `TradeCancel`.

### What players see

The World page (pause menu, Party window; `logic/world_page.rs`) says in words what `StoreInfo::state`
is, since when the world exists, whether it has a password, and lists `WorldPage::players`; who is
here now comes from the party. It asks (`AskWorld`) when it opens, when somebody comes or goes, and
every 10 s. On joining, only `Trouble`, `Full` and `Unreadable` are worth a line in the feed. The
password is typed after the code (`code#password`) and kept with it in the player's settings, as plain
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
  a rest nobody is there to see); roll elites and rare foes from it. The zone's authority keeps
  anything else with `ClientMsg::ZoneMemo { key, value, until_rest }`; it comes back in
  `ZoneWelcome::memos` and is relayed to the zone.
