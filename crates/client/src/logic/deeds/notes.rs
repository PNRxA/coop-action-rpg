//! What play notes for the deeds only it can count. A queue of its own, so that any code may add to
//! it without the game or the session in hand; `Game::deeds_tick` empties it once a tick. Everything
//! runs on the main thread, so the queue is that thread's.

use std::cell::RefCell;

/// Something counted towards a deed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// So many more.
    Add(&'static str, u32),
    /// So many in one go: the best stands.
    Best(&'static str, u32),
    /// A thing of a set.
    Thing(&'static str, String),
}

impl Note {
    pub fn id(&self) -> &'static str {
        match self {
            Note::Add(id, _) | Note::Best(id, _) | Note::Thing(id, _) => id,
        }
    }
}

thread_local! {
    static NOTED: RefCell<Vec<Note>> = const { RefCell::new(Vec::new()) };
}

/// Counts `n` more towards the deed `id`.
pub fn add(id: &'static str, n: u32) {
    note(Note::Add(id, n));
}

/// Something of the set `id` was seen, used, made...
pub fn thing(id: &'static str, what: &str) {
    note(Note::Thing(id, what.to_owned()));
}

pub fn note(n: Note) {
    NOTED.with_borrow_mut(|q| q.push(n));
}

/// Everything noted since the last time.
pub fn take() -> Vec<Note> {
    NOTED.with_borrow_mut(std::mem::take)
}
