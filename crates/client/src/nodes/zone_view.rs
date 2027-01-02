//! Visual + collision build of a zone: Godot `TileSet`s built in code from the biome tile JSON,
//! `TileMapLayer`s for terrain / one-way platforms / decorations, and a 3-layer parallax backdrop.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use godot::classes::tile_set::{CellNeighbor, TerrainMode};
use godot::classes::{
    FileAccess, Node2D, Sprite2D, TileMapLayer, TileSet, TileSetAtlasSource,
    canvas_item::TextureRepeat,
};
use godot::prelude::*;

use super::layers;
use super::sheet_sprite::texture;
use crate::logic::autotile::{NEIGHBOURS, RunPiece, TileCatalog, cell_hash, neighbour_mask};
use crate::logic::detail::{DetailInput, DetailPlan, plan};
use crate::logic::zone::{Biome, Cell, ObjKind, ZoneDef};

/// Draw order inside the world.
pub mod z {
    pub const BACKDROP_FAR: i32 = -40;
    pub const BACKDROP_MID: i32 = -35;
    /// Back rock face behind open air (interior-detail pass).
    pub const BACKWALL: i32 = -30;
    /// The piece of wall a door stands in (`door_surround.png`): scenery, behind the terrain.
    pub const DOOR_SURROUND: i32 = -20;
    pub const DECOR: i32 = -5;
    pub const TERRAIN: i32 = -2;
    /// Shading and buried features over the rock (no collision).
    pub const TERRAIN_DETAIL: i32 = -2;
    pub const PROPS: i32 = -1;
    /// Small floor accents in front of characters.
    pub const FOREGROUND: i32 = 12;
    pub const BACKDROP_NEAR: i32 = 30;
}

pub struct BiomeTiles {
    pub catalog: Rc<TileCatalog>,
    pub tileset: Gd<TileSet>,
    pub source_id: i32,
}

thread_local! {
    static BIOMES: RefCell<HashMap<Biome, Rc<BiomeTiles>>> = RefCell::new(HashMap::new());
}

/// Drops the cached tilesets (call at exit).
pub fn release() {
    BIOMES.with(|m| m.borrow_mut().clear());
}

/// Rock drawn outside the map (tiles), enough to fill a 640x360 view around any zone.
const MARGIN_X: i32 = 24;
const MARGIN_Y: i32 = 14;
/// Rock outside the map this many cells deep collides (nothing gets further out without
/// leaving through an exit first); the rest of the margin is drawn by a layer without
/// collision. Most of a zone's terrain cells are margin: building their collision shapes was
/// most of a zone change's engine time.
const MARGIN_SOLID: i32 = 2;

fn tiles_json_path(biome: Biome) -> String {
    format!("res://assets/tiles/{}_tiles.json", biome.id())
}

/// Tile catalogue + TileSet for a biome, built once and cached.
pub fn biome_tiles(biome: Biome) -> Option<Rc<BiomeTiles>> {
    if let Some(b) = BIOMES.with(|m| m.borrow().get(&biome).cloned()) {
        return Some(b);
    }
    let path = tiles_json_path(biome);
    if !FileAccess::file_exists(&path) {
        godot_error!("tileset manifest {path} missing");
        return None;
    }
    let text = FileAccess::get_file_as_string(&path).to_string();
    let catalog = match TileCatalog::from_json(&text) {
        Ok(c) => Rc::new(c),
        Err(e) => {
            godot_error!("{path}: {e}");
            return None;
        }
    };
    let (tileset, source_id) = build_tileset(&catalog)?;
    let b = Rc::new(BiomeTiles {
        catalog,
        tileset,
        source_id,
    });
    BIOMES.with(|m| m.borrow_mut().insert(biome, b.clone()));
    Some(b)
}

fn neighbor_for_bit(bit: u8) -> CellNeighbor {
    use crate::logic::autotile as a;
    match bit {
        a::N => CellNeighbor::TOP_SIDE,
        a::NE => CellNeighbor::TOP_RIGHT_CORNER,
        a::E => CellNeighbor::RIGHT_SIDE,
        a::SE => CellNeighbor::BOTTOM_RIGHT_CORNER,
        a::S => CellNeighbor::BOTTOM_SIDE,
        a::SW => CellNeighbor::BOTTOM_LEFT_CORNER,
        a::W => CellNeighbor::LEFT_SIDE,
        _ => CellNeighbor::TOP_LEFT_CORNER,
    }
}

