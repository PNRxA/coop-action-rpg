use coop_protocol::{
    Appearance, Delivery, EntityId, KnownPlayer, MarketListing, MarketView, Place, PlayerId,
    PublicId, StoreInfo, Welcome, WorldPage,
};

use super::*;

const FROM: PlayerId = PlayerId(9);

fn heard(event: GameEvent) -> GameEvent {
    match tidy(ServerMsg::Event { from: FROM, event }).unwrap() {
        ServerMsg::Event { event, .. } => event,
        m => panic!("{m:?}"),
    }
}

fn parcel(items: usize, item: &str) -> Held {
    Held {
        id: 1,
        goods: Goods {
            items: vec![item.to_owned(); items],
            coins: 5,
        },
        tag: "gift".into(),
        note: "for you".into(),
        from: PublicId(3),
        from_name: "Ann".into(),
        at: 7,
    }
}

fn page(n: usize) -> ServerMsg {
    let one = KnownPlayer {
        who: PublicId(3),
        name: "Ann".into(),
        title: "Hoarder of Lanternrest".into(),
        ..Default::default()
    };
    ServerMsg::WorldPage(WorldPage {
        players: vec![one; n],
        ..Default::default()
    })
}

/// What honest servers and players send, as large as it gets, comes out as it went in.
#[test]
fn honest_messages_are_untouched() {
    let json = r#"{"def":101,"rarity":"Legendary","ilvl":60}"#;
    let listing = MarketListing {
        id: 1,
        item: json.into(),
        price: 500_000,
        seller: PublicId(3),
        seller_name: "x".repeat(MAX_NAME_LEN),
        at: 1,
        until: 2,
    };
    let msgs = [
        page(5000),
        ServerMsg::Market(MarketView {
            goods: vec![listing; coop_protocol::market::MAX_LISTINGS],
            coins: u32::MAX,
            sold: 9,
            sales: vec![MarketSale::default(); 30],
        }),
        ServerMsg::Shelf {
            place: Place::Shared("chest".into()),
            held: vec![parcel(16, json); 200],
        },
        ServerMsg::Delivery(Delivery {
            goods: parcel(16, json).goods,
            note: "n".repeat(MAX_STORE_NOTE),
            ..Default::default()
        }),
        ServerMsg::Party {
            members: vec![
                PartyMember {
                    id: FROM,
                    name: "Ünïcödé Nämé äöüß ÄÖÜ".into(),
                    zone: "sounding-b67-ffff-3e7-1ff".into(),
                    who: PublicId(3),
                };
                2000
            ],
        },
        ServerMsg::Event {
            from: FROM,
            event: GameEvent::EntityDied {
                entity: EntityId(4),
                pos: [1.0, 2.0],
                xp: 860,
                seed: 3,
                kind: 1,
            },
        },
        // The best cook there is, and the strongest song.
        ServerMsg::Event {
            from: FROM,
            event: GameEvent::CampFeast {
                feast: 1225,
                pos: [0.0; 2],
                radius: 100.0,
                secs: 540.0 * 2.2,
                power: 220,
            },
        },
        ServerMsg::Event {
            from: FROM,
            event: GameEvent::SupportPulse {
                ability: 3,
                pos: [0.0; 2],
                radius: 150.0,
                heal_pct: 32,
                heal_bonus_pct: 60 + 25 + 30,
                status: 1,
                secs: 8.0,
                power: 60,
            },
        },
    ];
    for m in msgs {
        let size = coop_protocol::encode(&m).unwrap().len();
        assert!(size * 4 < MAX_MESSAGE_BYTES, "{size}");
        assert_eq!(tidy(m.clone()), Some(m));
    }
}

#[test]
fn every_foe_is_worth_what_it_is() {
    for k in &crate::logic::enemy_ai::catalog().kinds {
        assert_eq!(foe_xp(k.xp, k.xp), k.xp);
        assert!(k.xp <= max_kill_xp());
    }
    assert_eq!(foe_xp(u32::MAX, 12), 24);
    let b = crate::logic::balance::balance();
    // Even the most a message can say, in the highest zone, is one boss's worth or two.
    let most = b.kill_xp_for(max_kill_xp(), 66, true);
    assert!(most < 200_000, "{most}");
    assert_eq!(
        b.kill_xp_for(u32::MAX, u16::MAX, true),
        u32::MAX,
        "no overflow"
    );
}

#[test]
fn numbers_that_would_spoil_a_save_are_cut() {
    match heard(GameEvent::EntityDied {
        entity: EntityId(1),
        pos: [f32::NAN, 0.0],
        xp: u32::MAX,
        seed: 0,
        kind: u16::MAX,
    }) {
        GameEvent::EntityDied { xp, pos, .. } => {
            assert_eq!((xp, pos), (max_kill_xp(), [0.0; 2]));
        }
        e => panic!("{e:?}"),
    }
    for (secs, power) in [
        (f32::INFINITY, i32::MAX),
        (f32::NAN, i32::MIN),
        (-1.0, 0),
        (1e30, 100_000),
    ] {
        let e = heard(GameEvent::CampFeast {
            feast: 1225,
            pos: [0.0; 2],
            radius: 1e9,
            secs,
            power,
        });
        let GameEvent::CampFeast { secs, power, .. } = e else {
            panic!("{e:?}");
        };
        assert!((0.0..=3600.0).contains(&secs) && (100..=300).contains(&power));
        // (The arithmetic behind it.)
        let c = crate::logic::prof::prof().consumable(1225).unwrap();
        let _ = c.effects.scaled(power - 100);
        let e = heard(GameEvent::SupportPulse {
            ability: 1,
            pos: [0.0; 2],
            radius: 1e9,
            heal_pct: power * 1000,
            heal_bonus_pct: i32::MAX,
            status: 1,
            secs: 1e30,
            power: i32::MAX,
        });
        let GameEvent::SupportPulse {
            heal_pct,
            heal_bonus_pct,
            secs,
            power,
            ..
        } = e
        else {
            panic!("{e:?}");
        };
        assert_eq!((heal_pct, heal_bonus_pct, power), (100, 400, 300));
        assert!(secs <= 60.0);
    }
}

