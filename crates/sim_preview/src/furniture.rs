//! Home furniture: sleeping benches, the household table with its four stools
//! and seal-head oil lamp, and the shelf with a lidded grass basket.
//!
//! The pieces are original low-poly models made in Blender for this project
//! (see `assets/LICENSES.md`), under `assets/models/tango/`. Each is drawn
//! first as the old box primitives, which carry `kenney::Stand` and are removed
//! once the model has loaded, so a missing or unreadable file leaves the boxes.
//! `--no-models` draws only the boxes. Every piece carries the room's
//! `scene::Part`, so furniture on an upper floor hides with the floor toggle.
use crate::{
    Feed,
    activity::STOOLS,
    kenney::Stand,
    scene::{Part, center, color, facing},
    style::{CREAM, WOOD},
};
use bevy::prelude::*;
use std::collections::HashMap;

pub struct FurniturePlugin;

impl Plugin for FurniturePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, furnish.after(crate::scene::setup));
    }
}

/// The model files under `assets/models/tango/`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Piece {
    Bed,
    Table,
    Stool,
    Lamp,
    Basket,
}

const PIECES: [Piece; 5] = [
    Piece::Bed,
    Piece::Table,
    Piece::Stool,
    Piece::Lamp,
    Piece::Basket,
];

impl Piece {
    fn file(self) -> &'static str {
        match self {
            Piece::Bed => "bed",
            Piece::Table => "table",
            Piece::Stool => "stool",
            Piece::Lamp => "lamp",
            Piece::Basket => "basket",
        }
    }
}

/// One box in a room's frame: colour, centre, size, and the model it stands
/// in for (none for boxes that stay).
type Block = (u32, Vec3, Vec3, Option<Piece>);

/// The boxes and models of one home, in the room's frame (x across, z along
/// the room, y up from the floor). Models are placed by their floor centre.
fn layout(r: &sim_core::Room) -> (Vec<Block>, Vec<(Piece, Vec3)>) {
    let (w, l) = (r.width as f32, r.depth as f32);
    let mut boxes: Vec<Block> = Vec::new();
    let mut models = Vec::new();
    let v = Vec3::new;
    // Sleeping benches: grass mat, blue-grey blanket, headboard at -Z.
    for &[x, y] in &r.beds {
        let (x, z) = (x as f32, y as f32);
        let bed = Some(Piece::Bed);
        boxes.push((WOOD, v(x, 0.45, z), v(2., 0.52, 3.5), bed));
        boxes.push((0xe8decb, v(x, 0.78, z), v(1.9, 0.25, 3.4), bed));
        boxes.push((0x43727c, v(x, 0.94, z + 0.45), v(1.94, 0.12, 2.45), bed));
        boxes.push((CREAM, v(x, 1.01, z - 1.05), v(1.44, 0.21, 0.68), bed));
        boxes.push((WOOD, v(x, 1., z - 1.72), v(2., 1.35, 0.12), bed));
        models.push((Piece::Bed, v(x, 0., z)));
    }
    // The household table, where `activity::seat` puts seated residents.
    let t = v(-w * 0.12, 0., l / 2. - 5.);
    let table = Some(Piece::Table);
    boxes.push((0x4a3a30, t + v(0., 0.4, 0.), v(2.6, 0.8, 1.3), table));
    boxes.push((WOOD, t + v(0., 0.84, 0.), v(3.2, 0.14, 1.8), table));
    models.push((Piece::Table, t));
    let stool = Some(Piece::Stool);
    for (sx, sz) in STOOLS {
        let s = t + v(sx, 0., sz);
        boxes.push((0x486472, s + v(0., 0.3, 0.), v(0.8, 0.6, 0.8), stool));
        models.push((Piece::Stool, s));
    }
    // The seal-head oil lamp stands where the cup did, on the table top
    // (the model's top is 0.9 m up).
    let lamp = Some(Piece::Lamp);
    let cup = t + v(-0.7, 0.98, 0.);
    boxes.push((CREAM, cup, v(0.7, 0.14, 0.7), lamp));
    models.push((Piece::Lamp, t + v(-0.7, 0.9, 0.)));
    // The shelf of what the household keeps, with a ledge under each row; a
    // grass basket stands on the upper ledge in place of the last box.
    boxes.push((WOOD, v(w / 2. - 0.7, 1.3, 1.5), v(0.6, 2.4, 5.), None));
    let ledge = w / 2. - 1.15;
    for y in [0.62, 1.72] {
        boxes.push((WOOD, v(ledge, y, 1.5), v(0.34, 0.06, 5.), None));
    }
    for (k, c) in [0xb95740, 0xf1b851, 0x4d8686, 0xd9cfb5]
        .into_iter()
        .enumerate()
    {
        let p = v(
            w / 2. - 1.05,
            0.9 + (k % 2) as f32 * 1.1,
            -0.2 + k as f32 * 1.2,
        );
        let basket = k == 3;
        boxes.push((c, p, v(0.4, 0.5, 0.7), basket.then_some(Piece::Basket)));
        if basket {
            models.push((Piece::Basket, p - v(0.07, 0.25, 0.)));
        }
    }
    (boxes, models)
}