fn rect_poly(x: f32, y: f32, w: f32, h: f32) -> PackedVector2Array {
    // Tile-data polygons are relative to the tile centre.
    let (x, y) = (x - 8.0, y - 8.0);
    [
        Vector2::new(x, y),
        Vector2::new(x + w, y),
        Vector2::new(x + w, y + h),
        Vector2::new(x, y + h),
    ]
    .into_iter()
    .collect()
}

/// Builds a `TileSet` with one atlas source: terrain tiles get full collision + terrain peering
/// bits (terrain set 0, "Match Corners and Sides", so the editor's terrain painter also works)
/// and centre-variant probabilities; one-way pieces get a one-way collision strip; decorations
/// get no collision.
fn build_tileset(cat: &TileCatalog) -> Option<(Gd<TileSet>, i32)> {
    let tex = texture(&cat.texture)?;
    let [tw, th] = cat.tile_size;
    let mut ts = TileSet::new_gd();
    ts.set_tile_size(Vector2i::new(tw as i32, th as i32));
    ts.add_physics_layer();
    ts.set_physics_layer_collision_layer(0, layers::WORLD);
    ts.set_physics_layer_collision_mask(0, 0);
    ts.add_terrain_set();
    ts.set_terrain_set_mode(0, TerrainMode::CORNERS_AND_SIDES);
    ts.add_terrain(0);
    ts.set_terrain_name(0, 0, &cat.biome_name);

    let mut src = TileSetAtlasSource::new_gd();
    src.set_texture(&tex);
    src.set_texture_region_size(Vector2i::new(tw as i32, th as i32));
    let source_id = ts.add_source(&src);

    let mut created = std::collections::HashSet::new();
    let mut create = |src: &mut Gd<TileSetAtlasSource>, a: [i32; 2]| {
        if created.insert(a) {
            src.create_tile(Vector2i::new(a[0], a[1]));
        }
        src.get_tile_data(Vector2i::new(a[0], a[1]), 0)
    };
    let (fw, fh) = (tw as f32, th as f32);
    for t in &cat.terrain {
        let Some(mut td) = create(&mut src, t.atlas) else {
            continue;
        };
        td.add_collision_polygon(0);
        td.set_collision_polygon_points(0, 0, &rect_poly(0.0, 0.0, fw, fh));
        td.set_terrain_set(0);
        td.set_terrain(0);
        for (bit, _, _) in NEIGHBOURS {
            if t.mask & bit != 0 {
                td.set_terrain_peering_bit(neighbor_for_bit(bit), 0);
            }
        }
        td.set_probability(t.weight as f32);
    }
    let [rx, ry, rw, rh] = cat.oneway_rect;
    for a in cat.oneway {
        let Some(mut td) = create(&mut src, a) else {
            continue;
        };
        td.add_collision_polygon(0);
        td.set_collision_polygon_points(0, 0, &rect_poly(rx, ry, rw, rh));
        td.set_collision_polygon_one_way(0, 0, true);
    }
    for d in cat.decorations.values() {
        create(&mut src, d.atlas);
    }
    for d in &cat.details {
        create(&mut src, d.atlas);
    }
    Some((ts, source_id))
}

fn tile_layer(bt: &BiomeTiles, name: &str, z_index: i32, collision: bool) -> Gd<TileMapLayer> {
    let mut l = TileMapLayer::new_alloc();
    l.set_name(name);
    l.set_tile_set(&bt.tileset);
    l.set_collision_enabled(collision);
    l.set_z_index(z_index);
    l.set_material(&super::lighting::soft_material());
    l
}

/// The material that lets the back wall go out softly.
fn backwall_material(zone: &ZoneDef, p: &DetailPlan) -> Option<Gd<godot::classes::ShaderMaterial>> {
    use godot::classes::{Image, ImageTexture, image::Format};
    let (w, h) = (zone.width + 2 * MARGIN_X, zone.height + 2 * MARGIN_Y);
    // (Rock is solid: read smoothly, the wall is so up to its edge.)
    let mut bytes: Vec<u8> = (0..w * h * 4)
        .map(|i| (i % (2 * w) / 2 - MARGIN_X, i / (2 * w) / 2 - MARGIN_Y))
        .map(|(x, y)| if zone.looks_solid(x, y) { 255 } else { 0 })
        .collect();
    for (((x, y), _), quarters) in p.backwall.iter().zip(&p.fade) {
        let (cx, cy) = (2 * (x + MARGIN_X), 2 * (y + MARGIN_Y));
        for (i, q) in quarters.iter().enumerate() {
            let (qx, qy) = (i as i32 % 2, i as i32 / 2);
            bytes[((cy + qy) * 2 * w + cx + qx) as usize] = *q;
        }
    }
    let bytes = PackedByteArray::from(bytes.as_slice());
    let i = Image::create_from_data(2 * w, 2 * h, false, Format::R8, &bytes)?;
    let t = ImageTexture::create_from_image(&i)?;
    let mut m = super::fx::shader_material("res://shaders/backwall.gdshader");
    let px = |x: i32, y: i32| Vector2::new(x as f32, y as f32) * crate::logic::zone::TILE;
    m.set_shader_parameter("fade", &t.to_variant());
    m.set_shader_parameter("from", &px(-MARGIN_X, -MARGIN_Y).to_variant());
    m.set_shader_parameter("size", &px(w, h).to_variant());
    Some(m)
}

