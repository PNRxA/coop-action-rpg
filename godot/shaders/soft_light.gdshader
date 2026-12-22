// Default look of lit world art (tiles, props, furniture): the plain texture, with lights that
// brighten towards a ceiling instead of clipping (see `soft_light.gdshaderinc`).
shader_type canvas_item;

#include "res://shaders/soft_light.gdshaderinc"

global uniform vec3 lantern_lift;

void light() {
	LIGHT = soft_light(COLOR.rgb / lantern_lift, COLOR.rgb, LIGHT_COLOR.rgb, LIGHT_COLOR.a * LIGHT_ENERGY);
}
