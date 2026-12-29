// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ferry, drawn round the deck the game moves: a small blunt working
//! boat with a ramp at each end, wound up on wires from a frame over it, and
//! a wheelhouse on a sponson to port. The floor, the sloped foot of the
//! bulwarks and the raised ramps are where the rover's wheels find them. The
//! white water she leaves is the sea's own (`sea.wgsl`).

mod paintwork;

use crate::grain::Air;
use crate::rest::{Settle, unseen};
use crate::scene::{paint, srgb};
use crate::village::shape::Bag;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use paintwork::{DEPTH, SHEET};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use tango_core::game::{DUSK, sun_height};
use tango_core::noise::{mix, smoothstep};
use tango_core::world::BULWARK;

#[derive(Component)]
pub struct Hull;
/// A ramp, hinged at one end of the deck: false west, true east.
#[derive(Component)]
pub struct Ramp(bool);
/// One of the two wires that haul a ramp up: which ramp, and which side of it.
#[derive(Component)]
pub struct Wire(bool, f32);
/// The lamp on the wheelhouse roof.
#[derive(Component)]
pub struct Beacon;
/// Lit windows, for the dark.
#[derive(Component)]
pub struct NightGlass;
#[derive(Component)]
pub struct Flag;

const NAVY: u32 = 0x1f3f4d;
const CREAM: u32 = 0xe6dfcc;
const OXIDE: u32 = 0x8a3b2e;
const MUSTARD: u32 = 0xc8902c;
const PLATE: u32 = 0x4e5654;

/// Where the water off the deck gets out through the bulwarks, along her.
const PORTS: [f32; 5] = [-4.6, -2.1, 0.6, 2.7, 4.9];
/// How high over the deck the frame stands that a ramp hangs from, and how
/// long a ramp is.
const FRAME: f32 = 3.15;
const RAMP: f32 = 1.9;
/// How far a ramp turns to be right up, radians.
const RAISED: f32 = 1.15;

type Paint = Handle<StandardMaterial>;
/// A row of points, each with its place on the picture that covers it.
type Row = Vec<(Vec3, Vec2)>;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, sync.in_set(crate::Stage::Show));
}

/// How high the bulwark stands at a spot along her: she lifts at the ends.
fn sheer(z: f32, hz: f32) -> f32 {
    BULWARK + 0.36 + 0.3 * smoothstep(hz - 2.6, hz, z.abs())
}

/// Rows of points made into a skin that bends smoothly.
fn skin(rows: &[Row], flip: bool) -> Mesh {
    let wide = rows[0].len() as u32;
    let mut index = Vec::new();
    for i in 0..rows.len() as u32 - 1 {
        for j in 0..wide - 1 {
            let (a, b, c, d) = (i * wide + j, i * wide + j + 1, (i + 1) * wide + j + 1, (i + 1) * wide + j);
            index.extend(if flip { [a, c, b, a, d, c] } else { [a, b, c, a, c, d] });
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, rows.iter().flatten().map(|p| p.0.to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, rows.iter().flatten().map(|p| p.1.to_array()).collect::<Vec<_>>())
        .with_inserted_indices(Indices::U32(index))
        .with_computed_smooth_normals()
}

/// Walls with rounded corners, closed top and bottom. Each ring is a height,
/// then half its width and half its depth.
fn shell(rings: &[[f32; 3]], round: f32) -> Mesh {
    const BEND: usize = 6;
    let (mut at, mut normals, mut index) = (Vec::new(), Vec::new(), Vec::new());
    for [y, half_x, half_z] in rings {
        for k in 0..4 * BEND {
            let quarter = (k / BEND) as f32 * FRAC_PI_2;
            let out = Vec3::from(((quarter + (k % BEND) as f32 / (BEND - 1) as f32 * FRAC_PI_2).cos(), 0.0, (quarter + (k % BEND) as f32 / (BEND - 1) as f32 * FRAC_PI_2).sin()));
            let middle = quarter + FRAC_PI_2 * 0.5;
            let corner = Vec3::new(middle.cos().signum() * (half_x - round), *y, middle.sin().signum() * (half_z - round));
            at.push((corner + out * round).to_array());
            normals.push(out.to_array());
        }
    }
    let n = 4 * BEND as u32;
    for i in 0..rings.len() as u32 - 1 {
        for k in 0..n {
            let (a, b, c, d) = (i * n + k, i * n + (k + 1) % n, (i + 1) * n + (k + 1) % n, (i + 1) * n + k);
            index.extend([a, c, b, a, d, c]);
        }
    }
    for (row, up) in [(rings.len() as u32 - 1, true), (0, false)] {
        let from = at.len() as u32;
        for k in 0..n {
            at.push(at[(row * n + k) as usize]);
            normals.push([0.0, if up { 1.0 } else { -1.0 }, 0.0]);
        }
        for k in 1..n - 1 {
            index.extend(if up { [from, from + k + 1, from + k] } else { [from, from + k, from + k + 1] });
        }
    }
    let blank = vec![[0.0f32; 2]; at.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, blank)
        .with_inserted_indices(Indices::U32(index))
}

/// Where a rod one metre long goes to reach from `a` to `b`.
fn between(a: Vec3, b: Vec3) -> Transform {
    let along = b - a;
    Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y))).with_scale(Vec3::new(1.0, along.length(), 1.0))
}

