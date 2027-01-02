//! What every sound tells the player, and how somebody who cannot hear it learns the same: the
//! table behind the captions (`logic/captions.rs`), the Warnings volume (`logic/audio.rs`) and the
//! rule that nothing in the game is told by sound alone.
//!
//! Every event of the audio manifest and of `audio::ev` is on exactly one of the two lists, or a
//! test fails:
//!
//! - [`TELLS`]: the sound tells something. It needs something to see **and** a caption.
//! - [`PLAIN`]: feedback on what is on screen anyway, or mood. Nothing is lost without it.
//!
//! docs/ASSETS.md, "What sounds tell".

/// How much a caption matters: when the lines are full, the lower rank gives way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rank {
    /// Good to know (a chest opens).
    Small,
    /// Something to act on in a moment (a foe winds up, steam is about to blow).
    Near,
    /// Bosses, bells, calls, events.
    Main,
    /// The player's own life, a friend who is down.
    Vital,
}

/// The caption of a sound (without its brackets).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cap {
    /// With captions on.
    Always(&'static str, Rank),
    /// With captions on All.
    All(&'static str, Rank),
    /// With captions on All, and only while what makes it is out of sight.
    Unseen(&'static str),
    /// A foe's wind-up: whoever plays it says who and what (`nodes::captions::wind_up`).
    WindUp,
    /// The game says it in words at the same moment; where (a toast, a banner, the feed).
    Words(&'static str),
}

/// A sound that tells something.
#[derive(Debug, Clone, Copy)]
pub struct Tell {
    pub event: &'static str,
    /// What a hearing player learns from it.
    pub tells: &'static str,
    /// What shows the same.
    pub sees: &'static str,
    pub cap: Cap,
    /// On the Warnings volume: a danger, or somebody who needs the player.
    pub warning: bool,
}

const fn tell(event: &'static str, tells: &'static str, sees: &'static str, cap: Cap) -> Tell {
    Tell {
        event,
        tells,
        sees,
        cap,
        warning: false,
    }
}

const fn warn(event: &'static str, tells: &'static str, sees: &'static str, cap: Cap) -> Tell {
    Tell {
        event,
        tells,
        sees,
        cap,
        warning: true,
    }
}

const fn wind_up(event: &'static str) -> Tell {
    warn(
        event,
        "a foe is about to strike",
        "the held pose in a red rim, the mark over its head",
        Cap::WindUp,
    )
}

const fn roar(event: &'static str) -> Tell {
    warn(
        event,
        "a boss wakes, or its next phase begins",
        "its name or the news across the screen, the boss bar",
        Cap::Always("a boss roars", Rank::Main),
    )
}

use Cap::{All, Always, Unseen, Words};
use Rank::{Main, Near, Small, Vital};

/// Sounds that tell something.
#[rustfmt::skip]
pub const TELLS: &[Tell] = &[
    // -- bosses
    roar("boss_roar"), roar("kilnwraith_roar"), roar("sough_roar"), roar("false_roar"), roar("poise_roar"),
    warn("keeper_wake", "a boss wakes", "the boss rises, its bar", Always("the Caretaker wakes", Main)),
    // -- foes about to strike
    wind_up("flyer_dive_attack"), wind_up("bulwark_bash"), wind_up("burrower_erupt"),
    wind_up("lobber_launch"), wind_up("swarm_dart"), wind_up("kilnwraith_dash"),
    wind_up("kilnwraith_dive"), wind_up("kilnwraith_fan"), wind_up("shrike_rake"),
    wind_up("reelhook_throw"), wind_up("reelhook_snap"), wind_up("warden_shove"),
    wind_up("piper_tune"), wind_up("piper_hush"), wind_up("mote_dart"),
    wind_up("sough_swoop"), wind_up("sough_lances"), wind_up("sough_inhale"),
    wind_up("sough_squall"), wind_up("sough_summon"), wind_up("sough_shards"),
    wind_up("wicklure_snap"), wind_up("ballast_roll"), wind_up("knell_charge"),
    wind_up("cuttle_spit"), wind_up("cuttle_jet"), wind_up("oar_sweep"), wind_up("oar_smash"),
    wind_up("choir_chant"), wind_up("ferrymaster_throw"), wind_up("false_pincer"),
    wind_up("false_beam"), wind_up("false_barnacles"), wind_up("false_surge"),
    wind_up("false_scuttle"), wind_up("false_flares"),
    wind_up("false_landfall"), wind_up("false_foghorn"),
    wind_up("thudkin_windup"), wind_up("glintwing_aim"), wind_up("lacuna_fade"),
    wind_up("lodehulk_lift"), wind_up("splicer_tie"), wind_up("assayer_throw"),
    wind_up("poise_pan"), wind_up("poise_swing"), wind_up("poise_tip"), wind_up("poise_heave"),
    wind_up("poise_whirl"), wind_up("poise_lend"), wind_up("poise_settle"),
    wind_up("dustkin_gather"), wind_up("douser_cap"), wind_up("douser_step"), wind_up("swathe_billow"),
    wind_up("castor_run"), wind_up("pincushion_swell"), wind_up("quarterjack_raise"),
    wind_up("keeper_sweep"), wind_up("keeper_beat"), wind_up("keeper_cap"), wind_up("keeper_shake"),
    wind_up("keeper_clean"),
    warn("keeper_sheet_up", "the great sheet will fall over the whole room: only a burning lamp's light is safe", "the sheet goes up in its hands, warm marks round the lamps that burn", Always("cloth drawn up high: to a lamp!", Main)),
    // -- foes otherwise
    tell("enemy_spawned", "more foes are here", "a burst of light where they appear", All("foes appear", Near)),
    tell("crawler_idle", "a foe is near", "the foe; out of sight, a sign at the edge once it strikes", Unseen("something scuttles")),
    tell("flyer_flap", "a flying foe is near", "the foe", Unseen("wings flap")),
    tell("shrike_cry", "a shrike is near", "the foe", Unseen("a shrike cries")),
    tell("burrower_dig", "something moves under the ground", "a mound of earth that travels", All("something digs", Near)),
    tell("swarm_buzz", "a swarm is near", "the mites", Unseen("a swarm buzzes")),
    tell("bulwark_block", "the blow met a shield", "a spark on the shield, no number", All("a clang: blocked", Near)),
    tell("warden_block", "the blow met a shield", "a spark on the shield, no number", All("a clang: blocked", Near)),
    tell("ballast_clang", "the blow met a shell", "a spark on the shell, no number", All("a clang: blocked", Near)),
    tell("lintelhob_clang", "the blow met the lintel", "a spark on the stone, no number", All("a clang: blocked", Near)),
    tell("glintwing_shot", "a glass bolt is on its way", "the bolt; out of sight, a sign at the edge", Unseen("a glass bolt is shot")),
    tell("lacuna_step", "it steps out of nothing, close by", "the ring on the ground, then the foe", All("something steps out of nothing", Near)),
    tell("assayer_step", "it steps out of nothing, close by", "the ring on the ground, then the foe", All("something steps out of nothing", Near)),
    tell("splicer_snap", "a splicer's thread snapped", "the thread between the foes is gone", All("a thread snaps", Near)),
    tell("poise_level", "the great beam is level: it stands open", "the beam stands still, the foe leans", All("a clang: the beam is level", Near)),
    tell("poise_line_snap", "a line of the scale snapped: the last phase", "the line is gone, the news across the screen", Always("a steel line snaps", Main)),
    tell("keeper_sheet_fall", "the sheet is down, it stands tangled: strike it", "the sheet over everything, the light in its ribs", Always("the sheet falls: it is tangled", Main)),
    tell("keeper_unveil", "its sheet comes off: the last phase", "a bare frame with a light in it, the news across the screen", Always("the sheet slides off", Main)),
    tell("swathe_breath", "a piece of furniture near you is none", "its sheet breathes", All("cloth breathes", Small)),
    tell("castor_bounce", "it comes back", "it is thrown back from the wall", Unseen("wheels bounce off a wall")),
    tell("castor_tip", "it lies on its back: strike it", "its wheels in the air", All("it tips over", Near)),
    tell("knell_toll", "the ring of a knell goes out", "the ring itself", All("a bell tolls: a ring spreads", Near)),
    tell("choir_heal", "foes were mended", "green sparks and numbers on them", All("a chord: foes are mended", Near)),
    tell("lobber_burst", "a bomb went off", "the burst", Unseen("a bomb bursts")),
    // -- mini-bosses and rare foes (docs/MINIBOSSES.md)
    warn("tollbar_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Old Tollbar wakes", Main)),
    warn("tangle_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Mother Tangle wakes", Main)),
    warn("clapper_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Cracked Bell wakes", Main)),
    warn("siphon_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Old Siphon wakes", Main)),
    warn("eavesdrop_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Eavesdropper wakes", Main)),
    warn("wickweaver_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Wickweaver wakes", Main)),
    warn("sevenfold_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Sevenfold wakes", Main)),
    warn("echoheron_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Twice-Heard wakes", Main)),
    warn("clutchstone_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Clutchstone wakes", Main)),
    warn("snuffer_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Snuffer wakes", Main)),
    warn("grist_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Foreman Grist wakes", Main)),
    warn("slagwife_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Slagwife wakes", Main)),
    warn("wheeze_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Wheeze wakes", Main)),
    warn("strongbox_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Strongbox wakes", Main)),
    warn("gantry_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Old Gantry wakes", Main)),
    warn("kiteabbot_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Kite-Abbot wakes", Main)),
    warn("weathercock_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Weathercock wakes", Main)),
    warn("cantor_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Cantor Nine wakes", Main)),
    warn("standard_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Last Standard wakes", Main)),
    warn("heldbreath_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Held Breath wakes", Main)),
    warn("saintnobody_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Saint Nobody wakes", Main)),
    warn("saltwidow_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Salt Widow wakes", Main)),
    warn("sluicejaw_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Sluicejaw wakes", Main)),
    warn("figurehead_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Figurehead wakes", Main)),
    warn("divernought_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Diver Nought wakes", Main)),
    warn("stairwright_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Stairwright wakes", Main)),
    warn("upstairs_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Upstairs Neighbour wakes", Main)),
    warn("linewalker_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Linewalker wakes", Main)),
    warn("deadweight_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Deadweight wakes", Main)),
    warn("bellpull_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Old Bellpull wakes", Main)),
    warn("wingchair_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Good Chair wakes", Main)),
    warn("housemartlet_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Lodger wakes", Main)),
    warn("tallboy_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("the Tallboy wakes", Main)),
    warn("halfpast_wake", "a mini-boss wakes", "its name across the screen, its bar", Always("Half-Past wakes", Main)),
    tell("bellpull_rung", "the bell answers: it is stunned", "it hangs limp in gold", Always("a bell far up answers", Near)),
    tell("housemartlet_drop", "it was struck out of the air, or its nest is scattered", "it lies there in gold, its things fly", All("a clatter of small things", Near)),
    tell("halfpast_tock", "it turns: now it can be struck", "it hangs still for a moment", All("a tock: it turns", Near)),
    wind_up("tollbar_own"), wind_up("tangle_own"), wind_up("clapper_own"), wind_up("siphon_own"), wind_up("eavesdrop_own"), wind_up("wickweaver_own"), wind_up("sevenfold_own"), wind_up("echoheron_own"), wind_up("clutchstone_own"), wind_up("snuffer_own"), wind_up("grist_own"), wind_up("slagwife_own"), wind_up("wheeze_own"), wind_up("strongbox_own"), wind_up("gantry_own"), wind_up("kiteabbot_own"), wind_up("weathercock_own"), wind_up("cantor_own"), wind_up("standard_own"), wind_up("heldbreath_own"), wind_up("saintnobody_own"), wind_up("saltwidow_own"), wind_up("sluicejaw_own"), wind_up("figurehead_own"), wind_up("divernought_own"), wind_up("stairwright_own"), wind_up("upstairs_own"), wind_up("linewalker_own"), wind_up("deadweight_own"), wind_up("mini_ruins_swing"), wind_up("mini_crystal_swing"), wind_up("mini_foundry_swing"), wind_up("mini_gale_swing"), wind_up("mini_tide_swing"), wind_up("mini_dusk_swing"),
    wind_up("bellpull_own"), wind_up("wingchair_own"), wind_up("housemartlet_own"), wind_up("tallboy_own"), wind_up("halfpast_own"), wind_up("mini_eaves_swing"),
    tell("cutpurse_idle", "a rare foe is near", "its glint; the foe", Always("a strange jingle", Near)),
    tell("mosswink_idle", "a rare foe is near", "its glint; the foe", Always("a tuft of moss breathing", Near)),
    tell("crumbcaller_idle", "a rare foe is near", "its glint; the foe", Always("a small wooden whistle", Near)),
    tell("glasshare_idle", "a rare foe is near", "its glint; the foe", Always("a clear ping, twice", Near)),
    tell("stillshard_idle", "a rare foe is near", "its glint; the foe", Always("a crystal humming off key", Near)),
    tell("tuningtoad_idle", "a rare foe is near", "its glint; the foe", Always("a croak like a tuning fork", Near)),
    tell("cinderstoat_idle", "a rare foe is near", "its glint; the foe", Always("a scurry of tiny claws", Near)),
    tell("coldcoal_idle", "a rare foe is near", "its glint; the foe", Always("a piece of coal sighing", Near)),
    tell("ratchethen_idle", "a rare foe is near", "its glint; the foe", Always("ticking, and a tinny cluck", Near)),
    tell("windhopper_idle", "a rare foe is near", "its glint; the foe", Always("a flutter with no wind", Near)),
    tell("prayerleaf_idle", "a rare foe is near", "its glint; the foe", Always("paper folding itself", Near)),
    tell("loftling_idle", "a rare foe is near", "its glint; the foe", Always("a very small horn", Near)),
    tell("brassshrimp_idle", "a rare foe is near", "its glint; the foe", Always("a purse snapping shut", Near)),
    tell("mockpearl_idle", "a rare foe is near", "its glint; the foe", Always("a giggle from a shell", Near)),
    tell("shoalmother_idle", "a rare foe is near", "its glint; the foe", Always("a dinner bell", Near)),
    tell("strayounce_idle", "a rare foe is near", "its glint; the foe", Always("light ticks along the floor", Near)),
    tell("keyhole_idle", "a rare foe is near", "its glint; the foe", Always("a key turning in no door", Near)),
    tell("threadbare_idle", "a rare foe is near", "its glint; the foe", Always("a tug on a thread", Near)),
    tell("silverfish_idle", "a rare foe is near", "its glint; the foe", Always("a dry rustle, like a page", Near)),
    tell("buttonjar_idle", "a rare foe is near", "its glint; the foe", Always("a jar counting under its breath", Near)),
    tell("dinnergong_idle", "a rare foe is near", "its glint; the foe", Always("a very small, very firm bong", Near)),
    wind_up("rare_ruins_act"),
    wind_up("rare_crystal_act"),
    wind_up("rare_foundry_act"),
    wind_up("rare_gale_act"),
    wind_up("rare_tide_act"),
    wind_up("rare_dusk_act"),
    wind_up("rare_eaves_act"),
    tell("mini_reward", "the first win's reward", "a banner", Words("a banner")),
    // -- Old Fathom (docs/OLD_FATHOM.md)
    tell("fathom_horn", "Old Fathom is on its way", "a line at the top with the minutes left", Always("a far, low horn from below", Main)),
    tell("fathom_rise", "it comes up", "the brow and the hands over the edge", Always("something enormous comes up", Main)),
    tell("fathom_grip", "a hand has hold of the landing: its knot can be struck", "the hand lies on the slate", All("a huge hand takes hold", Near)),
    warn("fathom_lift", "a hand will come down flat", "the hand goes up in a red rim, its shadow on the floor", Always("rope creaks: a hand goes up", Near)),
    warn("fathom_draw", "a hand will sweep the landing", "the hand draws back in a red rim, the strip on the floor", Always("a scrape: a hand draws back", Near)),
    warn("fathom_tap", "the fingers will come down", "the fingers go up in a red rim, four marks on the floor", Always("small creaks: the fingers go up", Near)),
    warn("fathom_cock", "a stone is about to be flicked", "a finger bends in a red rim, the line of the shot", Always("a tight creak: a finger bends", Near)),
    warn("fathom_breath", "a sigh comes that shoves everybody along", "the head draws back in a red rim, dust runs to its mouth", Always("a huge breath in", Near)),
    tell("fathom_sigh", "the wind of it blows", "streaks along the floor, whoever stands in it slides", All("a huge sigh", Near)),
    warn("fathom_swell", "a hum comes: a ring to be jumped", "the cheeks fill, in a red rim", Always("its cheeks fill", Near)),
    tell("fathom_hum", "the ring of the hum goes out", "the ring itself", All("one low, kind note: a ring spreads", Near)),
    warn("fathom_tremble", "it is about to shake its head", "the roofs on its crown tremble, in a red rim", Always("little roofs rattle", Near)),
    warn("fathom_shed", "masonry is about to fall", "marks on the floor where it will", Always("masonry comes loose above", Near)),
    tell("fathom_undone", "a part of its hold is gone", "the line whips away, the bar of its hold drops", Always("a mooring line comes undone", Main)),
    tell("fathom_winding", "one winding less", "it springs off, the rest is still there", All("a winding springs loose", Small)),
    warn("fathom_reach", "a hand goes out for the lamp: strike it", "the hand over the landing in a red rim, the lamp's mark on the tracker", Always("rope creaks, curious: it wants the lamp", Near)),
    warn("fathom_cover", "a hand lies over the lamp, the flame is going", "the hand on the lamp, the flame bar falls", Always("the lamp is muffled", Main)),
    warn("fathom_haul", "it pulls: one side goes heavy, the other light", "the line stands taut, the landing leans and that side glows", Always("a line goes taut: the landing leans", Near)),
    tell("fathom_winch", "somebody turns a winch", "the winch turns, its bar fills", All("a winch ratchets", Small)),
    tell("fathom_winch_home", "a winch is home", "its bar is full, the pawl is down", Always("a clunk: the winch locks", Near)),
    tell("fathom_flare", "the lamp flares: everything of it lies open", "the light over the landing, it blinks", Always("the lamp blazes up, its glass sings", Main)),
    warn("fathom_lamp_low", "the lamp is nearly out", "the small flame, the flame bar on the tracker", Always("the lamp sputters: the flame is low", Main)),
    tell("fathom_content", "it is content: the fight is won", "the empty bar, it looks at the lamp", Always("a low, content murmur", Main)),
    tell("fathom_gives", "it leaves something for everybody", "the finger, and what lies there after", Always("something is set down, very carefully", Near)),
    tell("fathom_goes", "it is gone", "the hands let go, it sinks", Always("it sinks away, a low, sad note", Main)),
    wind_up("ravel_hop"),
    // -- the Dead Mile
    tell("haul_rolls", "the cart rolls", "she moves, her wheels turn", All("the lamp cart creaks along", Small)),
    tell("haul_pour", "oil for the lamp", "the lamp burns higher, its bar fills", All("oil glugs into the lamp", Small)),
    tell("haul_plank", "a plank lies over the hole", "the plank, and the count on the tracker", All("a plank claps down", Small)),
    tell("haul_shutter", "a shutter is to", "its slats are shut", All("shutters clatter to", Small)),
    warn("haul_dark", "your own wick is nearly out: into the light", "the small bar over your head turns red", Always("your wick gutters: the dark leans in", Main)),
    warn("haul_spill", "she hit the bottom of the slope and spilled oil", "the picture shakes, the bar of her oil drops", Always("the cart slams into the bottom of the slope", Main)),
    tell("ravel_idle", "a ravel is near", "the foe", Always("a tangle of line shuffles about", Small)),
    // -- the player's life
    warn("player_low_health", "one more blow may be the last", "a red edge around the view, the health bar", Always("heartbeat: low health", Vital)),
    tell("player_died", "somebody went down", "DOWN in the party list, a message, the marker at the edge", Words("a message; the friend's call has a caption of its own")),
    tell("shell_break", "the shell around you is gone", "the shell bursts", All("your shell breaks", Near)),
    tell("kindle_full", "enough kindle for everything", "the kindle bar is full and lit", All("a rising hum: kindle is full", Small)),
    // -- hazards and tides
    warn("hazard_vent_warning", "a steam vent is about to blow", "wisps over the vent", All("a hiss: steam is coming", Near)),
    tell("hazard_steam_vent", "a vent blows", "the column of steam", All("steam blows", Small)),
    warn("hazard_gust_warning", "a gust is about to blow", "streaks where it will blow", All("a whistle: a gust is coming", Near)),
    tell("hazard_gust", "a gust blows", "leaves and streaks in the wind", All("a gust blows", Small)),
    tell("hazard_crumble", "a ledge gives way", "it shakes, then falls", All("a ledge crumbles", Small)),
    warn("tide_bell", "the water rises in a moment", "the bell swings, the water's edge glows", Always("a harbour bell: the tide turns", Main)),
    warn("hollow_turn", "weight is about to turn", "the edge of the hollow trembles, the motes stand still", Always("a music box chime: weight is about to turn", Main)),
    tell("hollow_light", "everything is light now", "round dots far apart at the edge, the motes drift up", All("a rising tone: light", Near)),
    tell("hollow_heavy", "everything is heavy now", "dashes close together at the edge, the motes stream down", All("a falling tone: heavy", Near)),
    warn("light_going", "a light is about to go, and the dust in it", "the ledges crumble at the edges, the beam breaks into dashes", Always("a creak: the light is going", Main)),
    tell("light_on", "a shaft of light opens", "a beam, and ledges gather in it", All("light falls in", Near)),
    tell("lamp_wake", "a wakelamp lights", "its flame, and ledges gather in its light", All("a lamp wakes", Near)),
    tell("lamp_out", "a wakelamp has gone out", "smoke over the wick, dotted lines where ledges were", All("a lamp goes out", Near)),
    tell("lamp_cap", "something caps a wakelamp, or you strike the cap", "the cone on the lamp; it leans from a blow", All("a tin clap: a cap on a lamp", Near)),
    tell("tide_rise", "the water rises", "the water", All("the water rises", Near)),
    // -- friends and the party
    warn("ping_help", "a friend asks for help", "their mark in the world, a marker at the edge", Always("a call for help", Main)),
    warn("ping_danger", "a friend warns", "their mark in the world, a marker at the edge", Always("a danger ping", Main)),
    tell("ping_here", "a friend points at something", "their mark in the world, a marker at the edge", All("a ping", Near)),
    tell("ping_loot", "a friend found something", "their mark in the world, a marker at the edge", All("a ping: loot", Near)),
    tell("coop_player_joined", "somebody came", "a message, the party list", Always("a player joins", Small)),
    tell("coop_player_left", "somebody went", "a message, the party list", Always("a player leaves", Small)),
    tell("trade_request", "somebody wants to trade", "a message with the key to answer", Always("a trade request", Main)),
    tell("trade_open", "the trade begins", "the trade window", Words("the trade window")),
    tell("trade_ready", "the other side is ready", "READY on their side", Words("the trade window")),
    tell("trade_done", "the trade is done", "the window closes, the feed lists the goods", Words("the feed")),
    // -- events of the world
    tell("event_horn", "a world event is near", "the event's line at the top", Always("a horn: a world event", Main)),
    tell("event_start", "the event begins", "its tracker", Always("the world event begins", Main)),
    tell("event_fail", "the event is lost", "its results", Always("the world event is lost", Main)),
    tell("event_fanfare", "the event is won", "its results", Always("fanfare: the world event is won", Main)),
    tell("world_rested", "somebody rests here", "a warm glow", Always("a bell and a slow breath: rest", Small)),
    tell("world_rested_far", "the fallen foes are back", "a message", Always("a distant bell: the fallen return", Main)),
    // -- trials and soundings
    warn("trial_bell", "the trial begins", "its tracker, the countdown", Always("the trial bell rings", Main)),
    tell("trial_tether_snap", "a tether broke", "the line between the players is gone", Always("a tether snaps", Main)),
    tell("trial_lock", "a lock is open", "the lock's light", Always("a lock opens", Main)),
    tell("trial_plate", "a plate went down", "it sinks and lights", All("a plate sinks", Near)),
    tell("trial_lantern", "a lantern changed hands or was lit", "its flame", All("a lantern flares", Near)),
    tell("sounding_clear", "the room is clear", "a message, the way on opens", Words("a message")),
    tell("sounding_vote", "a vote was cast", "the votes on the doors", Words("the vote's window")),
    // -- chests, doors, finds
    tell("chest_opened", "a chest is open", "its lid, what falls out", All("a chest opens", Small)),
    tell("door_opened", "a door is open", "the door", All("a door opens", Small)),
    tell("rare_item_dropped", "something rare", "its beam of light, the feed", Words("the feed, or the screen it is bought on")),
    tell("companion_nose", "the companion found something hidden", "sparkles there", Always("a soft chime: something hidden is near", Main)),
    tell("companion_found", "a new companion", "a message", Words("a message")),
    tell("cosmetic_unlock", "a new look", "a message", Words("a message")),
    tell("waypoint_activated", "the waypoint is lit", "its flame, a message", Words("a message")),
    tell("checkpoint_activated", "the shrine is lit", "its flame, a message", Words("a message")),
    // -- progress
    tell("player_level_up", "a level", "a toast", Words("a toast")),
    tell("skill_level_up", "a skill's level", "a toast", Words("a toast")),
    tell("quest_accepted", "a new quest", "a banner", Words("a banner")),
    tell("quest_updated", "a step is done", "the quest tracker", Words("the quest tracker")),
    tell("quest_complete", "a quest is done", "a banner", Words("a banner")),
    // -- the checks of the professions
    tell("prof_strike", "a good strike", "a spark, the bar", All("a good strike", Small)),
    tell("prof_strike_perfect", "a perfect strike", "a large spark, the bar", All("a ringing strike: perfect", Small)),
    tell("prof_crystal", "a good strike on crystal", "a spark, the bar", All("a crystal rings: a good strike", Small)),
    tell("prof_cut", "a good cut", "a spark, the bar", All("a clean cut", Small)),
    tell("prof_pry", "the lid gives", "a spark, the bar", All("the lid gives", Small)),
    tell("prof_jam", "the pry bar slipped", "the bar falls back", All("a scrape: it jams", Small)),
    tell("prof_snap_shut", "the shell snapped shut", "a line in the feed", Words("the feed")),
    tell("prof_line_snap", "the line snapped", "a line in the feed", Words("the feed")),
    tell("prof_splash", "the catch is out of the water", "a splash, the feed", All("a splash: a catch", Small)),
    tell("prof_reel_loop", "the reel runs", "the tension bar", All("the reel hums", Small)),
    // -- what a ranged weapon says
    tell("arbalest_ready", "the arbalest is loaded", "the bolt lights up in the quiver", Always("a clunk: the arbalest is ready", Small)),
    tell("quiver_empty", "nothing left to shoot, or the focus is dark", "the empty quiver flashes; the broken, cold meter of a focus", Always("a dry click: the weapon isn't ready", Near)),
    tell("shot_hit_shield", "the shot was turned aside", "it bounces off", Always("a clank: a shot is turned aside", Small)),
    // -- what a focus says
    tell("glow_bright", "the glow is in the gold: casts do more, the special pours bright", "the meter past its tick, with a white line through it", Always("a rising ring: the focus is bright", Small)),
    tell("glow_gutter", "it was held too long: no casts for a moment", "smoke at the hand, the meter broken into cold slabs", Always("a sputter: the focus goes dark", Near)),
    tell("ui_locked", "that is not possible", "the reason beside it", Words("the screen's message")),
];

