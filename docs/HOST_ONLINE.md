# Hosting from inside the game (plan)

**Status: a plan. Nothing of this is built yet.** Checked against main `fa8b2b0` (protocol v23) and
Lilypad v0.1.2 (see the end). When it is built, this file is rewritten to say what is.

A player chooses *Host online* and gets a short code. Friends type the code and are in: no server to set
up, no router settings. The game starts our own server (`coop-server`) inside the client's process, on a
port only this computer can reach, and the library [Lilypad](https://github.com/PNRxA/lilypad) carries the
friends' connections to it, directly or through a small relay server.

- What stays: solo, joining by address, LAN play, dedicated servers. Without a configured Lilypad server
  the two new ways are not shown and everything else is as before.
- Who may play: whoever has the code, while the game is hosted. A new code every time.
- What it is not: protection from cheats. A friend's machine still simulates foes and is trusted with its
  own character ([ARCHITECTURE.md](ARCHITECTURE.md)).

## How the pieces fit

```text
 host's process                                             guest's process
 game ── ws ──> own door  127.0.0.1:a ┐                     game ── ws ──> 127.0.0.1:c (Lilypad)
                                      ├ coop-server                                  │
 Lilypad ─────> guest door 127.0.0.1:b┘  one world, one folder                       │
    └───────────────── encrypted, direct or relayed ─────────────────────────────────┘
```

**Two doors, one hub.** The host's own client uses one listener, Lilypad the other. The server uses the
address for nothing but its log today, so one listener would work. We still take two, because the guest door
gets rules of its own: the session's code in the login proof, limits per guest, no `/health`.

**One hosted world, one folder**: `user://hosted_worlds[_<profile>]/<n>/`, an ordinary data folder
([WORLD_STORE.md](WORLD_STORE.md#files)). Never the default folder of `coop-server`: there a guest could walk
into every other world of the host. The first version has one world per profile (`1`); the number leaves room.

### Changes to the server

"Needed" means that hosting for others is not safe or not correct without it.

| | Change | Why |
| --- | --- | --- |
| needed | `serve_*` takes several listeners ("doors"), each with its own rules | above |
| needed | **Only one world**: any other code gets one and the same refusal, and nothing is made | today a guest may enter every world of the folder that has no password, and make new ones (1000 in about a second, tested), after which the host's own is not kept |
| needed | **The owner is named**: the host's key hash makes them the founder | today the first player *with a key* founds a world and may set its password for good. The host also goes in before the code exists |
| needed | **The proof says where it is for** (below) | today a hostile host can sign in elsewhere as its guest |
| needed | A pause after a failed `accept`; at most 64 connections, 4 per guest | out of file descriptors the loop spins a core and floods the log; here those descriptors are the game's own, its saves included |
| needed | Shutdown also reaches connections that are still shaking hands | one silent connection holds it up for the full 5 s |
| needed | Limits per connection on rate and size of events | one guest can push others over the 8 MiB backlog, which disconnects them |
| needed | "Folder in use" as an error of its own | to say it in words |
| needed | Remove a player (called in process, never by a message from the net): closes the connection, refuses that key until hosting ends | the tunnel is the library's part (0.1.1), the player is ours |
| soon | Answers per player capped in bytes, goods counted as they lie in the JSON; a letter to oneself protects no place among the known players | one guest with made-up keys can fill the 256 places for good |
| soon | Silent connections are dropped | a ghost can stay the authority of a zone, whose foes then stand still |
| soon | `clap` and `tracing-subscriber` behind a feature | only the binary needs them |

### The login proof

Today `Proof` signs the server's number and the world code. Neither says *which* server asks. A hostile host
A can ask host B for a number, pass it to a player who is just joining A, and enter B's world as that player,
if both worlds have the same code (`public` is one such code on every server). Tested against the present
server. The guide of Lilypad suggests one fixed world code for all hosts; with our keys, which are made per
world code, that would open this to every pair of hosts.

1. **What the player is connected to is signed too** (the *channel binding* in `Hello`, prepared with v26): the tunnel's host key, 32 bytes, which TLS has proven to the guest (`Joining::host_id()`). The guest door
   accepts only the `Hosting::host_id()` of the moment, asked anew for every connection (a new one after every `lily.host`, the same after `new_code()`), and nobody while there is none. A's guests then sign for A only, those inside reconnect after a new code, and not
   even whoever runs the Lilypad server can stand in between. The normal door takes connections without a binding only. No `host_id` for a game joined by code: do not say `Hello` at all.

   Compared with the scheme in Lilypad's guide (section 6: the player signs purpose, protocol, challenge, save id and host key), ours signs the same things and more: the whole `Hello` as sent, with the character and the password, and one-time keys of both sides, from
   which every later message gets a check code. The server and the world sign as well, which the guide has as an extra. So ours stays. Their required tests 5 to 8 are taken over.
2. **Each hosted world has a random code of its own** (`h-` and 20 characters), which no player sees or types.
   Before `Hello` the client asks for it (`WhichWorld`); a dedicated server with many worlds answers "name one"
   and the client then shows the world code field. So different hosts see different keys of the same player, as
   [WORLD_STORE.md](WORLD_STORE.md#who-is-who) promises, and shops and bounties differ from world to world.
3. The server signs as well, with a key kept in its folder, and the client remembers which key belongs to a
   `world_id`. Today a client believes the `world_id` a server claims, so a hostile host that knows the id of another
   world can answer the open requests meant for that one (goods lost or doubled, tested).

This changes messages, so `PROTOCOL_VERSION` rises once. `PlayerKey::for_world` stays as it is.

## Screens

All from the kit ([UI.md](UI.md)): no new style, `RowButton` / `Button` / `LineEdit` / `PanelContainer`, words as well as
colours, every step with keyboard, mouse and pad. Sizes are from mocks run in the game at 100 %, 150 %, and 150 % with
larger text and high contrast: no layout issues. (Front end panels do not grow with the UI scale today, only with
larger text; UI.md says otherwise.)

**A. Play menu** (300 wide; about 312x161, 312x180 with larger text) becomes a chooser. The address form moves to a page of its own.

```text
 Play as Ada (Combat 12)
 [ Solo ]                         <- focus, as today
 With friends
 [ Host online ]
 Your computer runs the world. Friends join with a code.
 [ Join with code ]
 [ Join by server address ]       -> today's form, unchanged but for one name
 [ Back ]
```

Without an address of a Lilypad server the two buttons and the line between them are not there.
Today's button *Host new world* hosts nothing, it makes up a world code on the typed
server; it becomes *New world here*.

**B. Join with code** (about 312x122): the field (`types_at_once`; on a pad the on-screen keyboard of the accessibility
work), *Paste*, *Join*, *Back*. The last code is not kept: it is worthless tomorrow. Something with `.` or `:` in it
gets "That is a server address" and a button that opens the address page with it.

| State | Shown | Then |
| --- | --- | --- |
| typing | "Codes look like 7K3M-QX9D" | a wrong length or letter is said without asking anyone |
| finding | the waiting dialog of today: "Looking for 7K3M-QX9D...", seconds, Cancel | up to about 25 s, then today's 10 s for the welcome |
| welcomed | the game | session target = code |
| failed | page B, the sentence on top, the code still there and focused | |
| asked for a world | page B with the world code field (`code#password` as today) | only for dedicated servers with many worlds; a hosted world needs the code alone |

**C. Host online.** The waiting dialog: "Opening your world..." (folder, server, join own world: well under a second), then
the game starts. Going online happens in play and never holds up the host.

**D. Hosting window**, in play (240 wide; 252x201 with seven guests, before the switch below them was added), from a last row in the Party window ("Friends join with
7K3M-QX9D"). Not in the pause menu: online it has room for two more rows, and the accessibility work takes them.

```text
 Hosting online
      7K3M-QX9D            16 px
 [ Copy code ]
 Bryn     direct   23 ms   [Remove]
 Cass     relayed  61 ms   [Remove]
 [ ] Close to new guests
 [ Stop hosting ]  [ Close ]
```

| Lilypad says | Window | Feed, once |
| --- | --- | --- |
| `Starting` | "Going online..." | |
| `Online` | the code | "Friends can join with 7K3M-QX9D" |
| `Retrying` | the code, greyed, with the reason and "Trying again... Friends who are in play on." | "New friends can't join at the moment" |
| `Failed` | the reason, *Try again* | the same reason |

*Copy code* says "Code copied to the clipboard." *Stop hosting* asks first and says who is still in.

**Removing a guest.** *Remove* on a row (left / right moves from a name to it, on a pad too) opens a question with the focus on *Cancel*:

| Choice | What happens |
| --- | --- |
| *Remove and change the code* | `new_code()`, then `kick(id)`, in this order: nobody comes in with the old code from that moment. Those inside play on. "Bryn was removed. The code is new: tell the others." |
| *Remove* | `kick(id)` alone. "They can come back with the code." |
| *Cancel* | |

- Before the tunnel is cut our server closes the player's connection with a reason of its own, and refuses their key until hosting ends. That is only a courtesy lock: anybody can make a new key. The new
  code is what keeps somebody out.
- The Lilypad server has to be 0.1.1 or later for a new code; **the owner's is 0.1.0 now**. On `ServerTooOld` the code stays: the guest is removed, and the window says "The online server can't give out a new code
  yet. Close your world to new guests, or Bryn can come back." with *Close to new guests*. The same if the server is away or refuses (20 codes at once, then one in 10 s): "waiting for a new code", the old one is void all the same.
- **Close to new guests** (`set_open(false)`) is also a switch of its own in window D. The code is then greyed with "Nobody new comes in". Who loses the connection meanwhile can't come back; the window says so.
- The removed player reads "Ada has removed you from this world. You play on alone.", without *Join again*. Somebody at a closed door reads "Ada's world is not letting anybody new in at the moment."
- What they had put into the chest or the market stays, as with anybody who leaves; goods waiting for them stay theirs.
- A tunnel without a player for 15 s has a row too ("Somebody without a name", *Remove*), so a place that is held without playing can be seen and freed.
- Player and tunnel are matched when the guest door accepts (`PeerTable::get(addr)`), and kept with the player: the ids are new at every join, so they are no list of banned people.

"NAME joined your world" is new for every zone (today only those in the same zone hear of it). For streamers: *Hide code*
shows `****-****` in window, row and feed; copying still works.

**E. Guest in play**: the HUD line says "In Ada's world" with "relayed" if so. No address anywhere.

### When something goes wrong

| What | Player reads / game does |
| --- | --- |
| Code unknown, wrong game, full, closed, removed, too many tries, host does not answer | Lilypad's own sentences; "full" means the host's limit |
| Other version | Our own words with our numbers (as `version_refusal`), not the text that came over the wire |
| Lilypad server away, joining | "The online server can't be reached..." and *Join by server address* stays |
| ... hosting | The game runs; window D is retrying |
| ... during a game | Direct friends play on. Relayed ones freeze; Lilypad gives up after 30 s (measured) |
| Host silent for 3 s | "No answer from Ada's computer..." over the HUD, until it speaks or the tunnel ends |
| Host stops or quits | "Ada has closed the world. You play on alone." No Reconnect to a game that is over: *Join again* with the same code |
| Host's program dies | The same after up to 30 s |
| Folder in use (second game of the same profile) | "This world is already open in another window." |
| Folder cannot be written | "Your world can't be saved: ..." and the choice to host without keeping it, or go back |
| The server thread ends by itself | The host plays on alone, is told, *Try again* in window D |
| Goods waiting in a world whose host is away | The market and custody texts say "waits in Ada's world until it is open again" |

## Start and stop

The server lives in `host.rs` beside `net.rs`: one thread with a tokio runtime of its own. It never touches Godot.

**Start**: open the folder → bind both doors on `127.0.0.1:0` → serve → the host's client joins by the own door → after its `Welcome`
`lily.host(guest door)`. One `Lilypad` value per program, made when first needed, with the game name `coop-action-rpg` (never to be changed) and `PROTOCOL_VERSION`.

**Stop hosting** (the host plays on alone in the same zone, as after a lost connection), **return to title**: save the character → drop the
client's connection → stop the server (guests get its goodbye, worlds are written) → drop `hosting`. On a closing thread, never in a frame;
hosting again waits for it.

**Quit**, in `Game::exit_tree` after the saves of today: the same, waiting at most 2 s for the server, then `shut_down(500 ms)`. This also ends a race we
have today: nobody waits for the client's own goodbye. After `shut_down` a `Lilypad` is used up: make a new one.

**Crash, kill, power cut**: the folder's lock is the system's and goes with the process. Items are safe, the last second or two of a fight is not. Guests notice after
up to 30 s.

**Threads**: ours one, Lilypad two, more only for a moment. The extension must not be unloaded while they run: the program would crash on quitting.
`shut_down` does not promise that they are gone: while the Lilypad server hangs they can outlive it by some 3 s (0.1.2). So as soon as a `Lilypad` is made the library is kept loaded until the process ends (`dlopen` with
`RTLD_NODELETE`, `GetModuleHandleEx` with `PIN` on Windows; one small `unsafe` function), rather than making the player wait. Hot reload while hosting is refused in the developer notes.

## Characters and worlds

- Characters stay in each player's own save, so host and guests keep level, bag, quests and map wherever they play.
- A hosted world is not the solo world. Solo has no server: dead foes and levers last for the session. A hosted world remembers them, and has market, friends'
  chest and visits. A character walks between both.
- The host may play alone in the hosted world. The menu is not paused there, unlike solo.
- **Same world tomorrow**: yes, the folder is kept, friends are recognised, only the code is new.
- **What rests with the host**: chest, market goods, coins from sales, letters, parcels under way. None of it is lost when the host quits, but nobody can fetch it until
  that host hosts again; if the host deletes the folder, it is gone. The chest and the market say so once per hosted world.
- **What a host can see and change**: everything in the folder, it is plain JSON: names, looks, when somebody was there, all goods. Not the players' keys or other worlds.
- The world can move to a dedicated server: copy its `w-h-...` folder ([HOSTING.md](HOSTING.md#worlds-on-disk)).
- Later: *Host online* in the solo pause menu. The dev command `serve` shows that it works, but dead foes, a running dive or trial are lost on the way.

## Settings

| | |
| --- | --- |
| The Lilypad server's address | [below](#the-address-of-the-lilypad-server) |
| Settings → Gameplay → *Hide my IP address* | Off. Lilypad's "relay only", for hosting and joining. "Slower. Otherwise the friends you play with can see your internet address and the addresses in your home network." It stands in Help too, and is shown with the choice before somebody hosts or joins by code for the first time |
| Friends at most | 7 at first; the player can set more, in window D when nobody is in. **Our server counts the seats**, by player key, and says "Ada's world is full." `max_guests` is 4 higher: a friend whose game crashed still has a dead tunnel for some 30 s, and must get back into a full party. The same character joining again closes its older connection, as today |
| `play.address` | Never a `127.0.0.1` tunnel. The session gets a *target* (own world / address / code) in place of a URL, and every text, log and Reconnect goes by that |
| Dedicated server | `--lilypad-server` / `LILYPAD_SERVER`, `--lilypad-identity` / `LILYPAD_IDENTITY` (default `lilypad.key` in the data folder, so the code stays). Off without an address. It opens a guest door beside the normal port, does not wait for it, and prints the code |

### The address of the Lilypad server

`logic/online.rs` takes the first of these that is not empty:

1. `LILYPAD_SERVER` in the environment at run time,
2. the player's own (Settings → Gameplay → *Online server*, empty by default; the built-in address is not shown there),
3. what the build was given: `option_env!("LILYPAD_SERVER")`. The step of `build.yml` that compiles the client library sets it, for every platform:
   the repository variable of that name, else the owner's address written there (`${{ vars.LILYPAD_SERVER || '...' }}`). That line comes with the feature, not before.

- **None of them: *Host online* and *Join with code* are not there**, neither in the menu nor in the Party window. Everything else is as before.
- `off` at 1 or 2 means none, whatever comes after it.
- What is found but makes no sense is not skipped for the next one: hosting and joining say "The online server address in the settings is not valid."
- **The real address stands in that one line of the workflow and nowhere else**: not in code, docs, tests or examples. So builds of the workflow have hosting, and builds made at home do not, unless
  the variable is set. Changing it reaches players with the next release only, so the server's name
  has to stay, and its key has to be backed up (`server.key`): with a new key every game out there is cut off until it is updated.
- **No test and no CI job uses the real server.** The step that compiles for packaging sets the variable; jobs that run tests build their own client without it. One stage does run a client that has it: `export`, on the packaged
  Linux build. Hence `off`: `scripts/smoke.sh` sets `LILYPAD_SERVER=off` for every stage and the
  hosting stages set that of the server they start themselves on 127.0.0.1. Rust tests start one in the process. A test fails if anything but a loopback address is configured in a test run.

**Is it the right server?** The address is `HOST:PORT/KEY`. The part after the slash is the server's public key (Ed25519, 52 letters and digits), not a secret. The connection is TLS, and the library only goes on if the
other side proves in the handshake that it has the private half; the certificate's name and date do not count. So neither a wrong DNS answer nor somebody in the same Wi-Fi can pose as the server. If the key does not fit, nothing is
sent, nothing is tried again, and the player reads "The online server is not the one this game expects. Update the game or check the server address." Without a key in the address the usual web certificates are checked instead; the
workflow fails if the address has no key. The key says that it is *the owner's* server, not that the server may be trusted with everything (next section).

**If it is down**: the game starts and plays as always, for it is only asked when somebody hosts or joins. *Join with code*: after at most 8 s "The online server can't be reached. Check your internet connection and
try again.", the code still in the field. *Host online*: the host is in their world at once, window D says the same and "Trying again...", and the code appears when the server is back. In a running game direct friends notice nothing,
relayed ones are lost after 30 s, and nobody new gets in; when it is back the old code works again. Joining by address does not need it.

## What others learn, and what they can do

| Who | |
| --- | --- |
| **Friends in the game** | Host and guest learn each other's internet address and **those of all network connections of the computer** (home network, VPN), however the game travels; the host's go to anybody who has had the code, from the moment they knock. Guests do not learn each other's. *Hide my IP address* keeps back one's own. Name, look, level as in every world |
| **The Lilypad server** | Both internet addresses, the game's name and version, codes, who plays with whom, when and how much. Passing on, it sees no content. But whoever *runs* it could pose as host to the guest and as guest to the host, and then read and change everything, passwords included: the code is all the library checks, and the server knows it. With the host key in our login (above) that ends for everybody who joins with a player key |
| **The router** | Is asked for a port by UPnP / NAT-PMP |
| **A stranger** | Codes have 40 bits and come from a keyed hash; tries are limited per address and in all. Finding any one of 100 open games takes years |
| **A hostile guest** | Reaches the guest door only. Can take every free place (one computer can be many guests, tested), spoil the world's chest, levers and foes, and be removed, for good with a new code. Any header they send (`X-Forwarded-For`) is worth nothing: our server reads none, and must never do so on this door. Limits above |
| **A hostile host** | Runs the server, so whatever a server can do. Hence on the client: messages at most 1 MB (today 64 MB), items checked on arrival (affixes, values, level: today absurd ones are saved), at most 16 open requests *per world* rather than in all, and developer commands of others are off in hosted games unless the host allows them |

## Tests

- **Rust, with a real Lilypad server in the process** (`lilypad-server` as a dev-dependency): a guest through `lily.host` and `lily.join` is no founder, sets no password, enters no other
  world, makes none, has the guest door's limits, also when they come while the host is away; the host has none of these limits; a stranger on the guest door is refused.
  A guest that never reads the answer to its hello frees its place again (the fault of Lilypad 0.1.0).
  A signature for another host's key, and one without a binding, are refused at the guest door; after a new code somebody inside can still reconnect. `X-Forwarded-For: 127.0.0.1` changes nothing.
  Somebody in between (three `Lilypad`s: host, one who joins and hosts it on, guest) gets nothing, and no new player either; after stopping and hosting again a guest with the new code is recognised. A silent connection does not hold up a stop. The tunnel's address is never saved nor logged.
- **Unit**: address lookup (order, empty, `off`, nonsense), code or address, target → texts and Reconnect, states → words.
- **Smoke** (two clients, `examples/lily_server.rs` on 127.0.0.1): `host-online` (code, join, fight together, both leave, same world again with a new code), `join-code-fails` (wrong code, full, other version,
  no server), `remove-guest` (told why, place free again, chest untouched, key refused, new code works and the old one does not, the others play on; the same with a server that says it is 0.1.0), `host-quits` (clean and killed: the guest plays on, its open request survives), `relayed`, `lily-away` (server gone in mid-game and back), `lily-hangs` (a server that takes connections and never answers, then quit: no crash, no wait), `full-party` (a guest is killed in a full party and gets back in at once), `online-unset` (no trace of it in the menus, `join-fails` still passes).
- **Tour**: the new pages in every state, `ui-audit` in its six runs. `join_fails.txt` and `join_mute.txt` walk today's play menu and change with it.
- By hand: two homes with different routers, one phone network; Windows firewall; a real pad.

## Order of work

1. Server: doors, one world, owner, limits, stop; the proof and `WhichWorld` (one protocol version, after those of magic and rare spawns).
2. Client: session target, `host.rs`, quitting; checks on what a host sends.
3. Lilypad: dependency at a fixed revision, licence texts, address lookup, build variable.
4. Screens A to E, tour, smoke.
5. Dedicated server options. Docs: PLAYING, HOSTING, WORLD_STORE, ARCHITECTURE, UI, SETTINGS, DEVELOPMENT, README, `scripts/dist-readme.txt`.

It builds on the accessibility branch, which rewrites the same screens and brings the on-screen keyboard.

## The library

Reviewed at 0.1.0 (`ad128bf`), the difference to 0.1.1 read and tested, that to 0.1.2 read. **Depend on `rev = "c54c97eb2f4d8631217654a51427ade7920b8751"` (v0.1.2) or later, never on 0.1.0**: there a guest that did not read the answer to its hello kept its
place until hosting ended (reproduced; with 0.1.1 the place is free after 10 s). Builds were measured with 0.1.0, whose dependencies are the same.

| | |
| --- | --- |
| Linux | Builds with Rust 1.97, type-checks with 1.94; all 43 tests of 0.1.1 pass. A test inside our client went host → code → join → WebSocket |
| Windows | Our client with server and library builds and links (GNU). MSVC: Rust code checked only |
| macOS | Rust code checked only: the library for both processors, our client for Intel. Its CI has macOS too; 0.1.1 was released without waiting for that run. The least macOS becomes 11.0 for Intel too (10.12 today): in the export preset and as `MACOSX_DEPLOYMENT_TARGET` for cargo in `build.yml` |
| Not run | Anything on Windows or macOS, or inside Godot. A trial run of `build.yml` comes first in step 3 |
| Size | Client library on Linux 20.5 → 34.5 MB, zipped 7.6 → 13.0 MB (of which our server 0.6). Dedicated server 4.2 → 19.5 MB, zipped 1.8 → 7.8: there behind a cargo feature |
| Crates | 92 → 285 on Linux. No version of ours changes. `ring` stays the only crypto. About 60 % more compile time |
| Licences | The library MIT. New ones permissive (MIT, Apache, Unicode, BSD, Zlib). Many want their notice shipped, some that we have today as well, and the game ships none: `THIRD_PARTY.txt` in the packages |
| Known holes | None (`cargo audit`); one more unmaintained crate (chrono) |
| Running | 2 threads and a few that come and go, some 25 MB in a debug build, next to no CPU when idle. 80 rounds of hosting and joining leave no memory or socket behind; the threads are gone 32 ms after dropping it |
| Quitting | `shut_down` tells guests in 30 ms. Without it they wait 32 s |
| Slow lines | Up to 9 MB lie in the tunnel before our server notices a slow reader, so "newest state wins" works less well than on a plain connection. To be measured with a slow relay |

**To try by hand before a release**: whether Windows' firewall asks something when hosting or joining, and whether macOS asks about the local network (the library looks for the router with UPnP).

What we had asked for is in 0.1.2: the host's key on both sides, `set_port_mapping(false)` for UPnP alone, and `Failed` / `Ended` at once after `shut_down`.
