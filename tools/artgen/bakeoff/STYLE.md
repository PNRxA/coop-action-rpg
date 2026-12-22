# Bake-off style guide

One look for all seven groups. The kit is `kit.py`; read it before drawing.

1. **Silhouette first.** The shape must read filled solid black at 1x. Big shape, then a medium one, then small accents. Exaggerate the one feature that names the thing. Avoid perfect ellipses, ruler boxes and parallel tangents: build outlines from `blob()` splines or hand-placed pixels.
2. **Light** comes from above and a little from the front (`kit.LIGHT`; sprites face right, so upper right). Tops are light, undersides and the back are dark. Far limbs sit in shadow (`bias` negative, 2-3 darkest tones) so near and far limbs separate without outlines doing the work.
3. **Ramps.** Only colours from `kit.py` ramps (plus a few documented extras). 3-4 tones per material, 5 on the boss. Shadows go to indigo, lights to lantern yellow. At most ~5 materials per sprite: one dominant (60 %), one secondary, one accent.
4. **Accent = lantern warm (EMBER / GOLD) or crystal TEAL.** Save the hottest colours for eyes, cores and the thing the player must look at. The emissive overlay picks pixels with r>=220, g>=120, b<=170, r-b>=90, or g>=200, b>=200, r<=170: only things that should glow in the dark may match it.
5. **Clusters.** No single stray pixels except deliberate glints (eye, metal). No pillow shading, no 1 px bands hugging the outline all the way round, no dither on sprites. Jaggies: runs of an edge change length gradually.
6. **Outline**: 1 px `INK` outside. Inside a sprite separate parts with the ramp's darkest tone, not black, wherever the parts are the same thing.
7. **Animation** within the existing frame counts: anticipation (squash, lean away), a fast stretched contact, follow-through, settle. Secondary parts (cloth, hair, moss, antennae) lag one frame. Shift mass, not only limbs. Feet do not slide or leave the ground anchor.
8. **Death** is a staged event (buckle, break into readable chunks, settle), never a noise dissolve.
9. **Readable at 1x** on both a dark violet (#2b2239) and a mid grey-blue (#3a4050) background.
10. Original designs only. Keep each subject recognisably the same creature, item or person as the current one, so the comparison is about drawing, not about redesign.
