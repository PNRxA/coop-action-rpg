//! A world's password, as the server keeps it: salted and hashed many times over.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const ROUNDS: u32 = 50_000;
pub const MAX_LEN: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stored {
    salt: u64,
    rounds: u32,
    hash: String,
}

fn stretch(password: &str, salt: u64, rounds: u32) -> String {
    let first = |h: &[u8]| -> [u8; 32] {
        let mut d = Sha256::new();
        d.update(b"lanterns/world-password");
        d.update(salt.to_le_bytes());
        d.update(h);
        d.update(password.as_bytes());
        d.finalize().into()
    };
    let mut h = first(&[]);
    for _ in 1..rounds.clamp(1, 10_000_000) {
        h = first(&h);
    }
    super::core::hex(&h)
}

impl Stored {
    /// (Takes some milliseconds on purpose: not under the hub's lock.)
    pub fn new(password: &str) -> Self {
        let salt = super::random_id();
        Self {
            salt,
            rounds: ROUNDS,
            hash: stretch(password, salt, ROUNDS),
        }
    }

    pub fn matches(&self, password: &str) -> bool {
        password.len() <= MAX_LEN && stretch(password, self.salt, self.rounds) == self.hash
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_password_matches() {
        let s = Stored::new("open sesame");
        assert!(s.matches("open sesame"));
        assert!(!s.matches("Open sesame") && !s.matches(""));
        assert_ne!(s, Stored::new("open sesame"), "salted");
        assert!(!serde_json::to_string(&s).unwrap().contains("sesame"));
    }
}