/// The tile layers of a zone, added under `parent`. Returns the secret-wall layers (one per
/// connected group of `hidden` cells) with their cells, for [`SecretWalls`].
pub fn build_zone_tiles(zone: &ZoneDef, parent: &mut Gd<Node2D>) -> SecretWalls {
    let Some(bt) = biome_tiles(zone.biome) else {
        return SecretWalls::default();
    };
    let cat = &bt.catalog;
    let mut terrain = tile_layer(&bt, "Terrain", z::TERRAIN, true);
    let mut margin = tile_layer(&bt, "TerrainMargin", z::TERRAIN, false);
    let deep_margin = |x: i32, y: i32| {
        x < -MARGIN_SOLID
            || y < -MARGIN_SOLID
            || x >= zone.width + MARGIN_SOLID
            || y >= zone.height + MARGIN_SOLID
    };
    let mut decor = tile_layer(&bt, "Decor", z::DECOR, false);
    let mut shade = tile_layer(&bt, "Shade", z::TERRAIN_DETAIL, false);
    let mut inlay = tile_layer(&bt, "Inlay", z::TERRAIN_DETAIL, false);
    // Buried features sit a little back in the rock.
    inlay.set_modulate(Color::from_rgba(0.82, 0.8, 0.84, 1.0));
    let mut backwall = tile_layer(&bt, "Backwall", z::BACKWALL, false);
    let mut front = tile_layer(&bt, "Foreground", z::FOREGROUND, false);

    let set = |layer: &mut Gd<TileMapLayer>, x: i32, y: i32, a: [i32; 2]| {
        layer
            .set_cell_ex(Vector2i::new(x, y))
            .source_id(bt.source_id)
            .atlas_coords(Vector2i::new(a[0], a[1]))
            .done();
    };
    let looks_solid = |x: i32, y: i32| zone.looks_solid(x, y);
    // Draw a rock margin around the map so small zones and screen edges never show the void.
    for y in -MARGIN_Y..zone.height + MARGIN_Y {
        for x in -MARGIN_X..zone.width + MARGIN_X {
            if zone.hidden(x, y) {
                continue;
            }
            match zone.view_cell(x, y) {
                Cell::Solid => {
                    let mask = neighbour_mask(x, y, looks_solid);
                    let t = cat.resolve(mask, cell_hash(zone.seed, x, y));
                    let layer = if deep_margin(x, y) {
                        &mut margin
                    } else {
                        &mut terrain
                    };
                    set(layer, x, y, t.atlas);
                }
                Cell::OneWay => {
                    let l = zone.cell(x - 1, y) == Cell::OneWay;
                    let r = zone.cell(x + 1, y) == Cell::OneWay;
                    set(&mut terrain, x, y, cat.oneway_atlas(RunPiece::of(l, r)));
                }
                Cell::Air => {}
            }
        }
    }
    let decos = zone.decorations(cat);
    for ((x, y), name) in &decos {
        if let Some(d) = cat.decorations.get(name) {
            set(&mut decor, *x, *y, d.atlas);
        }
    }

    // Interior-detail pass: shading, buried features, back walls, foreground accents.
    let mut busy: std::collections::HashSet<(i32, i32)> = decos.iter().map(|(c, _)| *c).collect();
    for o in &zone.objects {
        if !matches!(o.kind, ObjKind::Deco(_)) {
            busy.insert(o.cell);
        }
    }
    let open = |x: i32, y: i32| {
        zone.view_cell(x, y) == Cell::Air && !zone.hidden(x, y) && zone.exit_at(x, y).is_none()
    };
    // (The back wall goes on behind a ledge.)
    let behind = |x: i32, y: i32| open(x, y) || zone.view_cell(x, y) == Cell::OneWay;
    // (`decor none` zones, like a lodging's room, get no floor accents either.)
    let floor_free = |x: i32, y: i32| {
        zone.auto_decor
            && x >= 0
            && y >= 0
            && x < zone.width
            && y + 1 < zone.height
            && open(x, y)
            && zone.solid(x, y + 1)
            && !busy.contains(&(x, y))
            && !busy.contains(&(x, y - 1))
    };
    let p = plan(
        &DetailInput {
            seed: zone.seed,
            x0: -MARGIN_X,
            y0: -MARGIN_Y,
            x1: zone.width + MARGIN_X,
            y1: zone.height + MARGIN_Y,
            rock: &looks_solid,
            open: &behind,
            floor_free: &floor_free,
            inlay_area: [0, 0, zone.width, zone.height],
        },
        &cat.details,
    );
    for ((x, y), a) in &p.shade {
        if !zone.hidden(*x, *y) {
            set(&mut shade, *x, *y, *a);
        }
    }
    for ((x, y), a) in &p.inlay {
        if !zone.hidden(*x, *y) {
            set(&mut inlay, *x, *y, *a);
        }
    }
    for ((x, y), a) in &p.backwall {
        set(&mut backwall, *x, *y, *a);
    }
    if let Some(m) = backwall_material(zone, &p) {
        backwall.set_material(&m);
    }
    for ((x, y), a) in &p.foreground {
        set(&mut front, *x, *y, *a);
    }

    // Secret walls: drawn like rock in their own layers (no collision), one per connected group.
    let mut secrets = SecretWalls::default();
    let mut seen = std::collections::HashSet::new();
    for o in zone.objects.iter().filter(|o| o.kind == ObjKind::Hidden) {
        if seen.contains(&o.cell) {
            continue;
        }
        let mut cells = Vec::new();
        let mut stack = vec![o.cell];
        seen.insert(o.cell);
        while let Some((x, y)) = stack.pop() {
            cells.push((x, y));
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let c = (x + dx, y + dy);
                if zone.hidden(c.0, c.1) && seen.insert(c) {
                    stack.push(c);
                }
            }
        }
        let mut layer = tile_layer(
            &bt,
            &format!("Secret{}", secrets.groups.len()),
            z::FOREGROUND,
            false,
        );
        for (x, y) in &cells {
            let mask = neighbour_mask(*x, *y, looks_solid);
            let t = cat.resolve(mask, cell_hash(zone.seed, *x, *y));
            set(&mut layer, *x, *y, t.atlas);
        }
        parent.add_child(&layer);
        secrets.groups.push((layer, cells, false, 1.0));
    }

    parent.add_child(&backwall);
    parent.add_child(&decor);
    parent.add_child(&terrain);
    parent.add_child(&margin);
    parent.add_child(&shade);
    parent.add_child(&inlay);
    parent.add_child(&front);
    secrets.backwall = Some(backwall.clone());
    secrets.detail = vec![shade, inlay, backwall, front];
    secrets.apply_detail();
    secrets
}

