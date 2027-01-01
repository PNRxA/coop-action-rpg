// The rock face behind open air next to walls: lit like every tile, and it goes out softly with its
// distance from the rock (`fade`, two texels to a cell; `logic/detail.rs`), in flat steps with a
// dithered edge instead of whole cells.
shader_type canvas_item;

#include "res://shaders/soft_light.gdshaderinc"
#include "res://shaders/atmosphere.gdshaderinc"

global uniform vec3 lantern_lift;
uniform sampler2D fade : filter_linear, repeat_disable, hint_default_white;
// The part of the world it covers (px).
uniform vec2 from;
uniform vec2 size = vec2(1.0);

varying vec2 world;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 0.0, 1.0)).xy;
}

void fragment() {
	vec2 w = floor(world);
	COLOR.a *= stepped(texture(fade, (w + 0.5 - from) / size).r, 8.0, w);
}

void light() {
	LIGHT = soft_light_to(COLOR.rgb / lantern_lift, COLOR.rgb, LIGHT_COLOR.rgb, LIGHT_COLOR.a * LIGHT_ENERGY, FULL_LIGHT);
}
