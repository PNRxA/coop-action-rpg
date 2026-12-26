//! Photo mode (docs/WEATHER_AND_PHOTOS.md): what can be chosen, how far the camera goes, when it may be
//! opened and what ends it. What must not be seen: [`veil`]; which input does what: [`keys`]; the frames
//! round a picture: [`frames`]; the file: [`file`]. The game's side is `nodes/game/photo.rs`.

pub mod file;
pub mod frames;
pub mod keys;
pub mod veil;

use coop_protocol::AnimState;
use serde::{Deserialize, Serialize};

use super::math::{Rect, V2};
use super::social::EMOTES;
use super::weather::{Kind, Weather};

pub use frames::Frame;

/// The picture, in pixels of the world.
pub const W: i32 = 640;
pub const H: i32 = 360;

// ---------------------------------------------------------------------------------------------
// Opening and closing
// ---------------------------------------------------------------------------------------------

/// What the player is doing when they ask for it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Situation {
    pub down: bool,
    pub duel: bool,
    /// Fading to another zone, or channelling a travel.
    pub travelling: bool,
    pub talking: bool,
    pub trading: bool,
    /// Another window, an instrument or a gathering check has the keys.
    pub busy: bool,
    /// Carrying a trial's lantern.
    pub lantern: bool,
    /// A Lantern Trial runs here, in a shared world: nobody in it looks around with a free camera.
    pub trial: bool,
    /// A boss fight in a shared world (alone it stands still like everything else).
    pub boss_fight: bool,
    /// Seconds since a blow was dealt or taken.
    pub since_combat: f32,
    /// The developer tools' free camera or debug view is on.
    pub dev_camera: bool,
}

/// Why there is no photo mode now.
pub fn refusal(s: &Situation) -> Option<&'static str> {
    Some(if s.down {
        "No photos while you are down"
    } else if s.duel {
        "No photos in a duel"
    } else if s.travelling {
        "No photos on the way"
    } else if s.talking {
        "Finish the talk first"
    } else if s.trading {
        "Finish the trade first"
    } else if s.dev_camera {
        "Free camera and debug view off first"
    } else if s.busy {
        "Your hands are full just now"
    } else if s.lantern {
        "Set the lantern down first"
    } else if s.trial {
        "Not during a Lantern Trial"
    } else if s.boss_fight {
        "Not during a boss fight"
    } else if s.since_combat < super::stuck::CALM_SECS {
        "Too soon after a fight"
    } else {
        return None;
    })
}

/// What ended it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The player.
    Left,
    Hit,
    /// Down or dead.
    Down,
    Zone,
    /// Somebody asks us to trade or to a duel, and waits for an answer.
    Asked,
    FriendDown,
    Boss,
    Trial,
    Lost,
    /// Something else came up on the screen.
    Window,
    /// The session is over.
    Ended,
}

impl Why {
    pub const ALL: [Why; 11] = [
        Why::Left,
        Why::Hit,
        Why::Down,
        Why::Zone,
        Why::Asked,
        Why::FriendDown,
        Why::Boss,
        Why::Trial,
        Why::Lost,
        Why::Window,
        Why::Ended,
    ];

    /// The message about it (`None`: the player knows).
    pub fn text(self) -> Option<&'static str> {
        Some(match self {
            Why::Left | Why::Ended | Why::Window => return None,
            Why::Hit => "Photo mode closed: you were hit",
            Why::Down => "Photo mode closed: you went down",
            Why::Zone => "Photo mode closed: you are in another place",
            Why::Asked => "Photo mode closed: somebody asks you something",
            Why::FriendDown => "Photo mode closed: a friend is down",
            Why::Boss => "Photo mode closed: a boss fight begins",
            Why::Trial => "Photo mode closed: a Lantern Trial begins",
            Why::Lost => "Photo mode closed: the connection is gone",
        })
    }
}

/// What photo mode looks at each tick, to see whether it has to close.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Watch {
    pub zone: u64,
    pub alive: bool,
    pub hp: i32,
    /// Blows taken so far.
    pub blows: u32,
    pub online: bool,
    pub boss: bool,
    pub trial: bool,
    /// Friends in the zone who are down.
    pub friends_down: u32,
    /// An invitation to a trade or a duel is waiting.
    pub asked: bool,
    pub travelling: bool,
    pub window: bool,
}

