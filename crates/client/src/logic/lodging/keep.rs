//! When the owner's client gives the room to a server that keeps the world
//! (`ClientMsg::KeepLodging`), for visitors while the owner is away.

use coop_protocol::LodgingLayout;

/// After joining.
const JOINED_SECS: f32 = 2.0;
/// A change has settled when nothing else changed for this long.
const SETTLED_SECS: f32 = 1.5;
/// Things nobody reports (a new trophy, another companion, a sold sword on the rack) are looked
/// for this often.
const LOOK_SECS: f32 = 20.0;

#[derive(Debug)]
pub struct Keeper {
    due: f32,
    /// What the server has from this connection.
    sent: Option<LodgingLayout>,
}

impl Default for Keeper {
    fn default() -> Self {
        Self {
            due: JOINED_SECS,
            sent: None,
        }
    }
}

impl Keeper {
    /// The room was changed.
    pub fn changed(&mut self) {
        self.due = SETTLED_SECS;
    }

    /// Time passes (while nobody decorates). `true`: look at the room now ([`Self::offer`]).
    pub fn tick(&mut self, dt: f32) -> bool {
        self.due -= dt;
        if self.due > 0.0 {
            return false;
        }
        self.due = LOOK_SECS;
        true
    }

    /// The room as it is: `true` if the server hasn't got it (send it).
    pub fn offer(&mut self, now: &LodgingLayout) -> bool {
        if self.sent.as_ref() == Some(now) {
            return false;
        }
        self.sent = Some(now.clone());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seconds (in tenths) until the keeper wants to look.
    fn wait(k: &mut Keeper) -> f32 {
        let mut t = 0.0;
        loop {
            t += 0.1;
            if k.tick(0.1) {
                return t;
            }
        }
    }

    #[test]
    fn a_room_goes_out_once_it_has_settled_and_only_when_it_changed() {
        let mut k = Keeper::default();
        let mut room = LodgingLayout::default();
        assert!(wait(&mut k) < 3.0);
        assert!(k.offer(&room), "on joining, whatever it is");
        // Ten quick changes: one look, after the last.
        for _ in 0..10 {
            room.rev += 1;
            k.changed();
            assert!(!k.tick(1.0));
        }
        assert!(wait(&mut k) < 2.0);
        assert!(k.offer(&room));
        // Nothing changed: now and then a look, nothing sent.
        assert!(wait(&mut k) > 15.0);
        assert!(!k.offer(&room));
        // A trophy nobody reported.
        room.trophies.push(1);
        assert!(k.offer(&room));
    }
}
