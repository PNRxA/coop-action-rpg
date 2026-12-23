//! Every float a server can send, in every message there is, set to what no float should be. The
//! messages are made by serde from their types alone, so one that is added tomorrow is tested
//! tomorrow.

use std::collections::BTreeSet;

use coop_protocol::{EntityId, PlayerId};
use serde::de::value::{Error, U32Deserializer};
use serde::de::{self, Deserialize, DeserializeSeed, Deserializer, IntoDeserializer, Visitor};
use serde_json::Value;

use super::*;

const BAD: [f64; 7] = [
    f64::NAN,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f32::MAX as f64,
    f32::MIN as f64,
    1e30,
    -1e30,
];

/// Makes a value of any type: numbers 1, texts "a", lists of one, options filled.
#[derive(Default)]
struct Maker {
    /// Which variant to take at the first, second... enum met; beyond that the first.
    script: Vec<u32>,
    /// The enums met: name, variant taken, names of all.
    met: Vec<(&'static str, u32, &'static [&'static str])>,
    floats: usize,
    /// Which float is bad, and how. The others are 1.
    bad: Option<(usize, f64)>,
}

impl Maker {
    fn float(&mut self) -> f64 {
        self.floats += 1;
        match self.bad {
            Some((i, v)) if i + 1 == self.floats => v,
            _ => 1.0,
        }
    }
}

macro_rules! ones {
    ($($name:ident $visit:ident)*) => {
        $(fn $name<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
            v.$visit(1)
        })*
    };
}

impl<'de> Deserializer<'de> for &mut Maker {
    type Error = Error;

    ones! {
        deserialize_i8 visit_i8
        deserialize_i16 visit_i16
        deserialize_i32 visit_i32
        deserialize_i64 visit_i64
        deserialize_u8 visit_u8
        deserialize_u16 visit_u16
        deserialize_u32 visit_u32
        deserialize_u64 visit_u64
    }
    fn deserialize_bool<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_bool(true)
    }
    fn deserialize_f32<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_f32(self.float() as f32)
    }
    fn deserialize_f64<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_f64(self.float())
    }
    fn deserialize_char<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_char('a')
    }
    fn deserialize_str<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_str("a")
    }
    fn deserialize_string<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_str("a")
    }
    fn deserialize_bytes<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_bytes(&[1; 32])
    }
    fn deserialize_byte_buf<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_bytes(&[1; 32])
    }
    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_some(self)
    }
    fn deserialize_unit<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_unit()
    }
    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        v: V,
    ) -> Result<V::Value, Error> {
        v.visit_unit()
    }
    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        v: V,
    ) -> Result<V::Value, Error> {
        v.visit_newtype_struct(self)
    }
    fn deserialize_seq<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_seq(More(self, 1))
    }
    fn deserialize_tuple<V: Visitor<'de>>(self, n: usize, v: V) -> Result<V::Value, Error> {
        v.visit_seq(More(self, n))
    }
    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        n: usize,
        v: V,
    ) -> Result<V::Value, Error> {
        v.visit_seq(More(self, n))
    }
    fn deserialize_map<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_map(More(self, 1))
    }
    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        v: V,
    ) -> Result<V::Value, Error> {
        v.visit_seq(More(self, fields.len()))
    }
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        v: V,
    ) -> Result<V::Value, Error> {
        let which = self.script.get(self.met.len()).copied().unwrap_or(0);
        self.met.push((name, which, variants));
        v.visit_enum(self)
    }
    fn deserialize_identifier<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
        Err(de::Error::custom("no names on the wire"))
    }
    fn deserialize_ignored_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        v.visit_unit()
    }
    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
        Err(de::Error::custom("the wire doesn't say what comes"))
    }
    fn is_human_readable(&self) -> bool {
        false
    }
}

/// So many more of a list, a structure or a map.
struct More<'a>(&'a mut Maker, usize);

impl<'de> de::SeqAccess<'de> for More<'_> {
    type Error = Error;
    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Error> {
        if self.1 == 0 {
            return Ok(None);
        }
        self.1 -= 1;
        seed.deserialize(&mut *self.0).map(Some)
    }
}

impl<'de> de::MapAccess<'de> for More<'_> {
    type Error = Error;
    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, k: K) -> Result<Option<K::Value>, Error> {
        de::SeqAccess::next_element_seed(self, k)
    }
    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, v: T) -> Result<T::Value, Error> {
        v.deserialize(&mut *self.0)
    }
}

