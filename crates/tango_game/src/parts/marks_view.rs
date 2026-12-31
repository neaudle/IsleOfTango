// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Shows what has gone over the ground: tyre tracks, footprints, worn
//! paths, and paint. The marks are the ones the wheels feel (`tango_core::marks`).
//!
//! Every marked square of ground near the camera gets a thin patch lying on
//! the terrain, cut to the same triangles, with a picture of its marks on
//! it. The pictures are painted on a worker thread and only when the marks
//! in them have changed.

use crate::grain::picture;
use crate::focus::{At, Focus};
use crate::terrain::{COARSE, Draped, Ground, Lie, Stood};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageAddressMode;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::ExtendedMaterial;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use tango_core::marks::{self, CELL, CHUNK, N};
use tango_core::noise::{mix, smoothstep};
use tango_core::world::{Surface, World};

/// How far off marks are still drawn, m.
const FAR: f32 = 92.0;
/// Pictures asked for at once, and when a cut is waiting for them.
const BATCH: usize = 8;
const RUSH: usize = 32;
/// Within this a cut does wait for them, m.
const NEAR: f32 = 30.0;
/// Points to a side at which the look of the bare ground is sampled.
const TAPS: usize = 17;
/// How many times finer ground with paint on it is drawn.
const FINE: usize = 4;
/// Seconds between two pictures of ground that keeps changing.
const PACE: f32 = 0.06;

/// A picture lying on the ground, on whatever the rings make of it.
type Lain = ExtendedMaterial<StandardMaterial, Draped>;

struct Wanted {
    at: At,
    /// Which ring of the terrain it lies on, if its shape is wanted too.
    shape: Option<usize>,
    turn: u32,
}

struct Painted {
    at: At,
    turn: u32,
    shape: Option<(usize, Mesh)>,
    /// `None` while nothing in it is pressed.
    tone: Option<(Image, Image)>,
}

struct Patch {
    entity: Entity,
    mesh: Handle<Mesh>,
    material: Handle<Lain>,
    tone: Handle<Image>,
    relief: Handle<Image>,
    level: usize,
    turn: u32,
    age: f32,
}

#[derive(Resource)]
pub struct Patches {
    ask: Sender<Vec<Wanted>>,
    done: Mutex<Receiver<Vec<Painted>>>,
    busy: bool,
    all: HashMap<At, Patch>,
    wet: f32,
}

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Lain>::default());
    app.add_systems(Startup, setup).add_systems(Update, follow.in_set(crate::Stage::Surroundings).after(crate::terrain::follow));
}

fn setup(mut commands: Commands, world: Res<crate::Island>) {
    let (ask, asked) = channel::<Vec<Wanted>>();
    let (send, done) = channel();
    let world: Arc<World> = world.0.clone();
    std::thread::spawn(move || {
        let mut grounds: HashMap<At, Vec<(Surface, [f32; 3])>> = HashMap::default();
        while let Ok(batch) = asked.recv() {
            if grounds.len() > 2000 {
                grounds.clear();
            }
            let painted = batch
                .into_iter()
                .map(|w| Painted {
                    at: w.at,
                    turn: w.turn,
                    shape: w.shape.map(|level| (level, drape(&world, w.at, level))),
                    tone: paint(&world, w.at, grounds.entry(w.at).or_insert_with(|| bare(&world, w.at))),
                })
                .collect();
            if send.send(painted).is_err() {
                break;
            }
        }
    });
    commands.insert_resource(Patches { ask, done: Mutex::new(done), busy: false, all: HashMap::default(), wet: 0.0 });
}

fn corner(at: At) -> Vec2 {
    Vec2::new(at.0 as f32, at.1 as f32) * CHUNK
}

