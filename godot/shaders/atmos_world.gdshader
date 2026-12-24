// Mock-up (`--mood=`): the world behind the characters, once more: a colour mood for the region, and
// cold shade everywhere the zone's lights don't reach. Drawn below players, foes, shots and loot, so
// those keep their own colours and stand out from it.
shader_type canvas_item;
render_mode unshaded;
#include "res://shaders/atmos.gdshaderinc"

const int MAX_LIGHTS = 24;
uniform sampler2D screen : hint_screen_texture, filter_nearest, repeat_disable;
uniform vec2 origin;
uniform int n_lights = 0;
// xy place (world px), z reach, w strength.
uniform vec4 lights[MAX_LIGHTS];
uniform vec4 tints[MAX_LIGHTS];
uniform float shade = 0.0;
uniform vec3 cold = vec3(0.35, 0.4, 0.62);
// One texel per cell: 1 = stays out of the shade (hazards, chests, levers, the edge one walks on).
uniform sampler2D kept : filter_linear, repeat_disable, hint_default_black;
uniform vec2 cells = vec2(1.0);
uniform float warmth = 0.0;
uniform float grade = 0.0;
uniform vec3 low = vec3(1.0);
uniform vec3 high = vec3(1.0);
uniform float sat = 1.0;

varying vec2 at;

void vertex() {
	at = VERTEX;
}

void fragment() {
	vec3 c = texture(screen, SCREEN_UV).rgb;
	vec2 w = floor(at) + origin;
	float l = dot(c, vec3(0.299, 0.587, 0.114));
	vec3 g = mix(vec3(l), c, sat) * mix(low, high, smoothstep(0.04, 0.55, l));
	c = mix(c, g, grade);
	float sum = 0.0;
	vec3 tone = vec3(0.0);
	for (int i = 0; i < n_lights; i++) {
		vec2 d = (w + 0.5 - lights[i].xy) / lights[i].z;
		float k = max(1.0 - dot(d, d), 0.0);
		k = k * k * lights[i].w;
		sum += k;
		tone += tints[i].rgb * k;
	}
	float lit = stepped(1.0 - exp(-1.9 * sum), 7.0, w);
	tone = sum > 0.001 ? tone / sum : vec3(1.0);
	vec3 dark = c * mix(vec3(1.0), cold, shade * (1.0 - texture(kept, (w + 0.5) / (16.0 * cells)).r));
	vec3 bright = c * mix(vec3(1.0), 0.45 + 0.75 * tone, warmth) + tone * 0.045 * warmth * lit;
	COLOR = vec4(mix(dark, bright, lit), 1.0);
}