/// Whether what is now, `now`, ends what began as `then`.
pub fn ends(then: &Watch, now: &Watch) -> Option<Why> {
    if then.online && !now.online {
        Some(Why::Lost)
    } else if now.zone != then.zone || now.travelling {
        Some(Why::Zone)
    } else if !now.alive {
        Some(Why::Down)
    } else if now.hp < then.hp || now.blows != then.blows {
        Some(Why::Hit)
    } else if now.boss && !then.boss {
        Some(Why::Boss)
    } else if now.trial && !then.trial {
        Some(Why::Trial)
    } else if now.friends_down > then.friends_down {
        Some(Why::FriendDown)
    } else if now.asked {
        Some(Why::Asked)
    } else if now.window {
        Some(Why::Window)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------------------------
// Camera
// ---------------------------------------------------------------------------------------------

/// Farthest the middle of the picture gets from the usual view's (px).
pub const REACH: V2 = V2::new(240.0, 135.0);
pub const ZOOMS: u8 = 4;
/// How fast the camera moves on screen (px/s).
pub const SPEED: f32 = 260.0;

/// The camera: the usual view is drawn at its usual size from [`Camera::world`], and the picture is
/// the middle part of it, enlarged. So a pixel of the world is always `zoom` x `zoom` whole pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Middle of the usual view.
    home: V2,
    size: V2,
    at: V2,
    pub zoom: u8,
}

impl Camera {
    /// `home`: the usual view's middle, `zone`: its size in pixels.
    pub fn new(home: V2, zone: V2) -> Self {
        let mut c = Self {
            home,
            size: zone,
            at: home,
            zoom: 1,
        };
        c.keep();
        c
    }

    fn keep(&mut self) {
        let z = f32::from(self.zoom);
        let one = |v: f32, home: f32, reach: f32, half: f32, size: f32| {
            let v = v.clamp(home - reach, home + reach);
            if size <= half * 2.0 {
                size / 2.0
            } else {
                v.clamp(half, size - half)
            }
        };
        let (w, h) = (W as f32 / 2.0 / z, H as f32 / 2.0 / z);
        self.at.x = one(self.at.x, self.home.x, REACH.x, w, self.size.x);
        self.at.y = one(self.at.y, self.home.y, REACH.y, h, self.size.y);
    }

    /// Moves it by so many pixels of the screen.
    pub fn pan(&mut self, by: V2) {
        self.at += by * (1.0 / f32::from(self.zoom));
        self.keep();
    }

    /// A step closer (1) or farther off (-1); whether there was one.
    pub fn zoom_by(&mut self, step: i32) -> bool {
        let to = (i32::from(self.zoom) + step).clamp(1, i32::from(ZOOMS)) as u8;
        let moved = to != self.zoom;
        self.zoom = to;
        self.keep();
        moved
    }

    /// The step of the row itself (its value clicked, or chosen): closer, and from the closest all the way
    /// back, so that one button is enough. The wheel and the zoom keys stop there.
    pub fn round(&self) -> i32 {
        if self.zoom < ZOOMS {
            1
        } else {
            1 - i32::from(ZOOMS)
        }
    }

    /// Back to the player: `me`, the middle of their body, in the middle as far as it goes.
    pub fn back_to(&mut self, me: V2) {
        self.at = if self.zoom == 1 { self.home } else { me };
        self.keep();
    }

    /// The middle of the picture.
    pub fn centre(&self) -> V2 {
        V2::new(self.at.x.round(), self.at.y.round())
    }

    /// Where the world is drawn from (at its usual size).
    pub fn world(&self) -> V2 {
        let mut c = Self { zoom: 1, ..*self };
        c.home = c.at;
        c.keep();
        V2::new(c.at.x.round(), c.at.y.round())
    }

    /// How far from the middle of that view the picture's is (whole px).
    pub fn offset(&self) -> (i32, i32) {
        let d = self.centre() - self.world();
        (d.x as i32, d.y as i32)
    }

    /// The usual view when it was opened.
    pub fn usual(&self) -> Rect {
        let c = Self::new(self.home, self.size).world();
        view_of(c)
    }

    /// Everything the camera can come to see from here.
    pub fn window(&self) -> Rect {
        let u = self.usual();
        Rect::new(
            u.pos.x - REACH.x,
            u.pos.y - REACH.y,
            u.size.x + 2.0 * REACH.x,
            u.size.y + 2.0 * REACH.y,
        )
    }
}

/// The usual view round `centre`.
pub fn view_of(centre: V2) -> Rect {
    let (w, h) = (W as f32, H as f32);
    Rect::new(centre.x - w / 2.0, centre.y - h / 2.0, w, h)
}

/// Which pixel of the world's view the picture shows at `px` (what the shader does).
pub fn sampled(px: (i32, i32), zoom: u8, offset: (i32, i32)) -> (i32, i32) {
    let one = |v: i32, half: i32, off: i32| {
        let u = (v as f32 + 0.5 - half as f32) / f32::from(zoom) + (half + off) as f32;
        u.floor() as i32
    };
    (one(px.0, W / 2, offset.0), one(px.1, H / 2, offset.1))
}

// ---------------------------------------------------------------------------------------------
// What can be chosen
// ---------------------------------------------------------------------------------------------

/// How the picture is toned: flat, one colour for one colour, so pixels stay as crisp as they are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grade {
    /// Its name in the settings file.
    pub id: &'static str,
    pub label: &'static str,
    /// 1 = the colours as they are, 0 = none.
    pub colour: f32,
    /// What black and white become.
    pub black: [f32; 3],
    pub white: [f32; 3],
    /// Below 1: the middle tones lighter.
    pub gamma: f32,
    /// Shadows and lights go this way, by so much.
    pub dark: [f32; 3],
    pub light: [f32; 3],
    pub tint: f32,
}