#[test]
fn a_duel_hears_nothing_it_could_not_say_itself() {
    use coop_protocol::{DuelMsg, DuelRing, DuelRules, DuelSnap};
    let heard = |msg| match heard(GameEvent::Duel { to: None, msg }) {
        GameEvent::Duel { msg, .. } => msg,
        e => panic!("{e:?}"),
    };
    let rules = DuelRules {
        hits: false,
        best_of: 3,
        even: true,
    };
    let honest = DuelSnap {
        id: u32::MAX,
        foe: PlayerId(4),
        rules,
        ring: DuelRing {
            x0: 96.0,
            x1: 400.0,
            y: 320.0,
        },
        phase: 3,
        left: 90.0,
        light: 1000,
        ends: vec![0, 1000, 1000, 0],
        gave_up: false,
        might: u32::MAX,
    };
    let as_it_was = DuelMsg::State(honest.clone());
    assert_eq!(heard(as_it_was.clone()), as_it_was);
    let DuelMsg::State(s) = heard(DuelMsg::State(DuelSnap {
        rules: DuelRules {
            best_of: 255,
            ..rules
        },
        left: f32::NAN,
        light: u16::MAX,
        ends: vec![9; 5000],
        ..honest
    })) else {
        panic!();
    };
    assert_eq!((s.rules.best_of, s.left, s.light), (3, 0.0, 1000));
    assert_eq!(s.ends.len(), 4);
    assert!(s.ends.capacity() < 100);
    let blow = DuelMsg::Blow {
        id: 1,
        round: 0,
        seq: 1,
        kind: 0,
        weight: u16::MAX,
        from: [f32::INFINITY, 0.0],
        knock: u16::MAX,
    };
    let DuelMsg::Blow {
        weight,
        from,
        knock,
        ..
    } = heard(blow)
    else {
        panic!();
    };
    assert_eq!((weight, from, knock), (250, [0.0; 2], 300));
    let DuelMsg::Met { cost, light, .. } = heard(DuelMsg::Met {
        id: 1,
        seq: 1,
        how: 9,
        cost: u16::MAX,
        light: u16::MAX,
    }) else {
        panic!();
    };
    assert_eq!((cost, light), (1000, 1000));
}

#[test]
fn lists_and_texts_are_cut() {
    let long = "x".repeat(100_000);
    let Some(ServerMsg::WorldPage(p)) = tidy(page(MAX_PEOPLE + 5)) else {
        panic!();
    };
    assert_eq!(p.players.len(), MAX_PEOPLE);
    // Goods that are too large stay so: they are refused later, whole.
    let mut big = parcel(1000, &long);
    big.note.clone_from(&long);
    big.from_name = format!("A\u{7}\n{long}");
    let Some(ServerMsg::Shelf { held, .. }) = tidy(ServerMsg::Shelf {
        place: Place::Player(PublicId(1)),
        held: vec![big; 3],
    }) else {
        panic!();
    };
    assert_eq!(
        held[0].goods.items,
        vec![String::new(); MAX_GOODS_ITEMS + 1]
    );
    assert!(crate::logic::plausible::goods(&held[0].goods).is_none());
    assert_eq!(held[0].note.len(), MAX_STORE_NOTE);
    assert!(held[0].from_name.starts_with("Axx") && held[0].from_name.len() == MAX_NAME_LEN);
    let Some(ServerMsg::Welcome(w)) = tidy(ServerMsg::Welcome(Welcome {
        your_id: FROM,
        world: long.clone(),
        authority: FROM,
        players: vec![PlayerInfo {
            id: FROM,
            name: "ß".repeat(500),
            appearance: Appearance::default(),
            state: None,
        }],
        entities: Vec::new(),
        server_time: u64::MAX,
        store: StoreInfo::default(),
        who: PublicId::NONE,
        proof: None,
        dusk: 0,
        dev: false,
    })) else {
        panic!();
    };
    assert_eq!((w.world.len(), w.server_time), (MAX_WORLD_LEN, 0));
    assert_eq!(w.players[0].name, "ß".repeat(MAX_NAME_LEN));
    let e = heard(GameEvent::Trade {
        to: FROM,
        step: TradeStep::Offer {
            rev: 1,
            items: vec![long; 50],
            coins: 1,
        },
    });
    let GameEvent::Trade {
        step: TradeStep::Offer { items, .. },
        ..
    } = e
    else {
        panic!("{e:?}");
    };
    assert_eq!(items, vec![String::new(); MAX_GOODS_ITEMS + 1]);
}

#[test]
fn what_others_say_we_did_counts_so_often() {
    // Forty friends healed at once, every ten seconds, for ten minutes.
    let mut c = Credits::default();
    for round in 0..60 {
        for _ in 0..40 {
            assert!(c.healed.take(round as f32 * 10.0));
        }
    }
    // A stream of it.
    let mut c = Credits::default();
    let n = (0..60_000)
        .filter(|i| c.healed.take(*i as f32 / 1000.0))
        .count();
    assert!((890..=901).contains(&n), "{n}");
}
