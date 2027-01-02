// A glow map (tools/artgen/glow.py) keeps only what is lit of each frame. It is drawn on the whole cell all the same,
// so that its corners snap and its pixels fall exactly as the body's do, however it is scaled, turned or tilted:
// what lies round the piece in the file belongs to other frames and is left out here.
shader_type canvas_item;
render_mode unshaded;

// The piece in the file: x, y, width, height (px).
instance uniform vec4 piece = vec4(0.0);

void fragment() {
	vec2 at = UV / TEXTURE_PIXEL_SIZE - piece.xy;
	if (any(lessThan(at, vec2(0.0))) || any(greaterThanEqual(at, piece.zw))) {
		COLOR.a = 0.0;
	}
}