/// Sounds that tell nothing one does not see at the same spot in the same moment, by reason.
#[rustfmt::skip]
pub const PLAIN: &[(&str, &[&str])] = &[
    ("the player's own moves, where the player is looking", &[
        "player_attack_swing", "player_jump", "player_land", "player_dash", "player_footstep",
        "player_down_slash_bounce", "player_wall_slide", "double_jump", "wall_jump", "class_special",
        "footstep_moss", "footstep_crystal", "footstep_metal", "footstep_wood", "water_kick", "water_splash",
    ]),
    ("a hit: the spark, the flash and the number are the message", &[
        "player_attack_hit_enemy", "player_attack_hit_wall", "player_damaged", "player_heal",
        "enemy_damaged", "status_burn_tick", "status_poison_tick", "status_chill_apply",
        "status_stagger", "shot_hit_flesh", "shot_hit_stone", "stone_skip", "stone_shatter",
        "kindred_strike", "mend_complete",
    ]),
    ("a foe's end, which is seen (and is no danger any more)", &[
        "crawler_died", "shrike_death", "reelhook_death", "warden_death", "piper_death", "mote_pop",
        "sough_death", "wicklure_death", "ballast_death", "knell_death", "cuttle_death",
        "oarsman_death", "choir_death", "false_death", "thudkin_death", "glintwing_death",
        "lacuna_death", "lintelhob_death", "lodehulk_death", "splicer_death", "assayer_death",
        "poise_death", "ravel_undone",
        "dustkin_death", "douser_death", "swathe_death", "castor_death", "pincushion_death",
        "quarterjack_death", "keeper_death",
        "mini_ruins_fall", "rare_ruins_fall", "mini_crystal_fall", "rare_crystal_fall", "mini_foundry_fall", "rare_foundry_fall", "mini_gale_fall", "rare_gale_fall", "mini_tide_fall", "rare_tide_fall", "mini_dusk_fall", "rare_dusk_fall", "mini_eaves_fall", "rare_eaves_fall",
    ]),
    ("said with the sound it comes with (a rare foe's own, the feed)", &["rare_glint"]),
    ("a foe's blow landing, after the wind-up that was told", &[
        "thudkin_land", "lacuna_reave", "lintelhob_butt", "lodehulk_press",
        "dustkin_roll", "douser_drop", "swathe_fall", "pincushion_pins", "quarterjack_strike",
        "fathom_slap", "fathom_sweep", "fathom_drum", "fathom_flick", "fathom_shake",
    ]),
    ("the player's own abilities, shots and bombs", &[
        "ability_bolt_cast", "ability_bolt_impact", "ability_slam", "ability_blink", "ability_spin",
        "ability_shell", "ability_pulse", "ability_boomerang", "ability_lure", "ability_chime",
        "ability_frost", "ability_spores", "bow_draw", "bow_loose", "arbalest_crank",
        "arbalest_loose", "sling_whirl", "sling_throw", "quiver_refill", "bomb_throw", "bomb_pop",
        "wisp_out", "wisp_hum", "wisp_home", "wisp_burst", "needle_throw", "knot_tie", "threads_snap",
        "coal_lob", "smoulder_light", "smoulder_flare", "cast_hit", "limn_strike",
    ]),
    ("menus and what the player just did in them", &[
        "ui_focus_changed", "ui_accept", "ui_cancel", "ui_tab", "inventory_opened",
        "inventory_closed", "item_equipped", "relic_equip", "skill_node_learned", "dressing_open",
        "dressing_close", "dye_tick", "cloth_rustle", "camera_shutter", "lodge_place",
        "lodge_pickup", "lodge_flip", "lodge_store", "lodge_door", "mirror_shimmer",
        "prof_sizzle", "prof_bubble",
    ]),
    ("pickups the feed lists", &["coin_picked_up", "item_picked_up"]),
    ("a voice for the text of a dialogue", &[
        "dialogue_blip_low", "dialogue_blip_mid", "dialogue_blip_high", "dialogue_blip_chirp",
        "dialogue_blip_player", "dialogue_open",
    ]),
    ("a companion's chatter", &[
        "companion_idle", "companion_chirp_small", "companion_chirp_mid", "companion_pet",
    ]),
    ("travel the player started (the bar fills, the view fades)", &[
        "waypoint_travel", "travel_hum_loop", "sounding_descend",
    ]),
    ("mood", &[
        "ambience_cave", "ambience_crystal", "ambience_foundry", "ambience_gale", "ambience_tide", "ambience_dusk", "ambience_eaves",
        "weather_rain", "weather_ash", "weather_glass", "weather_draught", "weather_mist", "weather_spores",
        "campfire_loop", "shared_hearth_loop", "hazard_conveyor",
    ]),
];

