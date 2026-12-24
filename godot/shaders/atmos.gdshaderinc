// Mock-up of a richer atmosphere (`--mood=`): what its shaders share. Everything is worked out per
// world pixel (never per screen pixel) and cut into a few flat steps with a thin dithered edge, like the
// light textures, so nothing looks like a smooth blur over the pixel art.

float bayer(vec2 p) {
	ivec2 q = ivec2(mod(p, 4.0));
	int m[16] = {0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5};
	return (float(m[q.y * 4 + q.x]) + 0.5) / 16.0;
}

// `v` in `n` flat steps; only near an edge do the two tones mix.
float stepped(float v, float n, vec2 p) {
	float x = clamp(v, 0.0, 1.0) * n;
	return min((floor(x) + step(0.4 + 0.2 * bayer(p), fract(x))) / n, 1.0);
}

float hash1(float n) {
	return fract(sin(n * 127.1) * 43758.5453);
}

float hash2(vec2 p) {
	p = fract(p * vec2(0.1031, 0.1030));
	p += dot(p, p.yx + 33.33);
	return fract((p.x + p.y) * p.x * 7.13 + p.y);
}

float vnoise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash2(i), hash2(i + vec2(1.0, 0.0)), f.x),
			mix(hash2(i + vec2(0.0, 1.0)), hash2(i + vec2(1.0, 1.0)), f.x), f.y);
}
