// The light model of everything lit in the world (`hit_flash.gdshader`, `soft_light.gdshader`):
// lanterns brighten a sprite towards a ceiling instead of adding up past white.
//
// The pool's lights use the MIX blend (`nodes/lighting.rs`), so a pixel becomes
// `mix(so_far, LIGHT.rgb, LIGHT.a)` per light. `soft_light` returns the brightest this pixel may
// get under a full light and how far one light takes it there. Up to `KNEE` a single light gives
// exactly what an additive one would (caves keep their contrast); above it a shoulder keeps the
// steps of a painted ramp apart. However many lights overlap, the ceiling is never passed. The
// scaling is by the brightest channel, half of it per channel: lit moss stays green, and pale
// things still go paler (not just more orange) next to a warm lantern.

// Light energy (texture centre) that maps to the ceiling.
const float FULL_LIGHT = 2.2;
const float KNEE = 0.45;
// Input brightness that maps to 1.0 on the shoulder.
const float WHITE_IN = 2.7;

float soft_max(vec3 c) {
	return max(c.r, max(c.g, c.b));
}

float soft_shoulder(float x) {
	if (x <= KNEE) {
		return x;
	}
	const float span = 1.0 - KNEE;
	const float w = (WHITE_IN - KNEE) / span;
	float u = (x - KNEE) / span;
	return min(KNEE + span * u * (1.0 + u / (w * w)) / (1.0 + u), 1.0);
}

// `unlit`: the pixel under the ambient alone; `albedo`: what lights multiply; `tint`: the light's
// colour; `amount`: its energy here (falloff included). `most`: the light that maps to the ceiling (less: however many
// lights there are, it stays darker).
vec4 soft_light_to(vec3 unlit, vec3 albedo, vec3 tint, float amount, float most) {
	vec3 full = unlit + albedo * tint * most;
	float x0 = soft_max(unlit);
	float x1 = soft_max(full);
	float top = soft_shoulder(x1);
	if (top <= x0 + 0.001) {
		return vec4(0.0);
	}
	float share = min(amount / most, 1.0);
	float now = soft_shoulder(mix(x0, x1, share));
	vec3 pale = vec3(soft_shoulder(full.r), soft_shoulder(full.g), soft_shoulder(full.b));
	return vec4(mix(full * (top / x1), pale, 0.5), clamp((now - x0) / (top - x0), 0.0, 1.0));
}

vec4 soft_light(vec3 unlit, vec3 albedo, vec3 tint, float amount) {
	return soft_light_to(unlit, albedo, tint, amount, FULL_LIGHT);
}