fn furnish(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
    feed: Res<Feed>,
) {
    let d = &feed.data;
    let use_models = !std::env::args().any(|a| a == "--no-models");
    let mut scenes: HashMap<Piece, Handle<Scene>> = HashMap::new();
    if use_models {
        for p in PIECES {
            let path = format!("models/tango/{}.glb#Scene0", p.file());
            scenes.insert(p, server.load(path));
        }
    }
    let cube = meshes.add(Cuboid::default());
    let mut palette: HashMap<u32, Handle<StandardMaterial>> = HashMap::new();
    for (j, r) in d.rooms.iter().enumerate() {
        if r.building == "outside" || r.outdoor || r.beds.is_empty() {
            continue;
        }
        let base = center(r);
        let q = facing(d, j);
        let part = || Part {
            room: j,
            roof: false,
            wall: false,
        };
        let (boxes, models) = layout(r);
        for (c, p, size, stands_for) in boxes {
            let mat = palette
                .entry(c)
                .or_insert_with(|| {
                    materials.add(StandardMaterial {
                        base_color: color(c),
                        perceptual_roughness: 0.87,
                        ..default()
                    })
                })
                .clone();
            let mut e = commands.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(mat),
                Transform {
                    translation: base + q * p,
                    rotation: q,
                    scale: size,
                },
                part(),
            ));
            if let Some(h) = stands_for.and_then(|piece| scenes.get(&piece)) {
                e.insert(Stand(h.clone()));
            }
        }
        for (piece, p) in models {
            if let Some(h) = scenes.get(&piece) {
                commands.spawn((
                    SceneRoot(h.clone()),
                    Transform::from_translation(base + q * p).with_rotation(q),
                    part(),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every model a home asks for has its stand-in boxes, so a missing file
    /// still leaves the old furniture; the stools sit where `activity::seat`
    /// seats residents; and the five model files are in the assets folder.
    #[test]
    fn every_model_has_a_stand_in_and_stools_match_seats() {
        let feed = Feed::at(42, 0);
        let r = feed
            .data
            .rooms
            .iter()
            .find(|r| !r.beds.is_empty() && !r.outdoor)
            .expect("a home");
        let (boxes, models) = layout(r);
        for piece in PIECES {
            assert!(models.iter().any(|m| m.0 == piece), "{piece:?}");
            assert!(boxes.iter().any(|b| b.3 == Some(piece)), "{piece:?}");
        }
        let beds = models.iter().filter(|m| m.0 == Piece::Bed).count();
        assert_eq!(beds, r.beds.len());
        let (w, l) = (r.width as f32, r.depth as f32);
        let stools: Vec<Vec3> = models
            .iter()
            .filter(|m| m.0 == Piece::Stool)
            .map(|m| m.1)
            .collect();
        assert_eq!(stools.len(), STOOLS.len());
        for (k, (sx, sz)) in STOOLS.into_iter().enumerate() {
            let want = Vec3::new(-w * 0.12 + sx, 0., l / 2. - 5. + sz);
            assert!(stools[k].distance(want) < 1e-4, "stool {k}");
        }
        for piece in PIECES {
            let dir = env!("CARGO_MANIFEST_DIR");
            let path = format!("{dir}/assets/models/tango/{}.glb", piece.file());
            assert!(std::path::Path::new(&path).exists(), "{path}");
        }
    }
}