impl<'de, 'a> de::EnumAccess<'de> for &'a mut Maker {
    type Error = Error;
    type Variant = &'a mut Maker;
    fn variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<(T::Value, Self), Error> {
        let which = self.met.last().unwrap().1;
        let which: U32Deserializer<Error> = which.into_deserializer();
        Ok((seed.deserialize(which)?, self))
    }
}

impl<'de> de::VariantAccess<'de> for &mut Maker {
    type Error = Error;
    fn unit_variant(self) -> Result<(), Error> {
        Ok(())
    }
    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value, Error> {
        seed.deserialize(self)
    }
    fn tuple_variant<V: Visitor<'de>>(self, n: usize, v: V) -> Result<V::Value, Error> {
        v.visit_seq(More(self, n))
    }
    fn struct_variant<V: Visitor<'de>>(
        self,
        fields: &'static [&'static str],
        v: V,
    ) -> Result<V::Value, Error> {
        v.visit_seq(More(self, fields.len()))
    }
}

fn made(script: &[u32], bad: Option<(usize, f64)>) -> (ServerMsg, Maker) {
    let mut m = Maker {
        script: script.to_vec(),
        bad,
        ..Default::default()
    };
    let msg = ServerMsg::deserialize(&mut m).expect("a type this test can't make");
    (msg, m)
}

/// Scripts that together take every variant of every enum anywhere in a `ServerMsg`, and the names
/// of all variants taken.
fn every_variant() -> (Vec<Vec<u32>>, BTreeSet<String>) {
    let mut todo = vec![Vec::new()];
    let (mut all, mut seen) = (Vec::new(), BTreeSet::new());
    while let Some(script) = todo.pop() {
        let (_, m) = made(&script, None);
        let taken: Vec<u32> = m.met.iter().map(|x| x.1).collect();
        for (i, (name, which, variants)) in m.met.iter().enumerate() {
            seen.insert(format!("{name}::{}", variants[*which as usize]));
            for (v, other) in variants.iter().enumerate() {
                if seen.insert(format!("{name}::{other}")) {
                    todo.push([&taken[..i], &[v as u32]].concat());
                }
            }
        }
        all.push(script);
    }
    (all, seen)
}

/// Every number with a fraction in it, with the name of its field.
fn floats(v: &Value, name: &str, out: &mut Vec<(String, f64)>) {
    match v {
        Value::Number(n) if n.is_f64() => out.push((name.to_owned(), n.as_f64().unwrap())),
        Value::Array(a) => a.iter().for_each(|v| floats(v, name, out)),
        Value::Object(o) => o.iter().for_each(|(k, v)| floats(v, k, out)),
        _ => {}
    }
}

/// The floats of a message as JSON has them: another way than the one under test. (JSON knows no
/// NaN and no infinity: they become `null`, which reads back as no float.)
fn floats_of(m: &ServerMsg) -> Vec<(String, f64)> {
    let json = serde_json::to_value(m).unwrap();
    let back: ServerMsg = serde_json::from_value(json.clone())
        .unwrap_or_else(|e| panic!("not a number in {m:?}: {e}"));
    assert_eq!(&back, m);
    let mut out = Vec::new();
    floats(&json, "", &mut out);
    out
}

#[test]
fn no_bad_float_of_any_message_gets_through() {
    let (scripts, seen) = every_variant();
    // (That it does find them, the ones deep inside too.)
    for v in [
        "ServerMsg::ChestLog",
        "GameEvent::FocusLit",
        "GameEvent::TrialState",
        "MusicMsg::Notes",
        "LodgingMsg::Layout",
        "TradeStep::ReadyByServer",
        "StoreAnswer::Done",
    ] {
        assert!(seen.contains(v), "{v} in {seen:?}");
    }
    let mut tried = 0;
    for script in &scripts {
        for i in 0..made(script, None).1.floats {
            for bad in BAD {
                let (msg, _) = made(script, Some((i, bad)));
                tried += 1;
                let was = format!("{msg:?}");
                let Some(msg) = tidy(msg) else { continue };
                for (name, f) in floats_of(&msg) {
                    let most = match name.as_str() {
                        "spot" | "aim" => PACKED,
                        _ => FAR,
                    };
                    assert!(f.abs() <= most.into(), "{name} = {f} of {was}");
                }
            }
        }
    }
    assert!(tried > 60 * BAD.len(), "{tried}");
}

