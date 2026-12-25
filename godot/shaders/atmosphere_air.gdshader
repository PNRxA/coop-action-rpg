// The open air behind the rock: drifting mist and slanted light with dust in it, in one pass. Where
// there is something to be seen (`light`, clearness), the air is clear.
shader_type canvas_item;
render_mode unshaded, blend_premul_alpha;
#include "res://shaders/atmosphere.gdshaderinc"

uniform vec2 origin;
uniform float time = 0.0;
uniform float dim = 1.0;
uniform float mist = 0.0;
uniform vec3 mist_tone = vec3(0.5);
uniform float shafts = 0.0;
uniform vec3 shaft_tone = vec3(0.3);
uniform float dust = 1.0;
uniform sampler2D mist_tex : filter_linear, repeat_enable;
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
	vec2 q = s + floor(origin * 0.6);
	vec2 u = (q + vec2(floor(time * 6.0), 0.0)) / vec2(512.0, 256.0);
	float n = texture(mist_tex, u).r * 0.65 + texture(mist_tex, u * 2.0 + vec2(time * 0.011, 0.3)).g * 0.35;
	float a = smoothstep(0.34, 0.8, n) * mix(0.15, 1.0, clamp(s.y / 360.0, 0.0, 1.0));
	a = mist * stepped(a * (1.0 - 0.8 * clear), 4.0, w);
	vec3 c = mist_tone * a;
	if (shafts > 0.0) {
		vec2 p = s + floor(origin * 0.85);
		float x = (p.x + s.y * 0.34) / 512.0;
		// (Row 0: how bright a shaft is across; row 1: its place in the slow breathing.)
		float phase = texture(shaft_tex, vec2(x, 0.75)).r;
		float b = texture(shaft_tex, vec2(x, 0.25)).r * (1.0 - clamp(s.y / 330.0, 0.0, 1.0));
		b *= 0.85 + 0.15 * sin(time * 0.4 + phase * 6.283);
		float lit = stepped(b * (1.0 - 0.7 * clear), 6.0, p) * shafts;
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
	COLOR = vec4(c * dim, a);
}
