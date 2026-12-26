// Hit flash for enemies and characters: mixes the sprite towards `flash_color` by `flash`.
// One ShaderMaterial per flashing object; child parts use the parent's material.
//
// Readability under the lighting model (`nodes/lighting.rs`): `lantern_lift` is 1 / ambient
// per channel (1 when lighting is off), and `self_lit` undoes that share of the ambient
// darkening, so characters and enemies always read against the darkened world while lanterns
// still add light on top. The flash is mostly lifted too (70%), so it pops without clipping
// into a solid glare during long fights. Lights work on the drawn colours (not the lifted ones)
// and brighten towards a ceiling (`soft_light.gdshaderinc`), so ramps survive next to a lantern.
shader_type canvas_item;

#include "res://shaders/soft_light.gdshaderinc"

global uniform vec3 lantern_lift;
// The same for everybody in a zone (`nodes/lighting.rs`): 1, less where a whole fight goes on round one great lamp.
global uniform float lamp_part;
uniform vec4 flash_color : source_color = vec4(1.0, 1.0, 1.0, 1.0);
uniform float flash : hint_range(0.0, 1.0) = 0.0;
uniform float self_lit : hint_range(0.0, 1.0) = 0.45;
// How much of the light around it a sprite takes. The townspeople stand all day where several
// lamps overlap and carry one themselves: at full strength their colours all end near white.
uniform float lamp_share : hint_range(0.0, 1.0) = 1.0;
// How much of the flash the drawing's dark tones hold back: at 1 the outline and the seams stay
// dark and the shadows turn only partly, so a very large body keeps its form. 0 = all of it flashes.
uniform float keep_lines : hint_range(0.0, 1.0) = 0.0;

varying vec3 albedo;

void fragment() {
	float light = dot(COLOR.rgb, vec3(0.299, 0.587, 0.114));
	float amount = flash * mix(1.0, smoothstep(0.08, 0.32, light), keep_lines);
	albedo = mix(COLOR.rgb, flash_color.rgb, amount);
	vec3 base = COLOR.rgb * mix(vec3(1.0), lantern_lift, self_lit);
	vec3 hot = flash_color.rgb * mix(vec3(1.0), lantern_lift, 0.7);
	COLOR = vec4(mix(base, hot, amount), COLOR.a);
}

void light() {
	LIGHT = soft_light(COLOR.rgb / lantern_lift, albedo, LIGHT_COLOR.rgb, LIGHT_COLOR.a * LIGHT_ENERGY * lamp_share * lamp_part);
}