#[test]
fn good_floats_of_every_message_get_through() {
    for script in every_variant().0 {
        let (msg, _) = made(&script, None);
        let was = floats_of(&msg);
        let now = tidy(msg).unwrap_or_else(|| panic!("{script:?} dropped"));
        assert_eq!(floats_of(&now), was, "{now:?}");
    }
}

const FROM: PlayerId = PlayerId(9);

fn heard(event: GameEvent) -> Option<GameEvent> {
    match tidy(ServerMsg::Event { from: FROM, event })? {
        ServerMsg::Event { event, .. } => Some(event),
        m => panic!("{m:?}"),
    }
}

fn seen(states: Vec<EntityState>) -> Vec<EntityState> {
    match tidy(ServerMsg::EntityStates { from: FROM, states }) {
        Some(ServerMsg::EntityStates { states, .. }) => states,
        m => panic!("{m:?}"),
    }
}

/// The largest floats an honest game sends.
#[test]
fn honest_extremes_are_untouched() {
    // A mini-boss whose three statues stand as far off as they can (`own_deep.rs`), dead without a
    // countdown.
    let e = EntityState {
        pos: [2500.0, 1500.0],
        vel: [-900.0, 1200.0],
        ai: EnemyAi {
            t: -1.0,
            cd: 60.0,
            aim: [PACKED - 1.0, 0.0],
            spot: Some([PACKED - 1.0; 2]),
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(seen(vec![e; 40]), [e; 40]);
    // Its telegraph is heard, too.
    let t = GameEvent::EnemyTelegraph {
        entity: EntityId(1),
        attack: 3,
        secs: 1.2,
        aim: [PACKED - 1.0; 2],
    };
    assert!(matches!(
        heard(t),
        Some(GameEvent::EnemyTelegraph { secs: 1.2, .. })
    ));
    // The clock of a computer that has been on for a year.
    let clock = ServerMsg::Clock {
        sent: 31_536_000.5,
        server_ms: 1_800_000_000_000,
    };
    assert_eq!(tidy(clock.clone()), Some(clock));
}

#[test]
fn a_foe_that_is_nowhere_is_left_out_and_the_others_come() {
    let good = EntityState {
        id: EntityId(1),
        ..Default::default()
    };
    let mut lost = good;
    lost.pos[1] = f32::NAN;
    let mut mad = good;
    mad.pos = [5.0, 6.0];
    mad.ai = EnemyAi {
        t: f32::NAN,
        cd: f32::INFINITY,
        aim: [f32::NAN, 0.0],
        spot: Some([0.0, f32::NEG_INFINITY]),
        ..Default::default()
    };
    let got = seen(vec![good, lost, mad]);
    assert_eq!(got.len(), 2);
    assert_eq!(got[0], good);
    let calm = EnemyAi {
        aim: mad.pos,
        ..Default::default()
    };
    assert_eq!(got[1].ai, calm);
}

/// Who waits for a zone gets in, whatever somebody left lying there.
#[test]
fn a_zone_is_entered_with_bad_floats_in_it() {
    let nan = PlayerState {
        pos: [f32::NAN; 2],
        ..Default::default()
    };
    let ann = PlayerInfo {
        id: FROM,
        name: "Ann".into(),
        appearance: Default::default(),
        state: Some(nan),
    };
    let zone = |empty_secs| {
        ServerMsg::ZoneWelcome(coop_protocol::ZoneWelcome {
            zone: "hub".into(),
            authority: FROM,
            players: vec![ann.clone()],
            entities: vec![EntityState {
                vel: [f32::INFINITY, 0.0],
                ..Default::default()
            }],
            props: Vec::new(),
            empty_secs,
            seed: 1,
            memos: Vec::new(),
        })
    };
    for (said, taken) in [(f32::NAN, 0.0), (-1.0, 0.0), (90.0, 90.0), (3e8, FAR)] {
        let Some(ServerMsg::ZoneWelcome(z)) = tidy(zone(said)) else {
            panic!("dropped");
        };
        assert_eq!(z.empty_secs, taken);
        assert!(z.players[0].state.is_none() && z.entities.is_empty());
    }
    assert_eq!(
        tidy(ServerMsg::PlayerState {
            id: FROM,
            state: nan
        }),
        None
    );
}

/// A knock that is none does not swallow the hit, nor the answer everybody's ledger waits for.
#[test]
fn hits_count_without_their_knock() {
    let bad = [f32::NAN, 1.0];
    let hit = GameEvent::EntityHit {
        seq: 1,
        entity: EntityId(1),
        damage: 5,
        crit: false,
        knockback: bad,
    };
    assert!(matches!(
        heard(hit),
        Some(GameEvent::EntityHit {
            damage: 5,
            knockback: [0.0, 0.0],
            ..
        })
    ));
    let answer = GameEvent::HitResolved {
        attacker: FROM,
        seq: 1,
        entity: EntityId(1),
        applied: true,
        damage: 5,
        crit: false,
        knockback: bad,
        hp: 1,
        max_hp: 6,
        killed: false,
        kill_no: 0,
    };
    assert!(matches!(
        heard(answer),
        Some(GameEvent::HitResolved {
            seq: 1,
            knockback: [0.0, 0.0],
            ..
        })
    ));
    let cast = GameEvent::AbilityCast {
        ability: 1,
        pos: bad,
        dir: [1.0, 0.0],
        windup: 0.5,
    };
    assert_eq!(heard(cast), None, "a cast from nowhere is none");
}

/// No warning lasts longer than its bound, and none in the game's data comes near it.
#[test]
fn warnings_end() {
    let shot = |delay| GameEvent::ProjectileFired {
        seq: 1,
        owner: EntityId(1),
        kind: 0,
        pos: [1.0; 2],
        vel: [1.0; 2],
        delay,
    };
    assert_eq!(heard(shot(1e30)), Some(shot(MAX_WARNING)));
    assert_eq!(heard(shot(1.7)), Some(shot(1.7)));
    let cast = |windup| GameEvent::AbilityCast {
        ability: 1,
        pos: [1.0; 2],
        dir: [1.0, 0.0],
        windup,
    };
    assert_eq!(heard(cast(9e4)), Some(cast(MAX_WARNING)));

    fn longest(v: &Value, name: &str, most: &mut f64) {
        match v {
            Value::Number(n) if name.contains("windup") || name.contains("_delay") => {
                *most = most.max(n.as_f64().unwrap());
            }
            Value::Array(a) => a.iter().for_each(|v| longest(v, name, most)),
            Value::Object(o) => o.iter().for_each(|(k, v)| longest(v, k, most)),
            _ => {}
        }
    }
    let mut most = 0.0;
    for file in ["enemies", "abilities"] {
        let path = format!(
            "{}/../../godot/data/{file}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let json = std::fs::read_to_string(path).unwrap();
        longest(&serde_json::from_str(&json).unwrap(), "", &mut most);
    }
    assert!(
        (1.0..f64::from(MAX_WARNING) / 2.0).contains(&most),
        "{most}"
    );
}

/// A list that was too long costs what is kept of it, not what came.
#[test]
fn a_cut_list_gives_its_memory_back() {
    let held = |n| ServerMsg::Shelf {
        place: coop_protocol::Place::Shared("chest".into()),
        held: (0..n)
            .map(|id| Held {
                id,
                goods: Goods::default(),
                tag: String::new(),
                note: String::new(),
                from: coop_protocol::PublicId(1),
                from_name: String::new(),
                at: 0,
            })
            .collect(),
    };
    let Some(ServerMsg::Shelf { held, .. }) = tidy(held(200_000)) else {
        panic!();
    };
    assert_eq!(held.len(), MAX_ENTRIES);
    assert!(held.capacity() < 2 * MAX_ENTRIES, "{}", held.capacity());
    let ids = (0..200_000).collect();
    let Some(ServerMsg::DeliveriesDone { ids }) = tidy(ServerMsg::DeliveriesDone { ids }) else {
        panic!();
    };
    assert!(ids.capacity() < 2 * MAX_ENTRIES);
}

#[test]
fn who_knocks_without_end_is_not_answered_without_end() {
    let mut door = Answers::knocks();
    // A minute of twenty knocks a second, and somebody else's in between.
    let n = (0..1200).filter(|i| door.to(FROM, *i as f32 / 20.0));
    assert!((60..=81).contains(&n.count()));
    for i in 0..20 {
        assert!(door.to(PlayerId(1), i as f32 * 3.0));
    }
    // Any number of players makes it no larger than a full world.
    for id in 0..100_000 {
        door.to(PlayerId(id), 60.0);
    }
    assert!(door.by.len() <= MAX_PEOPLE);
    assert!(door.to(PlayerId(200_000), 90.0), "and the quiet make room");
}