/// A sheet over one square of ground, on the very triangles the terrain has there.
fn drape(world: &World, at: At, level: usize) -> Mesh {
    let s = crate::terrain::cell(level);
    let n = (CHUNK / s).round() as usize;
    let lie = Lie::of(world, corner(at), s, n);
    // Coarse ground is seen from farther off, where depth is coarser too.
    let lift = if level == 0 { 0.005 } else { 0.03 };
    let (mut positions, mut normals, mut uvs, mut coarse) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for j in 0..=n {
        for i in 0..=n {
            let p = lie.spot(i, j);
            positions.push([p.x, lie.height(i, j) + lift, p.y]);
            normals.push(lie.normal(i, j).to_array());
            uvs.push([i as f32 / n as f32, j as f32 / n as f32]);
            let mut far = lie.coarse(i, j, level, 0.0);
            far[0] += lift;
            coarse.push(far);
        }
    }
    let v = |i: usize, j: usize| (j * (n + 1) + i) as u32;
    let indices = (0..n * n).flat_map(|k| {
        let (i, j) = (k % n, k / n);
        [v(i, j), v(i, j + 1), v(i + 1, j), v(i + 1, j), v(i, j + 1), v(i + 1, j + 1)]
    });
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_indices(Indices::U32(indices.collect()))
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0f32, 0.0, 0.0, 1.0]; positions.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(COARSE, coarse)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

/// What the ground is and how it looks with nothing on it, every half metre.
fn bare(world: &World, at: At) -> Vec<(Surface, [f32; 3])> {
    let from = corner(at);
    let step = CHUNK / (TAPS - 1) as f32;
    (0..TAPS * TAPS)
        .map(|k| {
            let (x, z) = (from.x + (k % TAPS) as f32 * step, from.y + (k / TAPS) as f32 * step);
            let g = world.ground(x, z);
            (g.surface, world.colour(x, z, &g))
        })
        .collect()
}