/// Draws the cells of `veil` as rock, for a photo (`logic/photo/veil.rs`), with the rock about them
/// redrawn as it would be if they were: no edge and no lit rim tells where they are. Only what lies in
/// `window` (cells: left, top, right, bottom). `before`: its place among the zone's nodes (the air has to
/// come after it). The caller frees it.
pub fn lay_veil(
    zone: &ZoneDef,
    parent: &mut Gd<Node2D>,
    veil: &std::collections::HashSet<(i32, i32)>,
    window: [i32; 4],
    before: Option<i32>,
) -> Option<Veil> {
    /// How far into the rock its shading knows of open air.
    const DEEP: i32 = 6;
    let bt = biome_tiles(zone.biome)?;
    let cat = &bt.catalog;
    let rock = |x: i32, y: i32| zone.looks_solid(x, y) || veil.contains(&(x, y));
    let [l, t, r, b] = window;
    let inside = |(x, y): (i32, i32)| x >= l && y >= t && x < r && y < b;
    let mut cells = std::collections::HashSet::new();
    let near = |v: i32, d: i32| v - d..=v + d;
    for &(x, y) in veil {
        if x < l - DEEP || y < t - DEEP || x > r + DEEP || y > b + DEEP {
            continue;
        }
        for c in near(y, DEEP).flat_map(|y| near(x, DEEP).map(move |x| (x, y))) {
            if inside(c) && rock(c.0, c.1) {
                cells.insert(c);
            }
        }
    }
    if cells.is_empty() {
        return None;
    }
    let mut root = Node2D::new_alloc();
    root.set_name("PhotoVeil");
    // In front: the pocket with all that stands in it, the secret walls, which hang there as well, and the
    // rock about them, for some of it stands out of the pocket. But where one can be, the rock stays behind.
    let mut over = tile_layer(&bt, "Over", z::FOREGROUND, false);
    let mut under = tile_layer(&bt, "Under", z::TERRAIN, false);
    let front: std::collections::HashSet<_> = (cells.iter().copied())
        .filter(|c| {
            let open = |(x, y): (i32, i32)| !zone.looks_solid(x, y) && !veil.contains(&(x, y));
            veil.contains(c)
                || zone.hidden(c.0, c.1)
                || !near(c.1, 2).any(|y| near(c.0, 2).any(|x| open((x, y))))
        })
        .collect();
    let set = |layer: &mut Gd<TileMapLayer>, (x, y): (i32, i32), a: [i32; 2]| {
        layer
            .set_cell_ex(Vector2i::new(x, y))
            .source_id(bt.source_id)
            .atlas_coords(Vector2i::new(a[0], a[1]))
            .done();
    };
    for c in &cells {
        let mask = neighbour_mask(c.0, c.1, rock);
        let t = cat.resolve(mask, cell_hash(zone.seed, c.0, c.1));
        set(
            if front.contains(c) {
                &mut over
            } else {
                &mut under
            },
            *c,
            t.atlas,
        );
    }
    for layer in [&under, &over] {
        root.add_child(layer);
    }
    if super::prefs::detail() {
        let none = |_: i32, _: i32| false;
        let p = plan(
            &DetailInput {
                seed: zone.seed,
                x0: l - DEEP,
                y0: t - DEEP,
                x1: r + DEEP,
                y1: b + DEEP,
                rock: &rock,
                open: &none,
                floor_free: &none,
                inlay_area: [0, 0, zone.width, zone.height],
            },
            &cat.details,
        );
        for (what, tone) in [(&p.shade, 1.0f32), (&p.inlay, 0.82)] {
            let mut over = tile_layer(&bt, "OverDetail", z::FOREGROUND, false);
            let mut under = tile_layer(&bt, "UnderDetail", z::TERRAIN_DETAIL, false);
            for (c, a) in what.iter().filter(|(c, _)| cells.contains(c)) {
                set(
                    if front.contains(c) {
                        &mut over
                    } else {
                        &mut under
                    },
                    *c,
                    *a,
                );
            }
            for mut layer in [under, over] {
                layer.set_modulate(Color::from_rgb(tone, tone, tone));
                root.add_child(&layer);
            }
        }
    }
    parent.add_child(&root);
    if let Some(i) = before {
        parent.move_child(&root, i);
    }
    // (The secret ones have the air over them already.)
    let front = front.into_iter().filter(|c| !zone.hidden(c.0, c.1));
    Some(Veil {
        root,
        front: front.collect(),
    })
}

