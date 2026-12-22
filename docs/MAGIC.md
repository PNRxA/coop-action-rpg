# Magic

Three weapon families that cast: the **focuses**. They are weapon classes like the melee and ranged
ones (own skill, own tree, gear tiers I-VI, looks, special), built on the same stat system. All
numbers live in `godot/data/magic.json` (glow, casts, lights) and `WeaponClass::params` (damage,
cadence, how many lights).

## The families

| | Wisplamp | Spindle | Censer |
| --- | --- | --- | --- |
| What it is | a caged lamp whose light leaves the cage | a drop spindle of bright thread | a swinging pot of coals on a chain |
| Class key; `class as u8`; id on the wire (`coop::weapon_class`) | `wisplamp` 11, 12 | `spindle` 12, 13 | `censer` 13, 14 |
| Skill (id, num) | Mothlight (`mothlight`, 28) | Threadwork (`threadwork`, 29) | Smoulder (`smoulder`, 30) |
| Plays as | **steer**: one light you fly through foes | **link**: stitch foes together, then pull | **place**: burning ground you lead foes over |
| Attack | hold: the wisp is out and flies the way you aim; let go: it comes home | each press throws a needle; it ties a **knot** (up to 4) | each press lobs a coal; where it lands it **smoulders** (up to 3) |
| Special | let go in the bright band: the wisp **bursts** where it is (**Wispburst**) | hold, let go: all threads **pull tight** (**Drawtight**) | hold, let go: all smoulders **flare up** (**Flare-up**) |

## The rhythm: glow

Casting costs nothing you have to save up. It makes the focus **glow**, 0 to 100, and glow is
good until it is too much:

- every cast adds glow; it cools by itself once you stop for a moment;
- from 60 on the focus is **bright** (the gold part of the meter): every cast does more damage;
- at 100 it **gutters**: dark for two seconds, no casting;
- the special **pours the glow out**: the more there was, the harder it hits, and it leaves none.

So the choice, all the time: stay in the gold and dance on the edge, or cash it in now. The quiver is
the other way round (a store that empties and asks for a pause), Kindle is a third thing (earned by
hits, spent on abilities).

**Limned.** Foes struck by a focus are limned (a pale outline). The next blow that is *not* a focus's (a
friend's blade or shot, or any ability, yours too) strikes the light out: that blow does more, and
the caster's glow cools a little.