const PLAIN: Grade = Grade {
    id: "plain",
    label: "Plain",
    colour: 1.0,
    black: [0.0; 3],
    white: [1.0; 3],
    gamma: 1.0,
    dark: [0.0; 3],
    light: [1.0; 3],
    tint: 0.0,
};

pub const GRADES: [Grade; 8] = [
    PLAIN,
    Grade {
        id: "lamplight",
        label: "Lamplight",
        colour: 1.05,
        black: [0.03, 0.01, 0.0],
        white: [1.08, 0.98, 0.8],
        gamma: 0.88,
        dark: [0.2, 0.07, 0.05],
        light: [1.0, 0.82, 0.5],
        tint: 0.22,
    },
    Grade {
        id: "cold_deep",
        label: "Cold deep",
        colour: 0.75,
        black: [0.0, 0.02, 0.06],
        white: [0.86, 1.0, 1.1],
        gamma: 0.92,
        dark: [0.02, 0.1, 0.24],
        light: [0.72, 0.95, 1.0],
        tint: 0.3,
    },
    Grade {
        id: "faded_print",
        label: "Faded print",
        colour: 0.6,
        black: [0.17, 0.13, 0.15],
        white: [0.98, 0.92, 0.8],
        gamma: 0.86,
        dark: [0.24, 0.17, 0.2],
        light: [0.98, 0.9, 0.74],
        tint: 0.18,
    },
    Grade {
        id: "ink",
        label: "Ink",
        colour: 0.0,
        black: [0.07, 0.06, 0.09],
        white: [1.0, 0.98, 0.93],
        gamma: 0.82,
        dark: [0.1, 0.09, 0.12],
        light: [0.97, 0.95, 0.9],
        tint: 0.0,
    },
    Grade {
        id: "dusk_rose",
        label: "Dusk rose",
        colour: 0.8,
        black: [0.07, 0.02, 0.08],
        white: [1.05, 0.93, 0.97],
        gamma: 0.88,
        dark: [0.24, 0.08, 0.26],
        light: [1.0, 0.76, 0.74],
        tint: 0.32,
    },
    Grade {
        id: "old_copper",
        label: "Old copper",
        colour: 0.5,
        black: [0.03, 0.05, 0.05],
        white: [1.04, 0.98, 0.86],
        gamma: 0.85,
        dark: [0.03, 0.2, 0.18],
        light: [1.0, 0.74, 0.48],
        tint: 0.38,
    },
    Grade {
        id: "open_sky",
        label: "Open sky",
        colour: 0.92,
        black: [0.06, 0.06, 0.09],
        white: [1.0, 1.0, 0.98],
        gamma: 0.58,
        dark: [0.2, 0.2, 0.3],
        light: [1.0, 1.0, 0.96],
        tint: 0.08,
    },
];

