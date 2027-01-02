//! The weather underground (docs/WEATHER_AND_PHOTOS.md): what kinds there are, and which one a zone has
//! when (`data/weather.json`). Looks and sound only: nothing here is sent, saved or felt in play.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use super::atmosphere::Look;
use super::autotile::cell_hash;
use super::zone::{Cell, ObjKind, TILE, ZoneDef};

/// A weather, and `Clear`, which is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Clear,
    /// Water off the roof.
    Rain,
    Spores,
    Ash,
    /// Banks of it roll through.
    Mist,
    /// Fine glass off the crystals, turning as it falls.
    Glass,
    /// A strong draught.
    Draught,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Clear,
        Kind::Rain,
        Kind::Spores,
        Kind::Ash,
        Kind::Mist,
        Kind::Glass,
        Kind::Draught,
    ];

    /// Its name in data, flags and the console.
    pub const fn id(self) -> &'static str {
        match self {
            Kind::Clear => "clear",
            Kind::Rain => "rain",
            Kind::Spores => "spores",
            Kind::Ash => "ash",
            Kind::Mist => "mist",
            Kind::Glass => "glass",
            Kind::Draught => "draught",
        }
    }

    /// Its name for players.
    pub const fn label(self) -> &'static str {
        match self {
            Kind::Clear => "Still and clear",
            Kind::Rain => "Dripping rain",
            Kind::Spores => "Drifting spores",
            Kind::Ash => "Ash fall",
            Kind::Mist => "Rolling mist",
            Kind::Glass => "Glass dust",
            Kind::Draught => "Strong draught",
        }
    }

    pub fn named(id: &str) -> Option<Kind> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }
}

/// What the air does just now: a kind, and how strong it is (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Weather {
    pub kind: Kind,
    pub strength: f32,
}

pub const WEATHER_EMBEDDED: &str = include_str!("../../../../godot/data/weather.json");

/// How often a place has which weather: the higher the number, the more often.
type Mix = BTreeMap<Kind, u32>;

/// What a weather at full strength does to the air of its region (`logic/atmosphere.rs`, [`Look`]).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Push {
    /// So much more of each.
    pub shade: f32,
    pub haze: f32,
    pub mist: f32,
    pub ground: f32,
    pub banks: f32,
    pub streaks: f32,
    /// Factors: on dark tones and light ones, on how colourful things are, on the tone of the mist.
    pub low: [f32; 3],
    pub high: [f32; 3],
    pub sat: f32,
    pub tone: [f32; 3],
    /// How much of these colours it has without its mist (Light, the calm picture): there is nothing then to
    /// make up for them, and foes stand out less.
    pub light: f32,
    /// How many times faster than usual the mist drifts, besides its usual pace.
    pub drift: f32,
    /// Of what falls or flies: how much there is far behind the rock.
    pub sheet: f32,
    /// How much darker it gets right behind what must be seen.
    pub hush: f32,
    /// How far plants and hanging lamps lean with the wind (px at their free end).
    pub lean: f32,
}

impl Default for Push {
    fn default() -> Self {
        Self {
            shade: 0.0,
            haze: 0.0,
            mist: 0.0,
            ground: 0.0,
            banks: 0.0,
            streaks: 0.0,
            low: [1.0; 3],
            high: [1.0; 3],
            sat: 1.0,
            tone: [1.0; 3],
            light: 0.5,
            drift: 0.0,
            sheet: 0.0,
            hush: 0.0,
            lean: 0.0,
        }
    }
}

/// `a` where `k` is 0, `a * b` where it is 1.
fn times(a: &mut f32, b: f32, k: f32) {
    *a *= 1.0 + (b - 1.0) * k;
}

