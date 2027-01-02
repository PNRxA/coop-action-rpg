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

/// Where `ClientMsg::WhichWorld` stands among the messages (a test holds it there).
const WHICH_WORLD: u32 = 19;

/// The network version of a `Hello` or a `WhichWorld`, also of one this build can't decode as a whole (an older
/// or newer client's: fields are only ever appended). `None` if `bytes` is neither.
pub fn hello_version(bytes: &[u8]) -> Option<u16> {
    let (variant, rest) = postcard::take_from_bytes::<u32>(bytes).ok()?;
    if variant != 0 && variant != WHICH_WORLD {
        return None;
    }
    postcard::take_from_bytes::<u16>(rest).ok().map(|(v, _)| v)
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

    /// The handshake is what lets two different versions talk at all: a client of any version
    /// must be able to send a `Hello` any server reads up to its `version`, and read the
    /// server's `Rejected` back, so the player sees "update your game / the server" instead of
    /// a hang or a silent disconnect. These bytes are pinned: never move these variants or
    /// fields (protocol changes append).
    #[test]
    fn the_version_handshake_bytes_never_change() {
        let hello = encode(&ClientMsg::Hello {
            version: 14,
            name: "Ann".into(),
            world: "w".into(),
            appearance: Appearance::default(),
            who: Default::default(),
        })
        .unwrap();
        // Variant 0 (Hello), then the version as a varint, then the name.
        assert_eq!(&hello[..5], &[0, 14, 3, b'A', b'n']);
        // Any server reads the version without understanding the rest of the message.
        assert_eq!(hello[1], 14);
        // ... also when the client's Hello ends earlier than ours (it is older).
        assert_eq!(hello_version(&hello[..8]), Some(14));
        assert_eq!(hello_version(&[5]), None);
        // The question that may come before it.
        let which = encode(&ClientMsg::WhichWorld { version: 14 }).unwrap();
        assert_eq!(which, vec![19, 14]);
        assert_eq!(hello_version(&which), Some(14));
        assert_eq!(hello_version(&[19, 14, 1, 2, 3]), Some(14));
        // (`LockWorld` stands right before it.)
        assert_eq!(hello_version(&[18, 14]), None);
        let rejected = encode(&ServerMsg::Rejected(RejectReason::VersionMismatch {
            server: 15,
        }))
        .unwrap();
        assert_eq!(
            rejected,
            vec![1, 0, 15],
            "ServerMsg::Rejected must stay variant 1"
        );
        let back: ServerMsg = decode(&[1, 0, 16]).unwrap();
        assert_eq!(
            back,
            ServerMsg::Rejected(RejectReason::VersionMismatch { server: 16 })
        );
    }

    /// Every message of the handshake keeps its number, whatever becomes of those before it.
    #[test]
    fn handshake_messages_keep_their_number() {
        let n = |b: Result<Vec<u8>, CodecError>| b.unwrap()[0];
        let proof = PlayerKey([3; 32]).prove(&Transcript::of(b"a", b"b"));
        assert_eq!(n(encode(&ClientMsg::Gone2)), 2);
        assert_eq!(n(encode(&ClientMsg::Gone11)), 11);
        assert_eq!(n(encode(&ClientMsg::Proof(proof))), 15);
        assert_eq!(n(encode(&ServerMsg::Gone8)), 8);
        assert_eq!(n(encode(&ServerMsg::Gone18)), 18);
        let prove = ServerMsg::Prove {
            nonce: [9; 32],
            session: [8; 32],
        };
        assert_eq!(n(encode(&prove)), 21);
        // (As v0.2.0 and v0.3.0 write it.)
        let world = ServerMsg::TheWorld {
            code: "w".into(),
            host: "Ada".into(),
        };
        assert_eq!(encode(&world).unwrap(), b"\x19\x01w\x03Ada");
    }

    /// What two builds must agree on byte for byte before either can say anything: the frames of
    /// the handshake (`secure.rs`). If this hash changes, so must [`PROTOCOL_VERSION`], or an
    /// older build meets a handshake it can't follow instead of the sentence who has to update.
    /// **The number and the hash below change together, and only together.**
    #[test]
    fn the_handshake_changes_only_with_the_version() {
        use sha2::Digest;
        const PINNED: (u16, &str) = (
            33,
            "3e6ca6c14ac2c9ddf74d0f6b664bd2fff17fe445cd6d47119dbcc224bb1a05d1",
        );
        let key = PlayerKey([3; 32]);
        let t = Transcript::of(b"hello", b"prove");
        let mut frames = sha2::Sha256::new();
        for f in [
            encode(&ClientMsg::Hello {
                version: 1,
                name: "Ada".into(),
                world: "public".into(),
                appearance: Appearance::default(),
                who: Identity {
                    key: Some(key.public()),
                    character: 9,
                    password: WorldPassword("pw".into()),
                    session: [4; 32],
                    binding: Binding {
                        kind: Binding::JOIN_CODE,
                        bytes: vec![1, 2],
                    },
                    dusk: 1,
                },
            }),
            encode(&ServerMsg::Prove {
                nonce: [9; 32],
                session: [8; 32],
            }),
            encode(&ClientMsg::Proof(key.prove(&t))),
            encode(&ServerMsg::Welcome(Welcome {
                your_id: PlayerId(3),
                world: "w".into(),
                players: vec![],
                server_time: 1_766_300_000,
                store: StoreInfo {
                    state: StoreState::Kept,
                    world_id: 1,
                    server_id: 2,
                    since: 3,
                },
                who: PublicId(77),
                proof: Some(Box::new(HostProof {
                    server: HostKey([1; 32]).sign(secure::Role::Server, &t),
                    world: Some(HostKey([2; 32]).sign(secure::Role::World, &t)),
                })),
                dusk: 2,
                dev: false,
            })),
        ] {
            let f = f.unwrap();
            frames.update((f.len() as u64).to_le_bytes());
            frames.update(f);
        }
        let hash = secure::to_hex(&frames.finalize().into());
        assert_eq!((PROTOCOL_VERSION, hash.as_str()), PINNED);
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
            status: 0b10_0001,
            total_level: 40,
            aura: 0b101,
            kindle: 85,
            aim: 0b10_1010,
            glow: 72,
            wisp: Some([-120, 45]),
            flags: crate::state_flags::AIR | crate::state_flags::LURES,
        }
    }

    #[test]
    fn simulated_zone_messages_roundtrip() {
        let hit = crate::Hit {
            seq: 1,
            entity: EntityId(7),
            damage: 41,
            crit: true,
            knockback: [120.0, -40.5],
            hold_ms: 90,
            shooter: Some(crate::Shooter {
                from: [12.0, 240.0],
                stagger_pct: 40,
            }),
            status: Some(crate::HitStatus {
                status: 2,
                secs: 3.5,
                power: -1,
                stacks: 2,
            }),
            limn: Some(crate::Limn {
                secs: 6.0,
                more: 20,
            }),
            strikes: true,
        };
        let plain = crate::Hit {
            shooter: None,
            status: None,
            limn: None,
            strikes: false,
            ..hit
        };
        for h in [hit, plain] {
            roundtrip(ClientMsg::Event(GameEvent::Hit(h)));
        }
        // (Dozens a second from everybody in a fight.)
        assert!(encode(&GameEvent::Hit(plain)).unwrap().len() <= 24);
        roundtrip(GameEvent::Lure {
            pos: [64.0, 128.0],
            radius: 160.0,
            secs: 4.0,
            small: true,
        });
        let v = crate::Visitor {
            novice: true,
            spared: true,
            windups: 1.4,
        };
        roundtrip(GameEvent::Visits(v));
        roundtrip(crate::Visitor::default());
        roundtrip(crate::ShotSnap {
            seq: u32::MAX,
            owner: EntityId(900),
            kind: 4,
            pos: [1.0, 2.0],
            vel: [-3.0, 4.0],
            delay: 0.5,
            age: 1.25,
        });
        roundtrip(crate::EventSnap {
            slot: 1_888_888,
            kind: 2,
            progress: 3,
            goal: 9,
            participants: 2,
            done: true,
        });
        roundtrip(ServerMsg::Event {
            from: PlayerId::ZONE,
            event: GameEvent::EnemyScale { players: 2 },
        });
        roundtrip(EntityState {
            aggro: true,
            ..Default::default()
        });
    }

    #[test]
    fn coop_v13_messages_roundtrip() {
        roundtrip(ClientMsg::Event(GameEvent::Trade {
            to: PlayerId(7),
            step: TradeStep::Offer {
                rev: 3,
                items: vec![r#"{"def":101,"rarity":"Rare","ilvl":12}"#.into()],
                coins: 250,
            },
        }));
        for step in [
            TradeStep::Request,
            TradeStep::Accept,
            TradeStep::Decline,
            TradeStep::Ready {
                rev: 2,
                peer_rev: 5,
            },
            TradeStep::Cancel,
            TradeStep::Done,
            TradeStep::Prepared { nonce: u64::MAX },
            TradeStep::Sync {
                mine: 7,
                yours: 0,
                state: 2,
                reply: true,
            },
            TradeStep::ReadyByServer {
                rev: u16::MAX,
                peer_rev: 0,
                nonce: u64::MAX,
            },
        ] {
            roundtrip(GameEvent::Trade {
                to: PlayerId(1),
                step,
            });
        }
        roundtrip(GameEvent::WorldEventState {
            slot: 1_888_888,
            kind: 1,
            progress: 7,
            goal: 20,
            participants: 3,
            done: false,
        });
        roundtrip(GameEvent::WorldEventPoints {
            slot: 1_888_888,
            amount: 2,
        });
        roundtrip(GameEvent::TrialState(crate::TrialSnap {
            kind: 2,
            phase: 2,
            secs: 93.5,
            falls: 1,
            party: 8,
            carrier: Some(PlayerId(7)),
            item: [120.0, 64.0],
            meter: 74,
            open: 0b101,
            timers: vec![0, 2500, 65_535],
            stage: 3,
            size: 4,
            stage_at: 101.0,
            misses: 2,
        }));
        roundtrip(GameEvent::TrialAct {
            act: 1,
            arg: 9,
            pos: [3.0, -4.5],
        });
        roundtrip(GameEvent::TrialNotice {
            zone: "trial-l-1f-c-0".into(),
            kind: 0,
            phase: 1,
            players: 4,
        });
        // Old Fathom (v32).
        roundtrip(GameEvent::GiantState(Box::new(sample_giant())));
        roundtrip(GameEvent::GiantAct {
            act: 3,
            arg: u32::MAX,
            pos: [3.0, -4.5],
        });
        roundtrip(GameEvent::GiantNotice {
            stage: 1,
            secs: 119,
            players: 30,
            slot: 247_814,
        });
        // The Dead Mile (v33).
        roundtrip(GameEvent::HaulState(Box::new(sample_haul())));
        roundtrip(GameEvent::HaulAct {
            act: 2,
            arg: 7,
            pos: [3.0, -4.5],
        });
        roundtrip(GameEvent::HaulNotice {
            zone: "haul-1f-20".into(),
            stage: 1,
            way: 40,
            players: 8,
        });
        // Lamps of one's own (v33).
        roundtrip(GameEvent::LampWork {
            post: 3,
            what: 6,
            arg: 255,
        });
        // Deeds (v30).
        roundtrip(GameEvent::DeedDone { deed: 1, step: 5 });
        // Friendly duels (v30).
        let (rules, ring) = (
            DuelRules {
                hits: true,
                best_of: 3,
                even: false,
            },
            DuelRing {
                x0: 96.0,
                x1: 384.5,
                y: 240.0,
            },
        );
        for msg in [
            DuelMsg::Ask {
                id: u32::MAX,
                rules,
            },
            DuelMsg::Accept { id: 7, ring },
            DuelMsg::Decline { id: 7, why: 2 },
            DuelMsg::Withdraw { id: 7 },
            DuelMsg::State(DuelSnap {
                id: 7,
                foe: PlayerId(2),
                rules,
                ring,
                phase: 3,
                left: 81.5,
                light: 640,
                ends: vec![0, 1000, 350],
                gave_up: true,
                might: 81_000,
            }),
            DuelMsg::Off { id: 7, why: 1 },
            DuelMsg::Blow {
                id: 7,
                round: 1,
                seq: 40,
                kind: 2,
                weight: 95,
                from: [120.0, 230.5],
                knock: 130,
            },
            DuelMsg::Met {
                id: 7,
                seq: 40,
                how: 1,
                cost: 95,
                light: 545,
            },
        ] {
            for to in [None, Some(PlayerId(9))] {
                roundtrip(GameEvent::Duel {
                    to,
                    msg: msg.clone(),
                });
            }
        }
        // Developer tools (v17).
        roundtrip(GameEvent::Dev {
            line: "spawn crawler 3".into(),
        });
        // Ranged combat (v18).
        roundtrip(GameEvent::ShotLoosed {
            seq: 7,
            shot: 9 | 0x80,
            pos: [120.5, -33.25],
            vel: [-310.0, 42.0],
            aim: 0b01_0010,
        });
        roundtrip(GameEvent::ShotEnded {
            seq: 7,
            pos: [98.0, -30.0],
            how: 2,
        });
        // Magic (v24).
        roundtrip(GameEvent::FocusCast {
            seq: 3,
            cast: 13 | 0x80,
            pos: [12.0, 40.5],
            vel: [0.8, 0.0],
        });
        roundtrip(GameEvent::FocusLit {
            seq: 4,
            pos: [98.0, -30.0],
            entity: Some(EntityId(12)),
            how: 2,
        });
        // Companions (v19).
        roundtrip(GameEvent::Companion { act: 2 });
        let music = |msg| GameEvent::Music { to: None, msg };
        roundtrip(music(MusicMsg::Hold { instrument: 3 }));
        roundtrip(music(MusicMsg::Beat {
            tempo: 2,
            set: 77,
            by: PlayerId(4),
        }));
        roundtrip(music(MusicMsg::Tune { tune: 1, bar: 9 }));
        roundtrip(GameEvent::Music {
            to: Some(PlayerId(3)),
            msg: MusicMsg::Give(MusicTune {
                name: "Slow Drip".into(),
                by: "Ann".into(),
                instrument: 1,
                notes: vec![(0, 4), (50, 0x84)],
            }),
        });
        // A lively hand: a press and a release a batch.
        let note = |ago, key| MusicNote { ago, key };
        let batch = GameEvent::Music {
            to: None,
            msg: MusicMsg::Notes {
                at: u32::MAX,
                beat: 3,
                notes: vec![note(80, 12), note(3, 0x8c)],
            },
        };
        assert!(
            encode(&crate::ClientMsg::Event(batch.clone()))
                .unwrap()
                .len()
                <= 18
        );
        roundtrip(batch);
        // Lodgings (v16).
        for msg in [
            crate::LodgingMsg::Knock,
            crate::LodgingMsg::Refused { reason: 1 },
            crate::LodgingMsg::Note {
                text: "Lovely room!".into(),
            },
            crate::LodgingMsg::Admire { day: 20_400 },
            crate::LodgingMsg::Admired { ok: true },
        ] {
            roundtrip(GameEvent::Lodging {
                to: Some(PlayerId(3)),
                msg,
            });
        }
        roundtrip(GameEvent::Lodging {
            to: None,
            msg: crate::LodgingMsg::Layout(full_layout()),
        });
        let inner = encode(&ServerMsg::PlayerState {
            id: PlayerId(2),
            state: sample_state(),
        })
        .unwrap();
        roundtrip(ServerMsg::Bundle {
            frames: vec![inner.clone(), inner],
        });
    }

    /// A layout at every bound: the most furnishings, each showing the most items and the
    /// longest text, the most trophies.
    fn full_layout() -> crate::LodgingLayout {
        crate::LodgingLayout {
            rev: u32::MAX,
            door: 2,
            wall: 5,
            floor: 5,
            mood: 3,
            music: 9,
            companion: 8,
            items: (0..crate::LODGING_MAX_ITEMS)
                .map(|i| crate::LodgingItem {
                    id: 1000 + i as u16,
                    x: 255,
                    y: 255,
                    flags: 3,
                    shown: vec![65_535; crate::LODGING_MAX_SHOWN],
                    text: "x".repeat(crate::LODGING_MAX_TEXT),
                })
                .collect(),
            trophies: (0..crate::LODGING_MAX_TROPHIES as u16)
                .map(|t| t * 600)
                .collect(),
        }
    }

    #[test]
    fn lodging_layouts_stay_small() {
        // A typical room (40 furnishings, nothing displayed, 30 trophies) is a few hundred
        // bytes; even a layout at every bound fits well inside one WebSocket frame.
        let typical = crate::LodgingLayout {
            rev: 812,
            items: (0..40)
                .map(|i| crate::LodgingItem {
                    id: i,
                    x: (i * 3) as u8,
                    y: 30,
                    ..Default::default()
                })
                .collect(),
            trophies: (0..30).collect(),
            ..Default::default()
        };
        let small = encode(&ClientMsg::Event(GameEvent::Lodging {
            to: None,
            msg: crate::LodgingMsg::Layout(typical),
        }))
        .unwrap();
        assert!(small.len() < 400, "typical layout {} bytes", small.len());
        let big = encode(&ClientMsg::Event(GameEvent::Lodging {
            to: None,
            msg: crate::LodgingMsg::Layout(full_layout()),
        }))
        .unwrap();
        assert!(big.len() < 12_000, "full layout {} bytes", big.len());
    }

    fn stored_world_messages_roundtrip() {
        let goods = Goods {
            items: vec![r#"{"def":101}"#.into()],
            coins: 12,
        };
        let held = Held {
            id: 5,
            goods: goods.clone(),
            tag: "gift".into(),
            ..Default::default()
        };
        for op in [
            StoreOp::Put {
                to: Place::Shared("chest".into()),
                tag: "gift".into(),
                note: "for you".into(),
            },
            StoreOp::Take {
                from: Place::Player(PublicId(3)),
                held: 5,
            },
            StoreOp::Move {
                from: Place::Shared("chest".into()),
                held: 5,
                to: Place::Player(PublicId(3)),
            },
            StoreOp::Trade {
                trade: 8,
                peer: PublicId(3),
                want: goods.clone(),
            },
            StoreOp::TradeCancel { trade: 8 },
        ] {
            roundtrip(ClientMsg::Store(StoreReq {
                id: u64::MAX,
                give: goods.clone(),
                op,
            }));
        }
        roundtrip(ClientMsg::StoreConfirm { ids: vec![1, 2] });
        roundtrip(ClientMsg::StoreLook {
            place: Place::Shared("chest".into()),
            watch: true,
        });
        roundtrip(ClientMsg::KeepLodging(full_layout()));
        roundtrip(ClientMsg::KnockStored { owner: PublicId(9) });
        roundtrip(ClientMsg::AskWorld);
        roundtrip(ClientMsg::LockWorld {
            password: WorldPassword("pw".into()),
        });
        roundtrip(ClientMsg::Proof(
            PlayerKey([3; 32]).prove(&Transcript::of(&[9; 32], b"w")),
        ));
        roundtrip(ServerMsg::Prove {
            nonce: [9; 32],
            session: [8; 32],
        });
        roundtrip(ServerMsg::StoreAnswer {
            id: 7,
            answer: StoreAnswer::Refused(StoreRefusal::Gone),
        });
        roundtrip(ServerMsg::Delivery(Delivery {
            id: 5,
            goods,
            ..Default::default()
        }));
        roundtrip(ServerMsg::DeliveriesDone { ids: vec![5] });
        roundtrip(ServerMsg::Shelf {
            place: Place::Shared("chest".into()),
            held: vec![held],
        });
        roundtrip(ServerMsg::StoreChanged(StoreInfo::default()));
        roundtrip(ServerMsg::StoredLodging {
            owner: PublicId(9),
            name: "Ann".into(),
            layout: None,
            reason: 2,
        });
        roundtrip(ServerMsg::Dusk {
            step: 2,
            by: "Ada".into(),
        });
        for why in [
            DuskRefusal::NotYours,
            DuskRefusal::Fight { name: "Bo".into() },
            DuskRefusal::NotKept,
        ] {
            roundtrip(ServerMsg::DuskRefused(why));
        }
        roundtrip(ServerMsg::Rejected(RejectReason::Darker { step: 1 }));
        roundtrip(ClientMsg::SetDusk { step: 3 });
        roundtrip(ClientMsg::Fighting(true));
        roundtrip(ServerMsg::WorldPage(WorldPage {
            players: vec![KnownPlayer {
                name: "Ann".into(),
                look: Some(Appearance::default()),
                ..Default::default()
            }],
            ..Default::default()
        }));
        roundtrip(ServerMsg::Rejected(RejectReason::Password { given: true }));
        roundtrip(ServerMsg::Rejected(RejectReason::NewWorlds));
    }

    #[test]
    fn client_messages_roundtrip() {
        roundtrip(ClientMsg::Hello {
            version: PROTOCOL_VERSION,
            name: "Ada".into(),
            world: "public".into(),
            appearance: Appearance::default(),
            who: Identity {
                key: Some(PlayerKey([3; 32]).public()),
                character: 9,
                password: WorldPassword("pw".into()),
                session: [4; 32],
                binding: Binding {
                    kind: Binding::JOIN_CODE,
                    bytes: vec![1, 2],
                },
                dusk: 1,
            },
        });
        stored_world_messages_roundtrip();
        roundtrip(ClientMsg::State(sample_state()));
        roundtrip(ClientMsg::Event(GameEvent::Chat { text: "hi".into() }));
        // Protocol v5: abilities and statuses.
        roundtrip(ClientMsg::Event(GameEvent::AbilityCast {
            ability: 6,
            pos: [1.0, 2.0],
            dir: [1.0, 0.0],
            windup: 0.35,
        }));
        roundtrip(ClientMsg::Event(GameEvent::AbilityCancelled { ability: 0 }));
        roundtrip(ClientMsg::Event(GameEvent::SupportPulse {
            ability: 6,
            pos: [5.0, 5.0],
            radius: 112.0,
            heal_pct: 22,
            heal_bonus_pct: 10,
            status: 255,
            secs: 0.0,
            power: 0,
        }));
        roundtrip(ClientMsg::Event(GameEvent::PlayerHealed {
            amount: 9,
            hp: 40,
            by: Some(crate::PlayerId(4)),
        }));
        // Protocol v4: enemy roster.
        roundtrip(ClientMsg::Event(GameEvent::EnemyTelegraph {
            entity: EntityId(1),
            attack: 7,
            secs: 0.9,
            aim: [1.0, 2.0],
        }));
        roundtrip(ClientMsg::Event(GameEvent::ProjectileFired {
            seq: 9,
            owner: EntityId(2),
            kind: 1,
            pos: [3.0, 4.0],
            vel: [-50.0, -120.0],
            delay: 0.0,
        }));
        roundtrip(ClientMsg::Event(GameEvent::ProjectileGone {
            by: PlayerId(4),
            seq: 9,
            struck: true,
        }));
        roundtrip(ClientMsg::Event(GameEvent::EnemyCue {
            entity: EntityId(3),
            cue: 2,
            arg: 3,
        }));
        // Protocol v6: social.
        roundtrip(ClientMsg::Event(GameEvent::Emote { id: 3 }));
        roundtrip(ClientMsg::Event(GameEvent::Profile(crate::PlayerProfile {
            level: 12,
            title: "Forgehand".into(),
            gear: vec![crate::GearInfo {
                slot: crate::EquipSlot::Weapon,
                def: 103,
                rarity: crate::Rarity::Rare,
                level: 9,
                name: "Keen Hammer +2".into(),
            }],
            total_level: 210,
            top_skills: vec![(3, 31), (11, 22)],
            duels: 9,
            duels_won: 4,
        })));
        roundtrip(ClientMsg::Event(GameEvent::HazardTriggered {
            id: "cinder_gate/crumble3".into(),
        }));
        roundtrip(ClientMsg::Event(GameEvent::WorldRested));
        // Protocol v8: skills.
        roundtrip(ClientMsg::Event(GameEvent::SkillLevelUp {
            skill: 9,
            level: 17,
            combat: 12,
            total: 99,
        }));
        // Protocol v9: professions.
        roundtrip(ClientMsg::Event(GameEvent::Gathering {
            node: "hub/node0".into(),
            skill: 19,
            active: true,
        }));
        roundtrip(ClientMsg::Event(GameEvent::Gathered {
            node: "hub/node0".into(),
            item: 955,
            count: 2,
            rich: false,
        }));
        roundtrip(ClientMsg::Event(GameEvent::CampFeast {
            feast: 1221,
            pos: [120.0, 300.0],
            radius: 150.0,
            secs: 300.0,
            power: 110,
        }));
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
            players: vec![info.clone()],
            server_time: 1_766_300_000,
            store: StoreInfo {
                state: StoreState::Kept,
                world_id: 1,
                server_id: 2,
                since: 3,
            },
            who: PublicId(77),
            proof: Some({
                let t = Transcript::of(b"a", b"b");
                Box::new(HostProof {
                    server: HostKey([1; 32]).sign(secure::Role::Server, &t),
                    world: Some(HostKey([2; 32]).sign(secure::Role::World, &t)),
                })
            }),
            dusk: 3,
            dev: false,
        }));
        roundtrip(ServerMsg::Rejected(RejectReason::WrongWay));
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
                kind: 80,
            },
        });
        roundtrip(ServerMsg::EntityStates {
            states: vec![EntityState {
                id: EntityId(7),
                kind: 6,
                hp: 500,
                max_hp: 1120,
                elite: 0,
                shield: 0,
                ai: crate::EnemyAi {
                    mode: 3,
                    t: 0.4,
                    cd: 0.2,
                    aim: [10.0, -4.0],
                    n: 8,
                    k: 3,
                    r: 2,
                    phase: 2,
                    meter: 5,
                    w: 2,
                    spot: Some([40.0, -8.0]),
                },
                status: 0b101,
                status_secs: [42, 0, 255, 0, 0, 0, 0, 0],
                status_power: [7, 0, 30, 0, 0, 0, 0, 0],
                ..Default::default()
            }],
        });
    }

    #[test]
    fn combat_events_roundtrip() {
        let events = [
            GameEvent::AttackStarted {
                dir: [-1, 0],
                weapon: 2,
            },
            GameEvent::HitResolved {
                attacker: PlayerId(4),
                seq: 7,
                entity: EntityId(3),
                applied: true,
                damage: 12,
                crit: true,
                knockback: [140.0, -80.0],
                hp: 0,
                max_hp: 38,
                killed: true,
                kill_no: 2,
            },
            GameEvent::EnemyScale { players: 3 },
            GameEvent::PlayerHurt {
                amount: 4,
                hp: 6,
                source: Some(EntityId(1)),
            },
            GameEvent::PlayerDowned { bleed_out: 15.0 },
            GameEvent::PlayerDied,
            GameEvent::PlayerRespawned,
            GameEvent::Reviving {
                target: PlayerId(2),
                active: true,
            },
            GameEvent::ReviveRequest {
                target: PlayerId(2),
            },
            GameEvent::PlayerRevived {
                by: PlayerId(5),
                hp: 4,
            },
            GameEvent::Ping {
                pos: [10.0, 20.0],
                kind: 1,
            },
            GameEvent::PropChanged {
                id: "hub/gate0".into(),
                state: 1,
            },
        ];
        for event in events {
            roundtrip(ClientMsg::Event(event.clone()));
            roundtrip(ServerMsg::Event {
                from: PlayerId(9),
                event,
            });
        }
        roundtrip(ClientMsg::SetZone {
            zone: "hub".into(),
            visitor: Default::default(),
        });
        roundtrip(ServerMsg::ZoneWelcome(ZoneWelcome {
            zone: "hub".into(),
            players: vec![],
            entities: vec![EntityState::default()],
            props: vec![("hub/gate0".into(), 1)],
            seed: u64::MAX,
            scale: 1,
            shots: vec![],
            trial: None,
            event: None,
            stale: false,
            giant: Some(Box::new(sample_giant())),
            haul: Some(Box::new(sample_haul())),
            lamps: [sample_lamp()].into(),
        }));
        roundtrip(ServerMsg::Party {
            members: vec![PartyMember {
                id: PlayerId(1),
                name: "Ada".into(),
                zone: "hub".into(),
                who: PublicId(4),
            }],
        });
        let mut st = sample_state();
        st.anim = AnimState::Downed;
        roundtrip(ClientMsg::State(st));
    }

    fn sample_giant() -> crate::GiantSnap {
        let hand = crate::GiantHand {
            does: 4,
            no: 700,
            t: 0.25,
            len: 1.25,
            from: 530.0,
            to: 1012.5,
        };
        crate::GiantSnap {
            stage: 4,
            t: 61.5,
            secs: 190.0,
            fight: 1_800_000_000,
            by: Some(PlayerId(3)),
            slot: 250_000,
            crew: 82,
            flame: 100,
            fed: 3,
            need: 10,
            flare: 90,
            hands: [hand; 2],
            head: hand,
            winch: [75, 100],
            turning: [2, 0],
            shut: 0b10_0100,
            lanterns: vec![crate::GiantLantern {
                id: 255,
                at: [640.0, 464.0],
                by: Some(PlayerId(9)),
            }],
        }
    }

    fn sample_lamp() -> crate::Lamp {
        let keeper = crate::LampKeeper {
            who: PublicId(u64::MAX),
            name: "x".repeat(crate::MAX_NAME_LEN),
            hung: 11,
        };
        crate::Lamp {
            post: 4,
            design: crate::LampDesign {
                foot: 9,
                head: 11,
                glass: 7,
                words: "x".repeat(crate::LAMP_MAX_WORDS),
            },
            keepers: vec![keeper; crate::LAMP_MAX_KEEPERS],
            asked: vec![PublicId(1); crate::LAMP_MAX_ASKED],
            since: 20_000,
            warmed: 1000,
            gone: true,
        }
    }

    #[test]
    fn what_is_asked_and_told_about_lamps_survives_the_wire() {
        use crate::{LampAct, LampLine, LampNo};
        let design = sample_lamp().design;
        for act in [
            LampAct::Light {
                design: design.clone(),
                hung: 3,
                with: vec![PublicId(5)],
            },
            LampAct::Dress(design.clone()),
            LampAct::Bring { design, hung: 9 },
            LampAct::Hang(2),
            LampAct::Ask(PublicId(7)),
            LampAct::Leave,
            LampAct::TakeDown,
            LampAct::Warm,
        ] {
            roundtrip(ClientMsg::Lamp { post: 2, act });
        }
        roundtrip(ClientMsg::MyLamps);
        let by = PlayerId(3);
        for lamp in [None, Some(sample_lamp())] {
            roundtrip(ServerMsg::LampNow { post: 2, lamp, by });
        }
        let why = LampNo::Again;
        roundtrip(ServerMsg::LampNo { post: 2, why });
        let line = LampLine {
            zone: "hub".into(),
            post: 1,
            warmed: 2,
            first: true,
        };
        roundtrip(ServerMsg::MyLamps { lamps: vec![line] });
        // (A zone has four of them at most, and a welcome all.)
        assert!(encode(&sample_lamp()).unwrap().len() < 320);
    }

    fn sample_haul() -> crate::HaulSnap {
        let load = crate::HaulLoad {
            id: 200,
            kind: 1,
            at: [4000.0, 464.0],
            by: Some(PlayerId(9)),
        };
        crate::HaulSnap {
            stage: 1,
            secs: 412.5,
            x: 4012.25,
            v: 17.0,
            lift: 120.0,
            oil: 61.5,
            cold: 12.0,
            stop: 6,
            count: 2,
            works: vec![100; 14],
            spots: vec![12; 20],
            lamps: 0b1011,
            loads: vec![load; 3],
            push: vec![PlayerId(1), PlayerId(2)],
            turn: vec![(PlayerId(3), 4)],
            hang: 2,
            falls: 3,
            party: 8,
        }
    }

    /// It is said once a second and on every change, to everybody on the road.
    #[test]
    fn the_carts_state_is_compact() {
        let bytes = encode(&GameEvent::HaulState(Box::new(sample_haul()))).unwrap();
        assert!(bytes.len() < 130, "{} bytes", bytes.len());
    }

    /// It is said some three times a second while there is a fight.
    #[test]
    fn the_giants_state_is_compact() {
        let bytes = encode(&GameEvent::GiantState(Box::new(sample_giant()))).unwrap();
        assert!(bytes.len() < 130, "{} bytes", bytes.len());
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