impl Grade {
    /// One colour toned (0 to 1 each); `godot/shaders/photo.gdshader` does the same.
    pub fn apply(&self, c: [f32; 3]) -> [f32; 3] {
        let grey = |c: [f32; 3]| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        let l = grey(c);
        let mut out = [0.0; 3];
        for i in 0..3 {
            let v = (l + (c[i] - l) * self.colour).clamp(0.0, 1.0);
            let v = v.powf(self.gamma);
            let v = self.black[i] + v * (self.white[i] - self.black[i]);
            let t = l.powf(self.gamma);
            let to = self.dark[i] + (self.light[i] - self.dark[i]) * t;
            out[i] = (v + (to - v) * self.tint).clamp(0.0, 1.0);
        }
        out
    }
}

/// How large the file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    Small,
    #[default]
    Middle,
    Large,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Small, Size::Middle, Size::Large];

    pub fn times(self) -> u32 {
        match self {
            Size::Small => 1,
            Size::Middle => 3,
            Size::Large => 6,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Size::Small => "small",
            Size::Middle => "middle",
            Size::Large => "large",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Size::Small => "640 x 360",
            Size::Middle => "1920 x 1080",
            Size::Large => "3840 x 2160",
        }
    }
}

/// How the player stands in the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    /// As they stood when it was opened, or do now where the world goes on.
    Own,
    Anim(AnimState),
    /// With the weapon that is aimed, or thrown, raised.
    Aim,
}

/// The poses there are; those of the emotes come first.
pub const POSES: [(Pose, &str); 13] = {
    use AnimState as A;
    [
        (Pose::Own, "As you stand"),
        (Pose::Anim(A::Idle), "At ease"),
        (Pose::Anim(A::Wave), "Wave"),
        (Pose::Anim(A::Cheer), "Cheer"),
        (Pose::Anim(A::Sit), "Sit"),
        (Pose::Anim(A::Lean), "Lean"),
        (Pose::Anim(A::Dance), "Dance"),
        (Pose::Aim, "Take aim"),
        (Pose::Anim(A::AttackSide), "Strike"),
        (Pose::Anim(A::AttackUp), "Strike up"),
        (Pose::Anim(A::Run), "Run"),
        (Pose::Anim(A::Jump), "Leap"),
        (Pose::Anim(A::Forage), "Kneel"),
    ]
};

/// Strengths of a chosen weather, in percent.
pub const STRENGTHS: [u8; 4] = [25, 50, 75, 100];

/// What the settings file keeps of it (`photo`): the names of the last look, frame and size.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub grade: String,
    pub frame: String,
    pub size: String,
}

/// A row of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Row {
    Shoot,
    Look,
    Frame,
    Size,
    Pose,
    Moment,
    Facing,
    Emote,
    Weather,
    Strength,
    Names,
    Others,
    Pet,
    Zoom,
    Home,
    Hide,
    Folder,
    Leave,
}

impl Row {
    pub const ALL: [Row; 18] = [
        Row::Shoot,
        Row::Look,
        Row::Frame,
        Row::Size,
        Row::Pose,
        Row::Moment,
        Row::Facing,
        Row::Emote,
        Row::Weather,
        Row::Strength,
        Row::Names,
        Row::Others,
        Row::Pet,
        Row::Zoom,
        Row::Home,
        Row::Hide,
        Row::Folder,
        Row::Leave,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Row::Shoot => "Take the photo",
            Row::Look => "Look",
            Row::Frame => "Frame",
            Row::Size => "Size",
            Row::Pose => "Pose",
            Row::Moment => "Moment",
            Row::Facing => "Facing",
            Row::Emote => "Emote",
            Row::Weather => "Weather",
            Row::Strength => "Strength",
            Row::Names => "Names, marks",
            Row::Others => "Others",
            Row::Pet => "Companion",
            Row::Zoom => "Zoom",
            Row::Home => "Back to me",
            Row::Hide => "Hide the page",
            Row::Folder => "Open folder",
            Row::Leave => "Leave",
        }
    }

    /// It does something; the others have a value to change.
    pub fn is_button(self) -> bool {
        matches!(
            self,
            Row::Shoot | Row::Home | Row::Hide | Row::Folder | Row::Leave
        )
    }
}

