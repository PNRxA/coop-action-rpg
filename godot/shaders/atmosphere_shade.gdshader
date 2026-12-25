// The Reduced setting's pass behind the characters: the same shade between the lamps and the region's
// tint, laid over the picture by multiplying. It never reads the picture back, which is what costs most
// of the full pass on a weak machine.
shader_type canvas_item;
render_mode unshaded, blend_mul;
#include "res://shaders/atmosphere.gdshaderinc"

uniform vec2 origin;
// The view's upper left corner in the world.
uniform vec2 corner;
uniform float shade = 0.0;
uniform vec3 cold = vec3(0.4, 0.45, 0.65);
uniform float grade = 0.0;
uniform vec3 low = vec3(1.0);
uniform vec3 high = vec3(1.0);
uniform float depth = 0.0;
uniform float edges = 0.0;
uniform float hush = 0.145;
uniform sampler2D light : filter_linear, repeat_disable;
uniform vec2 light_origin;
uniform vec2 light_size;
uniform sampler2D cells : filter_linear, repeat_disable, hint_default_black;
uniform vec2 zone_size = vec2(1.0);

varying vec2 at;

void vertex() {
	at = VERTEX;
}

void fragment() {
	vec2 w = floor(at) + origin;
	vec4 map = texture(light, (w + 0.5 - light_origin) / light_size);
	vec3 cell = texture(cells, (w + 0.5) / zone_size).rgb;
	float keep = cell.g;
	float lit = stepped(max(map.r, max(map.g, map.b)), 7.0, w);
	// (Without the picture: dark tones where it is dark, light ones where it is lit.)
	vec3 c = mix(vec3(1.0), min(mix(low, high, lit), vec3(1.0)), grade * (1.0 - keep));
	c *= mix(mix(vec3(1.0), cold, shade * (1.0 - max(keep, 0.9 * map.a))), vec3(1.0), lit);
	vec2 far = abs(w - corner - vec2(320.0, 180.0)) / vec2(320.0, 180.0);
	float rim = clamp(dot(far * far, vec2(0.62, 0.5)) - 0.22, 0.0, 1.0);
	float away = 1.0 - (1.0 - depth * cell.b) * (1.0 - edges * rim);
	c *= 1.0 - stepped(away * (1.0 - 0.85 * lit) * (1.0 - max(keep, map.a)), 14.0, w);
	c *= 1.0 - hush * map.a * map.a * (1.0 - keep);
	// (Over a secret wall: as solid as that is drawn.)
	COLOR = vec4(mix(vec3(1.0), c, COLOR.a), 1.0);
}