/// Rock over what a photo doesn't show ([`lay_veil`]).
pub struct Veil {
    pub root: Gd<Node2D>,
    /// The cells of it that hang in front of everybody, where the air has to be laid over them.
    pub front: Vec<(i32, i32)>,
}

/// Secret walls of a zone: each group turns see-through while the player is inside it (and
/// stays a little translucent once found).
/// One secret-wall group: (layer, cells, found, alpha).
type SecretGroup = (Gd<TileMapLayer>, Vec<(i32, i32)>, bool, f32);

#[derive(Default)]
pub struct SecretWalls {
    groups: Vec<SecretGroup>,
    /// The interior-detail layers (Settings -> Graphics -> Rock detail hides them) and
    /// whether they are shown.
    detail: Vec<Gd<TileMapLayer>>,
    detail_on: Option<bool>,
    /// The back rock face, darkened by Settings -> Access -> Dim the background.
    backwall: Option<Gd<TileMapLayer>>,
    dim: f32,
}

impl SecretWalls {
    /// The walls' cells, group by group.
    pub fn cells(&self) -> Vec<Vec<(i32, i32)>> {
        self.groups.iter().map(|(_, c, ..)| c.clone()).collect()
    }

    /// How solid each wall is drawn just now (1: like any rock).
    pub fn solid(&self) -> impl Iterator<Item = f32> + '_ {
        self.groups.iter().map(|(.., alpha)| *alpha)
    }

    /// Marks group `index` as found before (a previous visit): it starts translucent.
    pub fn mark_found(&mut self, index: usize) {
        if let Some((layer, _, found, alpha)) = self.groups.get_mut(index) {
            *found = true;
            *alpha = 0.75;
            layer.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.75));
        }
    }

    /// The secret passages not found yet: index and middle (world px).
    pub fn hidden_spots(&self) -> impl Iterator<Item = (usize, crate::logic::math::V2)> + '_ {
        let tile = crate::logic::zone::TILE;
        self.groups
            .iter()
            .enumerate()
            .filter(|(_, (_, cells, found, _))| !found && !cells.is_empty())
            .map(move |(i, (_, cells, ..))| {
                let n = cells.len() as f32;
                let (x, y) = cells
                    .iter()
                    .fold((0.0, 0.0), |a, c| (a.0 + c.0 as f32, a.1 + c.1 as f32));
                let p = crate::logic::math::V2::new(x / n + 0.5, y / n + 0.5);
                (i, p * tile)
            })
    }

    /// Fades groups by whether the player's body (cells at the feet and chest) is inside.
    /// Returns the index of a group entered for the first time since the zone was built.
    /// Shows or hides the interior-detail layers (Settings -> Graphics -> Rock detail).
    fn apply_detail(&mut self) {
        let on = super::prefs::detail();
        if self.detail_on == Some(on) {
            return;
        }
        self.detail_on = Some(on);
        for l in &mut self.detail {
            l.set_visible(on);
        }
    }

    pub fn update(&mut self, feet: crate::logic::math::V2, dt: f32) -> Option<usize> {
        self.apply_detail();
        let dim = super::prefs::dim_background();
        if self.dim != dim {
            self.dim = dim;
            if let Some(b) = &mut self.backwall {
                b.set_self_modulate(dimmed(dim));
            }
        }
        let tile = crate::logic::zone::TILE;
        let cx = (feet.x / tile).floor() as i32;
        let body = [
            (cx, ((feet.y - 4.0) / tile).floor() as i32),
            (cx, ((feet.y - 20.0) / tile).floor() as i32),
        ];
        let mut first = None;
        for (i, (layer, cells, found, alpha)) in self.groups.iter_mut().enumerate() {
            let inside = cells.iter().any(|c| body.contains(c));
            if inside && !*found {
                *found = true;
                first = Some(i);
            }
            let target = if inside {
                0.3
            } else if *found {
                0.75
            } else {
                1.0
            };
            let next = if *alpha > target {
                (*alpha - dt * 3.0).max(target)
            } else {
                (*alpha + dt * 1.5).min(target)
            };
            if next != *alpha {
                *alpha = next;
                layer.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, next));
            }
        }
        first
    }
}