/// The colour of pressed ground, how much of the bare ground it covers, and
/// how deep it looks, m.
fn look(on: Surface, bare: [f32; 3], p: f32) -> ([f32; 3], f32, f32) {
    let shade = |k: f32| bare.map(|c| c * k);
    let blend = |a: [f32; 3], b: [f32; 3], t: f32| [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
    match on {
        // Bent grass, then the brown earth coming through.
        Surface::Grass => (blend(shade(0.62), [0.31, 0.235, 0.155], smoothstep(0.22, 0.55, p)), (p * 5.0).min(0.92), 0.06),
        Surface::Mud => ([0.15, 0.115, 0.075], (p * 1.5).min(0.92), 0.08),
        Surface::Sand => (shade(0.55), (p * 1.7).min(0.9), 0.055),
        Surface::Snow => (blend([0.7, 0.78, 0.9], [0.5, 0.5, 0.49], smoothstep(0.7, 1.0, p)), (p * 1.6).min(0.95), 0.09),
        Surface::Dirt => (shade(0.68), (p * 1.6).min(0.85), 0.045),
        Surface::Gravel => (shade(0.76), (p * 1.8).min(0.7), 0.02),
        _ => (bare, 0.0, 0.0),
    }
}

/// The picture of one square's marks, and the slope of their sides.
fn paint(world: &World, at: At, ground: &[(Surface, [f32; 3])]) -> Option<(Image, Image)> {
    let n = N as i32;
    let m = N + 2;
    // One cell over the edge on every side, for the slopes.
    let press: Vec<f32> = (0..m * m).map(|k| world.marks.cell(at.0 * n + (k % m) as i32 - 1, at.1 * n + (k / m) as i32 - 1) as f32 / 255.0).collect();
    let tints: Vec<u8> = (0..m * m).map(|k| world.marks.paint_cell(at.0 * n + (k % m) as i32 - 1, at.1 * n + (k / m) as i32 - 1)).collect();
    if press.iter().all(|&p| p == 0.0) && tints.iter().all(|&t| t == 0) {
        return None;
    }
    let mut tone = Vec::with_capacity(N * N * 4 * 4 / 3);
    let mut relief = Vec::with_capacity(N * N * 4 * 4 / 3);
    for z in 0..N {
        for x in 0..N {
            let p = |dx: usize, dz: usize| press[(z + dz) * m + x + dx];
            let (gx, gz) = (x as f32 / N as f32 * (TAPS - 1) as f32, z as f32 / N as f32 * (TAPS - 1) as f32);
            let (surface, colour) = ground[gz.round() as usize * TAPS + gx.round() as usize];
            let (c, cover, deep) = look(surface, colour, p(1, 1));
            let slope = Vec2::new(p(2, 1) - p(0, 1), p(1, 2) - p(1, 0)) * (deep / (2.0 * CELL));
            // The lip of a groove catches the light just outside it.
            let cover = cover.max((slope.length() * 0.9).min(0.4) * if deep > 0.0 { 1.0 } else { 0.0 });
            tone.extend([c[0], c[1], c[2], cover].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
            // Pressed is lower, so the ground falls the way the press rises.
            let normal = Vec3::new(slope.x, -slope.y, 1.0).normalize();
            relief.extend([normal.x, normal.y, normal.z].map(|v| ((v * 0.5 + 0.5) * 255.0) as u8));
            relief.push(255);
        }
    }
    let (tone, size) = if tints.iter().any(|&t| t != 0) { (painted_over(&tone, &tints), N * FINE) } else { (tone, N) };
    Some((picture(tone, size, TextureFormat::Rgba8UnormSrgb, ImageAddressMode::ClampToEdge), picture(relief, N, TextureFormat::Rgba8Unorm, ImageAddressMode::ClampToEdge)))
}

/// The same picture finer, with the paint over the rest of it. Paint has a clean edge, which
/// goes between the cells it is kept in rather than fading from one to the next.
/// `tints` has one cell more on every side.
fn painted_over(tone: &[u8], tints: &[u8]) -> Vec<u8> {
    let (m, wide) = (N + 2, N * FINE);
    let cells: Vec<(usize, f32)> = tints.iter().map(|&t| marks::tinted(t).map_or((0, 0.0), |(hue, much)| (hue as usize, (much * 1.25).min(0.96)))).collect();
    let mut out = Vec::with_capacity(wide * wide * 4 * 4 / 3);
    for z in 0..wide {
        for x in 0..wide {
            // The four cells it lies between, counted with the extra ones.
            let from = |k: usize| (k as f32 + 0.5) / FINE as f32 + 0.5;
            let (u, v) = (from(x), from(z));
            let (i, j) = (u as usize, v as usize);
            let (u, v) = (u.fract(), v.fract());
            let four = [(i, j, (1.0 - u) * (1.0 - v)), (i + 1, j, u * (1.0 - v)), (i, j + 1, (1.0 - u) * v), (i + 1, j + 1, u * v)];
            let mut under = [0.0; 4];
            let (mut all, mut most, mut hue, mut best) = (0.0, 0.0f32, 0, 0.0);
            for (i, j, w) in four {
                let k = ((j.clamp(1, N) - 1) * N + i.clamp(1, N) - 1) * 4;
                for (sum, c) in under.iter_mut().zip(&tone[k..k + 4]) {
                    *sum += w * *c as f32 / 255.0;
                }
                let (h, much) = cells[j * m + i];
                all += w * much;
                most = most.max(much);
                if w * much > best {
                    (hue, best) = (h, w * much);
                }
            }
            if best > 0.0 {
                let over = most * smoothstep(0.36, 0.56, all / most);
                let hex = tango_core::paint::COLOURS[hue.clamp(1, tango_core::paint::COLOURS.len()) - 1];
                let cover = over + under[3] * (1.0 - over);
                for (c, by) in under.iter_mut().zip([16, 8, 0]) {
                    *c = mix(*c, (hex >> by & 0xff) as f32 / 255.0, over / cover.max(0.001));
                }
                under[3] = cover;
            }
            out.extend(under.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
    }
    out
}

/// Marked ground is wet when the ground round it is (`scene::light`).
fn soak(material: &mut StandardMaterial, wet: f32) {
    let k = 1.0 - 0.34 * wet;
    material.base_color = Color::srgb(k, k, k * 1.03);
    material.perceptual_roughness = 0.95 - 0.45 * wet;
    material.reflectance = 0.12 + 0.2 * wet;
}

#[allow(clippy::too_many_arguments)]
fn follow(
    time: Res<Time>,
    world: Res<crate::Island>,
    mut focus: ResMut<Focus>,
    ground: Res<Ground>,
    seen: Res<crate::sky::Seen>,
    mut patches: ResMut<Patches>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<Lain>>,
) {
    let patches = &mut *patches;
    let wet = seen.0.wet;
    let arrived = patches.done.lock().ok().and_then(|rx| rx.try_recv().ok());
    for new in arrived.into_iter().flatten() {
        patches.busy = false;
        let Some((tone, relief)) = new.tone else {
            // Mended, or never more than looked at.
            if let Some(old) = patches.all.get_mut(&new.at) {
                old.turn = new.turn;
                commands.entity(old.entity).insert(Visibility::Hidden);
            }
            continue;
        };
        if let Some(old) = patches.all.get_mut(&new.at) {
            if let Some((level, mesh)) = new.shape {
                let _ = meshes.insert(&old.mesh, mesh);
                old.level = level;
            }
            let _ = images.insert(&old.tone, tone);
            let _ = images.insert(&old.relief, relief);
            // Only a changed material looks at its pictures again.
            if let Some(material) = materials.get_mut(&old.material) {
                soak(&mut material.base, wet);
            }
            (old.turn, old.age) = (new.turn, 0.0);
            commands.entity(old.entity).insert(Visibility::Visible);
        } else if let Some((level, mesh)) = new.shape {
            let (mesh, tone, relief) = (meshes.add(mesh), images.add(tone), images.add(relief));
            let mut material = StandardMaterial {
                base_color_texture: Some(tone.clone()),
                normal_map_texture: Some(relief.clone()),
                alpha_mode: AlphaMode::Blend,
                depth_bias: 40.0,
                ..default()
            };
            soak(&mut material, wet);
            let material = materials.add(Lain { base: material, extension: default() });
            let entity = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::IDENTITY, Visibility::Visible, NotShadowCaster, Stood)).id();
            patches.all.insert(new.at, Patch { entity, mesh, material, tone, relief, level, turn: new.turn, age: 0.0 });
        }
    }
    if (patches.wet - wet).abs() > 0.02 {
        patches.wet = wet;
        for patch in patches.all.values() {
            if let Some(material) = materials.get_mut(&patch.material) {
                soak(&mut material.base, wet);
            }
        }
    }
    // Let go of what has been left behind.
    let (now, spot) = (focus.now().at, focus.coming().at);
    let off = |at: &At| (corner(*at) + CHUNK * 0.5).distance(spot);
    patches.all.retain(|at, patch| {
        patch.age += time.delta_secs();
        let keep = off(at).min((corner(*at) + CHUNK * 0.5).distance(now)) < FAR + 2.0 * CHUNK && world.0.marks.turn(at.0, at.1).is_some();
        if !keep {
            commands.entity(patch.entity).despawn();
        }
        keep
    });
    let (cx, cz) = marks::chunk_of(spot);
    let reach = (FAR / CHUNK) as i32;
    let mut wanted: Vec<(f32, Wanted)> = Vec::new();
    for z in cz - reach..=cz + reach {
        for x in cx - reach..=cx + reach {
            let at = (x, z);
            let Some(turn) = world.0.marks.turn(x, z) else { continue };
            // The slopes along its edges are cut from the squares beside it.
            let turn = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().filter_map(|(dx, dz)| world.0.marks.turn(x + dx, z + dz)).fold(turn, u32::wrapping_add);
            let Some(level) = ground.level_over(corner(at), CHUNK) else { continue };
            let have = patches.all.get(&at);
            if have.is_some_and(|p| p.level == level && (p.turn == turn || p.age < PACE)) {
                continue;
            }
            let shape = have.is_none_or(|p| p.level != level).then_some(level);
            wanted.push((off(&at), Wanted { at, shape, turn }));
        }
    }
    // Only what has never been drawn is worth holding a picture for.
    if focus.waiting() && (patches.busy || wanted.iter().any(|(away, w)| *away < NEAR && !patches.all.contains_key(&w.at))) {
        focus.owe();
    }
    if patches.busy || wanted.is_empty() {
        return;
    }
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    wanted.truncate(if focus.waiting() { RUSH } else { BATCH });
    patches.busy = patches.ask.send(wanted.into_iter().map(|(_, w)| w).collect()).is_ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_runs_on_from_one_patch_to_the_next() {
        let world = crate::test_island::new_world();
        // Steep ground on the cone.
        let (a, b) = ((281, 187), (282, 187));
        let y = 187.0 * CHUNK + 5.0;
        world.marks.stroke(Vec2::new(2254.0, y), Vec2::new(2258.0, y), 0.1, 0.5, 1.0);
        let points = |at: At| match drape(&world, at, 0).attribute(Mesh::ATTRIBUTE_POSITION).cloned() {
            Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) => p,
            _ => panic!(),
        };
        let (left, right) = (points(a), points(b));
        for j in 0..33 {
            assert_eq!(left[j * 33 + 32], right[j * 33]);
        }
        let picture = |at: At| paint(&world, at, &bare(&world, at)).unwrap();
        let ((ta, ra), (tb, rb)) = (picture(a), picture(b));
        for (l, r) in [(ta, tb), (ra, rb)] {
            let (l, r) = (l.data.unwrap(), r.data.unwrap());
            for z in 0..N {
                let (p, q) = (&l[(z * N + N - 1) * 4..][..4], &r[z * N * 4..][..4]);
                assert!(p.iter().zip(q).all(|(p, q)| p.abs_diff(*q) < 24), "row {z}: {p:?} {q:?}");
            }
        }
    }

    #[test]
    fn paint_is_one_colour_right_up_to_a_clean_edge() {
        let world = crate::test_island::new_world();
        let at = marks::chunk_of(tango_core::island::START);
        let middle = corner(at) + 4.0;
        world.marks.daub(middle, 1.2, 2, |q| ((1.0 - q.distance(middle)) / 0.05 + 0.5).clamp(0.0, 1.0));
        let (tone, _) = paint(&world, at, &bare(&world, at)).unwrap();
        let (tone, wide) = (tone.data.unwrap(), N * FINE);
        let row = &tone[wide / 2 * wide * 4..][..wide * 4];
        let blue = |p: &[u8]| p[2] > 150 && p[3] > 200;
        let across = row.chunks(4).filter(|p| blue(p)).count() as f32 * CELL / FINE as f32;
        assert!((across - 2.0).abs() < 0.12, "{across} m of it");
        // Neither paint nor bare: a finger's width on each side.
        let between = row.chunks(4).filter(|p| p[3] > 12 && !blue(p)).count();
        assert!(between <= 8, "{between}");
    }

    #[test]
    fn a_patch_lies_on_the_terrain_and_shows_only_what_is_pressed() {
        let world = crate::test_island::new_world();
        // Turf east of the depot yard.
        let p = tango_core::island::START + Vec2::new(26.0, 30.0);
        let at = marks::chunk_of(p);
        let ground = bare(&world, at);
        assert!(paint(&world, at, &ground).is_none());
        world.marks.dab(corner(at) + 4.0, Vec2::Y, Vec2::splat(0.3), 0.8, 1.0);
        let (tone, relief) = paint(&world, at, &ground).unwrap();
        let bytes = (0..8).map(|k| (N >> k) * (N >> k) * 4).sum::<usize>();
        assert_eq!(tone.data.as_ref().unwrap().len(), bytes);
        assert_eq!(relief.data.as_ref().unwrap().len(), bytes);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) = drape(&world, at, 0).attribute(Mesh::ATTRIBUTE_POSITION).cloned() else { panic!() };
        assert_eq!(points.len(), 33 * 33);
        for q in points {
            assert!((q[1] - world.untrodden(q[0], q[2]) - 0.005).abs() < 0.001);
        }
    }
}
