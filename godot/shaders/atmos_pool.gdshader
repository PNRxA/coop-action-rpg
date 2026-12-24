// Mock-up (`--mood=`): a puddle on the floor that mirrors what stands above it, row by row.
shader_type canvas_item;
render_mode unshaded;
#include "res://shaders/atmos.gdshaderinc"

uniform sampler2D screen : hint_screen_texture, filter_nearest, repeat_disable;
uniform vec2 extent = vec2(48.0, 7.0);
uniform vec3 tone = vec3(0.12, 0.2, 0.28);
uniform vec3 shine = vec3(0.5, 0.6, 0.7);
uniform float time = 0.0;

varying vec2 at;

void vertex() {
	at = VERTEX;
}

void fragment() {
	vec2 p = floor(at);
	// A lens: flat on top, rounded off below.
	float x = abs((p.x + 0.5) / extent.x * 2.0 - 1.0);
	float deep = extent.y * sqrt(max(1.0 - x * x * x, 0.0));
	if (p.y >= floor(deep + 0.5)) {
		discard;
	}
	float wave = floor(1.4 * sin(p.y * 1.9 + time * 1.7) + 0.5);
	vec2 up = vec2(wave, -(p.y * 3.0 + 3.0));
	// (Two screen lines apart at the most: it stays a picture and not a pattern.)
	vec3 m = texture(screen, SCREEN_UV + up * SCREEN_PIXEL_SIZE).rgb;
	vec3 c = mix(tone, m, 0.62) + tone * 0.35;
	if (p.y < 1.0) {
		float k = vnoise(vec2(p.x * 0.18 + time * 0.6, time * 0.3));
		c = mix(c, shine, k > 0.52 ? 0.75 : 0.25);
	}
	COLOR = vec4(c, 1.0);
}