/// Parts put together where they belong, with one sheet of plating running
/// over all of them.
#[derive(Default)]
struct Yard(Bag);

impl Yard {
    fn fit(&mut self, paint: &Paint, mesh: Mesh, at: Transform) {
        let mut mesh = mesh.transformed_by(at);
        let read = |a| match mesh.attribute(a) {
            Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
            _ => Vec::new(),
        };
        let (points, normals) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_NORMAL));
        let laid: Vec<[f32; 2]> = points
            .iter()
            .zip(&normals)
            .map(|(p, n)| {
                let n = Vec3::from(*n).abs();
                let (u, v) = if n.y > 0.7 {
                    (p[0], p[2])
                } else if n.x > n.z {
                    (p[2], -p[1])
                } else {
                    (p[0], -p[1])
                };
                [u / SHEET, v / SHEET]
            })
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, laid);
        self.0.add(paint, mesh, Transform::IDENTITY);
    }

    fn slab(&mut self, paint: &Paint, size: [f32; 3], at: [f32; 3]) {
        self.leant(paint, size, Transform::from_translation(at.into()));
    }

    fn leant(&mut self, paint: &Paint, size: [f32; 3], at: Transform) {
        self.fit(paint, Mesh::from(Cuboid::from_size(size.into())), at);
    }

    /// A bar or a pipe from one place to another.
    fn bar(&mut self, paint: &Paint, a: Vec3, b: Vec3, r: f32) {
        self.fit(paint, Cylinder::new(r, 1.0).mesh().resolution(10).build(), between(a, b));
    }

    fn hoop(&mut self, paint: &Paint, wide: f32, thick: f32, at: Transform) {
        self.fit(paint, Torus { major_radius: wide, minor_radius: thick }.mesh().major_resolution(22).minor_resolution(8).build(), at);
    }

    fn done(self, commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity) {
        self.0.spawn(commands, meshes, root);
    }
}

/// Her shape under the deck at one place along her: down the side and round
/// the turn of the bilge. Full amidships, cut away under each end.
fn section(z: f32, half: Vec2) -> Vec<Vec3> {
    let beam = half.x + 0.17;
    let away = smoothstep(2.6, half.y, z.abs());
    let keel = mix(-DEPTH, -0.78, away);
    let turn = mix(-2.7, -0.42, away);
    let inboard = mix(0.7, 1.0, away);
    let mut down: Vec<Vec3> = [0.0, 0.33, 0.66].map(|f| Vec3::new(beam, turn * f, z)).into();
    for k in 0..=6 {
        let a = k as f32 / 6.0 * FRAC_PI_2;
        down.push(Vec3::new(beam - inboard * (1.0 - a.cos()), turn + (keel - turn) * a.sin(), z));
    }
    down
}

/// Everything on her that is painted, new or otherwise.
struct Locker {
    navy: Paint,
    cream: Paint,
    oxide: Paint,
    mustard: Paint,
    plate: Paint,
    rubber: Paint,
    steel: Paint,
    rope: Paint,
    orange: Paint,
    white: Paint,
}

