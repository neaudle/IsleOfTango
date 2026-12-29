// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The grass and flowers standing within a stone's throw of the camera.
//! They grow only where the world says there is turf, in the colour it
//! gives the ground there, and lie down in the marks that the wheels feel,
//! so a line driven across a meadow stays to be seen and followed home.
//!
//! A worker thread grows them a square at a time. The squares close by have
//! a second, thicker helping. `turf.wgsl` does all the moving.

use crate::grain::{Air, Grain};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use tango_core::marks::{CHUNK, N};
use tango_core::noise::{fbm, mix, noise, rand01, smoothstep};
use tango_core::world::{Surface, World};

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("7c24ad90-13e5-4f6b-8b02-c6d95a1ef378");

/// How far off the last blade stands, and how far the thick growth goes, m.
const FAR: f32 = 27.0;
const NEAR: f32 = 11.0;
/// Points along a side at which the ground of one square is looked at:
/// the terrain's own finest grid.
const TAPS: usize = 33;
/// Plants to a square metre, far and near.
const THIN: f32 = 22.0;
const THICK: f32 = 85.0;

/// The picture of pressed turf: squares to a side, and points to a square.
/// It goes round and round the world (`WINDOW` in `turf.wgsl` is its width).
const SQUARES: usize = 8;
const POINTS: usize = N / 2;
const SIDE: usize = SQUARES * POINTS;

type At = (i32, i32);

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Blades {
    /// What the grass parts round: x z, how wide, and whether it is there.
    #[uniform(99)]
    bodies: [Vec4; 2],
    #[uniform(100)]
    air: Air,
    #[texture(101, visibility(vertex, fragment))]
    #[sampler(102, visibility(vertex, fragment))]
    pressed: Handle<Image>,
    #[texture(103)]
    #[sampler(104)]
    cloud: Handle<Image>,
    #[texture(105)]
    #[sampler(106)]
    cover: Handle<Image>,
}

impl MaterialExtension for Blades {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

type Grass = ExtendedMaterial<StandardMaterial, Blades>;

#[derive(Resource)]
pub struct Turf {
    ask: Sender<(At, bool)>,
    done: Mutex<Receiver<(At, bool, Option<Mesh>)>>,
    material: Handle<Grass>,
    pressed: Handle<Image>,
    /// Squares grown or asked for, thin and thick. `None` is on its way,
    /// or bare.
    grown: HashMap<(At, bool), Option<Entity>>,
    owed: usize,
    /// Which square each part of the picture shows, and as of when.
    shown: Vec<Option<(At, u32)>>,
}

impl Turf {
    pub fn busy(&self) -> bool {
        self.owed > 0
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Grass>::default());
    let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(SHADER.id(), Shader::from_wgsl(include_str!("turf.wgsl"), "turf.wgsl"));
    app.add_systems(Startup, setup).add_systems(Update, (follow, lie, blow).chain().in_set(crate::Stage::Surroundings).after(crate::sky::sync));
}

fn setup(mut commands: Commands, world: Res<crate::Island>, grain: Res<Grain>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<Grass>>) {
    let (ask, asked) = channel::<(At, bool)>();
    let (send, done) = channel();
    let world: Arc<World> = world.0.clone();
    std::thread::spawn(move || {
        while let Ok((at, thick)) = asked.recv() {
            if send.send((at, thick, grow(&world, at, thick))).is_err() {
                break;
            }
        }
    });
    let size = Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: 1 };
    let mut pressed = Image::new_fill(size, TextureDimension::D2, &[0], TextureFormat::R8Unorm, RenderAssetUsages::default());
    pressed.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    let pressed = images.add(pressed);
    let material = materials.add(Grass {
        // Seen from both sides, and lit like the ground it stands on from either.
        base: StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, reflectance: 0.15, cull_mode: None, ..default() },
        extension: Blades { bodies: default(), air: default(), pressed: pressed.clone(), cloud: grain.cloud.clone(), cover: grain.cover.clone() },
    });
    commands.insert_resource(Turf { ask, done: Mutex::new(done), material, pressed, grown: HashMap::default(), owed: 0, shown: vec![None; SQUARES * SQUARES] });
}

