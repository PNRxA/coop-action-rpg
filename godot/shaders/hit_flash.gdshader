// Hit flash for enemies and characters: mixes the sprite towards `flash_color` by `flash`.
// One ShaderMaterial per flashing object; child parts use the parent's material.
//
// Readability under the lighting model (`nodes/lighting.rs`): `lantern_lift` is 1 / ambient
// per channel (1 when lighting is off), and `self_lit` undoes that share of the ambient
// darkening, so characters and enemies always read against the darkened world while lanterns
// still add light on top. The flash is mostly lifted too (70%), so it pops without clipping
// into a solid glare during long fights.
shader_type canvas_item;

global uniform vec3 lantern_lift;
uniform vec4 flash_color : source_color = vec4(1.0, 1.0, 1.0, 1.0);
uniform float flash : hint_range(0.0, 1.0) = 0.0;
uniform float self_lit : hint_range(0.0, 1.0) = 0.45;

void fragment() {
	vec3 base = COLOR.rgb * mix(vec3(1.0), lantern_lift, self_lit);
	vec3 hot = flash_color.rgb * mix(vec3(1.0), lantern_lift, 0.7);
	COLOR = vec4(mix(base, hot, flash), COLOR.a);
}