fn setup(mut commands: Commands, world: Res<crate::Island>, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(deck) = &world.0.deck else {
        return;
    };
    let (hx, hz) = (deck.half.x, deck.half.y);
    let mut worn = |image: Image, rough: f32| materials.add(StandardMaterial { base_color_texture: Some(images.add(image)), perceptual_roughness: rough, reflectance: 0.35, ..default() });
    let (navy, cream) = (worn(paintwork::plating(NAVY, 0.3, 100), 0.55), worn(paintwork::plating(CREAM, 0.34, 200), 0.6));
    let (oxide, mustard) = (worn(paintwork::plating(OXIDE, 0.25, 300), 0.75), worn(paintwork::plating(MUSTARD, 0.45, 400), 0.6));
    let plate = worn(paintwork::plating(PLATE, 0.5, 500), 0.75);
    let (floor, side) = (worn(paintwork::deck(), 0.8), worn(paintwork::side(hz * 2.0, &PORTS), 0.55));
    let locker = Locker {
        navy,
        cream,
        oxide,
        mustard,
        plate,
        rubber: paint(&mut materials, 0x1b1d1e, 0.95),
        steel: paint(&mut materials, 0x868b89, 0.45),
        rope: paint(&mut materials, 0xa89468, 1.0),
        orange: paint(&mut materials, 0xd8642a, 0.65),
        white: paint(&mut materials, 0xe9e6dc, 0.7),
    };
    // The root sits on the middle of the floor; -z is towards the east slip
    // and +x to starboard of that course.
    let root = commands.spawn((Hull, Transform::default(), Visibility::Visible)).id();
    let mut hull = Yard::default();
    plates(&mut hull, &locker, &floor, &side, deck.half);
    for sx in [-1.0, 1.0] {
        bulwark(&mut hull, &locker, sx, deck.half);
    }
    let lens = paint(&mut materials, 0xe8e2c8, 0.2);
    for sz in [-1.0, 1.0] {
        frame(&mut hull, &locker, &lens, sz, deck.half);
    }
    hull.done(&mut commands, &mut meshes, root);

    let wire = meshes.add(Cylinder::new(0.014, 1.0).mesh().resolution(6).build());
    for east in [false, true] {
        for sx in [-1.0, 1.0] {
            commands.spawn((Wire(east, sx), Mesh3d(wire.clone()), MeshMaterial3d(locker.steel.clone()), Transform::default(), ChildOf(root)));
        }
        let sz = if east { -1.0 } else { 1.0 };
        let hinge = commands.spawn((Ramp(east), Transform::from_xyz(0.0, 0.0, sz * hz), Visibility::Visible, ChildOf(root))).id();
        ramp(&locker, sz, hx).done(&mut commands, &mut meshes, hinge);
    }
    let house = commands.spawn((Transform::from_xyz(-(hx + 1.14), 0.0, 0.2), Visibility::Visible, ChildOf(root))).id();
    wheelhouse(&mut commands, &mut meshes, &mut materials, &locker, house);
}

/// The hull and the floor: two sides that turn under, and a bottom that comes
/// up at each end so that she can put her chin on a slip.
fn plates(hull: &mut Yard, l: &Locker, floor: &Paint, side: &Paint, half: Vec2) {
    const FRAMES: usize = 22;
    let (hx, hz) = (half.x, half.y);
    let stations: Vec<Vec<Vec3>> = (0..=FRAMES).map(|k| section(hz * (2.0 * k as f32 / FRAMES as f32 - 1.0), half)).collect();
    for sx in [-1.0f32, 1.0] {
        let rows: Vec<Row> = stations.iter().map(|s| s.iter().map(|p| (Vec3::new(p.x * sx, p.y, p.z), Vec2::new(0.5 - sx * p.z / (hz * 2.0), -p.y / DEPTH))).collect()).collect();
        hull.0.add(side, skin(&rows, sx > 0.0), Transform::IDENTITY);
    }
    let across = |p: &Vec3, v: f32| [-1.0f32, 1.0].map(|sx| (Vec3::new(p.x * sx, p.y, p.z), Vec2::new(p.x * sx, v) / SHEET)).to_vec();
    let bottom: Vec<Row> = stations.iter().map(|s| across(&s[s.len() - 1], s[0].z)).collect();
    hull.0.add(&l.oxide, skin(&bottom, false), Transform::IDENTITY);
    for (end, sz) in [(0, -1.0f32), (FRAMES, 1.0)] {
        let rows: Vec<Row> = stations[end].iter().map(|p| across(p, -p.y)).collect();
        hull.0.add(&l.navy, skin(&rows, sz > 0.0), Transform::IDENTITY);
        // Rubber where she touches the quay.
        for x in [-1.9, -0.65, 0.65, 1.9] {
            hull.slab(&l.rubber, [0.5, 0.34, 0.1], [x, -0.36, sz * (hz + 0.03)]);
        }
    }
    let lane: [Row; 2] = [-1.0f32, 1.0].map(|z| [-1.0f32, 1.0].map(|x| (Vec3::new(x * hx, 0.0, z * hz), Vec2::new(0.5 + x * hx / 5.4, z * hz / 5.4))).to_vec());
    hull.0.add(floor, skin(&lane, true), Transform::IDENTITY);
}

