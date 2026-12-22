// Telegraph / stun rim of an enemy: a copy of its sprite drawn on top of it (and of its glow
// overlay) that shows nothing but a coloured outline, so the drawn pose stays readable.
//
// Two bands: the sprite's own outline pixels, recoloured by `inner`, and a ring of `ring_px`
// texels just outside them. Frames are cells of a sheet: `cell` (texels) keeps every lookup
// inside the current frame, so a neighbouring frame never leaks in. Unshaded: neither the cave's
// ambient nor any light changes it. Parameters: `logic/telegraph_look.rs`.
shader_type canvas_item;
render_mode unshaded;

uniform vec2 cell = vec2(32.0, 32.0);
uniform vec4 rim_color : source_color = vec4(1.0, 0.25, 0.2, 1.0);
// The other stripe of a dashed rim.
uniform vec4 stripe_color : source_color = vec4(1.0, 1.0, 1.0, 1.0);
uniform float strength : hint_range(0.0, 1.0) = 0.0;
uniform float inner : hint_range(0.0, 1.0) = 0.6;
// Texels outside the outline: 1 or 2.
uniform float ring_px = 1.0;
// Stripe period in texels (0 = a solid rim) and its offset.
uniform float dash = 0.0;
uniform float march = 0.0;

#define SOLID(q) (all(greaterThanEqual(q, lo)) && all(lessThan(q, hi)) && texelFetch(TEXTURE, ivec2(q), 0).a > 0.5)

void fragment() {
	vec2 p = floor(UV / TEXTURE_PIXEL_SIZE);
	vec2 lo = floor((p + 0.5) / cell) * cell;
	vec2 hi = lo + cell;
	const vec2 X = vec2(1.0, 0.0);
	const vec2 Y = vec2(0.0, 1.0);
	bool l = SOLID(p - X);
	bool r = SOLID(p + X);
	bool u = SOLID(p - Y);
	bool d = SOLID(p + Y);
	float a = 0.0;
	if (SOLID(p)) {
		a = (l && r && u && d) ? 0.0 : inner;
	} else if (l || r || u || d) {
		a = 1.0;
	} else if (ring_px > 1.5) {
		bool near = SOLID(p - 2.0 * X) || SOLID(p + 2.0 * X) || SOLID(p - 2.0 * Y) || SOLID(p + 2.0 * Y);
		near = near || SOLID(p - X - Y) || SOLID(p + X - Y) || SOLID(p - X + Y) || SOLID(p + X + Y);
		a = near ? 1.0 : 0.0;
	}
	vec3 c = rim_color.rgb;
	if (dash > 0.5 && fract((p.x + p.y + march) / dash) >= 0.5) {
		c = stripe_color.rgb;
	}
	COLOR = vec4(c, a * strength);
}