/// Three-layer parallax backdrop (far/mid behind the world, near in front), following the
/// camera horizontally at the manifest's motion scales and locked to the screen vertically.
pub struct Backdrop {
    tint: Color,
    root: Gd<Node2D>,
    /// Settings -> Graphics -> Parallax applied last.
    mode: Option<crate::logic::prefs::ParallaxMode>,
    /// Where the far and the middle layer begin ([`SEEN_FROM`]).
    from: [f32; 2],
    /// (sprite, motion scale, drift px/s): tiled layers scrolled through their region.
    layers: Vec<(Gd<Sprite2D>, f32, f32)>,
    /// Light shafts (god rays): (sprite, x in the 700 px period).
    shafts: Vec<(Gd<Sprite2D>, f32)>,
    /// The air it is seen through ([`Self::set_haze`]).
    haze: super::atmosphere::Haze,
    far: Vec<Gd<godot::classes::ShaderMaterial>>,
    size: Vector2,
    /// Settings -> Access -> Dim the background, applied last.
    dim: f32,
}

/// The shade "Dim the background" lays over scenery.
fn dimmed(dim: f32) -> Color {
    let k = 1.0 - dim;
    Color::from_rgb(k, k, k)
}

const BACKDROP_LAYERS: [(&str, f32, i32, f32); 3] = [
    ("far", 0.15, z::BACKDROP_FAR, 1.0),
    ("mid", 0.4, z::BACKDROP_MID, 1.0),
    // In front of gameplay: kept translucent so characters stay readable behind it.
    ("near", 1.25, z::BACKDROP_NEAR, 0.55),
];

/// Zones that see their region's far scenery from elsewhere, and their own things on the middle layer
/// (`<biome>_bg_mid_<zone>.png`) from there: where each layer begins (px).
const SEEN_FROM: [(&str, [f32; 2]); 6] = [
    ("the_landing", [120.0, 0.0]),
    ("long_rope", [430.0, 0.0]),
    ("rafter_walk", [250.0, 0.0]),
    ("lumber_room", [540.0, 0.0]),
    ("clock_case", [60.0, 0.0]),
    // (The shutter stands behind the middle of the arena.)
    ("last_shutter", [350.0, 252.0]),
];