/// One side of her from the deck up, and what hangs over it.
fn bulwark(hull: &mut Yard, l: &Locker, sx: f32, half: Vec2) {
    let (hx, hz) = (half.x, half.y);
    let (beam, x) = (hx + 0.17, sx * (hx + 0.09));
    // A rubbing strake the length of her, and tyres over it.
    hull.bar(&l.rubber, Vec3::new(sx * (beam + 0.02), -0.2, -hz), Vec3::new(sx * (beam + 0.02), -0.2, hz), 0.085);
    for z in [-5.2f32, -3.5, 3.5, 5.2] {
        let drop = 0.06 * (z * 7.3).sin();
        hull.hoop(&l.rubber, 0.24, 0.105, Transform::from_xyz(sx * (beam + 0.12), -0.62 + drop, z).with_rotation(Quat::from_rotation_z(FRAC_PI_2) * Quat::from_rotation_y(z)));
        for lean in [-0.09, 0.09] {
            hull.bar(&l.rope, Vec3::new(sx * (beam + 0.12), -0.4 + drop, z), Vec3::new(sx * (hx + 0.2), 0.42, z + lean), 0.014);
        }
    }
    // The wall, inside and out, under a pipe rail that lifts at the ends.
    const PANELS: usize = 14;
    let line: Vec<f32> = (0..=PANELS).map(|k| hz * (2.0 * k as f32 / PANELS as f32 - 1.0)).collect();
    for out in [-1.0f32, 1.0] {
        let rows: Vec<Row> = line.iter().map(|z| [sheer(*z, hz), -0.06].map(|y| (Vec3::new(x + out * 0.04, y, *z), Vec2::new(*z, -y) / SHEET)).to_vec()).collect();
        hull.0.add(&l.cream, skin(&rows, out > 0.0), Transform::IDENTITY);
    }
    for w in line.windows(2) {
        hull.bar(&l.mustard, Vec3::new(x, sheer(w[0], hz) + 0.02, w[0]), Vec3::new(x, sheer(w[1], hz) + 0.02, w[1]), 0.062);
    }
    // The sloped foot the wheels ride up before they reach it.
    let (run, rise) = (0.37f32, BULWARK);
    hull.leant(&l.plate, [run.hypot(rise), 0.04, hz * 2.0], Transform::from_xyz(sx * (hx - 0.08 - run * 0.5), rise * 0.5, 0.0).with_rotation(Quat::from_rotation_z(sx * (rise / run).atan())));
    // Stays, so that the wall reads as built and not poured.
    for z in &line[1..PANELS] {
        let tall = sheer(*z, hz);
        hull.slab(&l.cream, [0.09, tall - 0.06, 0.035], [sx * (hx + 0.01), tall * 0.5, *z]);
    }
    // Her side is the same picture seen from either hand, so its ports run
    // the other way to starboard.
    for z in PORTS.map(|z| -sx * z) {
        hull.slab(&l.rubber, [0.1, 0.13, 0.5], [x, 0.1, z]);
        hull.slab(&l.cream, [0.13, 0.03, 0.58], [x, 0.19, z]);
    }
    // Bitts on the shoulders, with a turn of rope left on some of them.
    for sz in [-1.0f32, 1.0] {
        let at = Vec3::new(sx * (beam + 0.13), 0.12, sz * (hz - 0.45));
        hull.slab(&l.navy, [0.26, 0.06, 0.62], [at.x, 0.0, at.z]);
        for dz in [-0.16, 0.16] {
            hull.bar(&l.steel, at + Vec3::new(0.0, -0.12, dz), at + Vec3::new(0.0, 0.2, dz), 0.055);
        }
        if sx * sz > 0.0 {
            for k in 0..3 {
                hull.hoop(&l.rope, 0.08, 0.02, Transform::from_translation(at + Vec3::new(0.0, -0.04 + 0.05 * k as f32, 0.16)));
            }
        }
    }
}

