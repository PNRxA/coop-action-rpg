shader_type canvas_item;
render_mode unshaded;
// The picture of photo mode: the middle of the world's view, enlarged by a whole number, each colour
// toned by itself (`Grade::apply` and `sampled` in crates/client/src/logic/photo/mod.rs do the same).

const vec2 VIEW = vec2(640.0, 360.0);

uniform float zoom = 1.0;
uniform vec2 offset = vec2(0.0);
uniform float colour = 1.0;
uniform vec3 black = vec3(0.0);
uniform vec3 white = vec3(1.0);
uniform float gamma = 1.0;
uniform vec3 dark = vec3(0.0);
uniform vec3 light = vec3(1.0);
uniform float tint = 0.0;

void fragment() {
	vec2 px = floor(UV * VIEW);
	vec2 at = floor((px + 0.5 - VIEW * 0.5) / zoom + VIEW * 0.5 + offset);
	vec3 c = textureLod(TEXTURE, (at + 0.5) / VIEW, 0.0).rgb;
	float l = dot(c, vec3(0.299, 0.587, 0.114));
	vec3 v = pow(clamp(mix(vec3(l), c, colour), 0.0, 1.0), vec3(gamma));
	v = mix(black, white, v);
	v = mix(v, mix(dark, light, pow(l, gamma)), tint);
	COLOR = vec4(clamp(v, 0.0, 1.0), 1.0);
}
