//! Which input does what in photo mode, for every set of bindings. The page's rows go by the menus' own
//! keys (arrows, D-pad), the camera by those the character moves with (W A S D) and by the sticks. Where one
//! hand has only one set of directions (the layouts for one hand on the keys, the right half of a gamepad)
//! they are the page's while it is up and the camera's while it is away. The rest is found among the
//! keys of play, so nothing is ever on two things at once, however the player has bound them.

use crate::logic::bindings::{Bind, Bindings, Device, Layout, keys, pad};

/// What one device does.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Keys {
    /// Through the rows and their values: left, right, up, down.
    pub rows: [Vec<Bind>; 4],
    /// The camera, in the same order. Empty: it moves with [`Self::rows`] while the page is away.
    pub camera: [Vec<Bind>; 4],
    pub accept: Vec<Bind>,
    /// Out of it, with one press.
    pub leave: Vec<Bind>,
    /// Puts the page away and brings it back.
    pub page: Option<Bind>,
    pub shoot: Option<Bind>,
    /// Back to the player.
    pub home: Option<Bind>,
    pub zoom_out: Vec<Bind>,
    pub zoom_in: Vec<Bind>,
}

/// The mouse works the page and drags the picture whatever it is bound to: left, right and the wheel.
fn of_the_page(b: Bind) -> bool {
    matches!(
        b,
        Bind::Mouse {
            button: 1 | 2 | 4..=7
        }
    )
}

pub const MOVES: [&str; 4] = ["move_left", "move_right", "move_up", "move_down"];

impl Keys {
    pub fn of(b: &Bindings, dev: Device) -> Self {
        let bound = |a: &str| -> Vec<Bind> {
            b.get(a).map_or(Vec::new(), |x| {
                (x.slots(dev).iter().flatten().copied())
                    .filter(|b| !of_the_page(*b))
                    .collect()
            })
        };
        let mut k = Self::default();
        let half = b.pad_half();
        match dev {
            Device::Keyboard => {
                k.rows =
                    [keys::LEFT, keys::RIGHT, keys::UP, keys::DOWN].map(|c| vec![Bind::key(c)]);
                // (As in every menu: the keys around WASD work it when no arrow key moves.)
                let menus = b.moves_without_arrows();
                k.accept = [keys::ENTER, keys::KP_ENTER, keys::SPACE]
                    .map(Bind::key)
                    .into();
                for (i, a) in MOVES.into_iter().enumerate() {
                    if menus {
                        k.rows[i].extend(bound(a));
                    } else {
                        k.camera[i] = bound(a);
                    }
                }
                if menus {
                    k.accept.extend(bound("jump"));
                }
                k.leave = vec![Bind::key(keys::ESCAPE)];
            }
            Device::Gamepad => {
                let stick = |x, y| {
                    [(x, false), (x, true), (y, false), (y, true)].map(|(a, p)| Bind::axis(a, p))
                };
                let (left, right) = (stick(pad::LX, pad::LY), stick(pad::RX, pad::RY));
                if half == Some(Layout::RightPad) {
                    k.rows = right.map(|b| vec![b]);
                } else {
                    k.rows = [pad::DLEFT, pad::DRIGHT, pad::DUP, pad::DDOWN]
                        .map(|i| vec![Bind::button(i)]);
                    k.camera = left.map(|b| vec![b]);
                    if half.is_none() {
                        for (c, r) in k.camera.iter_mut().zip(right) {
                            c.push(r);
                        }
                    }
                }
                let (ok, back) = b.menu_pad();
                k.accept = vec![ok];
                k.leave = vec![back, Bind::button(pad::START)];
            }
        }
        // One thing for one input: the way out goes first, then the menus' keys, then the camera.
        let mut taken: Vec<Bind> = Vec::new();
        let mut keep = |list: &mut Vec<Bind>| {
            list.retain(|b| {
                let free = !taken.contains(b);
                if free {
                    taken.push(*b);
                }
                free
            });
        };
        keep(&mut k.leave);
        keep(&mut k.accept);
        for list in &mut k.rows {
            keep(list);
        }
        let mut more = [bound("menu"), bound("photo")].concat();
        keep(&mut more);
        k.leave.extend(more);
        for list in &mut k.camera {
            keep(list);
        }
        if k.camera.iter().any(Vec::is_empty) {
            // (Half a camera is none.)
            for list in std::mem::take(&mut k.camera) {
                taken.retain(|b| !list.contains(b));
            }
        }
        let mut find = |actions: &[&str]| {
            let all = actions.iter().flat_map(|a| bound(a));
            let b = all.into_iter().find(|b| !taken.contains(b))?;
            taken.push(b);
            Some(b)
        };
        k.page = find(match dev {
            Device::Keyboard => &["emote", "ping", "inspect", "chat"],
            Device::Gamepad => &["use_potion", "emote", "ability_mod"],
        });
        k.shoot = find(&["attack", "dash"]);
        k.home = find(match dev {
            Device::Keyboard => &["mend", "charge", "ability_1"],
            Device::Gamepad => &["world_map", "ability_mod"],
        });
        let (mut far, mut near) = match dev {
            Device::Keyboard => {
                let (mut a, mut b) = (bound("use_potion"), bound("interact"));
                a.push(Bind::key(keys::PAGE_DOWN));
                b.push(Bind::key(keys::PAGE_UP));
                (a, b)
            }
            Device::Gamepad => {
                let (prev, next) = b.menu_pad_tabs();
                let more = |i| {
                    if half.is_none() {
                        vec![Bind::axis(i, true)]
                    } else {
                        Vec::new()
                    }
                };
                let (mut a, mut b) = (more(pad::LT), more(pad::RT));
                a.push(prev);
                b.push(next);
                (a, b)
            }
        };
        for (a, b) in [(&mut far, &mut k.zoom_out), (&mut near, &mut k.zoom_in)] {
            a.retain(|x| !taken.contains(x));
            taken.extend(a.iter().copied());
            *b = std::mem::take(a);
        }
        if k.zoom_out.is_empty() || k.zoom_in.is_empty() {
            (k.zoom_out, k.zoom_in) = Default::default();
        }
        k
    }

