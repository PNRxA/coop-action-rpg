// The open air behind the rock: drifting mist, mist banks and wind-torn streaks high up, slanted light
// with dust in it, heat from below, and the light that falls on a boss's arena; all in one pass. Where
// there is something to be seen (`light`, clearness), the air is clear.
shader_type canvas_item;
render_mode unshaded, blend_premul_alpha;
#include "res://shaders/atmosphere.gdshaderinc"

uniform vec2 origin;
uniform float time = 0.0;
uniform float dim = 1.0;
uniform float mist = 0.0;
uniform vec3 mist_tone = vec3(0.5);
uniform float banks = 0.0;
uniform float streaks = 0.0;
uniform float shafts = 0.0;
uniform vec3 shaft_tone = vec3(0.3);
uniform float dust = 1.0;
uniform float heat = 0.0;
uniform vec3 heat_tone = vec3(0.0);
// Strength, and the world's x under its middle.
uniform float spot = 0.0;
uniform float spot_x = 0.0;
uniform float fight = 0.0;
uniform vec3 spot_tone = vec3(0.0);
uniform sampler2D mist_tex : filter_linear, repeat_enable;
uniform sampler2D bank_tex : filter_linear, repeat_enable;
uniform sampler2D shaft_tex : filter_nearest, repeat_enable;
uniform sampler2D light : filter_linear, repeat_disable;
uniform vec2 light_origin;
uniform vec2 light_size;

varying vec2 at;

void vertex() {
	at = VERTEX;
}

void fragment() {
	vec2 s = floor(at);
	vec2 w = s + origin;
	float clear = texture(light, (w + 0.5 - light_origin) / light_size).a;
	float down = clamp(s.y / 360.0, 0.0, 1.0);
	// Low mist.
	vec2 u = (s + floor(origin * 0.6) + vec2(floor(time * 6.0), 0.0)) / vec2(512.0, 256.0);
	float n = texture(mist_tex, u).r * 0.65 + texture(mist_tex, u * 2.0 + vec2(time * 0.011, 0.3)).g * 0.35;
	float a = mist * smoothstep(0.34, 0.8, n) * mix(0.15, 1.0, down);
	// Banks and streaks: high up and further away.
	vec2 v = (s + floor(origin * 0.3)) / vec2(512.0, 256.0);
	// (While a boss fights, the middle is calm.)
	float high = (1.0 - 0.75 * smoothstep(0.3, 0.85, down)) * (1.0 - 0.75 * fight * smoothstep(0.16, 0.46, down));
	a = max(a, banks * high * smoothstep(0.38, 0.86, texture(bank_tex, v + vec2(time * 0.012, 0.0)).r));
	if (streaks > 0.0) {
		vec2 t = v * vec2(1.0, 1.3) + vec2(time * 0.075, 0.03 * sin(time * 0.4));
		a = max(a, streaks * high * smoothstep(0.55, 0.92, texture(bank_tex, t).g));
	}
	a = stepped(a * (1.0 - 0.85 * clear), 10.0, w);
	vec3 c = mist_tone * a;
	if (shafts > 0.0) {
		vec2 p = s + floor(origin * 0.85);
		float x = (p.x + s.y * 0.34) / 512.0;
		// (Row 0: how bright a shaft is across; row 1: its place in the slow breathing.)
		float phase = texture(shaft_tex, vec2(x, 0.75)).r;
		float b = texture(shaft_tex, vec2(x, 0.25)).r * (1.0 - clamp(s.y / 330.0, 0.0, 1.0));
		b *= 0.85 + 0.15 * sin(time * 0.4 + phase * 6.283);
		float lit = stepped(b * (1.0 - 0.75 * clear), 7.0, p) * shafts;
		if (dust > 0.0 && b > 0.08) {
			// One mote in a cell, wandering.
			vec2 m = p + vec2(time * 3.0, -time * 1.6);
			vec2 cell = floor(m / 13.0);
			vec2 h = fract(sin(vec2(dot(cell, vec2(12.9, 78.2)), dot(cell, vec2(39.3, 11.1)))) * 43758.5);
			if (h.x > 0.4 && all(equal(floor(m - cell * 13.0), floor(h.yx * 11.0) + 1.0))) {
				lit += dust * shafts * (0.6 + b);
			}
		}
		c += shaft_tone * lit;
	}
	if (spot > 0.0) {
		float wide = 46.0 + s.y * 0.42;
		float d = abs(w.x - spot_x - (s.y - 180.0) * 0.12) / wide;
		float b = (d < 0.62 ? 1.0 : (d < 1.0 ? 0.5 : 0.0)) * (1.0 - 0.6 * down);
		c += spot_tone * spot * stepped(b * (1.0 - 0.65 * clear), 8.0, w);
	}
	if (heat > 0.0) {
		float up = clamp((s.y - 90.0) / 270.0, 0.0, 1.0) * (0.86 + 0.14 * sin(time * 0.7 + w.x * 0.013));
		c += heat_tone * heat * stepped(up * up * (1.0 - 0.75 * clear), 9.0, w);
	}
	COLOR = vec4(c * dim, a);
}
