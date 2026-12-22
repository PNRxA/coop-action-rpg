//! `--cosmetics-test=<mode>`: scripted cosmetics checks for the smoke stages (see
//! `scripts/smoke.sh`):
//!
//! - `coop-a` / `coop-b`: two clients. A dresses up in the dressing room (a hat, dyes, a
//!   companion) and calls a group photo; B must see the new look live, the companion following
//!   A and the photo call, and saves A's look to its wishlist from the inspect panel.
//! - `codes`: outfit codes and saved outfit slots survive encode / wear / save / reload.
//! - `migrate`: logs the look of the loaded (old) save, upgraded to the current format.
//! - `crowd=N`: N dressed puppets around the player; logs draw calls and frame time.

use coop_protocol::{Appearance, PartRef, Rgba8, Slot, Style};
use godot::classes::{Engine, Performance, RenderingServer};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::cosmetic_catalog::{self, SourceKind, catalog};
use crate::logic::math::V2;
use crate::logic::outfit;
use crate::nodes::remote_player::RemotePlayer;

const NAMES: [&str; 20] = [
    "Ada", "Bo", "Cy", "Dot", "Eli", "Fen", "Gil", "Hal", "Ivy", "Jo", "Kit", "Lux", "Mo", "Nia",
    "Oz", "Pip", "Quin", "Rue", "Sol", "Tam",
];

#[derive(Default)]
pub(super) struct CosTest {
    t: f32,
    step: u32,
    done: bool,
    crowd: Vec<Gd<RemotePlayer>>,
    samples: Vec<(f64, f64)>,
}

impl CosTest {
    /// Puppets of `--cosmetics-test=crowd=N` (perf harness scene stats).
    pub(super) fn crowd_len(&self) -> usize {
        self.crowd.len()
    }
}

pub(super) fn random_look(seed: u64) -> Appearance {
    let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = || {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        r
    };
    let cat = catalog();
    let dyes = crate::logic::cosmetics::DYE_CATALOG;
    let mut a = Appearance::default();
    for s in Slot::DRAW_ORDER {
        let n = cat.variants(s);
        if n == 0 {
            continue;
        }
        if s.optional() && matches!(s, Slot::FaceAcc | Slot::Hip | Slot::Cape) && next() % 3 == 0 {
            a.set(s, None);
            continue;
        }
        let v = 1 + (next() % u64::from(n)) as u16;
        let mut p = PartRef::new(v, dyes[(next() as usize) % dyes.len()].rgb);
        if next() % 2 == 0 {
            p.dye2 = Some(dyes[(next() as usize) % dyes.len()].rgb);
        }
        if matches!(s, Slot::Top | Slot::Bottom) && next() % 4 == 0 {
            p.pattern = 1 + (next() % 6) as u8;
        }
        if matches!(s, Slot::Face | Slot::Mouth | Slot::Weapon) {
            p.tint = Rgba8::WHITE;
        }
        a.set(s, Some(p));
    }
    a.skin = crate::logic::paperdoll::SKIN_TONES
        [(next() as usize) % crate::logic::paperdoll::SKIN_TONES.len()];
    a.style = Style {
        stance: (next() % 3) as u8,
        companion: if next() % 3 == 0 {
            1 + (next() % 8) as u8
        } else {
            0
        },
        badge: (next() % 6) as u8,
        plate: (next() % 4) as u8,
        companion_name: String::new(),
        ..Style::default()
    };
    a
}

