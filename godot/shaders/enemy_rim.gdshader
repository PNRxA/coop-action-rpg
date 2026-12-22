// Telegraph / stun rim of an enemy: a copy of its sprite drawn on top of it (and of its glow
// overlay) that shows nothing but a coloured outline, so the drawn pose stays readable.
//
// Bands: the sprite's own outline pixels, recoloured by `inner`, and a ring of `ring_px`
// texels just outside them (high contrast: and a dark `edge` around that). Frames are cells of a sheet: `cell` (texels) keeps every lookup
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
// Texels outside the outline, and a dark band outside those (together at most 4).
uniform float ring_px = 1.0;
uniform float edge = 0.0;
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
	vec3 c = rim_color.rgb;
	if (dash > 0.5 && fract((p.x + p.y + march) / dash) >= 0.5) {
		c = stripe_color.rgb;
	}
	float a = 0.0;
	if (SOLID(p)) {
		a = (SOLID(p - X) && SOLID(p + X) && SOLID(p - Y) && SOLID(p + Y)) ? 0.0 : inner;
	} else {
		// Steps to the nearest pixel of the sprite.
		int reach = int(ring_px + edge + 0.5);
		int near = 9;
		for (int y = -reach; y <= reach; y++) {
			int w = reach - abs(y);
			for (int x = -w; x <= w; x++) {
				int n = abs(x) + abs(y);
				if (n < near && SOLID(p + vec2(float(x), float(y)))) {
					near = n;
				}
			}
		}
		if (near <= reach) {
			a = 1.0;
			if (float(near) > ring_px + 0.5) {
				c = vec3(0.03, 0.01, 0.05);
			}
		}
	}
	COLOR = vec4(c, a * strength);
}
