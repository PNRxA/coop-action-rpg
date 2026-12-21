// Full-screen low-health vignette (driven by the combat HUD).
shader_type canvas_item;

uniform float intensity = 0.0;
uniform vec4 tint : source_color = vec4(0.55, 0.0, 0.05, 1.0);

void fragment() {
	vec2 uv = UV - vec2(0.5);
	float d = length(uv * vec2(1.4, 1.0));
	float a = smoothstep(0.42, 0.95, d) * intensity;
	COLOR = vec4(tint.rgb, a);
}
