# Controls

Default bindings. Every binding can be changed in **Settings -> Controls**.

| Action | Keyboard | Gamepad |
| --- | --- | --- |
| Move | A/D or ←/→ | Left stick / D-pad |
| Aim attacks up / down (ranged weapons and focuses: eight ways) | W/S or ↑/↓ | Left stick / D-pad |
| Jump (hold for higher) | Space or Z | A / Cross |
| Attack (slash; shoot with a bow, arbalest or sling; cast with a focus) | J or X | X / Square |
| Cast at the pointer (focuses; hold to steer the wisp after it) | Left mouse button | - |
| Charged class special (ranged: full draw; wisplamp: let go in the gold) | hold Attack, release | hold X, release |
| Aim (ranged weapons and focuses): feet planted, the direction keys only aim or steer; flight line of a shot | hold L or F | - |
| Aim freely and shoot or cast (ranged weapons: draw by pushing, loose by letting go; wisplamp: steer) | - | Right stick |
| Dash | K, C or Shift | RB / RT |
| Drink a tonic (quick-use, 4 s cooldown) | Q | Y / Triangle |
| Abilities on the bar (slots 1-3) | 1 / 2 / 3 | hold LT + X / Y / B |
| Hearthmend (channelled self-heal, costs kindle) | R | hold LT + A |
| Interact: open chest, read sign, rest at shrine / waypoint, pull lever, talk | stand at it, Up | Up |
| Lantern Trials: the Trial Gate / a trial's bell; take, set down or deliver the lantern | Up | Up |
| Revive a downed teammate (co-op) | hold E next to them (or tap, with Settings -> Access -> Revive: Tap to toggle) | B / Circle |
| Ping: tap = "here" ("help" while downed); hold = ping wheel (here / help / loot / danger) | G | LB / L1 |
| Party window (travel to a player, trade) | P | R3 (world map), then Y; or Pause menu -> Party |
| Trade with the player next to you | Up (when nothing else is in reach) | D-Up |
| Trade window: coins by 100 | hold Ctrl with Left / Right | hold LT with D-pad Left / Right |
| Pet your companion | stand still, Up (when nothing and nobody else is in reach) | D-Up |
| Take out an instrument ([INSTRUMENTS.md](INSTRUMENTS.md#playing): its own keys) | N | emote wheel, then Y |
| Call your companion | emote wheel -> Call companion | same |
| Inventory | Tab or I | Back / Select |
| World map | M | Right stick press |
| Pause / system menu | Esc | Start |
| Emote wheel (aim + confirm, or 1-0) | T | Left stick press |
| Chat (Enter sends, Esc cancels) | Enter | - |
| Inspect the nearest player | V | - |
| Developer menu ([DEVTOOLS.md](DEVTOOLS.md)) | F1 | Pause menu -> Developer tools |
| Developer console | ~ (the key left of 1) or F2 | Y in the developer menu |
| Menus: move / select / back | arrows / Enter / Esc | D-pad / A / B |
| Menus and stations: previous / next tab | Page Up / Page Down | LB / RB |

The pause menu's **Help -> Controls** lists every action with its current binding for the
device you are using.

## Rebinding

- Every gameplay action is rebindable; menu navigation (arrows / Enter / Esc, D-pad / A / B,
  Page Up / Down, LB / RB) is fixed, and so are the face buttons that, with the ability
  modifier held, cast the bar (X / Y / B) and Hearthmend (A).
- Keyboard has three slots per action, gamepad two.
- Binding an input that another action already uses swaps the two. (Note keys and the keys of play are two
  sets: they may share an input.)
- Backspace clears a slot; reset one action or all of them.
- Esc is reserved for the pause menu.
- Button prompts show keys or gamepad buttons for the device used last, or a fixed style chosen
  in **Settings -> Gameplay**.
- While the chat line or the emote wheel is open, no gameplay input is read. While the
  developer menu or console is open, no input of any kind reaches the game.
- Settings -> Controls also has the stick dead zone (5-60 %) and vibration strength (0-100 %);
  Settings -> Access makes reviving and the fishing reel tap-to-toggle
  ([SETTINGS.md](SETTINGS.md#controls-input-controls)).

Implementation: `crates/client/src/logic/bindings.rs` (the action table; defaults mirror
`godot/project.godot`) and `nodes/prefs.rs` ([ARCHITECTURE.md](ARCHITECTURE.md#front-end-settings-hud-client)).

## Combat notes

- Down-slash only works in the air; landing it on an enemy or a projectile bounces you up (pogo).
- Slashing an enemy projectile strikes it down; catching it right at the start of a swing
  deflects it back at the enemies.
- Dashing gives brief invulnerability; attacks are buffered.
- Up beside a townsperson, a station or a shrine: with an attack it aims, alone it uses. It counts as
  aim while Attack is down or a swing, a draw or the aim key is on, up to 0.12 s after, and when
  Attack follows within 0.075 s. That short wait is there for every Up. With a ranged weapon or a focus in
  hand a held Up is aim for longer: it uses when you let go, or after 0.25 s.
- Ranged weapons ([RANGED.md](RANGED.md)): with a bow every press is an arrow; with an arbalest or a
  sling hold to draw and let go. A dash breaks a draw. No pogo from a shot.
- Focuses ([MAGIC.md](MAGIC.md)): with a spindle or a censer every press casts, held and let go it pours the
  glow out; with a wisplamp hold to keep the wisp out and steer it. The left mouse button is not rebindable; the
  Attack key does the same towards where you steer.