    /// The camera and the rows go by the same directions.
    pub fn shared(&self) -> bool {
        self.camera[0].is_empty()
    }

    /// What moves the camera while the page is up, or away.
    pub fn moves(&self, page: bool) -> [Vec<Bind>; 4] {
        std::array::from_fn(|i| {
            let mut all = self.camera[i].clone();
            if !page {
                all.extend(self.rows[i].iter().copied());
            }
            all
        })
    }

    /// Every input, with what it does.
    pub fn all(&self) -> Vec<(Bind, &'static str)> {
        let mut out = Vec::new();
        let mut add = |l: &[Bind], what| out.extend(l.iter().map(|b| (*b, what)));
        for i in 0..4 {
            add(&self.rows[i], ["left", "right", "up", "down"][i]);
            add(
                &self.camera[i],
                ["cam left", "cam right", "cam up", "cam down"][i],
            );
        }
        add(&self.accept, "accept");
        add(&self.leave, "leave");
        add(&self.zoom_out, "farther");
        add(&self.zoom_in, "closer");
        for (b, what) in [
            (self.page, "page"),
            (self.shoot, "shoot"),
            (self.home, "home"),
        ] {
            add(b.as_slice(), what);
        }
        out
    }
}

/// Presses of a direction that is kept down: the first at once, the next after a while, then quickly.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Repeat(Option<f32>);

impl Repeat {
    const FIRST: f32 = 0.38;
    const NEXT: f32 = 0.11;

    pub fn step(&mut self, down: bool, dt: f32) -> bool {
        match (&mut self.0, down) {
            (_, false) => {
                self.0 = None;
                false
            }
            (None, true) => {
                self.0 = Some(Self::FIRST);
                true
            }
            (Some(t), true) => {
                *t -= dt;
                let due = *t <= 0.0;
                if due {
                    *t += Self::NEXT;
                }
                due
            }
        }
    }

