// The world behind the characters once more: the region's colours, cool shade where no lamp reaches,
// and mist lying on the floors. Below players, foes, shots and loot, which keep their own colours; the
// air round them is clear and a little darker, so that they stand out.
shader_type canvas_item;
render_mode unshaded;
#include "res://shaders/atmosphere.gdshaderinc"

uniform sampler2D screen : hint_screen_texture, filter_nearest, repeat_disable;
uniform vec2 origin;
// The view's upper left corner in the world.
uniform vec2 corner;
// The same clock for the mist: weather makes it run faster, or the other way.
uniform float drift = 0.0;
uniform float dim = 1.0;
uniform float shade = 0.0;
uniform vec3 cold = vec3(0.4, 0.45, 0.65);
uniform float grade = 0.0;
uniform vec3 low = vec3(1.0);
uniform vec3 high = vec3(1.0);
uniform float sat = 1.0;
// How dark it is away from the open, and towards the edges of the view; how much lit things glow.
uniform float depth = 0.0;
uniform float edges = 0.0;
uniform float glow = 0.0;
// Warmth from below on what faces it.
uniform float heat = 0.0;
uniform vec3 heat_tone = vec3(0.0);
// How much darker it is right behind what must be seen.
uniform float hush = 0.145;
uniform float ground = 0.0;
// How far that mist goes round it.
uniform float part = 0.8;
// How much sooner it is all clear, and as dark as it gets there.
uniform float sooner = 1.0;
uniform vec3 mist_tone = vec3(0.5);
uniform sampler2D mist_tex : filter_linear, repeat_enable;
uniform sampler2D light : filter_linear, repeat_disable;
uniform vec2 light_origin;
uniform vec2 light_size;
// One texel per cell: how thick mist lies, how far the cell stays out of mist and shade.
uniform sampler2D cells : filter_linear, repeat_disable, hint_default_black;
uniform vec2 zone_size = vec2(1.0);

varying vec2 at;

void vertex() {
	at = VERTEX;
}

void fragment() {
	vec3 c = texture(screen, SCREEN_UV).rgb;
	vec2 w = floor(at) + origin;
	vec3 cell = texture(cells, (w + 0.5) / zone_size).rgb;
	float l = dot(c, vec3(0.299, 0.587, 0.114));
	c = mix(c, mix(vec3(l), c, sat) * mix(low, high, smoothstep(0.04, 0.55, l)), grade * (1.0 - 0.6 * cell.g));
	vec4 map = texture(light, (w + 0.5 - light_origin) / light_size);
	float full = max(map.r, max(map.g, map.b));
	float lit = stepped(full, 7.0, w);
	vec3 tone = full > 0.002 ? map.rgb / full : vec3(1.0);
	// (Less shade round what must be seen: the dark ones among the foes stand out by a lighter ground.)
	vec3 dark = c * mix(vec3(1.0), cold, shade * (1.0 - max(cell.g, 0.9 * map.a)));
	c = mix(dark, c * mix(vec3(1.0), tone, 0.35 * shade), lit);
	if (heat > 0.0) {
		float up = smoothstep(0.35, 1.0, (w.y - corner.y) / 360.0) * (1.0 - 0.7 * map.a) * (1.0 - cell.g);
		c = c * (1.0 + heat * up * (heat_tone * 1.6 - 0.12));
	}
	// Away from any light: the inside of the rock, ceilings, corners, the rim of the view.
	float must = max(cell.g, map.a);
	vec2 far = abs(w - corner - vec2(320.0, 180.0)) / vec2(320.0, 180.0);
	float rim = clamp(dot(far * far, vec2(0.62, 0.5)) - 0.22, 0.0, 1.0);
	float away = 1.0 - (1.0 - depth * cell.b) * (1.0 - edges * rim);
	float deep = 1.0 - stepped(away * (1.0 - 0.85 * lit) * (1.0 - must), 14.0, w);
	// (The rims and joints of the rock less than its faces: the shape of the room and the pattern stay.)
	c *= mix(deep, sqrt(deep), smoothstep(0.03, 0.14, l));
	// In lamplight: things glow with it. (Not right behind who is to be seen.)
	c = c * (1.0 + glow * tone * lit * lit * (1.0 - map.a)) + tone * tone * (0.085 * glow * lit * lit * (1.0 - map.a));
	// (Not on what is kept: thorns stand in this pass themselves, and are to be seen.)
	float seen = min(map.a * sooner, 1.0);
	c *= 1.0 - hush * stepped(map.a * map.a, 8.0, w) * (1.0 - cell.g);
	c *= 1.0 + 0.06 * cell.g;
	if (ground > 0.0) {
		vec2 u = (w + vec2(floor(drift * 9.0), 0.0)) / vec2(256.0, 96.0);
		float n = texture(mist_tex, u).g * 0.6 + texture(mist_tex, u * 0.5 + vec2(drift * 0.013, 0.0)).r * 0.4;
		// (The ragged top: the mist reaches higher where it is thick.)
		float lies = texture(cells, (w + vec2((texture(mist_tex, u * 1.7).r - 0.5) * 22.0, 0.5 + (n - 0.5) * 16.0)) / zone_size).r;
		// (Not on the face of the rock beside it.)
		lies = min(lies, 4.0 * cell.r);
		float a = lies * (0.3 + 0.9 * n) * (1.0 - smoothstep(0.35, 0.7, cell.g)) * (1.0 - part * seen);
		c = mix(c, (mist_tone + 0.14 * map.rgb) * dim, ground * stepped(a, 4.0, w));
	}
	// (Over a secret wall: as solid as that is drawn.)
	COLOR = vec4(c, COLOR.a);
}