/// What the page has to know to show its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct There {
    /// Other players are in the zone.
    pub others: bool,
    /// Our companion is out.
    pub pet: bool,
    /// The weapon in hand is aimed.
    pub aims: bool,
    /// Pictures of the chosen pose.
    pub moments: u32,
    /// A photo has been saved.
    pub saved: bool,
    /// Where the player looks by themselves (-1, 1).
    pub facing: i8,
}

/// Everything that is chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub grade: usize,
    pub frame: Frame,
    pub size: Size,
    /// Index into [`POSES`].
    pub pose: usize,
    pub moment: u32,
    /// `None`: as they stand.
    pub facing: Option<i8>,
    /// Index into [`EMOTES`].
    pub emote: Option<usize>,
    /// `None`: as it is.
    pub weather: Option<Kind>,
    /// Index into [`STRENGTHS`].
    pub strength: usize,
    pub names: bool,
    pub others: bool,
    pub pet: bool,
}

fn turn(at: usize, by: i32, n: usize) -> usize {
    (at as i32 + by).rem_euclid(n.max(1) as i32) as usize
}

impl Choice {
    /// As it begins: the last look, frame and size, the rest as it is (names and marks away).
    pub fn new(kept: &Kept) -> Self {
        Self {
            grade: (GRADES.iter().position(|g| g.id == kept.grade)).unwrap_or(0),
            frame: Frame::named(&kept.frame).unwrap_or_default(),
            size: (Size::ALL.into_iter().find(|s| s.id() == kept.size)).unwrap_or_default(),
            pose: 0,
            moment: 0,
            facing: None,
            emote: None,
            weather: None,
            strength: 2,
            names: false,
            others: true,
            pet: true,
        }
    }

    pub fn kept(&self) -> Kept {
        Kept {
            grade: GRADES[self.grade].id.into(),
            frame: self.frame.id().into(),
            size: self.size.id().into(),
        }
    }

    pub fn posed(&self) -> Pose {
        POSES[self.pose].0
    }

    /// The weather of the picture (`None`: the zone's own).
    pub fn picture(&self) -> Option<Weather> {
        self.weather.map(|kind| Weather {
            kind,
            strength: f32::from(STRENGTHS[self.strength]) / 100.0,
        })
    }

    /// The rows there are now, in order.
    pub fn rows(&self, t: &There) -> Vec<Row> {
        let shown = |r: &Row| match r {
            Row::Moment => self.posed() != Pose::Own && t.moments > 1,
            Row::Strength => self.weather.is_some_and(|k| k != Kind::Clear),
            Row::Others => t.others,
            Row::Pet => t.pet,
            Row::Folder => t.saved,
            _ => true,
        };
        Row::ALL.into_iter().filter(shown).collect()
    }

    /// The next value (1) or the one before (-1) of `row`. (Zoom is the camera's.)
    pub fn step(&mut self, row: Row, by: i32, t: &There) {
        match row {
            Row::Look => self.grade = turn(self.grade, by, GRADES.len()),
            Row::Frame => {
                let at = Frame::ALL.iter().position(|f| *f == self.frame);
                self.frame = Frame::ALL[turn(at.unwrap_or(0), by, Frame::ALL.len())];
            }
            Row::Size => {
                let at = Size::ALL.iter().position(|s| *s == self.size);
                self.size = Size::ALL[turn(at.unwrap_or(0), by, Size::ALL.len())];
            }
            Row::Pose => {
                self.pose = turn(self.pose, by, POSES.len());
                if self.posed() == Pose::Aim && !t.aims {
                    self.pose = turn(self.pose, by, POSES.len());
                }
                self.moment = 0;
            }
            Row::Moment => {
                self.moment = turn(self.moment as usize, by, t.moments as usize) as u32;
            }
            Row::Facing => self.facing = Some(-self.facing.unwrap_or(t.facing)),
            Row::Emote => {
                let at = turn(self.emote.map_or(0, |e| e + 1), by, EMOTES.len() + 1);
                self.emote = at.checked_sub(1);
            }
            Row::Weather => {
                let at = self
                    .weather
                    .and_then(|k| Kind::ALL.iter().position(|x| *x == k));
                let to = turn(at.map_or(0, |i| i + 1), by, Kind::ALL.len() + 1);
                self.weather = to.checked_sub(1).map(|i| Kind::ALL[i]);
            }
            Row::Strength => self.strength = turn(self.strength, by, STRENGTHS.len()),
            Row::Names => self.names = !self.names,
            Row::Others => self.others = !self.others,
            Row::Pet => self.pet = !self.pet,
            Row::Shoot | Row::Zoom | Row::Home | Row::Hide | Row::Folder | Row::Leave => {}
        }
    }

