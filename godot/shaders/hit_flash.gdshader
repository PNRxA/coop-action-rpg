// Hit flash for enemies and characters: mixes the sprite towards `flash_color` by `flash`.
// One ShaderMaterial per flashing object; child parts use the parent's material.
shader_type canvas_item;

uniform vec4 flash_color : source_color = vec4(1.0, 1.0, 1.0, 1.0);
uniform float flash : hint_range(0.0, 1.0) = 0.0;

void fragment() {
	COLOR = vec4(mix(COLOR.rgb, flash_color.rgb, flash), COLOR.a);
}
