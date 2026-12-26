//! Checks of the light model in `shaders/soft_light.gdshaderinc` (the shader itself only runs on
//! the GPU): the same few lines in Rust, with the constants read from the shader file.

const SHADER: &str = include_str!("../../../../godot/shaders/soft_light.gdshaderinc");
const LIT: [&str; 2] = [
    include_str!("../../../../godot/shaders/soft_light.gdshader"),
    include_str!("../../../../godot/shaders/hit_flash.gdshader"),
];

fn constant(name: &str) -> f32 {
    let at = format!("const float {name} = ");
    let rest = &SHADER[SHADER.find(&at).unwrap_or_else(|| panic!("no {name}")) + at.len()..];
    rest[..rest.find(';').unwrap()].parse().unwrap()
}

fn shoulder(x: f32) -> f32 {
    let (knee, white) = (constant("KNEE"), constant("WHITE_IN"));
    if x <= knee {
        return x;
    }
    let span = 1.0 - knee;
    let w = (white - knee) / span;
    let u = (x - knee) / span;
    (knee + span * u * (1.0 + u / (w * w)) / (1.0 + u)).min(1.0)
}

/// Brightness of a grey `albedo` under `ambient` and white lights of these energies.
fn lit(albedo: f32, ambient: f32, lights: &[f32]) -> f32 {
    let full = constant("FULL_LIGHT");
    let x0 = albedo * ambient;
    let x1 = x0 + albedo * full;
    let top = shoulder(x1);
    lights.iter().fold(x0, |c, e| {
        let now = shoulder(x0 + (x1 - x0) * (e / full).min(1.0));
        let a = ((now - x0) / (top - x0)).clamp(0.0, 1.0);
        c + (top - c) * a
    })
}

/// A lantern's energy at its centre (`nodes/lighting.rs`: 0.95 x `ENERGY_SCALE`).
const LANTERN: f32 = 0.95 * 1.8;

#[test]
fn one_light_on_dark_rock_is_what_it_always_was() {
    for albedo in [0.05, 0.1, 0.2] {
        for e in [0.1, 0.4, 0.8, LANTERN] {
            let additive: f32 = albedo * (0.5 + e);
            if additive < constant("KNEE") {
                assert!(
                    (lit(albedo, 0.5, &[e]) - additive).abs() < 0.004,
                    "{albedo} {e}"
                );
            }
        }
        // The pool still stands out from the dark around it.
        assert!(lit(albedo, 0.5, &[LANTERN]) > 3.5 * lit(albedo, 0.5, &[]));
    }
}

#[test]
fn ramps_survive_any_number_of_lanterns() {
    let ramp = [0.25, 0.4, 0.55, 0.7, 0.85, 1.0];
    for n in 1..=8 {
        let out = ramp.map(|a| lit(a, 0.55, &vec![LANTERN; n]) * 255.0);
        assert!(out.iter().all(|v| *v <= 255.0), "{n}: {out:?}");
        for w in out.windows(2) {
            assert!(w[1] - w[0] >= 5.0, "{n} lanterns: {out:?}");
        }
    }
    // More light never darkens.
    for a in ramp {
        assert!(lit(a, 0.5, &[LANTERN, 0.2]) >= lit(a, 0.5, &[LANTERN]));
    }
}

#[test]
fn lit_shaders_use_the_model() {
    for s in LIT {
        let calls = ["LIGHT = soft_light(", "LIGHT = soft_light_to("];
        assert!(s.contains("void light()") && calls.iter().any(|c| s.contains(c)));
    }
    // World art has the model's own ceiling, unless a material says otherwise.
    let most = format!("uniform float most = {:.1};", constant("FULL_LIGHT"));
    assert!(LIT[0].contains(&most), "{most}");
}