impl Push {
    /// A region's air in this weather, at strength `k`. (`whole`: its mist too; else only its tints.)
    pub fn onto(&self, l: &Look, k: f32, whole: bool) -> Look {
        let mut l = l.clone();
        l.shade = (l.shade + self.shade * k).min(0.75);
        l.haze = (l.haze + self.haze * k).min(0.8);
        times(&mut l.sat, self.sat, k);
        for i in 0..3 {
            times(&mut l.low[i], self.low[i], k);
            times(&mut l.high[i], self.high[i], k);
            times(&mut l.mist_tone[i], self.tone[i], k);
        }
        if whole {
            l.mist = (l.mist + self.mist * k).min(0.9);
            l.ground = (l.ground + self.ground * k).min(0.9);
            l.banks = (l.banks + self.banks * k).min(0.9);
            l.streaks = (l.streaks + self.streaks * k).min(0.9);
        }
        l
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    #[serde(rename = "_doc", default)]
    _doc: String,
    /// How long one weather lasts, and how long it takes to come and to go (s).
    pub slot: f64,
    pub turn: f64,
    /// For regions that are not named.
    pub default: Mix,
    pub biomes: BTreeMap<String, Mix>,
    /// Zones with a mix of their own.
    #[serde(default)]
    pub zones: BTreeMap<String, Mix>,
    pub kinds: BTreeMap<Kind, Push>,
}

impl Table {
    pub fn parse(text: &str) -> Result<Self, String> {
        let t: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if !(t.turn > 0.0 && t.slot > 2.0 * t.turn) {
            return Err("a weather is over before it is there".to_owned());
        }
        for m in t
            .biomes
            .values()
            .chain(t.zones.values())
            .chain([&t.default])
        {
            if m.values().sum::<u32>() == 0 {
                return Err("a place without any weather, not even clear".to_owned());
            }
        }
        Ok(t)
    }

    fn mix(&self, zone: &str, biome: &str) -> &Mix {
        self.zones
            .get(zone)
            .or_else(|| self.biomes.get(biome))
            .unwrap_or(&self.default)
    }

    /// What this weather does to the air.
    pub fn push(&self, k: Kind) -> Option<&Push> {
        self.kinds.get(&k)
    }

    /// The weather of a zone at `clock` (Unix seconds, the server's). Everybody in the world works out the
    /// same, whenever they come in. `calm`: [`stays_calm`], worked out once for the zone. `slot`: how long one
    /// lasts ([`Self::slot`], less in tests).
    pub fn at(&self, world: &str, place: &ZoneDef, calm: bool, clock: f64, slot: f64) -> Forecast {
        if calm {
            return Forecast::default();
        }
        let of = Hash::new().text(world).text(&place.id);
        let mix = self.mix(&place.id, place.biome.id());
        // (Zones don't all change at the same moment.)
        let t = clock / slot + of.part();
        let n = t.floor();
        let (now, next) = (kind_of(mix, of, n as i64), kind_of(mix, of, n as i64 + 1));
        let into = (t - n) * slot;
        // One goes, then the other comes.
        let turn = self.turn.min(slot / 3.0);
        let k = (into / turn).min((slot - into) / turn).clamp(0.0, 1.0) as f32;
        let most = 0.6 + 0.4 * of.number(n as i64).number(1).part() as f32;
        Forecast {
            now: Weather {
                kind: now,
                strength: if now == Kind::Clear {
                    0.0
                } else {
                    most * k * k * (3.0 - 2.0 * k)
                },
            },
            next,
            left: slot - into,
        }
    }
}

/// The weather, what comes after it, and in how many seconds.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Forecast {
    pub now: Weather,
    pub next: Kind,
    pub left: f64,
}

/// What a slot's lot says, not yet looking at its neighbours.
fn lot(mix: &Mix, of: Hash, n: i64) -> Kind {
    let all: u32 = mix.values().sum();
    let mut at = (of.number(n).number(0).part() * f64::from(all)) as u32;
    for (k, w) in mix {
        if at < *w {
            return *k;
        }
        at -= w;
    }
    Kind::Clear
}

/// The kind of slot `n`. Drawn twice running, a weather makes a pause: it is clear the second time.
fn kind_of(mix: &Mix, of: Hash, n: i64) -> Kind {
    let k = lot(mix, of, n);
    if k == lot(mix, of, n - 1) {
        Kind::Clear
    } else {
        k
    }
}

