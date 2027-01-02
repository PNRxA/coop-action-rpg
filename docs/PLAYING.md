# Playing

## Download and start

Get the game from the [Releases page](https://github.com/PNRxA/coop-action-rpg/releases)
(tagged versions) or from the artifacts of the latest run of the
[Build workflow](https://github.com/PNRxA/coop-action-rpg/actions/workflows/build.yml), which
builds every push to `main` for Windows and Linux (macOS comes with releases and with runs
started by hand):

- `coop-action-rpg-windows-x86_64.zip`, `coop-action-rpg-linux-x86_64.zip`,
  `coop-action-rpg-macos-universal.zip`: the game.
- `coop-server-<platform>.zip`: the relay server (see [HOSTING.md](HOSTING.md)).

Unzip it anywhere and keep the files together (the `.pck` and the `coop_client` library are the
game). The builds are not code-signed or notarised:

- **Windows**: run `coop-action-rpg.exe`. If SmartScreen shows "Windows protected your PC",
  click **More info**, then **Run anyway**.
- **macOS** 11 or later (Apple Silicon and Intel): move `coop-action-rpg.app` to Applications, then
  right-click it, **Open**, **Open**. If macOS says the app "is damaged", run
  `xattr -cr /Applications/coop-action-rpg.app` once in Terminal and open it again.
- **Linux**: run `./coop-action-rpg.x86_64` (needs glibc 2.35+; `chmod +x` it if your unzip
  tool lost the flag).

## Play with friends

There are two ways.

### With a code

No server, no router settings. (Builds of the release page can do this; without an online server these entries aren't there.)

1. One of you chooses **Play**, a character, **Play**, **Host online**, **Start hosting**. You are in your own world at once; a moment later the feed and the
   last row of the **Party** window (P) say the code, like `7K3M-QX9D`. That row opens the hosting window: copy or hide the code or get a new one, see who is in, remove somebody,
   close the world to new guests, set how many friends may come (7 at first), stop hosting.
2. The others choose **Join with code** and type or paste it. The host has to stay in the game: when they stop, everybody plays on alone where they are.
3. Tomorrow it is the same world with a new code. Friends are recognised. What lies in its chest and market, and coins from sales, rest on the host's computer:
   nothing is lost, but you reach it only while they host.

**Who sees your IP address**: host and guests can see each other's, and the addresses in their home networks, because the computers talk to each other directly where they can. Guests can't see each other's.
Tick **Hide my IP address (slower)** where you start hosting or type the code, and only the online server can see yours: everything goes through it then. The two boxes are separate, and the game remembers both. A host who hides hides everyone's address; a guest hides their own.
**Whoever has the code can come in**, so give it to friends
only. *New code* makes the old one useless, and whoever is in stays; *Remove and change the code* keeps somebody out. Whoever was just removed can't come back as the same player while you host. For streams, *Hide code* (in that
window, or in the settings before you host) shows `****-****`. If a server's code leads to another server than last time, the game says so before it joins: ask its owner.

If the connection to the host is lost, you play on alone; the pause menu has *Join again* or *Reconnect*.

### With a server's address

1. One person runs the relay server (`coop-server`, port 7777; forward TCP 7777 on the router,
   or use a VPS, Docker or a TLS proxy; see [HOSTING.md](HOSTING.md)), or everyone uses a server
   someone already hosts.
2. Everyone goes to title screen, **Play**, picks or creates a character, **Play**, **Join by server
   address**, then types the same server address and world code and presses **Join world**. **New world here** makes
   up a code to share. Addresses look like `ws://203.0.113.7:7777` (a plain server) or
   `wss://relay.example.com` (behind TLS); a bare `host:port` means `ws://host:port`.
3. Players can join and leave at any time; the world code is just a name you agree on. The last
   address and code are remembered. **Solo** needs no server.
4. A server normally keeps its worlds: they go on after everybody left. To lock one of your own, add
   a password to its code the first time you join it (`amber-moth-12#hush`); from then on everybody
   types it like that. If you didn't, join your world with the password behind the code and choose "Set the password
   you typed" under **World** in the pause menu; only whoever made the world can. **World** in the pause menu says whether this world is kept, who belongs to it
   and when they were last here.

## Your first weapon

Everyone starts with a short blade. After the first quest Wick shows you his training rack: pick one
weapon of any kind (melee, bow, arbalest, sling), free, and it goes straight into your hand, the blade
into your bag. Each kind says how it plays and which skill it trains. No hurry: *Let me think* leaves
the offer open (the `!` over Wick), also for characters from before there was a rack and for those who
skipped the tutorial. It is one each; Pell sells every kind for a few coins.

## Resting

Foes you beat stay down, for as long as you play, until someone rests at a shrine or waypoint (Up,
**Rest**). Resting fills your health and kindle (not within a few seconds
of a fight), sets where you return after a fall, and brings the fallen back all
over the world, for everyone playing in it. Rest when a quest or bounty needs more of them, or to
train. Bosses wait in their arenas again by themselves.

## Companions

Twenty small creatures can keep you company. Odile in Lanternrest knows about the first (ask her once
you have met Wick); the rest turn up all over: quests, bosses, rare foes, a fishing line, the forge, a
world event. The character menu's **Companions** tab shows who you have met and hints at who you
haven't. Name yours, and take it along: it grows fond of you as you play, and brings colours, small
things to wear and one modest talent (fetching coins, sniffing out chests, showing the way...). It
never fights and nothing can hurt it. More: [COMPANIONS.md](COMPANIONS.md).

## Menus

- **Title screen** -> **character select**: up to 8 save slots showing Combat / Total level,
  title and a live paper-doll preview. Delete asks to confirm.
- **New character** (the first Play goes straight there): a name, then the look. Both come filled in
  by chance, so pressing on makes somebody of your own; type over the name, or roll again with
  *Another name* and *Another look* (*Randomise* on the look's page). Nothing is saved before *Done*;
  Esc / B goes back a step.
- **Play menu**: Solo; with friends: Host online, Join with code, Join by server address
  ([above](#play-with-friends)).
- **Connecting**: the game starts once the server has answered (at most 10 s, with a code up to about
  35 s; Cancel, Esc or B gives up). If it can't be joined you are back where you typed the address or code, told why, with both
  as you typed them and *Play solo instead* below. A connection lost while playing never stops
  the game: it goes on solo, and the pause menu has *Reconnect*.
- **Pause menu** (Esc / Start in game): resume, party and world (co-op), character, settings, **Help**,
  **I'm stuck**, return to title, quit. Menus pause the game only in solo; in co-op the world keeps
  running. *I'm stuck* takes you back to your last rest point (beside the cart on the Dead Mile, and off the road if you stand there already; home to Lanternrest if you have none
  or stand at it); it costs nothing and heals nothing, and waits until a fight is over.
- **Help**: how to play, by topic (basics, growing, world, together, style, with friends), and the controls
  for the device you are using, with your current bindings.
- **Hints**: the first time something new matters (a skill point to spend, a resource node, a
  relic, a waypoint, foes that stay down, the mirror, the Sounding, the Trial Gate,
  a trial's lantern, a world event, another player nearby) a small
  "Tip" box shows at the right edge, once per character. It goes by itself, or when you do what it
  says, and never stops play; turn them off in Settings -> Gameplay.
- **Character menu**: inventory, character, quests, skills, kit, wardrobe and companions tabs; the
  Deeds, Challenges and Compendium buttons sit in its footer. Point at (or select) an item for its stats, the
  difference to what you wear and where to find it.

## Lantern Trials

Up at the **Trial Gate** in Lanternrest (on the ledge east of the stage) opens the trial board:
open a trial, open the week's featured trial, join a friend's, or visit the trial shop. Ring the
bell in the trial's antechamber to begin; friends can join before or after. Clears pay seals
(and, once a day per trial, coins, XP and trial caches) by rank; spend seals on trial-only looks.
Details: [TRIALS.md](TRIALS.md).

## Old Fathom

A giant for a group of friends (one can do it alone, too). It comes up to the **Lowest Landing** every two hours, and whenever somebody who has levelled the Great Balance
sends a light down the line at the landing's bell. The way down is the Low Line in Riggers' Rest, or any shrine while it is on its way. Undo what it holds on by, carry lost lanterns to the
Low Lamp, turn the winches. Details: [OLD_FATHOM.md](OLD_FATHOM.md).

## The Dead Mile

Hob Tallow, just inside the far end of Cinderworks Gate, has a lamp cart to bring along a road nobody lights any more. Talk to Hob to set out, or to go after a friend
who is on the way; 10 to 15 minutes, alone or with any number. Up at the cart puts your shoulder to her, Up at a cask takes oil, Up at a winch or shutter turns it. Stay in the light. Details: [LAMP_CART.md](LAMP_CART.md).

Launch flags that start a session (`--solo`, `--connect=`, `--customise`, the self-tests) skip
the menus; see [DEVELOPMENT.md](DEVELOPMENT.md#launch-flags).

## Settings

Open from the title screen or the pause menu. **Audio**: volume per bus. **Video**: window mode
(windowed, borderless fullscreen, exclusive), screen, window size (multiples of 640x360),
whole-pixel or fit scaling and its filter, vsync, frame cap, UI scale (window changes ask to be
kept and revert after 10 s). **Graphics**: Low / Medium / High presets, lighting, particles,
parallax, ambient effects, rock detail. **Gameplay**: screen shake, hit-stop and flash
intensity, damage numbers, chat bubbles, button prompt style, the quest tracker (Auto folds it
to the next step after a while and hides it during boss fights, world events and windows;
Always full; Off), first-time hints; for playing with friends, hiding the code and the online server. **Access**: high contrast, larger text, status colours
(green / red or the colour-blind-safe blue / orange; states always carry a word or a sign too),
sound captions, revive and fishing reel by holding or by tapping to toggle. **Controls**: stick
dead zone, vibration and key / gamepad bindings ([CONTROLS.md](CONTROLS.md)). Every option:
[SETTINGS.md](SETTINGS.md).

## Saves

Characters and settings are stored per user, not next to the game, so updating to a new build
keeps them:

| System | Folder |
| --- | --- |
| Windows | `%APPDATA%\Godot\app_userdata\coop-action-rpg` |
| macOS | `~/Library/Application Support/Godot/app_userdata/coop-action-rpg` |
| Linux | `~/.local/share/godot/app_userdata/coop-action-rpg` |

Inside it (Godot's `user://`):

- `characters/`: one versioned JSON file per character. A character (look, skills, coins, bag,
  equipment, wardrobe, trial seals and records) travels with the player to any world or
  server. Old saves (one level plus
  attributes) are converted to skills on load ([SKILLS.md](SKILLS.md#old-saves)).
- `characters.account.json`: what all characters share (stash, coin vault, compendium,
  unlocked dyes, looks and titles).
- `settings.json`: settings and bindings.
- `logs/`: log files.

`characters.lock` beside them is held by the running game: a second one on the same folder says so and asks
whether to go on, for each keeps its own copy of the shared part and the last to save wins. It is free
again however the first one ends.

`--profile=x` uses `characters_x/`, `characters_x.account.json` and `settings_x.json` instead.