fn corner(at: At) -> Vec2 {
    Vec2::new(at.0 as f32, at.1 as f32) * CHUNK
}

fn hex(c: u32) -> [f32; 3] {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| mix(a[i], b[i], t))
}

#[derive(Default)]
struct Bed {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    /// Height above the root, the plant's own number.
    own: Vec<[f32; 2]>,
    roots: Vec<[f32; 2]>,
    colours: Vec<[f32; 4]>,
}

/// Where a plant stands and what it leans its light on.
struct Root {
    at: Vec3,
    normal: Vec3,
    own: f32,
}

impl Bed {
    /// One corner of a leaf, `off` from its root.
    fn point(&mut self, root: &Root, off: Vec3, c: [f32; 3]) {
        self.positions.push((root.at + off).to_array());
        self.normals.push(root.normal.to_array());
        self.own.push([off.y, root.own]);
        self.roots.push([root.at.x, root.at.z]);
        self.colours.push([c[0].max(0.0).powf(2.2), c[1].max(0.0).powf(2.2), c[2].max(0.0).powf(2.2), 1.0]);
    }

    fn blade(&mut self, root: &Root, foot: Vec3, tip: Vec3, wide: f32, low: [f32; 3], high: [f32; 3]) {
        let side = Vec3::new(-(tip.z - foot.z), 0.0, tip.x - foot.x).normalize_or(Vec3::X) * wide * 0.5;
        self.point(root, foot - side, low);
        self.point(root, foot + side, low);
        self.point(root, tip, high);
    }

    /// A stem with a head of petals facing the sky.
    fn flower(&mut self, root: &Root, tall: f32, size: f32, petals: i32, petal: [f32; 3], heart: [f32; 3], green: [f32; 3], turn: f32) {
        let top = Vec3::new(turn.cos() * 0.015, tall, turn.sin() * 0.015);
        self.blade(root, Vec3::ZERO, top, 0.006, green.map(|v| v * 0.7), green);
        for k in 0..petals {
            let a = turn + k as f32 / petals as f32 * std::f32::consts::TAU;
            let (out, side) = (Vec3::new(a.cos(), 0.25, a.sin()) * size, Vec3::new(-a.sin(), 0.0, a.cos()) * size * 0.5);
            self.point(root, top, heart);
            self.point(root, top + out + side, petal);
            self.point(root, top + out - side, petal);
        }
    }

    fn mesh(self) -> Option<Mesh> {
        let n = self.positions.len() as u32;
        (n > 0).then(|| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.own)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.roots)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colours)
                .with_inserted_indices(Indices::U32((0..n).collect()))
        })
    }
}

