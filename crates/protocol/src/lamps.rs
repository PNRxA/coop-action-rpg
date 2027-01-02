//! Lamps of one's own (protocol v33, docs/OWN_LAMPS.md): what stands at a zone's posts, and what players ask of it.
//!
//! What is done to mend a dead post is the zone's ([`crate::GameEvent::LampWork`]); who keeps which lamp is the world's.

use serde::{Deserialize, Serialize};

use crate::store::PublicId;

/// Characters on a lamp.
pub const LAMP_MAX_WORDS: usize = 40;
/// Who shares a lamp.
pub const LAMP_MAX_KEEPERS: usize = 4;
/// Who has been asked to hang something on it, and hasn't yet.
pub const LAMP_MAX_ASKED: usize = 8;

/// What a lamp is made of: client-side ids of parts (one the reader doesn't know is the first of its kind).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LampDesign {
    pub foot: u8,
    pub head: u8,
    /// The colour of its light.
    pub glass: u8,
    pub words: String,
}

/// Somebody whose lamp it is.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LampKeeper {
    pub who: PublicId,
    /// As they were called when they were last at it.
    pub name: String,
    /// What they hung on it (client-side id; 0 = nothing).
    pub hung: u8,
}

/// A lamp that burns.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lamp {
    pub post: u8,
    pub design: LampDesign,
    /// Whoever built it first (they alone dress it), then those who share it.
    pub keepers: Vec<LampKeeper>,
    pub asked: Vec<PublicId>,
    /// The day it was lit (days since 1970).
    pub since: u32,
    /// How often somebody warmed their hands at it.
    pub warmed: u32,
    /// Nobody of its keepers has been here for so long that whoever wants the post may build their own. (Said by the server; never stored.)
    pub gone: bool,
}

/// What somebody at a post asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LampAct {
    /// Build a lamp on a post where none burns; `with` are asked to share it.
    Light {
        design: LampDesign,
        hung: u8,
        with: Vec<PublicId>,
    },
    /// Its first keeper changes how it looks.
    Dress(LampDesign),
    /// A keeper, or somebody who was asked, hangs something else on it.
    Hang(u8),
    /// A keeper asks somebody to share it.
    Ask(PublicId),
    /// A keeper doesn't want it any more. With the last one it goes.
    Leave,
    /// Its first keeper, or the world's founder, takes it down.
    TakeDown,
    /// Warm one's hands: counted once a day.
    Warm,
    /// The world's founder comes in with a lamp they built elsewhere: it stands here too, if the post is free. (A no isn't said.)
    Bring { design: LampDesign, hung: u8 },
}

/// Why a world says no.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LampNo {
    /// There is no such post here, or nothing burns there.
    Nothing,
    /// Somebody else's lamp burns there.
    Taken,
    /// They have a lamp in this zone already.
    OneEach,
    /// Four share it, or enough have been asked.
    Full,
    /// Only its keeper can.
    NotYours,
    /// The world doesn't know who they are (no key).
    Nobody,
    /// Once a day.
    Again,
}

/// One of somebody's lamps, for their list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LampLine {
    pub zone: String,
    pub post: u8,
    pub warmed: u32,
    /// They built it.
    pub first: bool,
}