/// Motion scale of the light shafts and their period (wider than the screen, so they wrap).
const SHAFT_SCALE: f32 = 0.55;
const SHAFT_PERIOD: f32 = 700.0;

fn backdrop_sprite(tex: &Gd<godot::classes::Texture2D>, zi: i32) -> Gd<Sprite2D> {
    let mut s = Sprite2D::new_alloc();
    s.set_texture(tex);
    s.set_centered(false);
    s.set_z_index(zi);
    s.set_z_as_relative(false);
    // Parallax layers are not lit (lanterns light the playfield, not the distant scenery)
    // and skip the ambient darkening: their values are authored, and `Backdrop::set_tint`
    // applies the scene mood instead.
    s.set_light_mask(0);
    s.set_material(&super::lighting::unshaded_material());
    s
}

impl Backdrop {
    /// The backdrop of `zone`: its region's, and its own layers where it has some.
    pub fn new(biome: Biome, zone: &str, parent: &mut Gd<Node2D>) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name("Backdrop");
        let from = SEEN_FROM.iter().find(|(z, _)| *z == zone);
        let from = from.map_or([0.0; 2], |(_, f)| *f);
        let mut layers = Vec::new();
        let mut size = Vector2::new(640.0, 360.0);
        for (name, scale, zi, alpha) in BACKDROP_LAYERS {
            let path = format!("res://assets/backgrounds/{}_bg_{name}", biome.id());
            // (Which zones have some: `SEEN_FROM`, so that nothing is looked for in vain.)
            let own = SEEN_FROM.iter().any(|(z, _)| *z == zone) && name != "far";
            let own = own
                .then(|| texture(&format!("{path}_{zone}.png")))
                .flatten();
            let Some(tex) = own.or_else(|| texture(&format!("{path}.png"))) else {
                continue;
            };
            size = tex.get_size();
            let mut s = backdrop_sprite(&tex, zi);
            s.set_region_enabled(true);
            s.set_texture_repeat(TextureRepeat::ENABLED);
            s.set_region_rect(Rect2::new(Vector2::ZERO, size));
            s.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, alpha));
            root.add_child(&s);
            layers.push((s, scale, 0.0));
        }
        // Depth haze: a low fog band between the mid layer and the world, drifting slowly.
        if let Some(tex) = texture(&format!("res://assets/lights/fog_{}.png", biome.id())) {
            let fs = tex.get_size();
            let mut s = backdrop_sprite(&tex, z::BACKDROP_MID + 2);
            s.set_region_enabled(true);
            s.set_texture_repeat(TextureRepeat::ENABLED);
            s.set_region_rect(Rect2::new(Vector2::ZERO, Vector2::new(size.x, fs.y)));
            s.set_position(Vector2::new(0.0, size.y - fs.y));
            s.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.75));
            root.add_child(&s);
            layers.push((s, 0.6, 6.0));
        }
        // God rays falling from cracks above (warm in the foundry, pale elsewhere).
        let mut shafts = Vec::new();
        if let Some(tex) = texture("res://assets/lights/shaft.png") {
            let tint = match biome {
                Biome::Ruins => Color::from_rgba(0.34, 0.3, 0.42, 1.0),
                Biome::Crystal => Color::from_rgba(0.2, 0.32, 0.42, 1.0),
                Biome::Foundry => Color::from_rgba(0.34, 0.16, 0.08, 1.0),
                Biome::Gale => Color::from_rgba(0.26, 0.36, 0.38, 1.0),
                Biome::Tide => Color::from_rgba(0.2, 0.3, 0.16, 1.0),
                Biome::Dusk => Color::from_rgba(0.38, 0.22, 0.4, 1.0),
                Biome::Eaves => Color::from_rgba(0.4, 0.36, 0.24, 1.0),
            };
            for (k, x) in [40.0f32, 300.0, 520.0].into_iter().enumerate() {
                let mut s = backdrop_sprite(&tex, z::BACKDROP_MID + 1);
                s.set_material(&super::lighting::additive_material());
                s.set_modulate(tint);
                s.set_flip_h(k == 1);
                root.add_child(&s);
                shafts.push((s, x));
            }
        }
        parent.add_child(&root);
        Self {
            tint: Color::WHITE,
            root,
            mode: None,
            from,
            layers,
            shafts,
            haze: super::atmosphere::Haze::default(),
            far: Vec::new(),
            size,
            dim: 0.0,
        }
    }

    /// Takes away the near layer (roots and grass in front of the camera): a room indoors has
    /// none.
    pub fn drop_near(&mut self) {
        self.layers.retain_mut(|(s, scale, _)| {
            let near = *scale > 1.0;
            if near {
                s.queue_free();
            }
            !near
        });
    }

    /// The region's air before the far scenery (`nodes/atmosphere.rs`); `time`: by its clock.
    pub fn set_haze(&mut self, haze: super::atmosphere::Haze, time: f32) {
        if haze != self.haze {
            let was = self.haze;
            let same = was.shafts_go == haze.shafts_go && was.shimmer == haze.shimmer;
            if same && was.amount > 0.0 && haze.amount > 0.0 {
                self.haze = haze;
                self.tune_haze();
            } else {
                self.make_haze(haze);
            }
        }
        if haze.shimmer > 0.0 {
            for m in &mut self.far {
                m.set_shader_parameter("time", &time.to_variant());
            }
        }
    }

    /// Its tone and how much there is of it, on the layers that have it.
    fn tune_haze(&mut self) {
        let [r, g, b] = self.haze.tone;
        // (Nearer things stand in less of it.)
        let far = self.layers.iter().filter(|(_, scale, _)| *scale < 0.5);
        for ((_, scale, _), m) in far.zip(&mut self.far) {
            let k = if *scale < 0.3 { 1.0 } else { 0.6 };
            m.set_shader_parameter("tone", &Vector3::new(r, g, b).to_variant());
            m.set_shader_parameter("amount", &(self.haze.amount * k).to_variant());
        }
    }

    fn make_haze(&mut self, haze: super::atmosphere::Haze) {
        self.haze = haze;
        self.far.clear();
        for (s, ..) in self.layers.iter_mut().filter(|(_, scale, _)| *scale < 0.5) {
            if haze.amount <= 0.0 {
                s.set_material(&super::lighting::unshaded_material());
                continue;
            }
            let mut m = super::fx::shader_material("res://shaders/atmosphere_far.gdshader");
            m.set_shader_parameter("shimmer", &haze.shimmer.to_variant());
            s.set_material(&m);
            self.far.push(m);
        }
        self.tune_haze();
        let shown = self.mode != Some(crate::logic::prefs::ParallaxMode::Simple) && !haze.shafts_go;
        for (s, _) in &mut self.shafts {
            s.set_visible(shown);
        }
    }

    /// Mood / quality tint of every layer (see `Lighting::backdrop_tint`).
    pub fn set_tint(&mut self, c: Color) {
        if c != self.tint {
            self.tint = c;
            self.root.set_modulate(c);
        }
    }

    /// Re-centres on the camera's view centre.
    pub fn follow(&mut self, view_centre: Vector2) {
        // Settings -> Graphics -> Parallax: "far layer only" hides the mid and near layers,
        // the fog band and the light shafts.
        let mode = super::prefs::parallax();
        if self.mode != Some(mode) {
            self.mode = Some(mode);
            let full = mode == crate::logic::prefs::ParallaxMode::Full;
            for (i, (s, _, _)) in self.layers.iter_mut().enumerate() {
                s.set_visible(i == 0 || full);
            }
            for (s, _) in &mut self.shafts {
                s.set_visible(full && !self.haze.shafts_go);
            }
        }
        // (Not the near layer: it hangs in front of the play, where darker means in the way.)
        let dim = super::prefs::dim_background();
        if self.dim != dim {
            self.dim = dim;
            godot_print!("[look] background dimmed by {:.0} %", dim * 100.0);
            let far = self.layers.iter_mut().filter(|(_, scale, _)| *scale <= 1.0);
            for s in far
                .map(|(s, _, _)| s)
                .chain(self.shafts.iter_mut().map(|(s, _)| s))
            {
                s.set_self_modulate(dimmed(dim));
            }
        }
        let half = self.size / 2.0;
        self.root.set_position((view_centre - half).round());
        let t = super::prefs::steady(
            godot::classes::Time::singleton().get_ticks_msec() as f32 / 1000.0,
            0.0,
        );
        for (i, (s, scale, drift)) in self.layers.iter_mut().enumerate() {
            let from = self.from.get(i).copied().unwrap_or(0.0);
            let off = (from + view_centre.x * *scale + t * *drift)
                .rem_euclid(self.size.x)
                .round();
            let r = s.get_region_rect();
            s.set_region_rect(Rect2::new(Vector2::new(off, 0.0), r.size));
        }
        let scroll = view_centre.x * SHAFT_SCALE;
        for (s, x) in &mut self.shafts {
            let sx = (*x - scroll).rem_euclid(SHAFT_PERIOD) - 30.0;
            s.set_position(Vector2::new(sx.round(), 0.0));
        }
    }
}
