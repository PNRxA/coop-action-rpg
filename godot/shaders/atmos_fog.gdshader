// Mock-up (`--mood=`): one layer of drifting fog: a few flat tones with a ragged edge. With `ground` it
// lies on the floors and in the pits of the zone (`floors`: one texel per cell).
shader_type canvas_item;
render_mode unshaded;
#include "res://shaders/atmos.gdshaderinc"

const int MAX_LIGHTS = 24;
uniform vec2 origin;
uniform float parallax = 1.0;
uniform float time = 0.0;
uniform float drift = 6.0;
uniform vec2 size = vec2(120.0, 26.0);
uniform vec3 tone = vec3(0.6);
uniform float amount = 0.5;
// The part of it that is there without any swirl (distance haze).
uniform float even = 0.0;
// Over the view's height: strength at the top and at the bottom.
uniform vec2 rise = vec2(1.0, 1.0);
uniform float levels = 4.0;
uniform float ground = 0.0;
uniform sampler2D floors : filter_linear, repeat_disable;
// (Not over what must be read: the same map as in atmos_world.)
uniform sampler2D kept : filter_linear, repeat_disable, hint_default_black;
uniform vec2 cells = vec2(1.0);
// What lamps add to it.
uniform float glow = 0.0;
uniform int n_lights = 0;
uniform vec4 lights[MAX_LIGHTS];
uniform vec4 tints[MAX_LIGHTS];

varying vec2 at;

void vertex() {
	at = VERTEX;
}

void fragment() {
	vec2 s = floor(at);
	vec2 w = s + origin;
	vec2 q = s + floor(origin * parallax);
	vec2 u = (q + vec2(floor(time * drift), 0.0)) / size;
	float n = vnoise(u + vec2(0.0, time * 0.05)) * 0.62
			+ vnoise(u * 2.3 + vec2(time * 0.09, 7.0)) * 0.38;
	float a = mix(smoothstep(0.34, 0.8, n), 1.0, even);
	a *= mix(rise.x, rise.y, clamp(s.y / 360.0, 0.0, 1.0));
	if (ground > 0.5) {
		// (The ragged top: the fog reaches higher where the noise is thick.)
		vec2 cell = (w + vec2(0.5, 0.5 + (n - 0.5) * 14.0)) / (16.0 * cells);
		a = texture(floors, cell).r * (0.35 + 0.9 * n);
		a *= 1.0 - 0.9 * smoothstep(0.35, 0.7, texture(kept, (w + 0.5) / (16.0 * cells)).r);
	}
	a = stepped(a, levels, w);
	vec3 c = tone;
	if (glow > 0.0) {
		vec3 sum = vec3(0.0);
		for (int i = 0; i < n_lights; i++) {
			vec2 d = (w + 0.5 - lights[i].xy) / (lights[i].z * 0.8);
			float k = max(1.0 - dot(d, d), 0.0);
			sum += tints[i].rgb * k * k * lights[i].w;
		}
		c += glow * floor(min(sum, vec3(1.0)) * 6.0 + bayer(w)) / 6.0;
	}
	COLOR = vec4(c, a * amount);
}
