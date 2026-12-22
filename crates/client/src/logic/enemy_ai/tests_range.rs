//! Melee play traces (temporary).
use super::*;
#[test]
fn melee_trace() {
    const DT: f32 = 1.0 / 60.0;
    let mut h: u64 = 0xcbf29ce484222325;
    let mut put = |v: u32| { h = (h ^ u64::from(v)).wrapping_mul(0x100000001b3); };
    let mut n = 0u32;
    for def in &catalog().kinds {
        for seed in 0..40u32 {
            let mut rng = seed * 7919 + u32::from(def.id);
            let mut r = || { rng = defs::mix(rng.wrapping_add(0x9e3779b9)); (rng % 10000) as f32 / 10000.0 };
            let mut b = EnemyBrain::new(def, V2::ZERO, 1 + seed as u16 % 30);
            if seed % 5 == 4 { b.set_elite(Elite::Fast); }
            let mut pos = V2::ZERO; let mut vel = V2::ZERO; let mut floor = true; let mut wall = 0i8;
            let mut p = V2::new(r() * 500.0 - 250.0, 0.0); let mut pvy = 0.0f32; let mut pv = 0.0f32;
            for i in 0..3600 {
                if i % 30 == 0 { pv = (r() * 3.0).floor() * 110.0 - 110.0; if r() < 0.7 { pv = (pos.x - p.x).signum() * 110.0; } if r() < 0.3 { pvy = -330.0; } }
                p.x += pv * DT; pvy += 900.0 * DT; p.y = (p.y + pvy * DT).min(0.0); if p.y >= 0.0 { pvy = 0.0; }
                if p.y >= 0.0 && seed % 4 == 3 { p.y = -60.0; }
                let t = [p, V2::new(r() * 20.0 + 150.0, 0.0)];
                let t = &t[..1 + (seed as usize % 3) / 2];
                let air = [p.y < 0.0, false];
                let s = Sense { dt: DT, pos, vel, on_floor: floor, wall, on_ceiling: false, ledge: false, targets: t, players: t.len() as u32, airborne: &air[..t.len()], partner: (seed % 2 == 0).then_some(pos + V2::new(50.0, 0.0)), wounded: i % 600 > 300 };
                let d = b.tick(&s);
                if let Some(q) = d.snap { pos = q; }
                vel.x = d.vx; if let Some(v) = d.vy { vel.y = v; } if d.gravity { vel.y = (vel.y + 900.0 * DT).min(400.0); }
                pos += vel * DT; floor = pos.y >= 0.0; if floor { pos.y = 0.0; vel.y = vel.y.min(0.0); }
                wall = 0; if pos.x < -400.0 { pos.x = -400.0; wall = -1; } if pos.x > 400.0 { pos.x = 400.0; wall = 1; }
                for e in std::mem::take(&mut b.events) { let e = format!("{e:?}"); for c in e.bytes() { put(u32::from(c)); } }
                let dx = pos.x - p.x;
                if i % 24 == 0 && dx.abs() < 65.0 && (pos.y - p.y).abs() < 60.0 {
                    let k = if p.y < -20.0 { V2::new(0.0, 120.0) } else { V2::new(dx.signum() * 140.0, -60.0) };
                    let res = b.take_shot(9, k, pos, p); for c in format!("{res:?}").bytes() { put(u32::from(c)); }
                }
                let w = b.wire();
                for v in [pos.x, pos.y, vel.x, w.t, w.cd, w.aim[0], w.aim[1], b.hp as f32] { put(v.to_bits()); }
                for v in [w.mode, w.n, w.k, w.r, w.phase, w.meter, b.facing as u8] { put(u32::from(v)); }
                n += 1;
            }
        }
    }
    println!("TRACE {n} ticks hash {h:016x}");
}