/// The frame over one end, to wind the ramp up from.
fn frame(hull: &mut Yard, l: &Locker, lens: &Paint, sz: f32, half: Vec2) {
    let (hx, hz) = (half.x, half.y);
    let z = sz * (hz - 0.16);
    for sx in [-1.0f32, 1.0] {
        let x = sx * (hx + 0.1);
        hull.slab(&l.mustard, [0.17, FRAME + 0.5, 0.2], [x, FRAME * 0.5 - 0.15, z]);
        hull.bar(&l.mustard, Vec3::new(x, 2.1, z), Vec3::new(x, sheer(hz - 1.7, hz), z - sz * 1.5), 0.05);
        hull.leant(&l.mustard, [0.6, 0.09, 0.12], Transform::from_xyz(sx * (hx - 0.13), FRAME - 0.28, z).with_rotation(Quat::from_rotation_z(-sx * 0.8)));
        // A wheel for the wire to run over.
        hull.fit(&l.steel, Cylinder::new(0.13, 0.05).mesh().resolution(16).build(), Transform::from_xyz(sx * (hx - 0.35), FRAME - 0.16, z + sz * 0.13).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    }
    hull.slab(&l.mustard, [hx * 2.0 + 0.4, 0.2, 0.18], [0.0, FRAME, z]);
    // Two lamps that look down on the deck.
    for x in [-0.8, 0.8] {
        let down = Quat::from_rotation_x(sz * 0.6);
        hull.leant(&l.rubber, [0.26, 0.16, 0.12], Transform::from_xyz(x, FRAME - 0.2, z - sz * 0.1).with_rotation(down));
        hull.leant(lens, [0.21, 0.11, 0.02], Transform::from_xyz(x, FRAME - 0.235, z - sz * 0.152).with_rotation(down));
    }
}

/// A ramp, lying out flat from its hinge.
fn ramp(l: &Locker, sz: f32, hx: f32) -> Yard {
    let mut ramp = Yard::default();
    let wide = hx * 2.0 - 0.5;
    ramp.slab(&l.plate, [wide, 0.05, RAMP], [0.0, 0.04, sz * RAMP * 0.5]);
    // Bars for wheels to bite, and the ribs that keep it straight.
    for k in 0..9 {
        ramp.slab(&l.steel, [wide - 0.24, 0.02, 0.035], [0.0, 0.072, sz * (0.16 + k as f32 * 0.2)]);
    }
    for k in -3..=3 {
        ramp.slab(&l.oxide, [0.06, 0.12, RAMP - 0.2], [k as f32 * 0.76, -0.04, sz * RAMP * 0.5]);
    }
    for sx in [-1.0, 1.0] {
        let x = sx * (hx - 0.3);
        ramp.slab(&l.mustard, [0.09, 0.2, RAMP], [x, 0.09, sz * RAMP * 0.5]);
        ramp.bar(&l.steel, Vec3::new(x - 0.12, 0.12, sz * 1.72), Vec3::new(x + 0.12, 0.12, sz * 1.72), 0.03);
    }
    ramp.slab(&l.oxide, [wide + 0.05, 0.1, 0.07], [0.0, 0.03, sz * RAMP]);
    ramp.bar(&l.steel, Vec3::new(-wide * 0.5, 0.0, 0.0), Vec3::new(wide * 0.5, 0.0, 0.0), 0.05);
    ramp
}

/// The wheelhouse, out over the water on the port side: a step up from the
/// bulwark, windows that look both ways, and what lives round it.
fn wheelhouse(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, l: &Locker, house: Entity) {
    let mut h = Yard::default();
    let v = Vec3::new;
    let here = Transform::IDENTITY;
    h.fit(&l.navy, shell(&[[-0.62, 0.78, 1.7], [-0.05, 0.98, 2.35]], 0.2), here);
    h.fit(&l.plate, shell(&[[-0.05, 1.0, 2.38], [0.0, 1.0, 2.38]], 0.2), here);
    for z in [-1.4, 0.0, 1.4] {
        h.bar(&l.navy, v(0.94, -1.35, z), v(-0.5, -0.5, z), 0.06);
    }
    // Hull colour to the sill and cream above, leaning out to shed the rain.
    let (sill, eaves, lean) = (1.0, 2.18, 0.2);
    h.fit(&l.navy, shell(&[[0.0, 0.76, 1.42], [sill - 0.06, 0.76, 1.42]], 0.16), here);
    h.fit(&l.mustard, shell(&[[sill - 0.06, 0.785, 1.445], [sill + 0.02, 0.785, 1.445]], 0.17), here);
    h.fit(&l.cream, shell(&[[sill + 0.02, 0.76, 1.42], [eaves, 0.76, 1.42 + lean]], 0.16), here);
    h.fit(&l.mustard, shell(&[[eaves, 0.94, 1.86], [eaves + 0.05, 0.97, 1.9], [eaves + 0.12, 0.9, 1.8]], 0.22), here);

    // Windows let into black rubber. One is made lying down with its face up,
    // its width along x and its height along z, and stood up where it goes.
    let glass = materials.add(StandardMaterial { base_color: srgb(0x1e2e36), perceptual_roughness: 0.08, reflectance: 0.7, ..default() });
    let mut panes = Yard::default();
    let up = Quat::from_rotation_x(FRAC_PI_2);
    let mut lights: Vec<(Vec3, Quat, Vec2)> = Vec::new();
    for sz in [-1.0f32, 1.0] {
        let turn = Quat::from_rotation_y(if sz > 0.0 { 0.0 } else { PI }) * Quat::from_rotation_x(FRAC_PI_2 + (lean / (eaves - sill)).atan());
        lights.extend([-0.33, 0.33].map(|x| (v(x, 1.61, sz * (1.42 + lean * 0.5)), turn, Vec2::new(0.56, 0.74))));
    }
    lights.extend([-0.82, 0.0, 0.82].map(|z| (v(-0.76, 1.61, z), Quat::from_rotation_y(-FRAC_PI_2) * up, Vec2::new(0.62, 0.74))));
    lights.extend([-0.86, -0.1].map(|z| (v(0.76, 1.61, z), Quat::from_rotation_y(FRAC_PI_2) * up, Vec2::new(0.62, 0.74))));
    // The one in the door.
    lights.push((v(0.795, 1.52, 0.82), Quat::from_rotation_y(FRAC_PI_2) * up, Vec2::new(0.3, 0.46)));
    for (at, turn, size) in lights {
        let set = Transform::from_translation(at).with_rotation(turn);
        let (x, z) = (size.x * 0.5, size.y * 0.5);
        h.fit(&l.rubber, shell(&[[-0.02, x + 0.035, z + 0.035], [0.022, x + 0.035, z + 0.035]], 0.075), set);
        panes.fit(&glass, shell(&[[-0.02, x, z], [0.03, x, z]], 0.06), set);
    }
    // The door is on the side towards the deck, with a gate in the bulwark
    // to get to it by.
    h.slab(&l.mustard, [0.05, 1.86, 0.66], [0.765, 1.0, 0.82]);
    h.bar(&l.steel, v(0.83, 1.02, 1.05), v(0.83, 1.18, 1.05), 0.018);
    h.slab(&l.mustard, [0.115, 0.68, 0.7], [1.05, 0.46, 0.82]);

    // On the roof: a panel, the radar, a horn, a mast with the lamp and a flag.
    let top = eaves + 0.12;
    let cells = paint(materials, 0x15233a, 0.2);
    let tilt = Quat::from_rotation_x(0.2);
    h.leant(&l.steel, [1.3, 0.035, 1.24], Transform::from_xyz(0.0, top + 0.19, 0.95).with_rotation(tilt));
    for x in [-0.32, 0.32] {
        for z in [-0.29, 0.29] {
            h.leant(&cells, [0.6, 0.02, 0.56], Transform::from_translation(v(x, top + 0.19, 0.95) + tilt * v(0.0, 0.024, z)).with_rotation(tilt));
        }
    }
    for x in [-0.55, 0.55] {
        h.bar(&l.steel, v(x, top - 0.02, 0.5), v(x, top + 0.28, 0.5), 0.018);
        h.bar(&l.steel, v(x, top - 0.02, 1.4), v(x, top + 0.1, 1.4), 0.018);
    }
    h.bar(&l.cream, v(0.0, top - 0.05, -0.55), v(0.0, top + 1.75, -0.55), 0.045);
    h.bar(&l.cream, v(-0.5, top + 1.05, -0.55), v(0.5, top + 1.05, -0.55), 0.025);
    for s in [-1.0, 1.0] {
        h.bar(&l.steel, v(s * 0.5, top + 1.05, -0.55), v(s * 0.75, top - 0.02, -0.55 + 0.3 * s), 0.008);
    }
    h.leant(&l.white, [1.05, 0.09, 0.1], Transform::from_xyz(0.0, top + 0.78, -0.72).with_rotation(Quat::from_rotation_y(0.5)));
    h.slab(&l.white, [0.2, 0.14, 0.24], [0.0, top + 0.68, -0.68]);
    h.fit(&l.steel, Cone { radius: 0.09, height: 0.3 }.mesh().resolution(14).build(), Transform::from_xyz(0.42, top + 0.1, -1.35).with_rotation(up));
    // Her stack, sooty at the lip.
    let stack = Transform::from_xyz(-0.55, 0.0, 1.98);
    h.fit(&l.navy, shell(&[[0.0, 0.2, 0.2], [2.45, 0.2, 0.2]], 0.17), stack);
    h.fit(&l.mustard, shell(&[[2.45, 0.21, 0.21], [2.72, 0.21, 0.21]], 0.18), stack);
    h.fit(&l.rubber, shell(&[[2.72, 0.16, 0.16], [2.98, 0.16, 0.16]], 0.14), stack);
    // Rails round the platform.
    for sz in [-1.0f32, 1.0] {
        let far = v(-0.92, 0.0, sz * 2.26);
        for y in [Vec3::Y * 0.5, Vec3::Y * 0.95] {
            h.bar(&l.mustard, v(0.85, 0.0, sz * 2.26) + y, far + y, 0.025);
            h.bar(&l.mustard, far + y, v(-0.92, 0.0, sz * 1.64) + y, 0.025);
        }
        for p in [v(0.0, 0.0, sz * 2.26), far, v(-0.92, 0.0, sz * 1.64)] {
            h.bar(&l.mustard, p, p + Vec3::Y * 0.97, 0.028);
        }
    }

    // A lifebuoy by the door, and what has collected on the platform: fish
    // boxes, a float, a coil of rope, and somebody's geranium.
    h.hoop(&l.orange, 0.24, 0.062, Transform::from_xyz(0.81, 0.62, -0.5).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    for k in 0..4 {
        let a = (k as f32 + 0.5) / 4.0 * TAU;
        h.slab(&l.white, [0.075, 0.14, 0.14], [0.81, 0.62 + 0.24 * a.sin(), -0.5 + 0.24 * a.cos()]);
    }
    for (hex, y, turn) in [(0x3f7d95, 0.12, 0.06), (0xb8b09a, 0.36, -0.1)] {
        let tub = paint(materials, hex, 0.8);
        h.fit(&tub, shell(&[[-0.11, 0.25, 0.36], [0.11, 0.28, 0.4]], 0.05), Transform::from_xyz(0.2, y, 1.84).with_rotation(Quat::from_rotation_y(FRAC_PI_2 + turn)));
    }
    h.fit(&l.orange, Sphere::new(0.17).mesh().uv(16, 10), Transform::from_xyz(-0.7, 0.2, -1.86));
    for k in 0..4 {
        h.hoop(&l.rope, 0.2 - 0.012 * k as f32, 0.026, Transform::from_xyz(0.2, 0.03 + 0.046 * k as f32, -1.88));
    }
    let (clay, leaf, bloom) = (paint(materials, 0x9c5a3c, 0.95), paint(materials, 0x4c6f3a, 0.9), paint(materials, 0xc03a3a, 0.9));
    let pot = v(0.84, 0.0, 1.5);
    h.fit(&clay, shell(&[[0.0, 0.07, 0.07], [0.16, 0.1, 0.1]], 0.068), Transform::from_translation(pot));
    for k in 0..12 {
        let (a, r, flower) = (k as f32 * 2.4, 0.03 + 0.009 * k as f32, k % 3 == 2);
        let at = pot + v(r * a.cos(), if flower { 0.32 } else { 0.21 + 0.03 * (k % 4) as f32 }, r * a.sin());
        h.fit(if flower { &bloom } else { &leaf }, Sphere::new(0.05).mesh().uv(8, 6), Transform::from_translation(at).with_scale(v(1.2, 0.65, 1.2)));
    }
    h.done(commands, meshes, house);
    for (paint, mesh) in panes.0.into_parts() {
        commands.spawn((NightGlass, Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint), Transform::IDENTITY, ChildOf(house)));
    }

    let mut lit = |hex: u32, glow: f32| materials.add(StandardMaterial { base_color: srgb(hex), emissive: srgb(hex).to_linear() * glow, ..default() });
    for (hex, x) in [(0xd02a22, -0.86), (0x1f9a5a, 0.86)] {
        commands.spawn((Mesh3d(meshes.add(Sphere::new(0.06))), MeshMaterial3d(lit(hex, 2.0)), Transform::from_xyz(x, top + 0.02, -1.72), ChildOf(house)));
    }
    let lamp = lit(0x6a5a30, 0.0);
    commands.spawn((Beacon, Mesh3d(meshes.add(Sphere::new(0.13))), MeshMaterial3d(lamp), Transform::from_xyz(0.0, top + 1.84, -0.55), ChildOf(house)));
    commands.spawn((Beacon, PointLight { color: srgb(0xffb040), intensity: 0.0, range: 30.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, top + 2.0, -0.55), ChildOf(house)));

    // A flag that has been out in everything: a bird's white on the sea's blue.
    let flag = commands.spawn((Flag, Transform::from_xyz(0.0, top + 1.62, -0.55), Visibility::Inherited, ChildOf(house))).id();
    for (hex, from, to) in [(0x2f6f86, 0.0, 0.4), (0xe9e2cf, 0.4, 0.7)] {
        let cloth = materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: 0.95, double_sided: true, cull_mode: None, ..default() });
        let rows: Vec<Row> = (0..=8)
            .map(|k| {
                let x = mix(from, to, k as f32 / 8.0);
                let wave = 0.06 * x.sqrt() * (x * 13.0).sin();
                [0.0, -0.21, -0.42].map(|y| (v(x, y * (1.0 - 0.12 * x) - 0.1 * x * x, wave + 0.06 * y * x), Vec2::ZERO)).to_vec()
            })
            .collect();
        commands.spawn((Mesh3d(meshes.add(skin(&rows, false))), MeshMaterial3d(cloth), Transform::IDENTITY, ChildOf(flag)));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sync(
    play: Res<crate::Play>,
    world: Res<crate::Island>,
    air: Res<Air>,
    mut hull: Query<&mut Transform, (With<Hull>, Without<Ramp>)>,
    mut ramps: Query<(&Ramp, &mut Transform), Without<Hull>>,
    mut wires: Query<(&Wire, &mut Transform), (Without<Hull>, Without<Ramp>)>,
    mut flags: Query<&mut Transform, (With<Flag>, Without<Hull>, Without<Ramp>, Without<Wire>)>,
    beacons: Query<&MeshMaterial3d<StandardMaterial>, With<Beacon>>,
    mut glow: Query<&mut PointLight, With<Beacon>>,
    glass: Query<&MeshMaterial3d<StandardMaterial>, With<NightGlass>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<(u8, bool)>,
    cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Hull>, Without<Ramp>, Without<Wire>, Without<Flag>)>,
) {
    let Some(deck) = &world.0.deck else {
        return;
    };
    let ferry = play.game.ferry;
    let (c, axis) = (deck.centre() + ferry.velocity(deck) * play.game.lead(), deck.axis());
    // A slow lift and settle under way, small enough that the wheels do not mind.
    let swell = ferry.way * 0.03 * ((play.game.clock / 30.0 * 1.3) as f32).sin();
    for mut t in &mut hull {
        // Seen from the far shore, the boat crosses in steps too small to see.
        let to = Transform::from_xyz(c.x, deck.height + swell, c.y).looking_to(Vec3::new(axis.x, 0.0, axis.y), Vec3::Y);
        let far = cam.0.translation.distance(to.translation) > 150.0 && play.shot.is_none();
        t.settle_within(to, if far { unseen(cam.0, cam.1, to.translation) } else { 0.0 });
    }
    // The east ramp lies out along -Z and the west one along +Z: each turns
    // about its hinge the way that lifts its far edge.
    let hung = |east: bool| {
        let sz = if east { -1.0 } else { 1.0 };
        (sz, Quat::from_rotation_x(-sz * ferry.ramps[east as usize] * RAISED))
    };
    for (ramp, mut t) in &mut ramps {
        let now = *t;
        t.settle(Transform { rotation: hung(ramp.0).1, ..now });
    }
    for (wire, mut t) in &mut wires {
        let (sz, turn) = hung(wire.0);
        let x = wire.1 * (deck.half.x - 0.35);
        let lug = turn * Vec3::new(0.0, 0.12, sz * 1.72);
        t.settle(between(Vec3::new(x, FRAME - 0.04, sz * (deck.half.y + 0.09)), Vec3::new(x, lug.y, lug.z + sz * deck.half.y)));
    }
    // The flag stands out in what wind there is, less what she makes by going.
    let blow = Vec2::new(air.wind.x, air.wind.y) - ferry.velocity(deck);
    let (across, aft) = (axis.x * blow.y - axis.y * blow.x, -axis.dot(blow));
    let flutter = 0.09 * (air.drift.z * 7.0).sin() + 0.06 * (air.drift.z * 11.3).sin();
    for mut t in &mut flags {
        let now = *t;
        t.settle(Transform { rotation: Quat::from_rotation_y((-aft).atan2(across) + flutter), ..now });
    }
    // The lamp flashes amber before sailing and burns white after dark.
    let dark = sun_height(play.game.minute_of_day()) - play.game.sky.gloom() < DUSK;
    let flash = ferry.warning() && (play.game.clock / 30.0).rem_euclid(1.0) < 0.5;
    let state = (if flash { 2 } else { dark as u8 }, dark);
    if *last == state {
        return;
    }
    *last = state;
    for handle in &beacons {
        if let Some(m) = materials.get_mut(&handle.0) {
            (m.base_color, m.emissive) = match state.0 {
                2 => (srgb(0xffb040), LinearRgba::rgb(14.0, 6.0, 0.6)),
                1 => (srgb(0xf4f1e6), LinearRgba::rgb(5.0, 4.8, 4.2)),
                _ => (srgb(0x6a5a30), LinearRgba::BLACK),
            };
        }
    }
    for mut light in &mut glow {
        light.intensity = match state.0 {
            2 => 90_000.0,
            1 => 25_000.0,
            _ => 0.0,
        };
    }
    for handle in &glass {
        if let Some(m) = materials.get_mut(&handle.0) {
            m.emissive = if dark { LinearRgba::rgb(2.2, 1.3, 0.45) } else { LinearRgba::BLACK };
        }
    }
}
