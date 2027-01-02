# Art pass tracker

The whole game has been redrawn in the style of [ART_STYLE.md](ART_STYLE.md). This page lists
every art asset and which session owns it. The tables are written by
`python3 tools/artgen/inventory.py` from the shipped manifests and the `redraw/` modules: don't
edit them by hand, and after a merge run it again.

## Sessions

| Session | Owns | State |
| --- | --- | --- |
| foundation | style guide, art kit, tooling; hub, Mossy Ruins, doors and gates of every biome, the Lantern Colossus | done |
| caverns | Crystal Caverns tiles and parallax; Lantern Trials room props | done |
| cinderworks | Cinderworks tiles, parallax, props, four enemies, the Kilnwraith | done |
| galewell | Galewell tiles, parallax, props, five enemies, the Soughmother | done |
| people | 15 portraits, 14 NPC sprites, the merchant (Pell) | done |
| slackwater | the Slackwater: tiles, parallax, props, enemies, the Falselight, its icons and cosmetics; companions, furnishings, fog, badge and map plate follow the sets above (`companions_tide.py`, `furnish_tide.py`, `lights.py`, `ui_marks.py`, `ui_map.py`) | done |
| plumbless | the Plumbless: tiles, parallax, props, gate, nodes, Edda and Farthing, its foes and icons; markers, door surround, fog and map plate follow the sets above | done |
| eaves | the Eaves: tiles, parallax, props, gate, nodes, its foes and icons; markers, door surround, fog, atmosphere and map plate follow the sets above | done |
| doll | all paper-doll variants on the redrawn poses, thumbnails | done |
| icons | the 252-cell icon atlas | done |
| ui | frames, buttons, HUD, glyphs, fonts, badges, quest marks, title screen, world map | done |
| effects | effect sheets, lights and fog, companions, lodgings | done |

A biome added on another branch is owned by the session that adds it.

## Rules for every session

- Ship complete sets. A half-redrawn set looks worse than an old one.
- One new module per subject in `tools/artgen/redraw/`. Don't edit `artkit.py` ramps or the
  layouts in `layout.json`; new helpers in the kit are fine.
- Delete the old drawing code of what you replaced (not of shared helpers others still call).
- Report with `compare.py` sheets, and look at the result in the real game.
- Starting points from the bake-off that this pass has not used yet are on the branch
  `claude/art-bakeoff` under `tools/artgen/bakeoff/`:
  `icons_ui_frames.py` (brass UI set). Its report names their weak points.

## Notes for single sessions

