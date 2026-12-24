// Mock-up (`--mood=`): slanted light from cracks above, in two flat tones, and dust that shows only
// where it drifts through a shaft.
shader_type canvas_item;
render_mode unshaded, blend_add;
#include "res://shaders/atmos.gdshaderinc"

uniform vec2 origin;
uniform float parallax = 0.8;
uniform float time = 0.0;
uniform vec3 tone = vec3(0.3);
uniform float amount = 1.0;
uniform float dust = 1.0;
uniform float slant = 0.34;
uniform float period = 230.0;

varying vec2 at;

void vertex() {
	at = VERTEX;
}

float shaft(vec2 q, float y) {
	float u = q.x + y * slant;
	float k = floor(u / period);
	float best = 0.0;
	// (Two in each stretch: a broad and a thin one.)
	for (int i = 0; i < 2; i++) {
		float s = k * 2.0 + float(i);
		if (hash1(s + 3.0) < 0.22) {
			continue;
		}
		float half_w = i == 0 ? 15.0 + 16.0 * hash1(s + 9.0) : 4.0 + 6.0 * hash1(s + 9.0);
		float mid = (k + 0.25 + 0.22 * hash1(s) + 0.36 * float(i)) * period;
		float d = abs(u - mid) / half_w;
		float reach = 190.0 + 170.0 * hash1(s + 5.0);
		float fall = 1.0 - clamp(y / reach, 0.0, 1.0);
		float breath = 0.82 + 0.18 * sin(time * (0.35 + 0.3 * hash1(s + 1.0)) + s * 2.1);
		float core = d < 0.55 ? 1.0 : (d < 1.0 ? 0.55 : 0.0);
		best = max(best, core * fall * breath);
	}
	return best;
}

void fragment() {
	vec2 s = floor(at);
	vec2 q = s + floor(origin * parallax);
	float b = shaft(q, s.y);
	float a = stepped(b, 6.0, q);
	// Dust: one mote in a cell, wandering.
	float motes = 0.0;
	if (dust > 0.0 && b > 0.08) {
		vec2 m = q + vec2(time * 3.0, -time * 1.6);
		vec2 c = floor(m / 13.0);
		vec2 p = vec2(hash2(c + 0.7), hash2(c + 5.3)) * 9.0 + 2.0;
		p += vec2(sin(time * 0.7 + c.x), cos(time * 0.5 + c.y)) * 1.6;
		if (hash2(c + 11.0) > 0.45 && all(equal(floor(m - c * 13.0), floor(p)))) {
			motes = 0.6 + 0.4 * sin(time * 1.3 + c.x * 3.0);
		}
	}
	COLOR = vec4(tone * (a * amount + motes * dust * (0.6 + b)), 1.0);
}