    /// Held since before it counted: nothing until it is let go.
    pub fn block(&mut self) {
        self.0 = Some(f32::INFINITY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(b: &Bindings, what: &str) {
        for dev in [Device::Keyboard, Device::Gamepad] {
            let k = Keys::of(b, dev);
            let all = k.all();
            for (i, (x, a)) in all.iter().enumerate() {
                assert_eq!(x.device(), dev);
                for (y, b) in &all[i + 1..] {
                    assert!(x != y, "{what}: {} is {a} and {b}", x.label());
                }
            }
            assert!(k.rows.iter().all(|r| !r.is_empty()), "{what}");
            assert!(!k.accept.is_empty() && !k.leave.is_empty(), "{what}");
            // The camera moves somehow: beside the page, or with it away.
            assert!(
                !k.shared() || k.page.is_some(),
                "{what}: no camera on {dev:?}"
            );
            assert!(k.moves(false).iter().all(|m| !m.is_empty()));
        }
    }

    #[test]
    fn nothing_is_on_two_things_in_any_layout() {
        for l in Layout::ALL {
            let mut b = Bindings::default();
            l.apply(&mut b);
            check(&b, l.label());
            let dev = l.device().unwrap_or(Device::Keyboard);
            let k = Keys::of(&b, dev);
            assert!(k.page.is_some() && k.shoot.is_some(), "{l:?}");
            let shared = matches!(l, Layout::LeftHand | Layout::RightHand | Layout::RightPad);
            assert_eq!(k.shared(), shared, "{l:?}");
        }
    }

    #[test]
    fn the_usual_keys() {
        let b = Bindings::default();
        let k = Keys::of(&b, Device::Keyboard);
        let name = |b: Option<Bind>| b.map(Bind::label).unwrap_or_default();
        assert_eq!([name(k.page), name(k.shoot), name(k.home)], ["T", "J", "R"]);
        assert_eq!(
            k.camera.each_ref().map(|c| c[0].label()),
            ["A", "D", "W", "S"]
        );
        assert_eq!(
            (k.zoom_out[0].label(), k.zoom_in[0].label()),
            ("Q".into(), "E".into())
        );
        let k = Keys::of(&b, Device::Gamepad);
        assert_eq!(
            [name(k.page), name(k.shoot), name(k.home)],
            ["Y", "X", "R3"]
        );
        assert_eq!(k.leave[0].label(), "B");
        assert_eq!((k.zoom_out.len(), k.zoom_in.len()), (2, 2));
    }

    /// (The right button put the page away and took a photo.)
    #[test]
    fn a_mouse_button_of_the_page_does_nothing_else() {
        use crate::logic::bindings::{ACTIONS, Set, set_of};
        for d in ACTIONS.iter().filter(|d| set_of(d.id) == Set::Play) {
            for button in [1, 2, 4, 5] {
                let mut b = Bindings::default();
                if b.assign(d.id, 0, Bind::Mouse { button }).is_ok() {
                    let k = Keys::of(&b, Device::Keyboard);
                    let mouse = |(x, _): &(Bind, _)| matches!(x, Bind::Mouse { .. });
                    assert!(!k.all().iter().any(mouse), "{} on {button}", d.id);
                    check(&b, d.id);
                }
            }
        }
        // (The thumb's buttons are free.)
        let mut b = Bindings::default();
        b.assign("emote", 0, Bind::Mouse { button: 8 }).unwrap();
        let page = Keys::of(&b, Device::Keyboard).page;
        assert_eq!(page, Some(Bind::Mouse { button: 8 }));
    }

    /// Whatever the player binds: each action on each input in turn.
    #[test]
    fn no_binding_of_the_players_breaks_it() {
        use crate::logic::bindings::{ACTIONS, Set, set_of};
        for l in Layout::ALL {
            let mut base = Bindings::default();
            l.apply(&mut base);
            for d in ACTIONS.iter().filter(|d| set_of(d.id) == Set::Play) {
                for code in [
                    keys::LEFT,
                    keys::UP,
                    keys::SPACE,
                    keys::ENTER,
                    'W' as u32,
                    'T' as u32,
                ] {
                    let mut b = base.clone();
                    if b.assign(d.id, 0, Bind::key(code)).is_ok() {
                        check(&b, d.id);
                    }
                }
                for i in pad::A..=pad::DRIGHT {
                    let mut b = base.clone();
                    if b.assign(d.id, 0, Bind::button(i)).is_ok() {
                        check(&b, d.id);
                    }
                }
            }
        }
    }

    #[test]
    fn a_key_kept_down_repeats() {
        let mut r = Repeat::default();
        let n = (0..60).filter(|_| r.step(true, 1.0 / 60.0)).count();
        assert!((6..=8).contains(&n), "{n}");
        assert!(!r.step(false, 0.1) && r.step(true, 0.1));
        r.block();
        assert!(!r.step(true, 9.0) && !r.step(false, 0.1) && r.step(true, 0.1));
    }
}