**ui**: done; the style is in [art/UI_STYLE.md](art/UI_STYLE.md), the pieces in [UI.md](UI.md#the-kit).
Art that lies on the interface (item icons, portraits, thumbnails) sits on dark wells: `#1b1324` in
slots, `#514a62` in the wardrobe. The feed box in `hud.rs` is 90 px high; captions (`captions.rs`) end at
y = 226 and are 260 px wide.

**caverns, cinderworks, galewell**: enemies' wind-up poses are held by the engine
(`crates/sim/src/enemy_ai/pose.rs` lists which row and frames), so draw those frames as the strongest poses
of the sheet. The Shellgrub, Gloam Moth, Bloomspitter, Driplurk and Stonehorn also appear in the
caverns: they are done. The resource node sheets are done for every biome.

**people**: done, on `redraw/people_kit.py`. A new NPC gets a module of its own on that kit
([ART_STYLE.md](ART_STYLE.md), "People") and a row at the end of `PORTRAIT_ROWS`.

**doll**: done. A piece added later (another biome's cosmetics) is a row in a `redraw/doll_*.py` table; run
`doll_check.py` on it.

**signposts, waypoints and shrines**: each biome has its own (`redraw/markers.py`; the ruins' in `ruins_props.py`), looked up
like the gates (`biome_sheet` in `nodes/props.rs`). A new biome shows the ruins' until it has sheets.

## Inventory

<!-- inventory:begin -->
| Group | Done | Of |
| --- | --- | --- |
| Tilesets | 7 | 7 |
| Parallax | 33 | 33 |
| Enemies | 83 | 83 |
| Bosses | 22 | 22 |
| Props | 126 | 126 |
| NPC sprites | 16 | 16 |
| Portraits | 17 | 17 |
| UI kit | 11 | 11 |
| Paper doll | 14 | 14 |
| Icons | 34 | 34 |
| Title screen | 1 | 1 |
| Effects | 129 | 129 |
| Companions | 26 | 26 |
| Lodgings | 5 | 5 |

### Tilesets

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| crystal_tiles | 64 tiles | **done** | caverns |
| dusk_tiles | 64 tiles | **done** | plumbless |
| eaves_tiles | 64 tiles | **done** | eaves |
| foundry_tiles | 64 tiles | **done** | cinderworks |
| gale_tiles | 64 tiles | **done** | galewell |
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
| foundry_bg_far | 640x360 | **done** | cinderworks |
| foundry_bg_mid | 640x360 | **done** | cinderworks |
| foundry_bg_near | 640x360 | **done** | cinderworks |
| gale_bg_far | 640x360 | **done** | galewell |
| gale_bg_mid | 640x360 | **done** | galewell |
| gale_bg_near | 640x360 | **done** | galewell |
| tide_bg_far | 640x360 | **done** | slackwater |
| tide_bg_mid | 640x360 | **done** | slackwater |
| tide_bg_near | 640x360 | **done** | slackwater |
| dusk_bg_far | 640x360 | **done** | plumbless |
| dusk_bg_mid | 640x360 | **done** | plumbless |
| dusk_bg_near | 640x360 | **done** | plumbless |
| eaves_bg_far | 640x360 | **done** | eaves |
| eaves_bg_mid | 640x360 | **done** | eaves |
| eaves_bg_near | 640x360 | **done** | eaves |
| eaves_bg_mid_the_landing | 640x360 | **done** | eaves |
| eaves_bg_near_the_landing | 640x360 | **done** | eaves |
| eaves_bg_mid_long_rope | 640x360 | **done** | eaves |
| eaves_bg_near_long_rope | 640x360 | **done** | eaves |
| eaves_bg_mid_rafter_walk | 640x360 | **done** | eaves |
| eaves_bg_near_rafter_walk | 640x360 | **done** | eaves |
| eaves_bg_mid_lumber_room | 640x360 | **done** | eaves |
| eaves_bg_near_lumber_room | 640x360 | **done** | eaves |
| eaves_bg_mid_clock_case | 640x360 | **done** | eaves |
| eaves_bg_near_clock_case | 640x360 | **done** | eaves |
| eaves_bg_mid_last_shutter | 640x360 | **done** | eaves |
| eaves_bg_near_last_shutter | 640x360 | **done** | eaves |

### Enemies

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| shellgrub | 67 frames | **done** | foundation |
| gloam_moth | 67 frames | **done** | foundation |
| bloomspitter, bloomspitter_glob | 54 frames + 8 fx | **done** | foundation |
| stonehorn | 88 frames | **done** | foundation |
| driplurk | 78 frames | **done** | foundation |
| anvilback | 73 frames | **done** | cinderworks |
| slagworm | 54 frames | **done** | cinderworks |
| cinderpot, cinderpot_bomb | 66 frames + 8 fx | **done** | cinderworks |
| sparkmite | 59 frames | **done** | cinderworks |
| galeshrike | 69 frames | **done** | galewell |
| reelhook, reelhook_hook | 75 frames + 4 fx | **done** | galewell |
| cairnwarden, cairnwarden_gust | 70 frames + 4 fx | **done** | galewell |
| hushpiper | 75 frames | **done** | galewell |
| hushmote | 58 frames | **done** | galewell |
| wicklure | 57 frames | **done** | slackwater |
| ballastback | 73 frames | **done** | slackwater |
| knelljelly, knelljelly_ring | 68 frames + 5 fx | **done** | slackwater |
| inkcuttle, inkcuttle_bolt, inkcuttle_cloud | 69 frames + 6 fx | **done** | slackwater |
| oarsman, oarsman_wave | 80 frames + 4 fx | **done** | slackwater |
| brinechoir, brinechoir_note, brinechoir_puff | 84 frames + 8 fx | **done** | slackwater |
| ferrymaster, ferrymaster_lamp | 90 frames + 4 fx | **done** | slackwater |
| thudkin, thudkin_wave | 71 frames + 4 fx | **done** | plumbless |
| glintwing, glintwing_bolt | 63 frames + 4 fx | **done** | plumbless |
| lacuna, lacuna_ring | 81 frames + 4 fx | **done** | plumbless |
| assayer, assayer_weight | 95 frames + 4 fx | **done** | plumbless |
| lintelhob | 72 frames | **done** | plumbless |
| lodehulk, lodehulk_ring | 72 frames + 5 fx | **done** | plumbless |
| splicer | 72 frames | **done** | plumbless |
| dustkin | 77 frames | **done** | eaves |
| douser, douser_mark | 96 frames + 4 fx | **done** | eaves |
| castor | 79 frames | **done** | eaves |
| pincushion, pincushion_pin | 89 frames + 4 fx | **done** | eaves |
| quarterjack, quarterjack_ring | 89 frames + 4 fx | **done** | eaves |
| tollbar, tollbar_coin | 106 frames + 4 fx | **done** | its own session |
| clapper, clapper_wave | 106 frames + 4 fx | **done** | its own session |
| siphon, siphon_glob, siphon_wash | 103 frames + 8 fx | **done** | its own session |
| eavesdrop, eavesdrop_shriek | 105 frames + 4 fx | **done** | its own session |
| wickweaver, wickweaver_wax | 89 frames + 4 fx | **done** | its own session |
| sevenfold, sevenfold_shard | 96 frames + 3 fx | **done** | its own session |
| echoheron, echoheron_ripple, echoheron_note | 106 frames + 10 fx | **done** | its own session |
| clutchstone, clutchstone_chip | 115 frames + 4 fx | **done** | its own session |
| snuffer, snuffer_smoke | 106 frames + 4 fx | **done** | its own session |
| grist, grist_clinker | 106 frames + 4 fx | **done** | its own session |
| slagwife, slagwife_gob, slagwife_pool | 106 frames + 10 fx | **done** | its own session |
| wheeze, wheeze_spark | 104 frames + 4 fx | **done** | its own session |
| strongbox, strongbox_wave, strongbox_ember | 104 frames + 8 fx | **done** | its own session |
| gantry, gantry_wave, gantry_ingot | 96 frames + 8 fx | **done** | its own session |
| kiteabbot, kiteabbot_slip | 92 frames + 4 fx | **done** | its own session |
| weathercock, weathercock_quill | 105 frames + 3 fx | **done** | its own session |
| cantor, cantor_chime | 106 frames + 6 fx | **done** | its own session |
| standard, standard_wave, standard_banner | 106 frames + 8 fx | **done** | its own session |
| saintnobody, saintnobody_hand | 107 frames + 8 fx | **done** | its own session |
| saltwidow, saltwidow_tear, saltwidow_statue | 107 frames + 12 fx | **done** | its own session |
| divernought, divernought_silt, divernought_bubble | 105 frames + 8 fx | **done** | its own session |
| stairwright, stairwright_step | 107 frames + 7 fx | **done** | its own session |
| upstairs, upstairs_plaster | 101 frames + 5 fx | **done** | its own session |
| deadweight, deadweight_wave | 98 frames + 4 fx | **done** | its own session |
| cutpurse | 71 frames | **done** | its own session |
| mosswink | 66 frames | **done** | its own session |
| crumbcaller | 60 frames | **done** | its own session |
| glasshare | 72 frames | **done** | its own session |
| stillshard | 66 frames | **done** | its own session |
| tuningtoad | 59 frames | **done** | its own session |
| cinderstoat | 72 frames | **done** | its own session |
| coldcoal | 66 frames | **done** | its own session |
| ratchethen | 60 frames | **done** | its own session |
| windhopper | 72 frames | **done** | its own session |
| prayerleaf | 66 frames | **done** | its own session |
| loftling | 60 frames | **done** | its own session |
| brassshrimp | 72 frames | **done** | its own session |
| mockpearl | 66 frames | **done** | its own session |
| shoalmother | 59 frames | **done** | its own session |
| strayounce | 72 frames | **done** | its own session |
| keyhole | 66 frames | **done** | its own session |
| threadbare | 59 frames | **done** | its own session |
| bellpull, bellpull_dust | 102 frames + 5 fx | **done** | its own session |
| silverfish | 73 frames | **done** | its own session |
| buttonjar | 67 frames | **done** | its own session |
| dinnergong | 63 frames | **done** | its own session |
| fathom_knot, fathom_stone, fathom_wreck, fathom_wave | 20 frames + 28 fx | **done** | its own session |
| fathom_snag | 20 frames | **done** | its own session |
| fathom_line | 20 frames | **done** | its own session |
| ravel | 20 frames | **done** | its own session |

### Bosses

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| colossus, colossus_orb, colossus_slam_fx | 24 frames + 16 fx | **done** | foundation |
| kilnwraith, kilnwraith_bolt, kilnwraith_flame | 43 frames + 12 fx | **done** | cinderworks |
| soughmother, soughmother_lance, soughmother_debris, soughmother_wave | 122 frames + 16 fx | **done** | galewell |
| falselight, falselight_barnacle, falselight_flare, falselight_wave, falselight_beam_flash | 144 frames + 19 fx | **done** | slackwater |
| counterpoise, counterpoise_weight, counterpoise_plumb, counterpoise_wave | 151 frames + 16 fx | **done** | plumbless |
| swathe | 75 frames | **done** | eaves |
| caretaker, caretaker_mothball, caretaker_dust, caretaker_wave, caretaker_cap, caretaker_cone, caretaker_sheet | 317 frames + 52 fx | **done** | eaves |
| tangle, tangle_root | 96 frames + 7 fx | **done** | its own session |
| heldbreath, heldbreath_gust | 95 frames + 4 fx | **done** | its own session |
| sluicejaw, sluicejaw_jet | 110 frames + 4 fx | **done** | its own session |
| figurehead, figurehead_splinter, figurehead_anchor | 106 frames + 6 fx | **done** | its own session |
| linewalker, linewalker_bob | 113 frames + 3 fx | **done** | its own session |
| tallboy, tallboy_sock, tallboy_wave, tallboy_heap | 114 frames + 13 fx | **done** | its own session |
| wingchair, wingchair_wave | 113 frames + 4 fx | **done** | its own session |
| housemartlet, housemartlet_loot, housemartlet_nest | 97 frames + 13 fx | **done** | its own session |
| halfpast, halfpast_hand | 98 frames + 4 fx | **done** | its own session |
| fathom_keeping | 21 frames | **done** | its own session |
| colossus_afterlit, afterlit_lamp | 46 frames + 12 fx | **done** | its own session |
| kilnwraith_afterlit, afterlit_bubble, afterlit_door | 65 frames + 16 fx | **done** | its own session |
| soughmother_afterlit, afterlit_plume | 144 frames + 10 fx | **done** | its own session |
| falselight_afterlit, afterlit_blast | 166 frames + 4 fx | **done** | its own session |
| counterpoise_afterlit | 173 frames | **done** | its own session |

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
| merchant | 4 frames | **done** | people |
| signpost | 1 frames | **done** | foundation |
| lever | 5 frames | **done** | foundation |
| forge | 4 frames | **done** | foundation |
| stash_chest | 2 frames | **done** | foundation |
| notice_board | 4 frames | **done** | foundation |
| waypoint | 7 frames | **done** | foundation |
| steam_vent | 7 frames | **done** | cinderworks |
| steam_column | 4 frames | **done** | cinderworks |
| crumble_ledge | 10 frames | **done** | foundation |
| conveyor | 4 frames | **done** | cinderworks |
| furnace | 4 frames | **done** | cinderworks |
| anvil_stack | 1 frames | **done** | cinderworks |
| crucible | 4 frames | **done** | cinderworks |
| chain_hoist | 4 frames | **done** | cinderworks |
| pipe_valve | 4 frames | **done** | cinderworks |
| node_vein | 41 frames | **done** | foundation |
| node_plant | 45 frames | **done** | foundation |
| node_pool | 33 frames | **done** | foundation |
| node_scrap | 19 frames | **done** | foundation |
| kitchen_hearth | 4 frames | **done** | foundation |
| copper_still | 4 frames | **done** | foundation |
| campfire | 4 frames | **done** | foundation |
| event_beacon | 13 frames | **done** | foundation |
| gust_vane | 9 frames | **done** | galewell |
| gust_streak | 1 frames | **done** | galewell |
| updraft_grate | 5 frames | **done** | galewell |
| updraft_column | 6 frames | **done** | galewell |
| sounding_well | 8 frames | **done** | galewell |
| windbanner | 6 frames | **done** | galewell |
| chime_post | 4 frames | **done** | galewell |
| rope_post | 1 frames | **done** | galewell |
| trial_gate | 6 frames | **done** | foundation |
| trial_bell | 5 frames | **done** | caverns |
| trial_plate | 6 frames | **done** | caverns |
| trial_lantern | 12 frames | **done** | caverns |
| trial_altar | 7 frames | **done** | caverns |
| lodge_door | 4 frames | **done** | foundation |
| lodge_cart | 2 frames | **done** | foundation |
| market_stall | 6 frames | **done** | foundation |
| friends_chest | 5 frames | **done** | foundation |
| lodge_ledger | 2 frames | **done** | effects |
| dressing_mirror | 4 frames | **done** | foundation |
| gate_crystal | 7 frames | **done** | foundation |
| gate_foundry | 7 frames | **done** | foundation |
| gate_gale | 7 frames | **done** | foundation |
| gate_tide | 7 frames | **done** | slackwater |
| door_surround | 9 frames | **done** | foundation |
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
| signpost_crystal | 1 frames | **done** | foundation |
| waypoint_crystal | 7 frames | **done** | foundation |
| signpost_foundry | 1 frames | **done** | foundation |
| waypoint_foundry | 7 frames | **done** | foundation |
| signpost_gale | 1 frames | **done** | foundation |
| waypoint_gale | 7 frames | **done** | foundation |
| signpost_tide | 1 frames | **done** | foundation |
| waypoint_tide | 7 frames | **done** | foundation |
| gate_dusk | 7 frames | **done** | plumbless |
| plumb_line | 11 frames | **done** | plumbless |
| turn_chime | 7 frames | **done** | plumbless |
| hung_lamp | 4 frames | **done** | plumbless |
| rigger_winch | 1 frames | **done** | plumbless |
| lead_stack | 1 frames | **done** | plumbless |
| inverted_door | 1 frames | **done** | plumbless |
| star_jar | 4 frames | **done** | plumbless |
| scale_pan | 1 frames | **done** | plumbless |
| slab_chain | 1 frames | **done** | plumbless |
| signpost_dusk | 1 frames | **done** | foundation |
| waypoint_dusk | 7 frames | **done** | foundation |
| checkpoint_shrine_crystal | 7 frames | **done** | foundation |
| checkpoint_shrine_foundry | 7 frames | **done** | foundation |
| checkpoint_shrine_gale | 7 frames | **done** | foundation |
| checkpoint_shrine_tide | 7 frames | **done** | foundation |
| checkpoint_shrine_dusk | 7 frames | **done** | foundation |
| dust_ledge | 24 frames | **done** | eaves |
| wakelamp | 10 frames | **done** | eaves |
| sheeted_armchair | 1 frames | **done** | eaves |
| sheeted_table | 1 frames | **done** | eaves |
| hat_stand | 1 frames | **done** | eaves |
| loft_trunk | 1 frames | **done** | eaves |
| book_stack | 1 frames | **done** | eaves |
| loft_ladder | 1 frames | **done** | eaves |
| great_reel | 1 frames | **done** | eaves |
| button_pile | 1 frames | **done** | eaves |
| linen_pile | 1 frames | **done** | eaves |
| jar_of_buttons | 1 frames | **done** | eaves |
| broken_toy | 1 frames | **done** | eaves |
| stopped_clock | 1 frames | **done** | eaves |
| slatted_hatch | 1 frames | **done** | eaves |
| nailed_note | 1 frames | **done** | eaves |
| hung_coat | 1 frames | **done** | eaves |
| clock_weight | 1 frames | **done** | eaves |
| great_rope | 1 frames | **done** | eaves |
| pendulum | 1 frames | **done** | eaves |
| cobweb_corner | 1 frames | **done** | eaves |
| spikes_eaves | 7 frames | **done** | eaves |
| gate_eaves | 7 frames | **done** | eaves |
| signpost_eaves | 1 frames | **done** | foundation |
| waypoint_eaves | 7 frames | **done** | foundation |
| checkpoint_shrine_eaves | 7 frames | **done** | foundation |
| low_lamp | 16 frames | **done** | foundation |
| landing_winch | 9 frames | **done** | foundation |
| landing_bell | 7 frames | **done** | foundation |
| low_line | 2 frames | **done** | foundation |
| lost_lantern | 8 frames | **done** | foundation |
| afterlight | 14 frames | **done** | foundation |
| stalls | 12 frames | **done** | foundation |

### NPC sprites

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| wick | 8 frames | **done** | people |
| bran | 8 frames | **done** | people |
| odile | 8 frames | **done** | people |
| hask | 8 frames | **done** | people |
| tamsin | 8 frames | **done** | people |
| fen | 8 frames | **done** | people |
| jory | 8 frames | **done** | people |
| nell | 8 frames | **done** | people |
| corra | 8 frames | **done** | people |
| marl | 8 frames | **done** | people |
| dregs | 8 frames | **done** | people |
| edda | 8 frames | **done** | people |
| farthing | 8 frames | **done** | people |
| nan | 8 frames | **done** | people |
| whisk | 8 frames | **done** | people |
| mott | 8 frames | **done** | people |

### Portraits

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| bran | 2 cells | **done** | people |
| corra | 2 cells | **done** | people |
| fen | 2 cells | **done** | people |
| hask | 2 cells | **done** | people |
| jory | 2 cells | **done** | people |
| mott | 2 cells | **done** | people |
| nell | 2 cells | **done** | people |
| odile | 2 cells | **done** | people |
| pell | 2 cells | **done** | people |
| tamsin | 2 cells | **done** | people |
| wick | 2 cells | **done** | people |
| marl | 2 cells | **done** | people |
| dregs | 2 cells | **done** | people |
| edda | 2 cells | **done** | people |
| farthing | 2 cells | **done** | people |
| nan | 2 cells | **done** | people |
| whisk | 2 cells | **done** | people |

### UI kit

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| npcs/marks (quest marks) | 16 frames | **done** | ui |
| save slots: card, card_selected | 2 files | **done** | ui |
| HUD: bar_fill_hp, bar_fill_mana, bar_fill_xp, bar_frame, health_pip_empty, health_pip_full, hud_plate, hud_portrait, hud_portrait_back, hud_icons, level_badge, ability_slot, cooldown_mask, status_frame, party_frame, nameplate | 16 files | **done** | ui |
| glyphs: keycap, pad_glyphs, pointer, selector_0, selector_1 | 5 files | **done** | ui |
| chat and emotes: chat_bubble, chat_tail, emotes, wheel_slot, wheel_slot_active | 5 files | **done** | ui |
| panels, buttons, slots, tabs: bar_fill_kindle, button_disabled, button_hover, button_normal, button_pressed, cell, cell_hover, deeds, giant_marks, hud_glow, hud_quiver, panel, slot, slot_common, slot_epic, slot_hover, slot_legendary, slot_placeholder_accessory, slot_placeholder_bottom, slot_placeholder_cape, slot_placeholder_headgear, slot_placeholder_top, slot_placeholder_weapon, slot_rare, slot_selected, slot_uncommon, sound_signs, tab_active, tab_hover, tab_inactive, tooltip | 31 files | **done** | ui |
| ui/kit: arrow, boss_frame, check_off, check_on, edit, edit_focus, focus, hint, hud_strip, inset, pip_off, pip_on, prompt, row_hover, row_normal, row_selected, scroll_grabber, scroll_grabber_hover, scroll_track, separator, slider, slider_fill, slider_grabber, slider_grabber_hover, toast | 25 files | **done** | ui |
| ui/cosmetics badges | 28 cells | **done** | ui |
| fonts: pixel_font_bold, pixel_font_large, pixel_font_large_outline, pixel_font_largest, pixel_font_outline, pixel_font_regular | 6 x 95 glyphs | **done** | ui |
| world map (ui/map, nodes/world_map.rs) | 16 files | **done** | ui |
| app icon (godot/icon.png, icon.py) | 1 file | **done** | ui |

### Paper doll

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| cape | 42 variants x 128 frames | **done** | doll |
| hair_back | 15 variants x 128 frames | **done** | doll |
| body | 10 variants x 128 frames | **done** | doll |
| bottom | 36 variants x 128 frames | **done** | doll |
| top | 58 variants x 128 frames | **done** | doll |
| hip | 21 variants x 128 frames | **done** | doll |
| face | 21 variants x 128 frames | **done** | doll |
| mouth | 20 variants x 128 frames | **done** | doll |
| brows | 10 variants x 128 frames | **done** | doll |
| face_acc | 21 variants x 128 frames | **done** | doll |
| hair | 34 variants x 128 frames | **done** | doll |
| headgear | 59 variants x 128 frames | **done** | doll |
| weapon | 100 variants x 128 frames | **done** | doll |
| ui/cosmetics thumbs (derived) | 302 cells | **done** | doll |

### Icons

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| weapon_* | 56 cells | **done** | icons |
| headgear_* | 10 cells | **done** | icons |
| top_* | 10 cells | **done** | icons |
| bottom_* | 8 cells | **done** | icons |
| cape_* | 5 cells | **done** | icons |
| coin | 1 cells | **done** | icons |
| potion_* | 5 cells | **done** | icons |
| mat_* | 53 cells | **done** | icons |
| ore_* | 7 cells | **done** | icons |
| gem_* | 4 cells | **done** | icons |
| drop_* | 5 cells | **done** | icons |
| key_* | 3 cells | **done** | icons |
| scroll_* | 2 cells | **done** | icons |
| trinket_* | 3 cells | **done** | icons |
| dye_vial | 1 cells | **done** | icons |
| ability_* | 15 cells | **done** | icons |
| status_* | 7 cells | **done** | icons |
| relic_* | 67 cells | **done** | icons |
| lorestone | 1 cells | **done** | icons |
| unlock_* | 2 cells | **done** | icons |
| skill_* | 30 cells | **done** | icons |
| node_* | 25 cells | **done** | icons |
| herb_* | 10 cells | **done** | icons |
| fish_* | 13 cells | **done** | icons |
| bar_* | 8 cells | **done** | icons |
| meal_* | 16 cells | **done** | icons |
| feast_* | 6 cells | **done** | icons |
| tonic_* | 5 cells | **done** | icons |
| coat_* | 3 cells | **done** | icons |
| bomb_* | 7 cells | **done** | icons |
| recipe_note | 1 cells | **done** | icons |
| gear_* | 107 cells | **done** | icons |
| glint | 1 cells | **done** | icons |
| set_* | 5 cells | **done** | icons |

### Title screen

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| title: menu_background, title_logo | 2 files | **done** | ui |

### Effects

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| ability_cinder_bolt | 4 frames | **done** | effects |
| ability_gale_lance | 4 frames | **done** | effects |
| ability_glare_burst | 6 frames | **done** | effects |
| ability_glare_lure | 8 frames | **done** | effects |
| ability_gyre_cut | 6 frames | **done** | effects |
| ability_lantern_pulse | 6 frames | **done** | effects |
| ability_moonhook | 4 frames | **done** | effects |
| ability_quickening_chime | 6 frames | **done** | effects |
| ability_rime_thistle | 6 frames | **done** | effects |
| ability_rootquake | 6 frames | **done** | effects |
| ability_sough_rim | 6 frames | **done** | effects |
| ability_sough_vortex | 6 frames | **done** | effects |
| ability_spore_veil | 6 frames | **done** | effects |
| ability_updraft_rim | 6 frames | **done** | effects |
| ability_updraft_whirl | 6 frames | **done** | effects |
| ability_wisp_step | 10 frames | **done** | effects |
| aim_dot | 12 frames | **done** | effects |
| barkward_shell | 4 frames | **done** | effects |
| brim_wave | 4 frames | **done** | effects |
| cast_focus | 12 frames | **done** | effects |
| cast_gather | 4 frames | **done** | effects |
| charge_ready | 4 frames | **done** | effects |
| coal | 4 frames | **done** | effects |
| damage_digits | 85 frames | **done** | effects |
| dash_puff | 4 frames | **done** | effects |
| death_poof | 6 frames | **done** | effects |
| discovery | 6 frames | **done** | effects |
| duel_chalk | 4 frames | **done** | effects |
| duel_count | 4 frames | **done** | effects |
| duel_dodge | 4 frames | **done** | effects |
| duel_place | 4 frames | **done** | effects |
| duel_post | 4 frames | **done** | effects |
| dusk_fall | 8 frames | **done** | effects |
| enemy_spawn | 6 frames | **done** | effects |
| glint_rich | 6 frames | **done** | effects |
| glow_bright | 6 frames | **done** | effects |
| glow_gutter | 6 frames | **done** | effects |
| heal_aura | 6 frames | **done** | effects |
| hit_spark | 4 frames | **done** | effects |
| hit_sparks | 20 frames | **done** | effects |
| hostile_blast | 8 frames | **done** | effects |
| hostile_impact | 4 frames | **done** | effects |
| hostile_slam | 8 frames | **done** | effects |
| hunt_mark | 4 frames | **done** | effects |
| jump_dust | 4 frames | **done** | effects |
| kindred_strike | 5 frames | **done** | effects |
| knot | 8 frames | **done** | effects |
| knot_snap | 5 frames | **done** | effects |
| land_dust | 4 frames | **done** | effects |
| landing_mark | 4 frames | **done** | effects |
| level_up | 6 frames | **done** | effects |
| limn_mark | 4 frames | **done** | effects |
| limn_strike | 5 frames | **done** | effects |
| loose_arbalest | 12 frames | **done** | effects |
| loose_bow | 12 frames | **done** | effects |
| loose_sling | 12 frames | **done** | effects |
| loot_beam | 16 frames | **done** | effects |
| loot_drop | 24 frames | **done** | effects |
| mend_channel | 16 frames | **done** | effects |
| named_axe | 4 frames | **done** | effects |
| named_brace | 3 frames | **done** | effects |
| named_drop | 6 frames | **done** | effects |
| named_echo | 5 frames | **done** | effects |
| named_feathers | 6 frames | **done** | effects |
| named_glint | 5 frames | **done** | effects |
| named_hold | 4 frames | **done** | effects |
| named_knock | 5 frames | **done** | effects |
| named_mark | 5 frames | **done** | effects |
| named_mend | 6 frames | **done** | effects |
| named_mote | 4 frames | **done** | effects |
| named_pocket | 3 frames | **done** | effects |
| named_quake | 6 frames | **done** | effects |
| named_reach | 6 frames | **done** | effects |
| named_rewind | 8 frames | **done** | effects |
| named_shade | 4 frames | **done** | effects |
| named_shade_cut | 5 frames | **done** | effects |
| named_shell_burst | 6 frames | **done** | effects |
| named_standin | 4 frames | **done** | effects |
| named_theft | 7 frames | **done** | effects |
| named_wings | 4 frames | **done** | effects |
| needle | 20 frames | **done** | effects |
| pickup_sparkle | 4 frames | **done** | effects |
| ping_marks | 16 frames | **done** | effects |
| plate_latch | 9 frames | **done** | effects |
| projectile_impact | 4 frames | **done** | effects |
| rest | 14 frames | **done** | effects |
| revive | 8 frames | **done** | effects |
| shot_arrow | 20 frames | **done** | effects |
| shot_arrow_full | 20 frames | **done** | effects |
| shot_bolt | 20 frames | **done** | effects |
| shot_bolt_full | 20 frames | **done** | effects |
| shot_hit | 12 frames | **done** | effects |
| shot_shard | 4 frames | **done** | effects |
| shot_stone | 4 frames | **done** | effects |
| shot_stone_full | 4 frames | **done** | effects |
| shot_stone_hot | 4 frames | **done** | effects |
| shot_stuck | 12 frames | **done** | effects |
| skill_up | 6 frames | **done** | effects |
| slash_arc | 12 frames | **done** | effects |
| slash_axe | 24 frames | **done** | effects |
| slash_dagger | 24 frames | **done** | effects |
| slash_hammer | 24 frames | **done** | effects |
| slash_long_blade | 24 frames | **done** | effects |
| slash_scythe | 24 frames | **done** | effects |
| slash_short_blade | 24 frames | **done** | effects |
| slash_spear | 24 frames | **done** | effects |
| slash_staff | 24 frames | **done** | effects |
| sling_whirl | 6 frames | **done** | effects |
| smoulder | 16 frames | **done** | effects |
| smoulder_flare | 5 frames | **done** | effects |
| smoulder_light | 4 frames | **done** | effects |
| smoulder_out | 6 frames | **done** | effects |
| special_cleaving_whirl | 6 frames | **done** | effects |
| special_crescent_wave | 4 frames | **done** | effects |
| special_earthsplitter | 4 frames | **done** | effects |
| special_ember_burst | 6 frames | **done** | effects |
| special_lunge | 4 frames | **done** | effects |
| special_riposte_flurry | 6 frames | **done** | effects |
| status_marks | 24 frames | **done** | effects |
| stone_burst | 5 frames | **done** | effects |
| stone_skip | 12 frames | **done** | effects |
| tether_bead | 8 frames | **done** | effects |
| wall_dust | 4 frames | **done** | effects |
| warn_mark | 4 frames | **done** | effects |
| wisp | 12 frames | **done** | effects |
| wisp_burst | 6 frames | **done** | effects |
| wisp_out | 5 frames | **done** | effects |
| wisp_trail | 5 frames | **done** | effects |
| lights and fog: fog_crystal, fog_dusk, fog_eaves, fog_foundry, fog_gale, fog_ruins, fog_tide, light_glint, light_l, light_m, light_s, shaft | 12 files | **done** | effects |

### Companions

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| accessories (bow, bell, lantern, scarf, sprig, crown, moss_monocle, shard_pin, ember_stud, prayer_tag, pearl_drop, latch_key, odd_button) | 13 x 4 frames + glow | **done** | effects |
| breath_wisp | 16 frames x 4 colours + glow | **done** | effects |
| crumb_mouse | 16 frames x 4 colours + glow | **done** | effects |
| drowned_wisp | 16 frames x 4 colours + glow | **done** | effects |
| ember_newt | 16 frames x 4 colours + glow | **done** | effects |
| fathom_ray | 16 frames x 4 colours + glow | **done** | effects |
| ferry_crab | 16 frames x 4 colours + glow | **done** | effects |
| geode_urchin | 16 frames x 4 colours + glow | **done** | effects |
| glow_moth | 16 frames x 4 colours + glow | **done** | effects |
| ink_bat | 16 frames x 4 colours + glow | **done** | effects |
| kiteling | 16 frames x 4 colours + glow | **done** | effects |
| lamp_bearer | 16 frames x 4 colours + glow | **done** | effects |
| lantern_jelly | 16 frames x 4 colours + glow | **done** | effects |
| lily_hopper | 16 frames x 4 colours + glow | **done** | effects |
| moss_sprite | 16 frames x 4 colours + glow | **done** | effects |
| nightlight | 16 frames x 4 colours + glow | **done** | effects |
| pebble_snail | 16 frames x 4 colours + glow | **done** | effects |
| pennyweight | 16 frames x 4 colours + glow | **done** | effects |
| potlid_crab | 16 frames x 4 colours + glow | **done** | effects |
| ravel | 16 frames x 4 colours + glow | **done** | effects |
| rivet_beetle | 16 frames x 4 colours + glow | **done** | effects |
| spark | 16 frames x 4 colours + glow | **done** | effects |
| thistle_wren | 16 frames x 4 colours + glow | **done** | effects |
| tuffet | 16 frames x 4 colours + glow | **done** | effects |
| vigil_owl | 16 frames x 4 colours + glow | **done** | effects |
| wickling | 16 frames x 4 colours + glow | **done** | effects |

### Lodgings

| Asset | Amount | Status | Session |
| --- | --- | --- | --- |
| furnishings | 104 drawings | **done** | effects |
| walls | 6 drawings | **done** | effects |
| floors | 6 drawings | **done** | effects |
| trophies | 8 drawings | **done** | effects |
| trophy_board | 1 drawings | **done** | effects |
<!-- inventory:end -->
