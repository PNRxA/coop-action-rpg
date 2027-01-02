// The dark of the Dead Mile (docs/LAMP_CART.md): over everything, but where somebody can stand. Its edge is exactly where the zone's
// rule has it (`coop_sim::haul::lights`), in three steps of an ordered 4x4 pattern on whole pixels.
shader_type canvas_item;
render_mode unshaded;

const int MOST = 24;
// x, y, how far it reaches.
uniform vec3 lights[MOST];
uniform int count = 0;
// The same for what can just be made out in the dark.
uniform vec3 sights[MOST];
uniform int seen = 0;
// Stretches of road where it never is dark (x from, x to).
uniform vec2 homes[2];
uniform float power : hint_range(0.0, 1.0) = 0.0;
// How much the edge breathes (px).
uniform float breath = 0.0;
uniform vec3 tone = vec3(0.027, 0.018, 0.055);

varying vec2 world;

const float BAYER[16] = { 0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0 };

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 0.0, 1.0)).xy;
}

void fragment() {
	vec2 p = floor(world) + 0.5;
	float far = 1000.0;
	for (int i = 0; i < count; i++) {
		far = min(far, distance(p, lights[i].xy) - lights[i].z);
	}
	for (int i = 0; i < 2; i++) {
		if (homes[i].y > homes[i].x) {
			far = min(far, max(homes[i].x - p.x, p.x - homes[i].y));
		}
	}
	float wave = sin(p.x * 0.031 + breath * 1.7) + sin(p.y * 0.043 - breath * 1.1);
	float k = clamp((far + 6.0 + wave * 3.0) / 42.0, 0.0, 1.0) * 3.0;
	ivec2 c = ivec2(mod(p, 4.0));
	float step_k = floor(k + (BAYER[c.y * 4 + c.x] + 0.5) / 16.0) / 3.0;
	float dim = 1.0;
	for (int i = 0; i < seen; i++) {
		dim = min(dim, clamp((distance(p, sights[i].xy) - sights[i].z * 0.5) / (sights[i].z * 0.5), 0.0, 1.0));
	}
	dim = floor(dim * 3.0 + (BAYER[c.y * 4 + c.x] + 0.5) / 16.0) / 3.0;
	COLOR = vec4(tone, clamp(step_k, 0.0, 1.0) * mix(0.62, 0.93, clamp(dim, 0.0, 1.0)) * power);
}
