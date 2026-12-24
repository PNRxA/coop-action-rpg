// The far scenery through the air of the region: paler towards the ground, in flat steps.
shader_type canvas_item;
render_mode unshaded;
#include "res://shaders/atmosphere.gdshaderinc"

uniform vec3 tone = vec3(0.5);
uniform float amount = 0.0;

// (What the backdrop is tinted and dimmed with has to reach the air before it as well.)
varying vec3 tint;

void vertex() {
	tint = COLOR.rgb;
}

void fragment() {
	vec2 p = floor(UV / TEXTURE_PIXEL_SIZE);
	float y = p.y * TEXTURE_PIXEL_SIZE.y;
	COLOR.rgb = mix(COLOR.rgb, tone * dot(COLOR.rgb, vec3(0.6)) + tone * tint * 0.6, amount * stepped(0.35 + 0.65 * y, 8.0, p));
}
