//! Compact binary codec (postcard). One message per WebSocket binary frame.

use serde::{Serialize, de::DeserializeOwned};

#[derive(Debug, thiserror::Error)]
pub enum CodecError {
    #[error("encode failed: {0}")]
    Encode(postcard::Error),
    #[error("decode failed: {0}")]
    Decode(postcard::Error),
}

/// Serialises a message to bytes.
pub fn encode<T: Serialize>(msg: &T) -> Result<Vec<u8>, CodecError> {
    postcard::to_allocvec(msg).map_err(CodecError::Encode)
}

/// Deserialises a message from bytes.
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, CodecError> {
    postcard::from_bytes(bytes).map_err(CodecError::Decode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    fn roundtrip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(v: T) {
        let bytes = encode(&v).unwrap();
        let back: T = decode(&bytes).unwrap();
        assert_eq!(v, back);
    }

    fn sample_state() -> PlayerState {
        PlayerState {
            pos: [12.5, -3.0],
            vel: [100.0, 0.0],
            facing: -1,
            anim: AnimState::AttackDown,
            hp: 7,
            max_hp: 10,
            level: 3,
        }
    }

    #[test]
    fn client_messages_roundtrip() {
        roundtrip(ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            name: "Ada".into(),
            world: "public".into(),
            appearance: Appearance::default(),
        });
        roundtrip(ClientMsg::State(sample_state()));
        roundtrip(ClientMsg::EntityStates(vec![EntityState {
            id: EntityId(4),
            kind: 1,
            hp: 3,
            ..Default::default()
        }]));
        roundtrip(ClientMsg::Event(GameEvent::HitEntity {
            entity: EntityId(9),
            damage: 5,
            knockback: [1.0, -0.5],
        }));
        roundtrip(ClientMsg::Event(GameEvent::Chat { text: "hi".into() }));
        roundtrip(ClientMsg::SetAppearance(Appearance::default()));
        roundtrip(ClientMsg::Leave);
    }

    #[test]
    fn server_messages_roundtrip() {
        let info = PlayerInfo {
            id: PlayerId(2),
            name: "Bo".into(),
            appearance: Appearance::default(),
            state: Some(sample_state()),
        };
        roundtrip(ServerMsg::Welcome(Welcome {
            your_id: PlayerId(3),
            world: "w".into(),
            authority: PlayerId(2),
            players: vec![info.clone()],
            entities: vec![EntityState::default()],
        }));
        roundtrip(ServerMsg::Rejected(RejectReason::VersionMismatch {
            server: 1,
        }));
        roundtrip(ServerMsg::PlayerJoined(info));
        roundtrip(ServerMsg::PlayerLeft { id: PlayerId(2) });
        roundtrip(ServerMsg::PlayerState {
            id: PlayerId(2),
            state: sample_state(),
        });
        roundtrip(ServerMsg::Event {
            from: PlayerId(1),
            event: GameEvent::EntityDied {
                entity: EntityId(1),
                pos: [0.0, 0.0],
                xp: 10,
                seed: 42,
            },
        });
        roundtrip(ServerMsg::AuthorityChanged {
            authority: PlayerId(5),
        });
    }

    #[test]
    fn state_messages_are_compact() {
        let bytes = encode(&ClientMsg::State(sample_state())).unwrap();
        assert!(bytes.len() < 40, "state message is {} bytes", bytes.len());
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        assert!(decode::<ClientMsg>(&[0xff, 0xff, 0xff]).is_err());
        assert!(decode::<ServerMsg>(&[]).is_err());
    }
}
