// What the shaders of the air share (docs/ATMOSPHERE.md). Everything is worked out per world pixel and
// cut into a few flat steps with a thin dithered edge, like the light textures, so nothing looks like a
// blur over pixel art.

float bayer(vec2 p) {
	const float m[16] = {0.03, 0.53, 0.16, 0.66, 0.78, 0.28, 0.91, 0.41, 0.22, 0.72, 0.09, 0.59, 0.97, 0.47, 0.84, 0.34};
	ivec2 q = ivec2(mod(p, 4.0));
	return m[q.y * 4 + q.x];
}

// `v` in `n` flat steps; only near an edge do two tones mix.
float stepped(float v, float n, vec2 p) {
	float x = clamp(v, 0.0, 1.0) * n;
	return min((floor(x) + step(0.4 + 0.2 * bayer(p), fract(x))) / n, 1.0);
}