/// Everything standing in one square of ground, measured from its corner.
fn grow(world: &World, at: At, thick: bool) -> Option<Mesh> {
    let from = corner(at);
    let step = CHUNK / (TAPS - 1) as f32;
    // How readily grass takes here, and how much of it is sedge in a bog.
    let takes = |g: &tango_core::world::Ground| {
        let share = |s: Surface| if g.surface == s { g.paved } else { 0.0 } + if g.beside == s { 1.0 - g.paved } else { 0.0 };
        // Rock shows sharp-edged from about a half: nothing grows out of it.
        let soil = 1.0 - smoothstep(0.3, 0.5, g.stone);
        if g.water.is_some() { (0.0, 0.0) } else { (share(Surface::Grass) * soil, share(Surface::Mud)) }
    };
    let taps: Vec<_> = (0..TAPS * TAPS)
        .map(|k| {
            let (x, z) = (from.x + (k % TAPS) as f32 * step, from.y + (k / TAPS) as f32 * step);
            let g = world.land(x, z);
            let (turf, bog) = takes(&g);
            (world.untrodden(x, z), turf, bog, world.colour(x, z, &g), world.habitat(x, z))
        })
        .collect();
    if taps.iter().all(|t| t.1 + t.2 < 0.3) {
        return None;
    }
    let kept = world.settled(from + CHUNK * 0.5);
    let mut bed = Bed::default();
    let count = (CHUNK * CHUNK * if thick { THICK } else { THIN }) as i32;
    let id = at.0.wrapping_mul(7919) ^ at.1;
    for k in 0..count {
        let r = |salt: u32| rand01(k, id, world.seed ^ (if thick { 8200 } else { 8100 } + salt));
        let (gx, gz) = (r(0) * (TAPS - 1) as f32, r(1) * (TAPS - 1) as f32);
        let (ix, iz) = ((gx as usize).min(TAPS - 2), (gz as usize).min(TAPS - 2));
        let (fx, fz) = (gx - ix as f32, gz - iz as f32);
        let tap = |dx: usize, dz: usize| &taps[(iz + dz) * TAPS + ix + dx];
        let (_, mut turf, mut bog, ground, here) = *tap(fx.round() as usize, fz.round() as usize);
        // On a verge the nearest tap is not near enough.
        if [tap(0, 0), tap(1, 0), tap(0, 1), tap(1, 1)].iter().any(|t| (t.1 + t.2 - turf - bog).abs() > 0.05) {
            (turf, bog) = takes(&world.land(from.x + gx * step, from.y + gz * step));
        }
        if r(2) > smoothstep(0.35, 0.8, turf + bog) {
            continue;
        }
        // On the very triangles the terrain is drawn with.
        let (a, b, c, d) = (tap(0, 0).0, tap(1, 0).0, tap(0, 1).0, tap(1, 1).0);
        let y = if fx + fz < 1.0 { a + (b - a) * fx + (c - a) * fz } else { d + (c - d) * (1.0 - fx) + (b - d) * (1.0 - fz) };
        let normal = Vec3::new(a - b, step, a - c).normalize();
        let (x, z) = (gx * step, gz * step);
        let (wx, wz) = (from.x + x, from.y + z);
        if world.under_house(wx, wz, 0.03) {
            continue;
        }
        // Bare on the high scree, thin on the tops, deep where water seeps.
        let high = smoothstep(140.0, 330.0, y);
        // Little comes up through needles, in the shade.
        if r(3) < (high * 0.85).max(here.wood * 0.8) {
            continue;
        }
        let lush = 0.4 + 0.35 * fbm(wx / 9.0, wz / 9.0, 2, world.seed ^ 8001) + 0.45 * here.meadow - 0.3 * here.heath;
        let root = Root { at: Vec3::new(x, y - 0.004, z), normal, own: r(4) };
        let turn = r(5) * std::f32::consts::TAU;
        let tall = if kept { 0.055 } else { mix(0.065, 0.17, smoothstep(0.25, 0.75, lush)) } * (0.7 + 0.6 * r(6)) * (1.0 - 0.4 * high);

        // Flowers keep company: each sort has its own patches, in the
        // country that suits it.
        let patch = |salt: u32, size: f32| noise(wx / size, wz / size, world.seed ^ salt);
        let green = blend(ground, hex(0x5c7a35), 0.5);
        if bog > 0.5 {
            if r(7) < 0.05 {
                // Cotton grass nods over the wet.
                bed.flower(&root, 0.13 + 0.06 * r(8), 0.022, 5, hex(0xf6f3ea), hex(0xe6dfcc), green, turn);
                continue;
            }
        } else if r(7) < 0.15 * here.meadow * smoothstep(0.0, 0.4, patch(8011, 11.0)) {
            bed.flower(&root, tall + 0.03, 0.02, 5, hex(0xf2c22e), hex(0xd98a1c), green, turn);
            continue;
        } else if r(8) < 0.11 * (1.0 - here.heath) * (1.0 - here.fell) * smoothstep(0.02, 0.4, patch(8012, 14.0)) {
            bed.flower(&root, tall + 0.025, 0.024, 6, hex(0xf7f4ea), hex(0xe3c64a), green, turn);
            continue;
        } else if r(9) < 0.11 * here.heath.max(here.fell) * smoothstep(0.0, 0.4, patch(8013, 17.0)) {
            bed.flower(&root, tall + 0.04, 0.022, 5, blend(hex(0xc64f8f), hex(0xe58bb8), r(10)), hex(0x7d2e63), green, turn);
            continue;
        } else if !kept && r(11) < 0.07 * smoothstep(0.35, 0.55, here.wet) * smoothstep(0.05, 0.4, patch(8014, 23.0)) * (1.0 - high) {
            // Wild iris in the damp.
            bed.flower(&root, tall + 0.06, 0.034, 3, blend(hex(0x4a45b8), hex(0x7a62cf), r(10)), hex(0xe9d36a), green, turn);
            continue;
        }
        let dry = smoothstep(0.6, 1.05, r(12) + 0.35 * high + 0.15 * (0.5 - lush));
        let low = ground.map(|v| v * 0.6);
        let tip = blend(ground.map(|v| v * 1.32), hex(0xd6c27a), dry * 0.8);
        let wide = if thick { 0.011 } else { 0.018 } * (0.8 + 0.4 * r(13));
        for j in 0..3 {
            let s = |salt: u32| rand01(k * 3 + j, id, world.seed ^ (8300 + salt + thick as u32 * 50));
            let a = turn + (j as f32 + 0.6 * s(0)) * 2.1;
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let h = tall * (0.65 + 0.5 * s(1));
            bed.blade(&root, out * 0.008, out * h * (0.25 + 0.55 * s(2)) + Vec3::Y * h, wide, low, tip.map(|v| v * (0.88 + 0.24 * s(3))));
        }
    }
    bed.mesh()
}

