# Art pass tracker

The whole game is being redrawn in the style of [ART_STYLE.md](ART_STYLE.md). This page lists
every art asset, what is done and which session owns the rest. The tables are written by
`python3 tools/artgen/inventory.py` from the shipped manifests and the `redraw/` modules: don't
edit them by hand, and after a merge run it again.

## Sessions

| Session | Owns | Ships as |
| --- | --- | --- |
| foundation | style guide, art kit, tooling; hub, Mossy Ruins, doors and gates of every biome, the Lantern Colossus | done with this page |
| caverns | Crystal Caverns tiles and parallax; Lantern Trials room props | one biome |
| cinderworks | Cinderworks tiles, parallax, props, four enemies, the Kilnwraith | one biome |
| galewell | Galewell tiles, parallax, props, five enemies, the Soughmother | one biome (the biggest) |
| slackwater | the Slackwater: tiles, parallax, props, enemies, the Falselight | done |
| people | 11 portraits, 10 NPC sprites, the merchant (Pell) | one set |
| doll | all paper-doll variants on the redrawn poses, thumbnails | done, one set |
| icons | the icon atlas (288 cells) | done, one set |
| ui | frames, buttons, HUD, glyphs, fonts, badges, quest marks, title screen, world map | one set |
| effects | effect sheets, lights and fog, companions, lodgings | one set each |

A biome added on another branch is owned by the session that adds it.

## Rules for every session

- Ship complete sets. A half-redrawn set looks worse than an old one.
- One new module per subject in `tools/artgen/redraw/`. Don't edit `artkit.py` ramps or the
  layouts in `layout.json`; new helpers in the kit are fine.
- Delete the old drawing code of what you replaced (not of shared helpers others still call).
- Report with `compare.py` sheets, and look at the result in the real game.
- Starting points from the bake-off that this pass has not used yet are on the branch
  `claude/art-bakeoff` under `tools/artgen/bakeoff/`: `wick.py` and `wick_portrait.py` (people), `icons_ui.py` (18 icons, used),
  `icons_ui_frames.py` (brass UI set). Its report names their weak points.

## Notes for single sessions

**ui**: code outside the art tools counts on these. Change both sides together.

- `nodes/display.rs` draws `panel.png` with 6 px patch margins and a 5 px inset.
- `nodes/theme.rs`: the high-contrast colours are literals, and a text-colour remap matches the
  exact `COL_DIM` / `COL_TEXT` values. `scripts/ui_contrast.py` keeps its own copy of the colours.
- The large font (7x10) is derived from the 5x7 glyphs in `tools/artgen/font.py`.
- The feed box in `hud.rs` is 90 px high; captions (`captions.rs`) end at y = 226 and are 260 px wide.

**caverns, cinderworks, galewell**: enemies' wind-up poses are held by the engine
(`logic/enemy_ai/pose.rs` lists which row and frames), so draw those frames as the strongest poses
of the sheet. The Shellgrub, Gloam Moth, Bloomspitter, Driplurk and Stonehorn also appear in the
caverns: they are done. The resource node sheets are done for every biome.

**people**: `npcs/stalls.png` is done (hub furniture). NPCs stand beside the redrawn stations: check
them there (`scene.py hub`).