/// Places that are always still and clear: where a boss is at home, trials, the lowest landing, the Dead Mile, lodgings.
pub fn stays_calm(z: &ZoneDef) -> bool {
    use super::enemy_ai::{enemy_def, kind_id};
    super::trials::RunId::parse(&z.id).is_some()
        || super::lodging::is_lodge(&z.id)
        || coop_sim::giant::is_landing(&z.id)
        || coop_sim::haul::is_road(&z.id)
        || z.objects.iter().any(|o| match &o.kind {
            ObjKind::Enemy(e) if !e.summon => {
                kind_id(&e.kind).is_some_and(|k| enemy_def(k).is_boss())
            }
            _ => false,
        })
}

/// Which way a draught goes in a zone: 1 to the right, -1 to the left.
pub fn wind(zone: &str) -> f32 {
    if Hash::new().text(zone).part() < 0.5 {
        -1.0
    } else {
        1.0
    }
}

/// FNV-1a with a finish that spreads its bits: the same on every machine and in every build.
#[derive(Clone, Copy)]
struct Hash(u64);

impl Hash {
    const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn bytes(self, all: &[u8]) -> Self {
        Self(all.iter().fold(self.0, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
        }))
    }

    /// (With an end, so that "ab", "c" is not "a", "bc".)
    fn text(self, s: &str) -> Self {
        self.bytes(s.as_bytes()).bytes(&[0xff])
    }

    fn number(self, n: i64) -> Self {
        self.bytes(&n.to_le_bytes())
    }

    /// 0 to 1.
    fn part(self) -> f64 {
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((x ^ (x >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The game's own file (it is checked by the tests).
pub fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| Table::parse(WEATHER_EMBEDDED).expect("data/weather.json"))
}

/// A stretch of open air one cell wide that water falls through, in world px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    pub top: f32,
    pub floor: f32,
    /// How much falls here, 0 to 1: more in some places, little through a ledge.
    pub heavy: f32,
}

/// Where water falls in a zone, by column of cells: from what one sees of its roofs to its floors.
pub fn falls(z: &ZoneDef) -> Vec<Vec<Fall>> {
    // (Curtains some cells wide with thinner rain between them.)
    let bump = |x: i32| {
        let at = |i: i32| ((cell_hash(z.seed ^ 0x4a17, i, 0) >> 8) & 0xff) as f32 / 255.0;
        let (i, f) = (x.div_euclid(6), x.rem_euclid(6) as f32 / 6.0);
        let k = at(i) + (at(i + 1) - at(i)) * f * f * (3.0 - 2.0 * f);
        0.35 + 0.65 * ((k - 0.45) / 0.3).clamp(0.0, 1.0)
    };
    let open = |x: i32, y: i32| z.cell(x, y) != Cell::Solid && !z.hidden(x, y);
    (0..z.width)
        .map(|x| {
            let mut out = Vec::new();
            let mut y = 0;
            while y < z.height {
                if !open(x, y) || z.cell(x, y) == Cell::OneWay {
                    y += 1;
                    continue;
                }
                let from = y;
                while y < z.height && open(x, y) && z.cell(x, y) != Cell::OneWay {
                    y += 1;
                }
                let ledge = from > 0 && z.cell(x, from - 1) == Cell::OneWay;
                if y - from >= 2 {
                    out.push(Fall {
                        // (A ledge is thinner than its cell.)
                        top: from as f32 * TILE - if ledge { 8.0 } else { 0.0 },
                        floor: y as f32 * TILE,
                        heavy: bump(x) * if ledge { 0.4 } else { 1.0 },
                    });
                }
            }
            out
        })
        .collect()
}

/// Floors under the open sky of the cave: (left, right, height) in world px, each one straight run.
pub fn floors(z: &ZoneDef) -> Vec<(f32, f32, f32)> {
    let top =
        |x: i32, y: i32| z.cell(x, y) == Cell::Air && !z.hidden(x, y) && z.looks_solid(x, y + 1);
    let mut out = Vec::new();
    for y in 0..z.height {
        let mut x = 0;
        while x < z.width {
            let from = x;
            while x < z.width && top(x, y) {
                x += 1;
            }
            if x - from >= 3 {
                let px = |c: i32| c as f32 * TILE;
                out.push((px(from), px(x), px(y + 1)));
            }
            x += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn every_kind_is_found_by_its_name() {
        for k in Kind::ALL {
            assert_eq!(Kind::named(k.id()), Some(k));
        }
        assert_eq!(Kind::named("snow"), None);
    }

    fn zones() -> &'static BTreeMap<String, ZoneDef> {
        static Z: OnceLock<BTreeMap<String, ZoneDef>> = OnceLock::new();
        Z.get_or_init(|| {
            let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../godot/levels");
            ["", "landing", "lodgings", "trials"]
                .iter()
                .flat_map(|d| std::fs::read_dir(format!("{root}/{d}")).unwrap())
                .map(|e| e.unwrap().path())
                .filter(|p| p.extension().is_some_and(|e| e == "zone"))
                .map(|p| ZoneDef::parse(&std::fs::read_to_string(p).unwrap()).unwrap())
                .map(|z| (z.id.clone(), z))
                .collect()
        })
    }

    const T0: f64 = 1.75e9;

    fn at(world: &str, zone: &str, clock: f64) -> Forecast {
        {
            let z = &zones()[zone];
            table().at(world, z, stays_calm(z), clock, table().slot)
        }
    }

    #[test]
    fn the_file_names_places_there_are_and_clear_is_common() {
        let t = Table::parse(WEATHER_EMBEDDED).unwrap();
        for b in t.biomes.keys() {
            assert!(
                super::super::zone::Biome::ALL.iter().any(|x| x.id() == b),
                "{b}"
            );
        }
        for z in t.zones.keys() {
            assert!(zones().contains_key(z), "{z}");
        }
        for m in t
            .biomes
            .values()
            .chain(t.zones.values())
            .chain([&t.default])
        {
            let all: u32 = m.values().sum();
            assert!(m.get(&Kind::Clear).is_some_and(|c| c * 5 >= all), "{m:?}");
        }
        // Every kind but clear air does something to the air, and nothing that shouts.
        for k in Kind::ALL.into_iter().filter(|k| *k != Kind::Clear) {
            let p = t.push(k).unwrap_or_else(|| panic!("{k:?}"));
            assert_ne!(*p, Push::default(), "{k:?}");
            for f in p.low.iter().chain(&p.high).chain(&p.tone).chain([&p.sat]) {
                assert!((0.5..=1.6).contains(f), "{k:?}: {f}");
            }
        }
        assert!(Table::parse(&WEATHER_EMBEDDED.replacen("\"haze\"", "\"hase\"", 1)).is_err());
    }

    #[test]
    fn everybody_in_a_world_has_the_same_weather_and_other_worlds_their_own() {
        let day = |w: &str, z: &str| -> Vec<Kind> {
            (0..200)
                .map(|i| at(w, z, T0 + f64::from(i) * 300.0).now.kind)
                .collect()
        };
        assert_eq!(day("OAK", "rootwound"), day("OAK", "rootwound"));
        assert_ne!(day("OAK", "rootwound"), day("ELM", "rootwound"));
        assert_ne!(day("OAK", "rootwound"), day("OAK", "mossgate_walk"));
        // (Pinned: another machine, or a later build, must not disagree.)
        assert_eq!(Hash::new().text("OAK").number(7).0, PINNED);
    }

    const PINNED: u64 = 15_106_792_046_850_365_232;

    #[test]
    fn weather_is_there_about_half_the_time_and_never_the_same_twice_running() {
        for (id, z) in zones().iter().filter(|(_, z)| !stays_calm(z)) {
            let slot = table().slot;
            let kinds: Vec<Kind> = (0..4000)
                .map(|i| {
                    table()
                        .at("W", z, false, T0 + f64::from(i) * slot, slot)
                        .now
                        .kind
                })
                .collect();
            for w in kinds.windows(2) {
                assert!(w[0] != w[1] || w[0] == Kind::Clear, "{id}: {w:?} twice");
            }
            let share = |k: Kind| kinds.iter().filter(|x| **x == k).count() as f32 / 4000.0;
            let clear = share(Kind::Clear);
            assert!((0.3..0.75).contains(&clear), "{id}: clear {clear}");
            for (k, w) in table().mix(id, z.biome.id()) {
                assert!(*w == 0 || share(*k) > 0.03, "{id}: {k:?} hardly ever");
            }
        }
    }

    #[test]
    fn it_comes_and_goes_softly_and_a_second_off_is_hardly_seen() {
        let slot = table().slot;
        for zone in ["rootwound", "glimmer_hall", "crucible_hall", "gale_stair"] {
            let mut was = at("W", zone, T0);
            for i in 1..(20.0 * slot) as i32 * 10 {
                let f = at("W", zone, T0 + f64::from(i) * 0.1);
                let step = (f.now.strength - was.now.strength).abs();
                assert!(step < 0.04, "{zone}: {step} in a tenth of a second");
                if f.now.kind != was.now.kind {
                    assert!(f.now.strength < 0.01 && was.now.strength < 0.01, "{zone}");
                    assert_eq!(f.now.kind, was.next, "{zone}: as it was told");
                }
                was = f;
            }
            for i in 0..2000 {
                let t = T0 + f64::from(i) * 7.3;
                let (a, b) = (at("W", zone, t).now, at("W", zone, t + 1.0).now);
                assert!((a.strength - b.strength).abs() < 0.3, "{zone}: {a:?} {b:?}");
            }
        }
    }

    #[test]
    fn where_a_boss_lives_and_in_rooms_of_their_own_it_is_calm() {
        let calm = |z: &str| stays_calm(&zones()[z]);
        for z in ["wraith_arena", "sough_arena", "lowest_landing"] {
            assert!(calm(z), "{z}");
            assert_eq!(at("W", z, T0), Forecast::default());
        }
        let mut lodge = zones()["lodge"].clone();
        "lodge-1".clone_into(&mut lodge.id);
        assert!(stays_calm(&lodge));
        assert!(!calm("hub") && !calm("rootwound"));
        let id = super::super::trials::RunId::parse("trial-l-1-5-0").unwrap();
        let run = super::super::trials::build_run(&zones()["gloam_crossing"], &id);
        assert!(stays_calm(&run));
    }

    #[test]
    fn a_region_nobody_named_has_the_usual_mix() {
        let t = table();
        assert_eq!(t.mix("somewhere", "marsh"), &t.default);
    }

    #[test]
    fn rain_falls_from_roofs_to_floors_and_never_in_rock_or_behind_secret_walls() {
        for (id, z) in zones() {
            for (x, column) in falls(z).iter().enumerate() {
                for f in column {
                    let x = x as i32;
                    let (a, b) = ((f.top / TILE).ceil() as i32, (f.floor / TILE) as i32);
                    assert!(a < b, "{id}");
                    for y in a..b {
                        assert!(z.cell(x, y) == Cell::Air && !z.hidden(x, y), "{id} {x},{y}");
                    }
                    assert!(b >= z.height || z.looks_solid(x, b) || z.cell(x, b) == Cell::OneWay);
                    assert!((0.0..=1.0).contains(&f.heavy));
                }
            }
        }
    }

    #[test]
    fn at_no_strength_the_air_is_the_region_s_own() {
        let look = &super::super::atmosphere::atmosphere().regions["ruins"];
        for p in table().kinds.values() {
            assert_eq!(p.onto(look, 0.0, true), *look);
            let l = p.onto(look, 1.0, false);
            assert_eq!(
                (l.mist, l.ground, l.banks),
                (look.mist, look.ground, look.banks)
            );
        }
    }
}