/// Has the squares round the camera grown, and lets go of those behind.
fn follow(mut commands: Commands, focus: Res<crate::terrain::Focus>, mut turf: ResMut<Turf>, mut meshes: ResMut<Assets<Mesh>>) {
    let turf = &mut *turf;
    let off = |at: At| {
        let mid = corner(at) + CHUNK * 0.5;
        ((focus.0 - mid).abs() - CHUNK * 0.5).max(Vec2::ZERO).length()
    };
    let arrived: Vec<_> = turf.done.lock().map(|rx| rx.try_iter().take(6).collect()).unwrap_or_default();
    for (at, thick, mesh) in arrived {
        turf.owed -= 1;
        if let (Some(place), Some(mesh)) = (turf.grown.get_mut(&(at, thick)), mesh) {
            let from = corner(at);
            *place = Some(commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(turf.material.clone()), Transform::from_xyz(from.x, 0.0, from.y), NotShadowCaster)).id());
        }
    }
    // A camera flung across the island must not leave a trail of old orders.
    turf.grown.retain(|(at, thick), entity| {
        let keep = off(*at) < if *thick { NEAR } else { FAR } + CHUNK;
        if let (false, Some(entity)) = (keep, *entity) {
            commands.entity(entity).despawn();
        }
        keep
    });
    if turf.owed > 24 {
        return;
    }
    let (cx, cz) = tango_core::marks::chunk_of(focus.0);
    let reach = (FAR / CHUNK).ceil() as i32;
    let mut wanted: Vec<(f32, At, bool)> = Vec::new();
    for z in cz - reach..=cz + reach {
        for x in cx - reach..=cx + reach {
            for (thick, far) in [(false, FAR), (true, NEAR)] {
                let away = off((x, z));
                if away < far && !turf.grown.contains_key(&((x, z), thick)) {
                    wanted.push((away, (x, z), thick));
                }
            }
        }
    }
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, at, thick) in wanted {
        if turf.ask.send((at, thick)).is_ok() {
            turf.grown.insert((at, thick), None);
            turf.owed += 1;
        }
    }
}