**doll**: done. A piece added later (another biome's cosmetics) is a row in a `redraw/doll_*.py` table; run
`doll_check.py` on it. Humanoid NPCs are composed from the doll's parts until their own sprites land.

## Inventory

<!-- inventory:begin -->
| Group | Done | Of |
| --- | --- | --- |
| Tilesets | 3 | 5 |
| Parallax | 9 | 15 |
| Enemies | 12 | 21 |
| Bosses | 2 | 4 |
| Props | 49 | 67 |
| NPC sprites | 0 | 12 |
| Portraits | 0 | 13 |
| UI kit | 0 | 10 |
| Paper doll | 14 | 14 |
| Icons | 32 | 32 |
| Title screen | 0 | 1 |
| Effects | 0 | 15 |
| Companions | 0 | 12 |
| Lodgings | 0 | 5 |

### Tilesets

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| crystal_tiles | 64 tiles | **done** | caverns |
| foundry_tiles | 64 tiles | todo | cinderworks |
| gale_tiles | 64 tiles | todo | galewell |
| ruins_tiles | 64 tiles | **done** | foundation |
| tide_tiles | 64 tiles | **done** | slackwater |

### Parallax

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| ruins_bg_far | 640x360 | **done** | foundation |
| ruins_bg_mid | 640x360 | **done** | foundation |
| ruins_bg_near | 640x360 | **done** | foundation |
| crystal_bg_far | 640x360 | **done** | caverns |
| crystal_bg_mid | 640x360 | **done** | caverns |
| crystal_bg_near | 640x360 | **done** | caverns |
| foundry_bg_far | 640x360 | todo | cinderworks |
| foundry_bg_mid | 640x360 | todo | cinderworks |
| foundry_bg_near | 640x360 | todo | cinderworks |
| gale_bg_far | 640x360 | todo | galewell |
| gale_bg_mid | 640x360 | todo | galewell |
| gale_bg_near | 640x360 | todo | galewell |
| tide_bg_far | 640x360 | **done** | slackwater |
| tide_bg_mid | 640x360 | **done** | slackwater |
| tide_bg_near | 640x360 | **done** | slackwater |

### Enemies

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| shellgrub | 15 frames | **done** | foundation |
| gloam_moth | 13 frames | **done** | foundation |
| bloomspitter, bloomspitter_glob | 15 frames + 8 fx | **done** | foundation |
| stonehorn | 27 frames | **done** | foundation |
| driplurk | 18 frames | **done** | foundation |
| anvilback | 24 frames | todo | cinderworks |
| slagworm | 25 frames | todo | cinderworks |
| cinderpot, cinderpot_bomb | 22 frames + 8 fx | todo | cinderworks |
| sparkmite | 13 frames | todo | cinderworks |
| galeshrike | 21 frames | todo | galewell |
| reelhook, reelhook_hook | 29 frames + 4 fx | todo | galewell |
| cairnwarden, cairnwarden_gust | 24 frames + 4 fx | todo | galewell |
| hushpiper | 25 frames | todo | galewell |
| hushmote | 13 frames | todo | galewell |
| wicklure | 19 frames | **done** | slackwater |
| ballastback | 27 frames | **done** | slackwater |
| knelljelly, knelljelly_ring | 22 frames + 5 fx | **done** | slackwater |
| inkcuttle, inkcuttle_bolt, inkcuttle_cloud | 19 frames + 6 fx | **done** | slackwater |
| oarsman, oarsman_wave | 31 frames + 4 fx | **done** | slackwater |
| brinechoir, brinechoir_note, brinechoir_puff | 28 frames + 8 fx | **done** | slackwater |
| ferrymaster, ferrymaster_lamp | 36 frames + 4 fx | **done** | slackwater |

### Bosses

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| colossus, colossus_orb, colossus_slam_fx | 24 frames + 16 fx | **done** | foundation |
| kilnwraith, kilnwraith_bolt, kilnwraith_flame | 43 frames + 12 fx | todo | cinderworks |
| soughmother, soughmother_lance, soughmother_debris, soughmother_wave | 122 frames + 16 fx | todo | galewell |
| falselight, falselight_barnacle, falselight_flare, falselight_wave, falselight_beam_flash | 144 frames + 19 fx | **done** | slackwater |

### Props

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| chest | 6 frames | **done** | foundation |
| checkpoint_shrine | 7 frames | **done** | foundation |
| gate | 7 frames | **done** | foundation |
| breakables | 12 frames | **done** | foundation |
| spikes | 7 frames | **done** | foundation |
| moving_platform | 2 frames | **done** | foundation |
| coin_drop | 6 frames | **done** | foundation |
| potion_drop | 12 frames | **done** | foundation |
| merchant | 4 frames | todo | people |
| signpost | 1 frames | **done** | foundation |
| lever | 5 frames | **done** | foundation |
| forge | 4 frames | **done** | foundation |
| stash_chest | 2 frames | **done** | foundation |
| notice_board | 4 frames | **done** | foundation |
| waypoint | 7 frames | **done** | foundation |
| steam_vent | 7 frames | todo | cinderworks |
| steam_column | 4 frames | todo | cinderworks |
| crumble_ledge | 10 frames | **done** | foundation |
| conveyor | 4 frames | todo | cinderworks |
| furnace | 4 frames | todo | cinderworks |
| anvil_stack | 1 frames | todo | cinderworks |
| crucible | 4 frames | todo | cinderworks |
| chain_hoist | 4 frames | todo | cinderworks |
| pipe_valve | 4 frames | todo | cinderworks |
| node_vein | 33 frames | **done** | foundation |
| node_plant | 37 frames | **done** | foundation |
| node_pool | 25 frames | **done** | foundation |
| node_scrap | 15 frames | **done** | foundation |
| kitchen_hearth | 4 frames | **done** | foundation |
| copper_still | 4 frames | **done** | foundation |
| campfire | 4 frames | **done** | foundation |
| event_beacon | 13 frames | **done** | foundation |
| gust_vane | 9 frames | todo | galewell |
| gust_streak | 1 frames | todo | galewell |
| updraft_grate | 5 frames | todo | galewell |
| updraft_column | 6 frames | todo | galewell |
| sounding_well | 8 frames | todo | galewell |
| windbanner | 6 frames | todo | galewell |
| chime_post | 4 frames | todo | galewell |
| rope_post | 1 frames | todo | galewell |
| trial_gate | 6 frames | **done** | foundation |
| trial_bell | 5 frames | **done** | caverns |
| trial_plate | 6 frames | **done** | caverns |
| trial_lantern | 12 frames | **done** | caverns |
| trial_altar | 7 frames | **done** | caverns |
| lodge_door | 4 frames | **done** | foundation |
| lodge_cart | 2 frames | **done** | foundation |
| lodge_ledger | 2 frames | todo | effects |
| dressing_mirror | 4 frames | **done** | foundation |
| gate_crystal | 7 frames | **done** | foundation |
| gate_foundry | 7 frames | **done** | foundation |
| gate_gale | 7 frames | **done** | foundation |
| gate_tide | 7 frames | **done** | slackwater |
| door_surround | 7 frames | **done** | foundation |
| water_surface | 6 frames | **done** | slackwater |
| water_bubble | 4 frames | **done** | slackwater |
| tide_gauge | 10 frames | **done** | slackwater |
| tide_bell | 7 frames | **done** | slackwater |
| drowned_light | 6 frames | **done** | slackwater |
| ferry_boat | 4 frames | **done** | slackwater |
| harbour_lamp | 4 frames | **done** | slackwater |
| wreck_rib | 1 frames | **done** | slackwater |
| mooring_post | 1 frames | **done** | slackwater |
| diving_bell | 4 frames | **done** | slackwater |
| net_rack | 4 frames | **done** | slackwater |
| lock_gate_wheel | 13 frames | **done** | slackwater |
| stalls | 6 frames | **done** | foundation |

### NPC sprites

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| wick | 8 frames | todo | people |
| bran | 8 frames | todo | people |
| odile | 8 frames | todo | people |
| hask | 8 frames | todo | people |
| tamsin | 8 frames | todo | people |
| fen | 8 frames | todo | people |
| jory | 8 frames | todo | people |
| nell | 8 frames | todo | people |
| corra | 8 frames | todo | people |
| marl | 8 frames | todo | people |
| dregs | 8 frames | todo | people |
| mott | 8 frames | todo | people |

### Portraits

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| bran | 2 cells | todo | people |
| corra | 2 cells | todo | people |
| fen | 2 cells | todo | people |
| hask | 2 cells | todo | people |
| jory | 2 cells | todo | people |
| mott | 2 cells | todo | people |
| nell | 2 cells | todo | people |
| odile | 2 cells | todo | people |
| pell | 2 cells | todo | people |
| tamsin | 2 cells | todo | people |
| wick | 2 cells | todo | people |
| marl | 2 cells | todo | people |
| dregs | 2 cells | todo | people |

### UI kit

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| npcs/marks (quest marks) | 16 frames | todo | ui |
| HUD: bar_fill_hp, bar_fill_mana, bar_fill_xp, bar_frame, health_pip_empty, health_pip_full, hud_plate, hud_portrait, hud_portrait_back, hud_icons, level_badge, ability_slot, cooldown_mask, status_frame, party_frame, nameplate | 16 files | todo | ui |
| glyphs: keycap, pad_glyphs, pointer, selector_0, selector_1 | 5 files | todo | ui |
| chat and emotes: chat_bubble, chat_tail, emotes, wheel_slot, wheel_slot_active | 5 files | todo | ui |
| panels, buttons, slots, tabs: button_hover, button_normal, button_pressed, panel, slot, slot_common, slot_epic, slot_legendary, slot_placeholder_accessory, slot_placeholder_bottom, slot_placeholder_cape, slot_placeholder_headgear, slot_placeholder_top, slot_placeholder_weapon, slot_rare, slot_selected, slot_uncommon, tab_active, tab_inactive, tooltip | 20 files | todo | ui |
| ui/kit: focus, hint, hud_strip, inset, row_hover, row_normal, row_selected, scroll_grabber, scroll_grabber_hover, scroll_track, toast | 11 files | todo | ui |
| ui/cosmetics badges | 20 cells | todo | ui |
| fonts: pixel_font_bold, pixel_font_large, pixel_font_large_outline, pixel_font_outline, pixel_font_regular | 5 x 95 glyphs | todo | ui |
| world map (drawn in nodes/world_map.rs, no sheet) | code | todo | ui |
| app icon (godot/icon.png, icon.py) | 1 file | todo | ui |

### Paper doll

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| cape | 28 variants x 80 frames | **done** | doll |
| hair_back | 15 variants x 80 frames | **done** | doll |
| body | 10 variants x 80 frames | **done** | doll |
| bottom | 31 variants x 80 frames | **done** | doll |
| top | 47 variants x 80 frames | **done** | doll |
| hip | 16 variants x 80 frames | **done** | doll |
| face | 21 variants x 80 frames | **done** | doll |
| mouth | 20 variants x 80 frames | **done** | doll |
| brows | 10 variants x 80 frames | **done** | doll |
| face_acc | 18 variants x 80 frames | **done** | doll |
| hair | 34 variants x 80 frames | **done** | doll |
| headgear | 47 variants x 80 frames | **done** | doll |
| weapon | 32 variants x 80 frames | **done** | doll |
| ui/cosmetics thumbs (derived) | 302 cells | **done** | doll |

### Icons

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| weapon_* | 8 cells | **done** | icons |
| headgear_* | 10 cells | **done** | icons |
| top_* | 10 cells | **done** | icons |
| bottom_* | 8 cells | **done** | icons |
| cape_* | 5 cells | **done** | icons |
| coin | 1 cells | **done** | icons |
| potion_* | 5 cells | **done** | icons |
| mat_* | 35 cells | **done** | icons |
| ore_* | 5 cells | **done** | icons |
| gem_* | 4 cells | **done** | icons |
| drop_* | 5 cells | **done** | icons |
| key_* | 3 cells | **done** | icons |
| scroll_* | 2 cells | **done** | icons |
| trinket_* | 3 cells | **done** | icons |
| dye_vial | 1 cells | **done** | icons |
| ability_* | 15 cells | **done** | icons |
| status_* | 6 cells | **done** | icons |
| relic_* | 37 cells | **done** | icons |
| lorestone | 1 cells | **done** | icons |
| unlock_* | 2 cells | **done** | icons |
| skill_* | 24 cells | **done** | icons |
| node_* | 23 cells | **done** | icons |
| herb_* | 8 cells | **done** | icons |
| fish_* | 9 cells | **done** | icons |
| bar_* | 6 cells | **done** | icons |
| meal_* | 12 cells | **done** | icons |
| feast_* | 4 cells | **done** | icons |
| tonic_* | 3 cells | **done** | icons |
| coat_* | 3 cells | **done** | icons |
| bomb_* | 5 cells | **done** | icons |
| recipe_note | 1 cells | **done** | icons |
| gear_* | 24 cells | **done** | icons |

### Title screen

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| title: menu_background, title_emblem, title_divider, card, card_selected | 5 files | todo | ui |

### Effects

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| slash_arc | 12 frames | todo | effects |
| hit_spark | 4 frames | todo | effects |
| dash_puff | 4 frames | todo | effects |
| land_dust | 4 frames | todo | effects |
| pickup_sparkle | 4 frames | todo | effects |
| death_poof | 6 frames | todo | effects |
| heal_aura | 6 frames | todo | effects |
| level_up | 6 frames | todo | effects |
| projectile_impact | 4 frames | todo | effects |
| loot_beam | 16 frames | todo | effects |
| damage_digits | 85 frames | todo | effects |
| ability_gale_lance | 4 frames | todo | effects |
| ability_sough_vortex | 6 frames | todo | effects |
| ability_updraft_whirl | 6 frames | todo | effects |
| lights and fog: fog_crystal, fog_foundry, fog_gale, fog_ruins, fog_tide, light_glint, light_l, light_m, light_s, shaft | 10 files | todo | effects |

### Companions

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| breath_wisp | 8 frames + glow | todo | effects |
| drowned_wisp | 8 frames + glow | todo | effects |
| ember_newt | 8 frames + glow | todo | effects |
| fathom_ray | 8 frames + glow | todo | effects |
| ferry_crab | 8 frames + glow | todo | effects |
| glow_moth | 8 frames + glow | todo | effects |
| ink_bat | 8 frames + glow | todo | effects |
| lantern_jelly | 8 frames + glow | todo | effects |
| moss_sprite | 8 frames + glow | todo | effects |
| pebble_snail | 8 frames + glow | todo | effects |
| potlid_crab | 8 frames + glow | todo | effects |
| spark | 8 frames + glow | todo | effects |

### Lodgings

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| furnishings | 83 drawings | todo | effects |
| walls | 6 drawings | todo | effects |
| floors | 6 drawings | todo | effects |
| trophies | 8 drawings | todo | effects |
| trophy_board | 1 drawings | todo | effects |
<!-- inventory:end -->
