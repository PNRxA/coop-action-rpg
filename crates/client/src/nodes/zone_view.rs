//! Visual + collision build of a zone: Godot `TileSet`s built in code from the biome tile JSON,
//! `TileMapLayer`s for terrain / one-way platforms / decorations, and a 3-layer parallax backdrop.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use godot::classes::tile_set::{CellNeighbor, TerrainMode};
use godot::classes::{
    Camera2D, FileAccess, Node, Node2D, Sprite2D, TileMapLayer, TileSet, TileSetAtlasSource,
    canvas_item::TextureRepeat,
};
use godot::prelude::*;

use super::layers;
use super::sheet_sprite::texture;
use crate::logic::autotile::{NEIGHBOURS, RunPiece, TileCatalog, cell_hash, neighbour_mask};
use crate::logic::zone::{Biome, Cell, ZoneDef};

/// Draw order inside the world.
pub mod z {
    pub const BACKDROP_FAR: i32 = -40;
    pub const BACKDROP_MID: i32 = -35;
    pub const DECOR: i32 = -5;
    pub const TERRAIN: i32 = -2;
    pub const PROPS: i32 = -1;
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
    Some((ts, source_id))
}

/// The tile layers of a zone, added under `parent`.
pub fn build_zone_tiles(zone: &ZoneDef, parent: &mut Gd<Node2D>) {
    let Some(bt) = biome_tiles(zone.biome) else {
        return;
    };
    let cat = &bt.catalog;
    let mut terrain = TileMapLayer::new_alloc();
    terrain.set_name("Terrain");
    terrain.set_tile_set(&bt.tileset);
    terrain.set_z_index(z::TERRAIN);
    let mut decor = TileMapLayer::new_alloc();
    decor.set_name("Decor");
    decor.set_tile_set(&bt.tileset);
    decor.set_collision_enabled(false);
    decor.set_z_index(z::DECOR);

    let set = |layer: &mut Gd<TileMapLayer>, x: i32, y: i32, a: [i32; 2]| {
        layer
            .set_cell_ex(Vector2i::new(x, y))
            .source_id(bt.source_id)
            .atlas_coords(Vector2i::new(a[0], a[1]))
            .done();
    };
    // Draw a rock margin around the map so small zones and screen edges never show the void.
    for y in -MARGIN_Y..zone.height + MARGIN_Y {
        for x in -MARGIN_X..zone.width + MARGIN_X {
            match zone.view_cell(x, y) {
                Cell::Solid => {
                    let mask = neighbour_mask(x, y, |x, y| zone.view_cell(x, y) == Cell::Solid);
                    let t = cat.resolve(mask, cell_hash(zone.seed, x, y));
                    set(&mut terrain, x, y, t.atlas);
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
    for ((x, y), name) in zone.decorations(cat) {
        if let Some(d) = cat.decorations.get(&name) {
            set(&mut decor, x, y, d.atlas);
        }
    }
    parent.add_child(&decor);
    parent.add_child(&terrain);
}

/// Three-layer parallax backdrop (far/mid behind the world, near in front), following the
/// camera horizontally at the manifest's motion scales and locked to the screen vertically.
pub struct Backdrop {
    root: Gd<Node2D>,
    layers: Vec<(Gd<Sprite2D>, f32)>,
    size: Vector2,
}

const BACKDROP_LAYERS: [(&str, f32, i32, f32); 3] = [
    ("far", 0.15, z::BACKDROP_FAR, 1.0),
    ("mid", 0.4, z::BACKDROP_MID, 1.0),
    // In front of gameplay: kept translucent so characters stay readable behind it.
    ("near", 1.25, z::BACKDROP_NEAR, 0.55),
];

impl Backdrop {
    pub fn new(biome: Biome, parent: &mut Gd<Node2D>) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name("Backdrop");
        let mut layers = Vec::new();
        let mut size = Vector2::new(640.0, 360.0);
        for (name, scale, zi, alpha) in BACKDROP_LAYERS {
            let path = format!("res://assets/backgrounds/{}_bg_{name}.png", biome.id());
            let Some(tex) = texture(&path) else { continue };
            size = tex.get_size();
            let mut s = Sprite2D::new_alloc();
            s.set_texture(&tex);
            s.set_centered(false);
            s.set_region_enabled(true);
            s.set_texture_repeat(TextureRepeat::ENABLED);
            s.set_region_rect(Rect2::new(Vector2::ZERO, size));
            s.set_z_index(zi);
            s.set_z_as_relative(false);
            s.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, alpha));
            root.add_child(&s);
            layers.push((s, scale));
        }
        parent.add_child(&root);
        Self { root, layers, size }
    }

    /// Re-centres on the camera's view centre.
    pub fn follow(&mut self, view_centre: Vector2) {
        let half = self.size / 2.0;
        self.root.set_position((view_centre - half).round());
        for (s, scale) in &mut self.layers {
            let off = (view_centre.x * *scale).rem_euclid(self.size.x).round();
            s.set_region_rect(Rect2::new(Vector2::new(off, 0.0), self.size));
        }
    }
}

/// The local player's camera (a child of the avatar).
pub fn find_camera(node: &Gd<Node>) -> Option<Gd<Camera2D>> {
    node.get_children()
        .iter_shared()
        .find_map(|c| c.try_cast::<Camera2D>().ok())
}

/// Per-zone camera limits (smoothing/shake belong to the camera owner). Zones smaller than the
/// view are centred (the drawn rock margin fills the rest).
pub fn set_camera_limits(cam: &mut Gd<Camera2D>, w: f32, h: f32) {
    use godot::builtin::Side;
    let (vw, vh) = (640.0, 360.0);
    let (l, r) = if w < vw {
        let l = ((w - vw) / 2.0).floor();
        (l, l + vw)
    } else {
        (0.0, w)
    };
    let (t, b) = if h < vh {
        let t = ((h - vh) / 2.0).floor();
        (t, t + vh)
    } else {
        (0.0, h)
    };
    cam.set_limit(Side::LEFT, l as i32);
    cam.set_limit(Side::TOP, t as i32);
    cam.set_limit(Side::RIGHT, r as i32);
    cam.set_limit(Side::BOTTOM, b as i32);
}