    /// What stands beside the name of `row` (nothing for a button).
    pub fn value(&self, row: Row, zoom: u8, t: &There) -> String {
        let shown = |on: bool| if on { "Shown" } else { "Hidden" };
        match row {
            Row::Look => GRADES[self.grade].label.into(),
            Row::Frame => self.frame.label().into(),
            Row::Size => self.size.label().into(),
            Row::Pose => POSES[self.pose].1.into(),
            Row::Moment => format!("{} of {}", self.moment + 1, t.moments),
            Row::Facing => match self.facing.unwrap_or(t.facing) {
                f if f < 0 => "Left".into(),
                _ => "Right".into(),
            },
            Row::Emote => self.emote.map_or("None", |e| EMOTES[e].name).into(),
            Row::Weather => self.weather.map_or("As it is", Kind::label).into(),
            Row::Strength => format!("{} %", STRENGTHS[self.strength]),
            Row::Names => shown(self.names).into(),
            Row::Others => shown(self.others).into(),
            Row::Pet => shown(self.pet).into(),
            Row::Zoom => format!("{zoom}x"),
            _ => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::prefs::Settings;

    fn calm() -> Situation {
        Situation {
            since_combat: 60.0,
            ..Default::default()
        }
    }

    #[test]
    fn refused_with_a_short_reason_of_its_own() {
        assert_eq!(refusal(&calm()), None);
        let c = calm();
        let cases = [
            Situation { down: true, ..c },
            Situation { duel: true, ..c },
            Situation {
                travelling: true,
                ..c
            },
            Situation { talking: true, ..c },
            Situation { trading: true, ..c },
            Situation { busy: true, ..c },
            Situation { lantern: true, ..c },
            Situation { trial: true, ..c },
            Situation {
                boss_fight: true,
                ..c
            },
            Situation {
                since_combat: 1.0,
                ..c
            },
            Situation {
                dev_camera: true,
                ..c
            },
        ];
        let said: std::collections::BTreeSet<_> =
            cases.iter().map(|s| refusal(s).expect("refused")).collect();
        assert_eq!(said.len(), cases.len());
        assert!(said.iter().all(|t| t.len() <= 40), "{said:?}");
    }

    #[test]
    fn whatever_happens_to_one_closes_it() {
        let then = Watch {
            zone: 7,
            alive: true,
            hp: 80,
            online: true,
            friends_down: 1,
            ..Default::default()
        };
        assert_eq!(ends(&then, &then), None);
        // (Healed, and a friend up again: no reason.)
        let better = Watch {
            hp: 90,
            friends_down: 0,
            ..then
        };
        assert_eq!(ends(&then, &better), None);
        for (now, why) in [
            (Watch { hp: 79, ..then }, Why::Hit),
            (Watch { blows: 1, ..then }, Why::Hit),
            (
                Watch {
                    alive: false,
                    hp: 0,
                    ..then
                },
                Why::Down,
            ),
            (Watch { zone: 8, ..then }, Why::Zone),
            (
                Watch {
                    travelling: true,
                    ..then
                },
                Why::Zone,
            ),
            (
                Watch {
                    online: false,
                    ..then
                },
                Why::Lost,
            ),
            (Watch { boss: true, ..then }, Why::Boss),
            (
                Watch {
                    trial: true,
                    ..then
                },
                Why::Trial,
            ),
            (
                Watch {
                    friends_down: 2,
                    ..then
                },
                Why::FriendDown,
            ),
            (
                Watch {
                    asked: true,
                    ..then
                },
                Why::Asked,
            ),
            (
                Watch {
                    window: true,
                    ..then
                },
                Why::Window,
            ),
        ] {
            assert_eq!(ends(&then, &now), Some(why));
        }
        let said: Vec<_> = Why::ALL.into_iter().filter_map(Why::text).collect();
        assert_eq!(said.len(), 8);
        assert!(said.iter().all(|t| t.len() <= 60));
    }

    #[test]
    fn the_camera_stays_near_and_inside_the_zone() {
        let zone = V2::new(1600.0, 800.0);
        let home = V2::new(700.0, 400.0);
        for zoom in 1..=ZOOMS {
            let mut c = Camera::new(home, zone);
            c.zoom_by(i32::from(zoom) - 1);
            assert_eq!(c.zoom, zoom);
            for dir in [
                V2::new(1.0, 0.0),
                V2::new(-1.0, 0.0),
                V2::new(0.7, 1.0),
                V2::new(-0.3, -1.0),
            ] {
                for _ in 0..600 {
                    c.pan(dir * 7.3);
                    let d = c.centre() - home;
                    assert!(d.x.abs() <= REACH.x && d.y.abs() <= REACH.y, "{d:?}");
                    // Every pixel of the picture is one of the drawn view, which is all zone.
                    let v = view_of(c.world());
                    assert!(v.pos.x >= 0.0 && v.pos.y >= 0.0);
                    assert!(v.pos.x + v.size.x <= zone.x && v.pos.y + v.size.y <= zone.y);
                    for px in [(0, 0), (W - 1, H - 1)] {
                        let (x, y) = sampled(px, zoom, c.offset());
                        assert!((0..W).contains(&x) && (0..H).contains(&y), "{x} {y}");
                    }
                    let w = c.window();
                    assert!(v.pos.x >= w.pos.x && v.pos.y >= w.pos.y);
                    assert!(v.pos.x + v.size.x <= w.pos.x + w.size.x);
                    assert!(v.pos.y + v.size.y <= w.pos.y + w.size.y);
                }
            }
            c.back_to(V2::new(690.0, 420.0));
            assert_eq!(c.centre().x, if zoom == 1 { 700.0 } else { 690.0 });
        }
        // At a zone's corner, and in a room smaller than the view.
        let mut c = Camera::new(V2::new(320.0, 180.0), zone);
        c.pan(V2::new(-900.0, -900.0));
        assert_eq!(c.world(), V2::new(320.0, 180.0));
        c.zoom_by(3);
        c.pan(V2::new(-9000.0, -9000.0));
        assert_eq!(c.centre(), V2::new(80.0, 45.0));
        assert_eq!(c.offset(), (-240, -135));
        let mut c = Camera::new(V2::new(200.0, 180.0), V2::new(400.0, 360.0));
        c.pan(V2::new(500.0, 0.0));
        assert_eq!(c.world(), V2::new(200.0, 180.0));
    }

    #[test]
    fn only_the_row_itself_goes_round() {
        let mut c = Camera::new(V2::new(700.0, 400.0), V2::new(1600.0, 800.0));
        let mut seen = vec![c.zoom];
        for _ in 0..ZOOMS {
            assert!(c.zoom_by(c.round()));
            seen.push(c.zoom);
        }
        assert_eq!(seen, [1, 2, 3, 4, 1]);
        c.zoom_by(3);
        assert!(!c.zoom_by(1));
        assert_eq!(c.zoom, ZOOMS);
    }

    #[test]
    fn a_pixel_of_the_world_is_a_whole_block_of_the_picture() {
        for zoom in 1..=ZOOMS {
            let mut runs = Vec::new();
            let mut n = 0;
            for x in 1..W {
                n += 1;
                let (a, b) = (
                    sampled((x - 1, 0), zoom, (3, 0)).0,
                    sampled((x, 0), zoom, (3, 0)).0,
                );
                assert!(b == a || b == a + 1);
                if b != a {
                    runs.push(n);
                    n = 0;
                }
            }
            // (The first one may be cut by the edge.)
            assert!(runs[1..].iter().all(|r| *r == i32::from(zoom)), "{zoom}x");
        }
        assert_eq!(sampled((17, 99), 1, (0, 0)), (17, 99));
    }

    #[test]
    fn looks_keep_light_lighter_than_dark() {
        assert!((6..=8).contains(&GRADES.len()));
        for v in 0..=20 {
            let c = [v as f32 / 20.0, 0.3, 0.8];
            let plain = GRADES[0].apply(c);
            assert!((0..3).all(|i| (plain[i] - c[i]).abs() < 1e-5));
        }
        for g in &GRADES {
            let grey = |v: f32| {
                let c = g.apply([v; 3]);
                c[0] + c[1] + c[2]
            };
            let steps: Vec<f32> = (0..=20).map(|v| grey(v as f32 / 20.0)).collect();
            assert!(steps.windows(2).all(|w| w[1] >= w[0]), "{}", g.id);
            assert!(steps[20] - steps[0] > 1.8, "{} is flat", g.id);
            if g.colour == 0.0 {
                let c = g.apply([0.9, 0.2, 0.1]);
                let d = g.apply([0.4035; 3]);
                assert!((0..3).all(|i| (c[i] - d[i]).abs() < 0.01), "{}", g.id);
            }
        }
    }

    #[test]
    fn every_value_comes_round_and_has_a_name() {
        let t = There {
            others: true,
            pet: true,
            aims: true,
            moments: 4,
            saved: true,
            facing: 1,
        };
        for row in Row::ALL.into_iter().filter(|r| !r.is_button()) {
            for by in [1, -1] {
                let mut c = Choice::new(&Kept::default());
                let first = c.value(row, 1, &t);
                assert!(!first.is_empty() && first.len() <= 16, "{row:?}: {first}");
                if row == Row::Zoom {
                    continue;
                }
                let mut n = 0;
                loop {
                    c.step(row, by, &t);
                    n += 1;
                    let v = c.value(row, 1, &t);
                    assert!(!v.is_empty() && v.len() <= 16, "{row:?}: {v}");
                    if v == first {
                        break;
                    }
                    assert!(n < 40, "{row:?} never comes back");
                }
                assert!(n >= 2, "{row:?}");
            }
        }
        assert!(Row::ALL.iter().all(|r| r.label().len() <= 14));
    }

    #[test]
    fn rows_that_would_do_nothing_are_left_out() {
        let mut c = Choice::new(&Kept::default());
        let none = There {
            facing: 1,
            ..Default::default()
        };
        let rows = c.rows(&none);
        for r in [
            Row::Moment,
            Row::Strength,
            Row::Others,
            Row::Pet,
            Row::Folder,
        ] {
            assert!(!rows.contains(&r), "{r:?}");
        }
        c.step(Row::Weather, 1, &none);
        assert_eq!(c.weather, Some(Kind::Clear));
        assert!(!c.rows(&none).contains(&Row::Strength));
        c.step(Row::Weather, 1, &none);
        assert!(c.rows(&none).contains(&Row::Strength));
        assert_eq!(c.picture().unwrap().strength, 0.75);
        // Without a weapon to aim that pose is passed over, both ways.
        let aim = POSES.iter().position(|p| p.0 == Pose::Aim).unwrap();
        for by in [1, -1] {
            for _ in 0..POSES.len() * 2 {
                c.step(Row::Pose, by, &none);
                assert_ne!(c.pose, aim);
            }
        }
    }

    #[test]
    fn only_look_frame_and_size_are_kept() {
        let t = There {
            aims: true,
            moments: 4,
            facing: 1,
            ..Default::default()
        };
        let mut c = Choice::new(&Kept::default());
        for row in Row::ALL {
            c.step(row, 1, &t);
        }
        let mut s = Settings {
            photo: c.kept(),
            ..Default::default()
        };
        let text = s.merge_into_json("{}");
        s = Settings::from_json(&text);
        let again = Choice::new(&s.photo);
        assert_eq!(
            (again.grade, again.frame, again.size),
            (c.grade, c.frame, c.size)
        );
        assert_eq!((again.pose, again.weather, again.emote), (0, None, None));
        // A file from before it, and one from a later version with a look nobody knows.
        assert_eq!(Settings::from_json("{}").photo, Kept::default());
        let odd = Settings::from_json(r#"{"photo":{"grade":"sepia9","size":"large"}}"#);
        let c = Choice::new(&odd.photo);
        assert_eq!((c.grade, c.size), (0, Size::Large));
        let broken = Settings::from_json(r#"{"photo":{"grade":3}}"#);
        assert_eq!(broken.photo, Kept::default());
    }
}
