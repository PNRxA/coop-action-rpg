# Controls

Default bindings. Every binding can be changed in **Settings -> Controls**.

| Action | Keyboard | Gamepad |
| --- | --- | --- |
| Move | A/D or ←/→ | Left stick / D-pad |
| Aim attacks up / down (ranged weapons and focuses: eight ways) | W/S or ↑/↓ | Left stick / D-pad |
| Jump (hold for higher) | Space or Z | A / Cross |
| Attack (slash; shoot with a bow, arbalest or sling; cast with a focus) | J or X | X / Square |
| Attack at the pointer (ranged weapons: a bow shoots on the press, the others when you let go; focuses: hold to steer the wisp after it) | Left mouse button | - |
| Charged class special (ranged: full draw; wisplamp: let go in the gold) | hold Attack, release | hold X, release |
| Charged attack with one press: winds up, lets go when full; again: early | not bound | not bound |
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
| Party window (travel to a player, trade, friendly duel) | P | R3 (world map), then Y; or Pause menu -> Party |
| Trade with the player next to you, or ask them to a friendly duel | Up (when nothing else is in reach) | D-Up |
| Answer an invitation to trade or duel (standing still) | hold Space: yes; hold K: no | hold A: yes; hold RB: no |
| Trade window: coins by 100 | hold Ctrl with Left / Right | hold LT with D-pad Left / Right |
| Pet your companion | stand still, Up (when nothing and nobody else is in reach) | D-Up |
| Take out an instrument ([INSTRUMENTS.md](INSTRUMENTS.md#playing): its own keys) | N | emote wheel, then Y |
| Photo mode ([its keys](#photo-mode)) | H | Pause menu -> Photo mode |
| Call your companion | emote wheel -> Call companion | same |
| Inventory | Tab or I | Back / Select |
| World map | M | Right stick press |
| Pause / system menu | Esc | Start |
| Emote wheel (aim + confirm, or 1-0) | T | Left stick press |
| Chat (Enter sends, Esc cancels) | Enter | Pause menu -> Chat, with the on-screen keyboard |
| Type into a text field | click it, or go to it with the arrows | A on it: the on-screen keyboard |
| Inspect the nearest player | V | - |
| Developer menu ([DEVTOOLS.md](DEVTOOLS.md)) | F1 | Pause menu -> Developer tools |
| Developer console | ~ (the key left of 1) or F2 | Y in the developer menu |
| Menus: move / select / back | arrows / Enter / Esc | D-pad / A / B |
| Menus and stations: previous / next tab | Page Up / Page Down | LB / RB |
| Long lists (bag, stash, shop, market, trade): a page up / down | hold Ctrl with Up / Down | hold LT with D-pad Up / Down |
| Long lists: first / last | Home / End | - |

The pause menu's **Help -> Controls** lists every action with its current binding for the
device you are using.

## Rebinding

- Every gameplay action is rebindable; menu navigation (arrows / Enter / Esc, D-pad / A / B,
  Page Up / Down, LB / RB) is fixed, with additions when the bindings leave it out of reach
  ([below](#menus)).
- **The ability modifier (LT) goes by place**: while it is on, X / Y / B cast abilities 1 / 2 / 3
  and A starts Hearthmend, whatever those buttons are bound to, and they do nothing else until let
  go. Other buttons work as usual. If the modifier itself goes on a face button, that cast moves
  to the button the modifier left. Prompts say what is true now (`[LT+X]`).
- Abilities and Hearthmend can also have gamepad buttons of their own (no modifier needed), like
  every other action.
- Keyboard has three slots per action, gamepad two. The right, middle and side mouse buttons can go
  in keyboard slots (`RMB`, `MMB`, `M4`, `M5`); the left one stays the click.
- Binding an input that another action already uses swaps the two. (Note keys and the keys of play
  are two sets: they may share an input.)
- Backspace clears a slot; reset one action or all of them. Neither takes the last way to an action
  that has to stay (moving, Jump, Attack, Inventory, Pause): a reset gives it an input in return, or
  leaves the default where it is.
- Esc is reserved for the pause menu.
- Button prompts show keys or gamepad buttons for the device used last, or a fixed style chosen
  in **Settings -> Gameplay**.
- While the chat line or the emote wheel is open, no gameplay input is read. While the
  developer menu or console is open, no input of any kind reaches the game.
- Settings -> Controls also has the stick dead zone (5-60 %) and vibration strength (0-100 %);
  Settings -> Access makes reviving and the fishing reel tap-to-toggle
  ([SETTINGS.md](SETTINGS.md#controls-input-controls)).

## Playing with one hand

A layout (`Layout` in `logic/bindings.rs`) replaces the bindings of one device and leaves the other
alone. It also turns on the options it needs, so that one input at a time is enough (all of
[Taps in place of holds](#taps-in-place-of-holds)). Standard brings the usual bindings back and
leaves the options. Single bindings can still be changed after.

| | Left hand (keys) | Right hand (keys) | Left half (gamepad) | Right half (gamepad) |
| --- | --- | --- | --- | --- |
| Move, Up / Down | W A S D | arrows | left stick | right stick |
| Jump | Space | / or Num0 | LB | A |
| Attack | F | . or Num. | LT | X |
| Charged attack | R | ; or Num3 | D-Down | RT |
| Dash | Shift or Caps | , or Num1 | D-Right | RB |
| Tonic | Q | ' or Del | D-Up | Y |
| Revive | E | - or End | D-Left | B |
| Ability modifier | - | - | L3 | R3 |
| Ability 1 / 2 / 3 | 1 / 2 / 3 | [ ] \ or Num4-6 | L3, then D-Left / D-Up / D-Right | R3, then X / Y / B |
| Hearthmend | 4 | = or Num7 | L3, then D-Down | R3, then A |
| Ping | G | O | L3, then LB | R3, then RB |
| World map | Z | M or Ins | L3, then LT | R3, then RT |
| Inventory | Tab | I or Home | L3, then Back | R3, then Start |
| Pause | Esc | Backspace or Esc | Back | Start |
| Aim (ranged) | C | L or Num2 | - | - |
| Emotes / chat / party / inspect | T / V / X / 5 | K / Enter / P / J | Pause menu: Chat, Party | Pause menu: Chat, Party |
| Photo mode | Pause menu | H | Pause menu | Pause menu |
| Menus: move | W A S D | arrows | left stick, D-pad | right stick |
| Menus: select / back | Space / Esc | Enter / Backspace | LB / Back | A / B |
| Menus: previous / next tab | Q / E | [ / ] | L3 / LT | RT / RB |

Not on a half of a gamepad: the emote wheel (an instrument is in the pause menu), the aiming stance and free aim (shots go where the
stick points). Up or Down tapped just before Attack still aims it.

### An instrument with one hand

| | Left hand (keys) | Right hand (keys) | Left half (gamepad) | Right half (gamepad) |
| --- | --- | --- | --- | --- |
| Take it out | B | N | Pause menu: Instrument | Pause menu: Instrument |
| Notes, upwards | Z X C V B | N M , . / | D-pad down, left, up, right, LB, LT | A, X, Y, B, RB, RT |
| An octave higher | A S D F G | H J K L ; | tap the stick up | tap the stick up |
| Another octave | Q W E R T | Y U I O P | (down: an octave lower) | (down: an octave lower) |
| Easy / full scale | 1 | [ | stick right | stick right |
| Shared beat | 2 | ] | stick left | stick left |
| Tune book | 3 or Tab | \ | L3 | R3 |
| Record | 4 | = | in the tune book | in the tune book |
| Sharp (full scale) | tap Space | tap ' | - | - |
| Put away | Esc | Backspace or Esc | Back | Start |

- Five keys are the whole easy scale. The full scale has the first five notes of each octave there
  (six on a gamepad) and no sharps on a gamepad; a tune with others in it goes to the easy scale by itself.
- Sharp and octave stay on after a tap, until the next one (**Ability modifier: tap**, which these
  layouts turn on); the strip says `on`. Holding works too.
- Whistle, fiddle and bellows still sound only while a note is held. The drum has five of its seven
  strokes on the keys, six on a gamepad.

### Photo mode

The arrows and the D-pad are the page's, what the character moves with is the camera's. Where one hand has only one set of
directions, it is the page's while the page is up and the camera's while it is hidden.

| | Keyboard | Gamepad | Left hand (keys) | Right hand (keys) | Left half (gamepad) | Right half (gamepad) |
| --- | --- | --- | --- | --- | --- | --- |
| Rows of the page, their values | arrows | D-pad | W A S D | arrows | D-pad | right stick |
| Camera | W A S D; page hidden: arrows too | either stick; page hidden: D-pad too | page hidden: W A S D | page hidden: arrows | left stick; page hidden: D-pad too | page hidden: right stick |
| Hide / show the page | T | Y | T | K | L3 | Y |
| Zoom out / in | Q / E, Page Down / Up | LB / RB, LT / RT | Q / E | ' / -, Page Down / Up | the row Zoom | RT / RB |
| Take the photo | J; page hidden: Enter too | X; page hidden: A too | F | . | LT | X |
| Back to me | R | R3 | 4 | = | the row Back to me | R3 |
| Leave | Esc or H | B or Start | Esc | Backspace, Esc or H | Back | B or Start |

They follow the bindings (Emote wheel, Tonic, Revive, Attack, Hearthmend...), and nothing is ever on two things at once
(`logic/photo/keys.rs`). The mouse drags the picture, zooms with its wheel, hides and shows the page with the right
button (a click on the picture brings it back too) and has every row to click.

### Menus

Menus follow the bindings: when no arrow key moves, the keys that do also move
in menus, Jump selects, and Tonic / Revive change the tab; a key that opens the pause menu also
goes back; when everything on the gamepad is on one half, the menu buttons above are added. In a
text field letters are only letters.

## Taps in place of holds

Settings -> Access -> Hands. All off by default; rules in `logic/hands.rs`.

| Option | With it |
| --- | --- |
| Hold to keep attacking | Holding Attack repeats swings and shots as fast as pressing. Arbalest and sling draw almost full each time. The special is on **Charged attack** then. |
| Keep running | A tap of a direction (under 0.25 s) runs on. The same one again, the other one, Down on the ground, a blow, a menu, talk, another zone, or spikes right ahead stop it. A direction kept down walks as usual. Up / Down count for an attack up to 0.4 s after a tap. |
| Jump: always full | Every jump has its full height. |
| Aim: tap | Tap Aim to plant the feet, again to stop. |
| Ability modifier: tap | A tap arms it (gold frames around the abilities), the next button casts. Another tap or 3 s end it. Holding works too. On an instrument: Sharp and octave stay on until tapped again. |
| Ping wheel: tap | A tap opens it: a direction, then Jump / Attack / select. Ping again or select without a direction: "here" ("help" when down). Back closes it. |
| Revive, Fishing reel: tap | Tap to start, tap to stop. With Revive on tap, an invitation is answered by two taps. |

**Charged attack** works without any option for whoever binds it: one press winds up and lets go
when full; a second press lets go early (a melee swing is called off, a draw is loosed as it is).

## On-screen keyboard

A gamepad's select on a text field opens it (character and companion names, server, join code, world code,
outfit code, lodging notes); chat opens it by itself. Done is an Enter in the field, but for server and world
code: there is Join world for that. `logic/osk.rs`, `nodes/osk.rs`.

| | Gamepad | Left half |
| --- | --- | --- |
| Choose a key / press it | D-pad or a stick / A | same / LB |
| Delete / space | X / Y | LT / the Space key |
| Caret left / right | LB / RB | the < > keys |
| Shift (once, lock, off) / symbols | LT / RT | their keys |
| Done (an Enter in the field) / cancel (the old text) | Start / B | L3 / Back |

The mouse can click the keys. A real keyboard types as usual meanwhile; after arrow keys Enter
presses the chosen key, after typing it is Done.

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
  sling hold to draw and let go. A dash breaks a draw. No pogo from a shot. The left mouse button does the same
  towards the pointer, a full draw's special too.
- Focuses ([MAGIC.md](MAGIC.md)): with a spindle or a censer every press casts, held and let go it pours the
  glow out; with a wisplamp hold to keep the wisp out and steer it. The left mouse button is not rebindable; the
  Attack key does the same towards where you steer.