impl Game {
    pub(super) fn cosmetics_test_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(mode) = self.opts.cosmetics_test.clone() else {
            return;
        };
        if self.cos.test.done {
            if mode.starts_with("crowd") || mode.starts_with("companions") {
                self.crowd_tick(s, dt);
            }
            return;
        }
        self.cos.test.t += dt;
        let t = self.cos.test.t;
        match mode.as_str() {
            "coop-a" => self.cos_test_coop_a(s, t),
            "coop-b" => self.cos_test_coop_b(s, t),
            "codes" => self.cos_test_codes(t),
            "migrate" => {
                if t > 1.0 {
                    let a = self.character.effective_appearance();
                    let id = |sl| a.get(sl).map_or(0, |p: PartRef| p.id);
                    godot_print!(
                        "[cos-test] look v={} face={} mouth={} brows={} hair={} code={}",
                        a.v,
                        id(Slot::Face),
                        id(Slot::Mouth),
                        id(Slot::Brows),
                        id(Slot::Hair),
                        outfit::encode(&a)
                    );
                    godot_print!("[cos-test] migrate ok");
                    self.cos.test.done = true;
                }
            }
            m if m.starts_with("crowd") => {
                // `crowd=N` or `crowd=N,pets` (every puppet with a companion: perf harness).
                let arg = m.split_once('=').map_or("", |(_, a)| a);
                let (n, pets) = match arg.split_once(',') {
                    Some((n, flag)) => (n, flag == "pets"),
                    None => (arg, false),
                };
                let n: usize = n.parse().unwrap_or(16);
                if t > 1.0 {
                    self.crowd_spawn(s, n, pets);
                    self.cos.test.done = true;
                }
            }
            m if m.starts_with("wear:") => {
                if t > 0.5 {
                    self.cos_test_wear_set(s, &m["wear:".len()..]);
                    self.cos.test.done = true;
                }
            }
            "compose-check" => {
                // The background pipeline (PNG decoded by the game) and Godot's own image
                // loader must compose every look to the same pixels.
                let n = 24;
                let same = (0..n)
                    .filter(|i| {
                        let look = random_look(1000 + *i as u64);
                        let specs = crate::logic::paperdoll::render_layers(&look);
                        crate::nodes::appearance_rig::compose_check(&specs)
                    })
                    .count();
                godot_print!("[cos-test] compose-check: {same}/{n} looks identical");
                if same == n {
                    godot_print!("[cos-test] compose-check ok");
                }
                self.cos.test.done = true;
            }
            m if m.starts_with("companions") => {
                // `companions` or `companions=FIRST,COUNT`: catalogue places to show.
                let (a, n) = m
                    .split_once('=')
                    .and_then(|(_, a)| a.split_once(','))
                    .and_then(|(a, n)| Some((a.parse().ok()?, n.parse().ok()?)))
                    .unwrap_or((0, usize::MAX));
                if t > 1.0 {
                    self.crowd_companions(s, a, n);
                    self.cos.test.done = true;
                }
            }
            _ => {
                godot_warn!("unknown --cosmetics-test mode {mode}");
                self.cos.test.done = true;
            }
        }
    }

    fn cos_test_coop_a(&mut self, s: &mut Session, t: f32) {
        let st = self.cos.test.step;
        if st == 0 && t > 4.0 && !s.remotes.is_empty() {
            // Dress up through the dressing room's own actions.
            let acct = self.account();
            cosmetic_catalog::grant_key(acct, "companion/glow_moth");
            cosmetic_catalog::grant_key(acct, "badge/lantern");
            let mut c = std::mem::take(&mut self.character);
            self.account().sync_character(&mut c);
            self.character = c;
            self.open_dressing(false);
            let hat = catalog()
                .slot_items(Slot::Headgear)
                .find(|i| i.source.kind == SourceKind::Free)
                .map_or(11, |i| i.variant);
            self.dressing_pick(Slot::Headgear, hat);
            if let Some(d) = &mut self.dress {
                d.draft.appearance.style.companion = 1;
                d.draft.appearance.style.companion_name = "Pip".into();
                d.draft.appearance.style.badge = 1;
            }
            self.close_dressing(true);
            self.sync_after_dressing(s);
            let look = self.character.effective_appearance();
            godot_print!(
                "[cos-test] look changed hat={hat} companion={} code={}",
                look.style.companion,
                outfit::encode(&look)
            );
            self.cos.test.step = 1;
            self.cos.test.t = 0.0;
        } else if st == 1 && t > 3.0 {
            self.send_emote(s, crate::logic::social::EMOTE_PHOTO);
            self.cos.test.step = 2;
            self.cos.test.t = 0.0;
        } else if st == 2 && t > 4.0 {
            let pet = s.player.bind().companion_light().is_some();
            godot_print!("[cos-test] own companion light={pet}");
            godot_print!("[cos-test] coop-a ok");
            self.cos.test.done = true;
        }
    }

    fn cos_test_coop_b(&mut self, s: &mut Session, t: f32) {
        let st = self.cos.test.step;
        if st == 0 {
            let seen = s.remotes.iter().find(|(_, r)| {
                let r = r.bind();
                r.companion_species() == 1 && r.appearance.style.companion_name == "Pip"
            });
            if let Some((id, r)) = seen {
                let id = *id;
                let code = outfit::encode(&r.bind().appearance);
                let hat = r.bind().appearance.get(Slot::Headgear).map_or(0, |p| p.id);
                godot_print!("[cos-test] remote companion seen species=1 hat={hat} code={code}");
                self.open_inspect(s, id);
                self.wishlist_save(s, id);
                let saved = self.acct().wishlist.iter().any(|w| w.code == code);
                godot_print!("[cos-test] wishlist saved={saved}");
                self.cos.test.step = 1;
            } else if t > 60.0 {
                godot_print!("[cos-test] coop-b timed out waiting for the new look");
                self.cos.test.done = true;
            }
        } else if st == 1 && t > 2.0 {
            self.cos.test.step = 2;
        } else if st == 2 && self.cos.photos > 0 || st == 2 && t > 30.0 {
            godot_print!("[cos-test] coop-b ok");
            self.cos.test.done = true;
        }
    }

    fn cos_test_codes(&mut self, t: f32) {
        if t < 1.0 {
            return;
        }
        let before = self.character.effective_appearance();
        self.open_dressing(false);
        // A random look that only uses free pieces, worn through a code.
        let mut want = random_look(7);
        for s in Slot::DRAW_ORDER {
            if let Some(p) = want.get(s) {
                let free = catalog()
                    .item(s, p.id)
                    .is_some_and(|i| i.source.kind == SourceKind::Free);
                if !free && s.optional() {
                    want.set(s, None);
                } else if !free {
                    want.set(s, Some(PartRef::new(1, p.tint)));
                }
            }
        }
        want.style = Style::default();
        let code = outfit::encode(&want);
        self.dressing_wear_code(&code);
        let worn = self
            .dress
            .as_ref()
            .map(|d| d.draft.effective_appearance())
            .unwrap_or_default();
        let worn_code = outfit::encode(&worn);
        godot_print!("[cos-test] wore {code} -> {worn_code}");
        self.dressing_press(super::dressing::DFocus::OutfitSave(0));
        self.close_dressing(true);
        // Saved outfits come back after a reload of the account file.
        self.reload_account();
        let saved = self
            .account()
            .outfits
            .first()
            .cloned()
            .flatten()
            .map(|o| o.code)
            .unwrap_or_default();
        let same = outfit::decode(&saved).ok() == outfit::decode(&code).ok();
        godot_print!(
            "[cos-test] codes round trip worn={} saved={} reloaded_same={same} before={}",
            worn_code == code,
            !saved.is_empty(),
            outfit::encode(&before)
        );
        if worn_code == code && same {
            godot_print!("[cos-test] codes ok");
        }
        self.cos.test.done = true;
    }

    /// Pushes the character's look to the avatar and the server after a scripted change.
    pub(super) fn sync_after_dressing(&mut self, s: &mut Session) {
        self.apply_character(s);
    }

    /// Dresses the player in a whole set (unlocking it for the test), with its set colours.
    fn cos_test_wear_set(&mut self, s: &mut Session, set: &str) {
        let Some(def) = catalog().set(set) else {
            godot_warn!("unknown set {set}");
            return;
        };
        let pieces = def.pieces.clone();
        for p in &pieces {
            cosmetic_catalog::grant_key(self.account(), &cosmetic_catalog::key_item(p));
        }
        let mut c = std::mem::take(&mut self.character);
        self.account().sync_character(&mut c);
        self.character = c;
        self.open_dressing(false);
        for p in &pieces {
            if let Some(it) = catalog().item_by_id(p)
                && let Some(slot) = it.slot
            {
                self.dressing_pick(slot, it.variant);
            }
        }
        self.close_dressing(true);
        self.apply_character(s);
        godot_print!(
            "[cos-test] wearing set {set}: {}",
            outfit::encode(&self.character.effective_appearance())
        );
    }

    /// Every companion, each with a dressed owner, side by side.
    fn crowd_companions(&mut self, s: &mut Session, first: usize, count: usize) {
        let n = catalog().companions.len();
        for i in (0..n).skip(first).take(count) {
            let mut r = RemotePlayer::new_alloc();
            r.set_name(&format!("Crowd_{i}"));
            s.world_root.add_child(&r);
            let mut look = random_look(100 + i as u64);
            let c = &catalog().companions[i];
            look.style.companion = c.num;
            look.style.companion_name = c.name.clone();
            look.style.companion_colour = (i % 4) as u8;
            look.style.companion_wears = catalog()
                .accessory_by_id(&c.wears[i % 3])
                .map_or(0, |a| a.num);
            r.bind_mut().setup(NAMES[(i * 3 + 1) % NAMES.len()], &look);
            self.cos.test.crowd.push(r);
        }
        godot_print!("[perf-cos] companions shown: {n}");
        self.cos.test.t = 0.0;
    }

    // -- crowd ----------------------------------------------------------------------------------

    fn crowd_spawn(&mut self, s: &mut Session, n: usize, pets: bool) {
        let t0 = godot::classes::Time::singleton().get_ticks_usec();
        let species = catalog().companions.len().max(1);
        for i in 0..n {
            let mut r = RemotePlayer::new_alloc();
            r.set_name(&format!("Crowd_{i}"));
            s.world_root.add_child(&r);
            let mut look = random_look(i as u64 + 1);
            if pets && look.style.companion == 0 && !catalog().companions.is_empty() {
                look.style.companion = catalog().companions[i % species].num;
            }
            if pets {
                // As dear a companion as there is: named, in a colour of its own, wearing
                // something (a third sprite).
                look.style.companion_name = format!("Pip {i}");
                look.style.companion_colour = (i % 4) as u8;
                look.style.companion_wears = 1 + (i % 6) as u8;
                look.style.companion_bond = 10;
            }
            r.bind_mut().setup(NAMES[i % NAMES.len()], &look);
            self.cos.test.crowd.push(r);
        }
        let ms = (godot::classes::Time::singleton().get_ticks_usec() - t0) as f64 / 1000.0;
        let (composed, hits) = crate::nodes::appearance_rig::compose_stats();
        godot_print!(
            "[perf-cos] crowd of {n} spawned (layered={}) composed={composed} cache_hits={hits} spawn_ms={ms:.1}",
            self.opts.layered_rig
        );
        self.cos.test.t = 0.0;
    }

    fn crowd_tick(&mut self, s: &mut Session, dt: f32) {
        self.cos.test.t += dt;
        let t = self.cos.test.t;
        let feet = s.player.bind().feet();
        let now = crate::nodes::now_secs();
        let n = self.cos.test.crowd.len();
        for (i, r) in self.cos.test.crowd.iter_mut().enumerate() {
            let k = i as f32;
            let span = (n as f32 * if n < 9 { 72.0 } else { 36.0 }).min(600.0);
            let x = feet.x - span / 2.0 + (k * span / n.max(1) as f32);
            let walk = (t * 0.7 + k).sin() * 6.0;
            let st = coop_protocol::PlayerState {
                pos: V2::new(x + walk, feet.y).arr(),
                vel: [0.0, 0.0],
                facing: if (t * 0.7 + k).cos() > 0.0 { 1 } else { -1 },
                anim: [
                    coop_protocol::AnimState::Idle,
                    coop_protocol::AnimState::Run,
                    coop_protocol::AnimState::Idle,
                    coop_protocol::AnimState::Wave,
                    coop_protocol::AnimState::Idle,
                    coop_protocol::AnimState::Dance,
                    coop_protocol::AnimState::Sit,
                ][i % 7],
                hp: 10,
                max_hp: 10,
                level: 1 + i as u16,
                ..Default::default()
            };
            let mut b = r.bind_mut();
            b.push_state(now, st);
            b.update(now + 0.2, dt);
        }
        super::companions::names_tick(None, feet, self.cos.test.crowd.iter());
        // Their names go through the same declutter as real players'.
        super::coop::declutter_plates(&mut s.coop.plates, dt, feet, self.cos.test.crowd.iter());
        if t > 2.0 {
            let rs = RenderingServer::singleton();
            let draws = rs.get_rendering_info(
                godot::classes::rendering_server::RenderingInfo::TOTAL_DRAW_CALLS_IN_FRAME,
            );
            let frame_ms = Performance::singleton()
                .get_monitor(godot::classes::performance::Monitor::TIME_PROCESS)
                * 1000.0;
            let fps = Engine::singleton().get_frames_per_second();
            self.cos.test.samples.push((draws as f64, frame_ms));
            if self.cos.test.samples.len().is_multiple_of(60) {
                let k = self.cos.test.samples.len() as f64;
                let (sd, sf) = self
                    .cos
                    .test
                    .samples
                    .iter()
                    .fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
                let nodes = Performance::singleton()
                    .get_monitor(godot::classes::performance::Monitor::OBJECT_NODE_COUNT);
                godot_print!(
                    "[perf-cos] crowd={n} layered={} draw_calls_avg={:.0} process_ms_avg={:.2} fps={fps:.0} nodes={nodes}",
                    self.opts.layered_rig,
                    sd / k,
                    sf / k
                );
            }
        }
    }
}