/// What `event` tells, if anything.
pub fn tell_of(event: &str) -> Option<&'static Tell> {
    TELLS.iter().find(|t| t.event == event).or_else(|| {
        // (A new boss's roar before it is on the list.)
        event
            .ends_with("_roar")
            .then(|| TELLS.iter().find(|t| t.event == "boss_roar"))
            .flatten()
    })
}

/// Whether `event` is on the Warnings volume.
pub fn is_warning(event: &str) -> bool {
    tell_of(event).is_some_and(|t| t.warning)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const WHAT_TO_DO: &str = "has no decision about players who cannot hear it. In \
        crates/client/src/logic/sounds.rs put it on ONE list: TELLS if a hearing player learns \
        something from it (say what, what SHOWS the same, and its caption; `warn` for dangers and \
        calls for help), or PLAIN if everything it says is seen at the same spot anyway. \
        docs/ASSETS.md, \"What sounds tell\"";

    /// Every event of the manifest and every name in `audio::ev`.
    fn events() -> BTreeSet<String> {
        let manifest = include_str!("../../../../godot/assets/audio/sfx/manifest.json");
        let bank = crate::logic::audio::AudioBank::from_manifest(manifest).unwrap();
        let mut all: BTreeSet<String> = bank.events.keys().cloned().collect();
        let src = include_str!("audio.rs");
        let consts = src
            .split_once("pub mod ev {")
            .and_then(|(_, r)| r.split_once("\n}"))
            .expect("the list of event names")
            .0;
        all.extend(
            consts
                .lines()
                .filter(|l| l.trim_start().starts_with("pub const"))
                .filter_map(|l| l.split('"').nth(1).map(str::to_owned)),
        );
        assert!(all.len() > 200, "{}", all.len());
        all
    }

    #[test]
    fn every_sound_is_classified_once() {
        let mut lists: BTreeMap<&str, u32> = BTreeMap::new();
        for e in TELLS
            .iter()
            .map(|t| t.event)
            .chain(PLAIN.iter().flat_map(|(_, l)| l.iter().copied()))
        {
            *lists.entry(e).or_default() += 1;
        }
        let events = events();
        let missing: Vec<&String> = events
            .iter()
            .filter(|e| !lists.contains_key(e.as_str()))
            .collect();
        assert!(
            missing.is_empty(),
            "\n\nThe sound(s) {missing:?} {WHAT_TO_DO}\n"
        );
        for (e, n) in lists {
            assert_eq!(
                n, 1,
                "\n\n{e} is on the lists of logic/sounds.rs {n} times\n"
            );
            assert!(
                events.contains(e),
                "\n\n{e} is on a list of logic/sounds.rs, but there is no such sound any more: \
                 take it off\n"
            );
        }
    }

    #[test]
    fn what_a_sound_tells_is_also_seen_and_read() {
        for t in TELLS {
            assert!(!t.tells.is_empty(), "{}: what does it tell?", t.event);
            assert!(!t.sees.is_empty(), "{}: what shows it?", t.event);
            match t.cap {
                Always(s, _) | All(s, _) | Unseen(s) => {
                    assert!(!s.is_empty() && s.len() <= 44, "{}: {s}", t.event);
                    assert!(!s.contains(['[', ']']), "{}: brackets are added", t.event);
                }
                Words(s) => assert!(!s.is_empty(), "{}: where are the words?", t.event),
                Cap::WindUp => assert!(t.warning, "{}", t.event),
            }
        }
    }

    #[test]
    fn every_wind_up_in_the_roster_is_a_wind_up_here() {
        for k in &crate::logic::enemy_ai::catalog().kinds {
            for e in k.sounds.attack.iter().chain(k.sounds.attacks.values()) {
                assert!(is_warning(e), "{}: {e} {WHAT_TO_DO}", k.key);
            }
        }
    }
}
