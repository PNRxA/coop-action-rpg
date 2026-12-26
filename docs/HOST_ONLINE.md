# Hosting from inside the game

A player chooses *Host online* and gets a short code. Friends type the code and are in: no server to set
up, no router settings. The game runs our own server (`coop-server`, as a library) inside the client's process, on
ports only this computer can reach, and the library [Lilypad](https://github.com/PNRxA/lilypad) carries the
friends' connections to it, directly or through a small online server.

- What stays as it was: solo, joining by address, LAN play, dedicated servers. Without a configured online
  server the two new ways are not shown.
- Who may play: whoever has the code, while the game is hosted. A new code every time.
- What it is not: protection from cheats. A friend's machine is trusted with its
  own character ([ARCHITECTURE.md](ARCHITECTURE.md)).

What players read about it: [PLAYING.md](PLAYING.md#play-with-friends). In texts for players the Lilypad server is
"the online server".

## How the pieces fit

```text
 host's process                                             guest's process
 game ── ws ──> own door  127.0.0.1:a ┐                     game ── ws ──> 127.0.0.1:c (Lilypad)
                                      ├ coop-server                                  │
 Lilypad ─────> guest door 127.0.0.1:b┘  one world, one folder                       │
    └───────────────── encrypted, direct or relayed ─────────────────────────────────┘
```

| Code | |
| --- | --- |
| `crates/server/src/lib.rs`, `guests.rs` | `serve_entrances`: several doors on one hub, only one world, seats, removal, all of it steered in process (`Control`), never by a message from the net |
| `crates/client/src/host.rs` | Our server on a thread of its own: start, stop, the world's folder |
| `crates/client/src/tunnel.rs` | The only file that names Lilypad |
| `crates/client/src/hosting.rs` | What has to happen in a certain order: a new code, removing somebody, stopping, quitting. Without Godot, so the tests go through the same functions as the game |
| `logic/online.rs` | Address, codes, targets, states and failures, and what they read like |
| `logic/online_page.rs` | The words of the screens |
| `nodes/game/online.rs` | Keeps server and tunnels for the running game and ends them in the right order |
| `nodes/game/joining.rs` | The way into a world: tunnel, `WhichWorld`, `Hello`, `Welcome` |
| `nodes/game/play_menu.rs` | The play menu: the chooser and a page behind each way |
| `nodes/game/host_window.rs` | The host's window; news of friends |

**Two doors, one hub.** The host's own client uses one listener, Lilypad the other. The guest door
has rules of its own: the session's key in the login proof, limits per guest (4 connections, 64 in all), no `/health`.

**The own door is for this very game.** Any program on the computer can find its port, so it takes nobody who doesn't name a secret of 32 random
bytes, made at every start and handed over in the process (`Hosted::own_way`, `Binding::OWN_GAME`; it is never shown, saved or logged). Without a player key
nobody gets in either, and it tells nobody the world's code. It has 8 places, and nobody is dropped for being silent: on Windows the clock
goes on while the computer sleeps. The developers' `bots` get the secret in an environment variable (`COOP_OWN_DOOR`), never on their command line.

**The host's computer runs every zone somebody is in** ([SIMULATION.md](SIMULATION.md)), on up to four threads of the server's own: not on
the game's, so nobody else's fight waits while the host's window is dragged, minimised or loading. That costs it little: under 1% of a core for a zone with
one or two in it, 2% for one with eight. `Serving::content` gives the server the levels and numbers the host plays with (`None`: those compiled in),
`Serving::hooks` the test options from the game's command line (`Hooks::parse`).

**Developer tools** are off for everybody, the host too, until the game says otherwise: `Control::set_dev_tools(DevTools::Off | HostOnly | Everyone)`,
at any time and from any thread. The host is whoever came by the own door (so the developers' `bots` count as the host). Whom a change concerns is told at once
(`Welcome::dev`, `ServerMsg::DevTools`); the server refuses commands for a zone from everybody else, and tells everybody who uses the tools
(`ServerMsg::DevUsed`, once in five minutes for each). It remembers nothing of this: the game does, with the world (`dev_tools` in `hosted.json`; the page to start hosting shows it and can change it before anybody
is in). The world begins with *Off*. `--host-dev=off|host|everyone` sets it for tests.

**No door is for web pages.** A page in any browser may connect to ports of its own computer: to both doors at the host's, and at a guest's to the
port their tunnel begins at. A browser always sends the header `Origin` with that, and our game never does. So both doors, and the one for codes of a dedicated
server, refuse every request that has one (403) before a word is said (`Entrance::web`). Ordinary servers don't care, as ever.

**One hosted world, one folder**: `user://hosted_worlds[_<profile>]/1/`, an ordinary data folder
([WORLD_STORE.md](WORLD_STORE.md#files)). Never the default folder of `coop-server`: there a guest could walk
into every other world of the host. The number leaves room for more worlds.

**The host's key makes them the founder**, also if a guest were first. Any other world's code gets one and the same
refusal, and nothing is made.

## The login

1. **What the player is connected to is signed**: the binding is the tunnel's host key, 32 bytes, which TLS has proven to the guest (`Joining::host_id()`; `Binding::TUNNEL_HOST_KEY`). The guest door
   accepts only the `Hosting::host_id()` of the moment, asked anew for every connection (a new one after every `lily.host`, the same after `new_code()`), and nobody while there is none. A dishonest host's guests then sign for that host only, those inside
   reconnect after a new code, and not even whoever runs the Lilypad server can stand in between. The own door wants its secret, and a server's normal port takes connections without a binding only. No `host_id` for a game joined by code: do not say `Hello` at all.

   Compared with the scheme in Lilypad's guide (section 6: the player signs purpose, protocol, challenge, save id and host key), ours signs the same things and more: the whole `Hello` as sent, with the character and the password, and one-time keys of both sides, from
   which every later message gets a check code. The server and the world sign as well, which the guide has as an extra. So ours stays. Their required tests 5 to 8 are taken over.
2. **Each hosted world has a random code of its own** (`h-` and 20 characters), which no player sees or types.
   Before `Hello` the client asks for it (`WhichWorld`, a new message); a dedicated server with many worlds answers "name one"
   and the client then shows the world code field. So different hosts see different keys of the same player, and shops and bounties differ from world to world.

## Screens

All from the kit ([UI.md](UI.md)). Every page and state is a step of the UI tour with made-up data (`front_play_online`,
`front_host*`, `front_code*`, `front_connecting_hidden`, `map_party_hosting`, `host_*`, `hud_friends_world`, `hud_host_silent`,
`settings_friends`, `pause_help_friends`).

**Play menu**: a chooser, with *Host online*, *Join with code* and *Join by server address* under *With friends*. The first two are
only there if `online_address().offered()`. The form with server and world code is a page of its own. What fails comes back to
the page one set out from (`fe.way`), with the reason on top, what was typed as it was, and *Play solo instead*.

**Host online**: a page with *Start hosting* and the box below; the world opens from there.

**Hide my IP address (slower)** is a box on that page, and another one on the page to type a code: two choices, each kept by itself (`online.hide_hosting`,
`online.hide_joining`), both off at first. So it can be made anew for each game, and hiding as a guest does not change how one hosts. Under it stands who can
see whose address as it is ticked now. There is no page before the first time and nothing in the settings: the box is where it counts, and says all there is
to know. Whoever had the older single setting on (`hide_address`) hides in both ways (`prefs::online_section`).

- A game keeps the choice it was begun with (`Trip::hide`, `Hosting::hide`): also for *Join again*, *Reconnect*, *Host again*, *Try again* and more friends than the code was made for.
- **A host who hides covers everyone** (since Lilypad 0.1.5): "Your friends' addresses are hidden too." The guests' games hear of it from the online server
  before they connect to anything, and go over it whatever they chose (`Joining::host_hides`). The wait shows the box ticked and locked then, with "This host
  hides everyone's IP address."; the feed says it once more on coming in, and after a failed try the page is so for that code. It can't be known before *Join*
  is pressed: the library only asks when it sets out. The guest's own choice stays as it was (`FrontState::code_hides`, `Trip::hide`).
- A guest who hides hides their own address only, and still learns the host's.
- An online server older than 0.1.5 could not tell the guests, so a host who hides gets no code there: the window says why, and that hosting without hiding works.

**Join with code**: a wrong length or letter is said without asking anybody. Something with `.`, `:` or `/` is "a server address",
and a button takes it to the other page. The code is not kept. A password typed for one world is not sent to another one that a code leads to (`password_for`), and what a failed try left in the
world field is not sent to another code (`world_with_code`). The field for a world's code is only there when a server with many
worlds has asked for one, or for a password (`code#password` as everywhere). The search takes up to about 25 s, then the usual 10 s for the welcome.

**The host's world could not be opened**: why, *Try again*, and if the folder takes no files *Host without keeping it*.

**The host's window**, from the last row of the Party window (closing it leads back there): the code at 16 px, *Copy code*,
*Hide code* (`****-****` in window, row and feed, for streams; copying gives it all the same; also in the settings, to be set before the first code is there), *New code* with its question, who is in with way and ping, *Remove*,
*Close to new guests*, *Friends at most* while nobody is in, *Stop hosting* with its question. *Developer tools: Off / Only me /
Everyone* goes on to the next at each press, and counts at once; F1 while they are off leads the host here. Going online never holds up the host. The row of the Party window says how it stands while that is open.

| Lilypad says | Window | Feed, once |
| --- | --- | --- |
| `Starting` | "Going online..." | |
| `Online` | the code | "Friends can join with 7K3M-QX9D" |
| `Retrying` | the code, greyed, with the reason and "Trying again... Friends who are in play on." | "New friends can't join at the moment" |
| ... `ServerCannotHide` | "The online server needs an update before it can hide everyone's IP address, so nobody new can join. Trying again... To host now, return to the title and untick "Hide my IP address" before you host again." | "Friends can't join: the online server can't hide everyone's IP address yet" |
| `Failed` | the reason, *Try again* | the same reason |

**New code** asks first ("Those who are in stay. The old code lets nobody in any more."), then `hosting::new_code`: `new_code()`, and every tunnel without a player
at that moment is cut, since it was made with the old one. Without a new one (`ServerTooOld`) the note says that the old one goes on, and the focus is on *Close to new guests*.

**Removing a guest** opens a question with the focus on *Cancel*:

| Choice | What happens |
| --- | --- |
| *Remove and change the code* | `new_code()`, then every tunnel without a player at that moment is cut, then our server closes their connection and tells them why, then `kick(id)`: nobody comes in with the old code from the first moment, nor through a second tunnel that was held ready. Those inside play on |
| *Remove* | The same without the new code. Their key is refused as long as this world is hosted, so they can't come back as the same player; the texts say so, and that a new code keeps them out for good |

- The question may stand open for a while. So the player is looked for by their key (`Control::ban`): whoever has come back over another connection
  since is removed there, and the key of one who has left is refused all the same. The window says if nobody was there any more.
- A friend who was just on the way in when the code changed loses the tunnel too, and reads "Ada has changed the code just now, before you were in. Ask for the
  new one.", not that they were removed.
- Who holds a second tunnel *with a player in it*, under another key, is another player for us: they have a row of their own.
- That key lock is only a courtesy: anybody can make a new key. The new code is what keeps somebody out.
- The online server has to be Lilypad 0.1.1 or later for a new code. On `ServerTooOld`, or if it is away or refuses, the window says so and
  points to *Close to new guests*.
- *Close to new guests* (`set_open(false)`, kept when the world goes online again): who loses the connection meanwhile can't come back; the window says so.
- What they had put into the chest or the market stays; goods waiting for them stay theirs.
- A tunnel without a player for 15 s has a row too ("Somebody without a name"), so a place that is held without playing can be seen and freed.

**In play** the HUD's corner says "In Ada's world", with "relayed" if so. "NAME joined your world" is said wherever they are (in worlds by
address only "dropped in", as before). The first time the chest or the market of a hosted world is opened it says whose computer the things are on.

### When something goes wrong

| What | Player reads / game does |
| --- | --- |
| Code unknown, wrong game, full, closed, removed, too many tries, host does not answer | A sentence each (`Trouble::text`); "full" means the host's *Friends at most* |
| Other version | Our own words with our numbers, not the text that came over the wire |
| Online server away, joining | "The online server can't be reached..." |
| ... hosting | The game runs; the window is retrying |
| ... during a game | Direct friends play on. Relayed ones freeze; Lilypad gives up after 30 s |
| The host's own connection to their server breaks | "The connection to your own world was lost. You play on alone.", with *Reconnect*: the server runs on |
| Host silent for 3 s | "No answer from Ada's computer...": a warning in the feed, and in the HUD's corner until it speaks or the tunnel ends |
| Host stops or quits | "Ada has closed the world. You play on alone." The pause menu has *Join again*, with the same code |
| Host's program dies | The same after up to 30 s |
| Code changed on the way in | "Ada has changed the code just now, before you were in. Ask for the new one." |
| A dedicated server's code leads to another server than before | "This code led to another server before...": *Join* once more goes on |
| Removed | "Ada has removed you from this world. You play on alone.", without *Join again* |
| Folder in use (second game of the same profile) | "This world is already open in another window." |
| The server thread ends by itself | The host plays on alone, is told, and the pause menu has *Host again* |
| Goods waiting in a world whose host is away | The market and the chest say that they wait in Ada's world until it is open again |

**Nothing of this goes into a log**: join codes (`notices::keep_secret` masks those that were on screen, `Hud::private_message`; the on-screen keyboard logs only how many characters were typed), and the
`127.0.0.1` addresses of tunnels and of our own server, which are not shown or saved either: a session knows how it got there by its
`Target`. The smoke stages check it.

## Start and stop

The server is one thread with a tokio runtime of its own. It never touches Godot.

**Start**: open the folder → bind both doors on `127.0.0.1:0` → serve → the host's client joins by the own door → after its `Welcome`
`lily.host(guest door)`. One `Lilypad` value per program, made when first needed, with the game name `coop-action-rpg` (never to be changed) and `PROTOCOL_VERSION`.

**Stop hosting** (the host plays on alone in the same zone, as after a lost connection), **return to title**: save the character → drop the
client's connection → stop the server (guests get its goodbye, worlds are written) → drop `hosting`. On a closing thread, never in a frame;
hosting again waits for it.

**Quit**, in `Game::exit_tree` after the saves of today: the same, waiting at most 2 s for the server, then `shut_down(500 ms)`. After `shut_down` a `Lilypad` is used up: make a new one.

**Crash, kill, power cut**: the folder's lock is the system's and goes with the process. Items are safe, the last second or two of a fight is not. Guests notice after
up to 30 s.

**Threads**: ours one, Lilypad two, more only for a moment. The extension must not be unloaded while they run: the program would crash on quitting.
While the online server hangs they can outlive `shut_down` by some 3 s. So as soon as a `Lilypad` is made it keeps our library loaded until the
process ends, rather than making the player wait.

## Characters and worlds

- Characters stay in each player's own save, so host and guests keep level, bag, quests and map wherever they play.
- A hosted world is not the solo world. Solo has no server: dead foes and levers last for the session. A hosted world remembers them, and has market, friends'
  chest and visits. A character walks between both.
- The host may play alone in the hosted world. The menu is not paused there, unlike solo.
- **Same world tomorrow**: yes, the folder is kept, friends are recognised, only the code is new.
- **What rests with the host**: chest, market goods, coins from sales, letters, parcels under way. None of it is lost when the host quits, but nobody can fetch it until
  that host hosts again; if the host deletes the folder, it is gone. The chest and the market say so once per hosted world. (*Host without keeping it*: chest and market don't work there, and nothing is said.)
- **What a host can see and change**: everything in the folder, it is plain JSON: names, looks, when somebody was there, all goods. Not the players' keys or other worlds.
- The world can move to a dedicated server: copy its `w-h-...` folder ([HOSTING.md](HOSTING.md#worlds-on-disk)).

## Settings

| | |
| --- | --- |
| The Lilypad server's address | [below](#the-address-of-the-lilypad-server) |
| *Host online* → *Hide my IP address (slower)* | Off. Lilypad's "relay only" for our world, guests included ([above](#screens)) |
| *Join with code* → *Hide my IP address (slower)* | Off. The same for the way to a friend's world |
| Settings → Gameplay → *Hide code* | Off. The same as the button in the host's window |
| Friends at most | 7 at first, up to 31; in the host's window while nobody is in. More than the code was made for means going online again with a new code: the window says so before, and waits a moment after the last press. **Our server counts the seats**, by player key, and says "Ada's world is full." `max_guests` is 4 higher: a friend whose game crashed still has a dead tunnel for some 30 s, and must get back into a full party. The same character joining again closes its older connection, as today |
| `play.address` | Never a `127.0.0.1` tunnel. The session gets a *target* (own world / address / code) in place of a URL, and every text, log and Reconnect goes by that |
| Dedicated server | `--lilypad-server` / `LILYPAD_SERVER`, `--lilypad-identity` / `LILYPAD_IDENTITY` (default `lilypad.key` in the data folder, so the code stays). Off without an address. It opens a guest door beside the normal port, does not wait for it, and prints the code. Cargo feature `lilypad` of `coop-server`, not in the packages ([HOSTING.md](HOSTING.md#5-friends-join-by-a-code)) |

### The address of the Lilypad server

`logic/online.rs` takes the first of these that is not empty:

1. `LILYPAD_SERVER` in the environment at run time,
2. the player's own (Settings → Gameplay → *Online server*, empty by default; the built-in address is not shown there),
3. what the build was given: `option_env!("LILYPAD_SERVER")`. The step of `build.yml` that compiles the client library sets it, for every platform:
   the repository variable of that name, else the owner's address written there (`${{ vars.LILYPAD_SERVER || '...' }}`).

- **None of them: *Host online* and *Join with code* are not there**, neither in the menu nor in the Party window, the settings or Help. Everything else is as before.
- `off` at 1 or 2 means none, whatever comes after it.
- What is found but makes no sense is not skipped for the next one: hosting and joining say "The online server address in the settings is not valid."
- **The real address stands in that one line of the workflow and nowhere else**: not in code, docs, tests or examples. So builds of the workflow have hosting, and builds made at home do not, unless
  the variable is set. Changing it reaches players with the next release only, so the server's name
  has to stay, and its key has to be backed up (`server.key`): with a new key every game out there is cut off until it is updated.
- **No test and no CI job uses the real server.** The step that compiles for packaging sets the variable; jobs that run tests build their own client without it. One stage does run a client that has it: `export`, on the packaged
  Linux build. Hence `off`: `scripts/smoke.sh` sets `LILYPAD_SERVER=off` for every stage and the
  hosting stages set that of the server they start themselves on 127.0.0.1. Rust tests start one in the process. `scripts/test_release.py` checks that the address stands nowhere else.

**Is it the right server?** The address is `HOST:PORT/KEY`. The part after the slash is the server's public key (Ed25519, 52 letters and digits), not a secret. The connection is TLS, and the library only goes on if the
other side proves in the handshake that it has the private half; the certificate's name and date do not count. So neither a wrong DNS answer nor somebody in the same Wi-Fi can pose as the server. If the key does not fit, nothing is
sent, nothing is tried again, and the player reads "The online server is not the one this game expects. Update the game or check the server address." Without a key in the address the usual web certificates are checked instead; the
workflow fails if the address has no key. The key says that it is *the owner's* server, not that the server may be trusted with everything (next section).

**If it is down**: the game starts and plays as always, for it is only asked when somebody hosts or joins. *Join with code*: after at most 8 s "The online server can't be reached. Check your internet connection and
try again.", the code still in the field. *Host online*: the host is in their world at once, the window says the same and "Trying again...", and the code appears when the server is back. In a running game direct friends notice nothing,
relayed ones are lost after 30 s, and nobody new gets in; when it is back the old code works again. Joining by address does not need it.

## What others learn, and what they can do

| Who | |
| --- | --- |
| **Friends in the game** | Host and guest learn each other's internet address and **those of all network connections of the computer** (home network, VPN), however the game travels; the host's go to anybody who has had the code, from the moment they knock. Guests do not learn each other's. A host who ticks *Hide my IP address* hides everyone's: nobody learns anybody's. A guest who does keeps back their own, and still learns the host's. Name, look, level as in every world |
| **The Lilypad server** | Both internet addresses, the game's name and version, codes, who plays with whom, when and how much. Passing on, it sees no content. But whoever *runs* it could pose as host to the guest and as guest to the host, and then read and change everything, passwords included: the code is all the library checks, and the server knows it. With the host key in our login (above) nobody can stand *in between* any more, for everybody who joins with a player key. They can still *be* the other end: see below |
| **Whoever answers to a code** | Gets what is said to a server there: name, look, the key for that world, and **a password typed with the code** (`code#password`), in the clear for them. A code says nothing about who that is; whoever runs the Lilypad server can answer to any code themselves, posing as your friend's dedicated server. So the game remembers the key of every server that it joined by a code and that did not name its only world, as a world hosted in the game does (`online.servers`; a hosted world that has moved there counts, whatever its name) and asks before it says anything to another one under the same code. The first time there is nothing to compare: use a password for that world only. (Worlds hosted from inside the game have a new code and key each time and need no password) |
| **Programs on the host's computer** | Find the own door's port but not its secret, and at the guest door they are nobody's guest: refused at both. A program that can read the game's memory or files can do whatever the host can. One that holds all 8 places of the own door can keep the host from reconnecting |
| **Web pages**, open at the host's or a guest's | Can't connect at all (`Origin`, above) |
| **The router** | Is asked for a port by UPnP / NAT-PMP |
| **A stranger** | Codes have 40 bits and come from a keyed hash; tries are limited per address and in all. Finding any one of 100 open games takes years |
| **A hostile guest** | Reaches the guest door only. Can take every free place (one computer can be many guests, tested), spoil the world's chest, levers and foes, and be removed, for good with a new code. Any header they send (`X-Forwarded-For`) is worth nothing: our server reads none, and must never do so on this door. Limits above |
| **A hostile host** | Runs the server, so whatever a server can do ([WORLD_STORE.md](WORLD_STORE.md) lists it; the client checks what it is sent). Developer commands of others are off in hosted games unless the host allows them |

## Tests

- **Rust, with a real Lilypad server in the process** (`crates/client/tests/online.rs`, `crates/server/tests/hosted.rs`): founder, passwords, other
  worlds, limits, seats, removal, web pages, the own door's secret, signatures for another host's key, somebody in between, a server that says it can't give out codes, quick stops.
- **Unit**: `logic/online.rs`, `logic/online_page.rs`, `tunnel.rs`, `host.rs`, `crates/server/src/guests.rs`.
- **Smoke** (real clients, `examples/lily_server.rs` on 127.0.0.1): `host-online`, `join-code-fails`, `online-unset` on every push; `remove-guest`,
  `host-quits`, `relayed`, `hide-address`, `hide-rejoin`, `hide-dusk`, `lily-away`, `lily-hangs`, `full-party`, `host-retry` (can't be saved, a wrong key put right, more friends) and `code-many-worlds` in the full suite. `scripts/smoke.sh --list` says what each covers. Clients hand on the code by
  `--host-code-file=` and `--join-code-file=` ([DEVELOPMENT.md](DEVELOPMENT.md#launch-flags)).
- **Tour**: every page and state, in all runs of `ui-audit`.

**To try by hand before a release**: two homes with different routers, one phone network; a real pad; whether Windows' firewall asks something when hosting or
joining, and whether macOS asks about the local network (the library looks for the router with UPnP).

## Not built

- *Host online* from the solo pause menu. The dev command `serve` shows that it works, but dead foes, a running dive or trial are lost on the way.
- More than one hosted world per profile.
- Slow lines: up to 9 MB lie in the tunnel before our server notices a slow reader, so "newest state wins" works less well than on a plain connection. To be measured with a slow relay.

## The library

Used at `rev = "cd98af81960bb9aa5da7bc7264d9fe97253bd765"` (v0.2.0), the test server at the same. **Never 0.1.0**: there a guest that did not read the answer to its hello kept its
place until hosting ended. Since 0.1.4 a tunnel no game ever uses ends after 5 minutes, and when the world is full, one unused for a minute makes room. Since 0.1.5 a host who is relay only hides the guests' addresses too; that needs an online server of 0.1.5 or later, so **update the online server before releasing a game with this**. Since 0.2.0 nobody gets a host's addresses without the code, and a host open for more than 48 hours is found again after the online server restarts; guests with an older library can't join such a host and are told to update. Reviewed at 0.1.0, the differences since then read; sizes and builds were measured with 0.1.0. Look at a new version's changes before changing the revision, and at
`PROTOCOL_VERSION`: it is the version Lilypad compares.

| | |
| --- | --- |
| Linux | Builds with Rust 1.97, type-checks with 1.94; all 43 tests of 0.1.1 pass. A test inside our client went host → code → join → WebSocket |
| Windows | Our client with server and library builds and links (GNU). MSVC: Rust code checked only |
| macOS | 11.0 is the least, for Intel too: in the export preset and as `MACOSX_DEPLOYMENT_TARGET` in `build.yml` |
| Not run | Hosting on Windows and macOS |
| Size | Client library on Linux 20.5 → 34.5 MB, zipped 7.6 → 13.0 MB (of which our server 0.6). Dedicated server 4.2 → 19.5 MB, zipped 1.8 → 7.8: there behind a cargo feature |
| Crates | 92 → 285 on Linux. No version of ours changes. `ring` stays the only crypto. About 60 % more compile time |
| Licences | The library MIT. The others permissive; their notices are in `THIRD_PARTY.txt` of every package ([DEVELOPMENT.md](DEVELOPMENT.md#licences-of-others)) |
| Known holes | None (`cargo audit`); one more unmaintained crate (chrono) |
| Running | 2 threads and a few that come and go, some 25 MB in a debug build, next to no CPU when idle. 80 rounds of hosting and joining leave no memory or socket behind; the threads are gone 32 ms after dropping it |
| Quitting | `shut_down` tells guests in 30 ms. Without it they wait 32 s |