/// Copies the marks round the camera into the picture the blades lie down by.
fn lie(world: Res<crate::Island>, focus: Res<crate::terrain::Focus>, mut turf: ResMut<Turf>, mut images: ResMut<Assets<Image>>) {
    let turf = &mut *turf;
    let marks = &world.0.marks;
    let (cx, cz) = tango_core::marks::chunk_of(focus.0 - CHUNK * 0.5);
    let half = SQUARES as i32 / 2;
    let mut stale: Vec<(usize, At, u32)> = Vec::new();
    for z in cz - half + 1..=cz + half {
        for x in cx - half + 1..=cx + half {
            let slot = z.rem_euclid(SQUARES as i32) as usize * SQUARES + x.rem_euclid(SQUARES as i32) as usize;
            let turn = marks.turn(x, z).unwrap_or(0);
            if turf.shown[slot] != Some(((x, z), turn)) {
                stale.push((slot, (x, z), turn));
            }
        }
    }
    if stale.is_empty() {
        return;
    }
    let Some(data) = images.get_mut(&turf.pressed).and_then(|image| image.data.as_mut()) else { return };
    for (slot, at, turn) in stale {
        let (left, top) = (slot % SQUARES * POINTS, slot / SQUARES * POINTS);
        for z in 0..POINTS {
            for x in 0..POINTS {
                let cell = |dx: usize, dz: usize| marks.cell(at.0 * N as i32 + (x * 2 + dx) as i32, at.1 * N as i32 + (z * 2 + dz) as i32);
                data[(top + z) * SIDE + left + x] = if turn == 0 { 0 } else { cell(0, 0).max(cell(1, 0)).max(cell(0, 1)).max(cell(1, 1)) };
            }
        }
        turf.shown[slot] = Some((at, turn));
    }
}

fn blow(play: Res<crate::Play>, air: Res<Air>, turf: Res<Turf>, mut materials: ResMut<Assets<Grass>>) {
    let Some(grass) = materials.get_mut(&turf.material) else { return };
    let body = |at: Vec3| Vec4::new(at.x, at.z, 0.36, 1.0);
    grass.extension.air = *air;
    grass.extension.bodies = [body(play.game.shown_rover().0), play.game.bot.as_ref().map_or(Vec4::ZERO, |bot| body(bot.rover.pos))];
    // Rain darkens it with the ground.
    let k = 1.0 - 0.3 * air.cover.w;
    grass.base.base_color = Color::srgb(k, k, k);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grass_grows_on_turf_and_never_on_the_road() {
        let world = World::new(42);
        let start = tango_core::marks::chunk_of(tango_core::island::START);
        assert!(grow(&world, start, true).is_none(), "the depot yard is asphalt");
        // Turf east of the yard.
        let at = tango_core::marks::chunk_of(tango_core::island::START + Vec2::new(26.0, 30.0));
        let mesh = grow(&world, at, true).unwrap();
        let read = |id: bevy::mesh::MeshVertexAttribute| match mesh.attribute(id).cloned() {
            Some(bevy::mesh::VertexAttributeValues::Float32x3(v)) => v.iter().map(|p| Vec3::from_array(*p)).collect::<Vec<_>>(),
            Some(bevy::mesh::VertexAttributeValues::Float32x2(v)) => v.iter().map(|p| Vec3::new(p[0], 0.0, p[1])).collect(),
            _ => panic!(),
        };
        let (points, roots, own) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_UV_1), read(Mesh::ATTRIBUTE_UV_0));
        assert!(points.len() > 3000);
        for ((p, root), own) in points.iter().zip(&roots).zip(&own).step_by(97) {
            let (x, z) = (corner(at).x + root.x, corner(at).y + root.z);
            assert!(matches!(world.land(x, z).surface, Surface::Grass | Surface::Mud) || world.land(x, z).paved < 0.7);
            assert!((p.y - own.x - world.untrodden(x, z)).abs() < 0.05, "rooted in the ground");
        }
    }
}
