// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Draws the ground as nested square rings around whatever the camera is
//! attending to: 25 cm cells underfoot, coarser with distance, out to the far
//! island. Every vertex is asked of the same `World` the wheels roll on, so
//! a rut you can see is a rut you can feel. Each also says what the ground
//! there is made of, and `soil.wgsl` lays that stuff's texture over it.
//! The roads are finer than any cell, so the shader is handed every stretch
//! and every hole of them and works out for itself where it is on one.
//!
//! Rings are rebuilt on a worker thread as the focus moves, heights and
//! triangles both, so driving never waits on the ground being meshed. The
//! rings that change together are swapped in on the same frame: a ring and
//! the hole cut for it in the next one out never disagree.

use crate::grain::{Air, Grain};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::math::Vec3Swizzles;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::render::storage::ShaderStorageBuffer;
use bevy::shader::ShaderRef;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use tango_core::world::plots::TROD;
use tango_core::world::{Ground as Land, Surface, WORLD_D, WORLD_W, World};

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("d5b81f36-2c9e-4a75-b1d8-7e30a94c5f12");

/// Cells from a ring's centre to its edge.
const HALF: i32 = 96;
const LEVELS: usize = 5;
const SIDE: usize = (HALF * 2 + 1) as usize;

pub fn cell(level: usize) -> f32 {
    0.25 * 4f32.powi(level as i32)
}

/// Where the ground should be finest. The camera rig sets it each frame.
#[derive(Resource, Default)]
pub struct Focus(pub Vec2);

pub struct RingData {
    level: usize,
    centre: Vec2,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colours: Vec<[f32; 4]>,
    /// Turf and stones, then sand and how freely the mats grow. Rock is the colour's fourth number. The
    /// roads are not in it: the shader has those from `Roads`.
    stuff: [Vec<[f32; 2]>; 2],
}

#[derive(Component)]
pub struct Ring {
    level: usize,
    mesh: Handle<Mesh>,
}

/// Where each ring is centred, finest first.
type Plan = [Vec2; LEVELS];

#[derive(Resource)]
pub struct Ground {
    ask: Sender<Plan>,
    done: std::sync::Mutex<Receiver<(Plan, Vec<(usize, Mesh)>)>>,
    /// What is drawn now.
    plan: Option<Plan>,
    /// Rings that have ground to show. All of them, once the world is ready.
    pub ready: usize,
    /// The worker still owes the rings their ground.
    pub busy: bool,
}

impl Ground {
    /// The finest of the first two rings that covers all of a square.
    pub fn level_over(&self, corner: Vec2, side: f32) -> Option<usize> {
        let plan = self.plan?;
        (0..2).find(|&level| {
            let reach = cell(level) * HALF as f32;
            let from = corner - plan[level];
            from.min_element() >= -reach && from.max_element() + side <= reach
        })
    }
}

fn to_linear(c: f32) -> f32 {
    c.max(0.0).powf(2.2)
}

/// What a spot is made of with any road taken off it: turf, stones, sand,
/// and how much rock comes through.
fn made_of(g: &Land) -> [f32; 4] {
    match g.beside {
        Surface::Grass | Surface::Rock => [1.0, 0.0, 0.0, g.stone],
        Surface::Mud => [0.7, 0.0, 0.3, 0.0],
        Surface::Gravel => [0.0, 1.0, 0.0, 0.0],
        // Ledges come through the sand between the tides.
        _ => [0.0, 0.0, 1.0, g.stone],
    }
}

/// One straight stretch of road, as `soil.wgsl` reads it.
#[derive(Clone, Copy, Debug, ShaderType)]
struct Stretch {
    a: Vec2,
    b: Vec2,
    /// How far gone it is at each end.
    worn: Vec2,
    half_width: f32,
    /// Metres down the road to `a`.
    along: f32,
    /// 0 dirt, 1 gravel, 2 tar.
    kind: u32,
    /// The holes and patches on it and on its neighbours.
    first: u32,
    last: u32,
    /// An open yard, with no wheel lines and nothing painted on it.
    yard: u32,
}

#[derive(Clone, Copy, Debug, ShaderType)]
struct Hole {
    at: Vec2,
    way: Vec2,
    half: Vec2,
    depth: f32,
    turn: f32,
}

/// Squares the roads are sorted into (`PLOT` and `ACROSS` in `soil.wgsl`), m.
const PLOT: f32 = 32.0;
const ACROSS: usize = (WORLD_W / PLOT) as usize;
const DOWN: usize = (WORLD_D / PLOT) as usize;

/// Every road there is, for drawing them point by point: which stretches
/// come near each plot, the stretches, and what is wrong with them.
struct Roads {
    plots: Vec<UVec2>,
    near: Vec<u32>,
    stretches: Vec<Stretch>,
    holes: Vec<Hole>,
}

impl Roads {
    fn of(world: &World) -> Roads {
        let (mut stretches, mut holes) = (Vec::new(), Vec::new());
        let mut sorted: Vec<Vec<u32>> = vec![Vec::new(); ACROSS * DOWN];
        let mut sort = |a: Vec2, b: Vec2, reach: f32, id: u32| {
            let (lo, hi) = ((a.min(b) - reach) / PLOT, (a.max(b) + reach) / PLOT);
            for z in lo.y.max(0.0) as usize..=(hi.y as usize).min(DOWN - 1) {
                for x in lo.x.max(0.0) as usize..=(hi.x as usize).min(ACROSS - 1) {
                    sorted[z * ACROSS + x].push(id);
                }
            }
        };
        // Trodden paths are the narrowest sort of dirt road.
        for path in &world.plots.paths {
            for leg in path.windows(2) {
                let half_width = TROD + 0.2;
                sort(leg[0], leg[1], half_width + 1.5, stretches.len() as u32);
                stretches.push(Stretch { a: leg[0], b: leg[1], worn: Vec2::ZERO, half_width, along: 0.0, kind: 0, first: 0, last: 0, yard: 0 });
            }
        }
        for road in &world.roads {
            let mut from = vec![holes.len() as u32];
            for found in &road.flaws {
                holes.extend(found.iter().map(|f| Hole { at: f.at, way: f.way, half: f.half, depth: f.depth, turn: f.turn }));
                from.push(holes.len() as u32);
            }
            let reach = road.half_width + 1.5;
            for (s, pair) in road.pts.windows(2).enumerate() {
                let (a, b) = (pair[0].xz(), pair[1].xz());
                sort(a, b, reach, stretches.len() as u32);
                stretches.push(Stretch {
                    a,
                    b,
                    worn: Vec2::new(road.worn[s], road.worn[s + 1]),
                    half_width: road.half_width,
                    along: s as f32 * 4.0,
                    kind: match road.kind {
                        Surface::Asphalt => 2,
                        Surface::Gravel => 1,
                        _ => 0,
                    },
                    first: from[s.saturating_sub(1)],
                    last: from[(s + 2).min(from.len() - 1)],
                    yard: (road.half_width > 3.0) as u32,
                });
            }
        }
        let mut near = Vec::new();
        let plots = sorted
            .into_iter()
            .map(|list| {
                let at = near.len() as u32;
                near.extend(list);
                UVec2::new(at, near.len() as u32)
            })
            .collect();
        // A buffer has to have something in it.
        if holes.is_empty() {
            holes.push(Hole { at: Vec2::ZERO, way: Vec2::X, half: Vec2::ONE, depth: 0.0, turn: 0.0 });
        }
        Roads { plots, near, stretches, holes }
    }
}

fn build_ring(world: &World, level: usize, centre: Vec2) -> RingData {
    let s = cell(level);
    let m = SIDE + 2;
    let at = |i: usize, j: usize| (centre.x + (i as f32 - HALF as f32 - 1.0) * s, centre.y + (j as f32 - HALF as f32 - 1.0) * s);
    let mut heights = vec![0.0f32; m * m];
    for j in 0..m {
        for i in 0..m {
            let (x, z) = at(i, j);
            // Marks are narrower than a cell: `marks_view` lays them on top.
            heights[j * m + i] = world.untrodden(x, z);
        }
    }
    let mut positions = Vec::with_capacity(SIDE * SIDE);
    let mut normals = Vec::with_capacity(SIDE * SIDE);
    let mut colours = Vec::with_capacity(SIDE * SIDE);
    let mut stuff = [Vec::with_capacity(SIDE * SIDE), Vec::with_capacity(SIDE * SIDE)];
    for j in 1..=SIDE {
        for i in 1..=SIDE {
            let (x, z) = at(i, j);
            let h = heights[j * m + i];
            positions.push([x, h, z]);
            let n = Vec3::new(heights[j * m + i - 1] - heights[j * m + i + 1], 2.0 * s, heights[(j - 1) * m + i] - heights[(j + 1) * m + i]).normalize();
            normals.push(n.to_array());
            // Far cells are wider than most patches of anything: average a
            // few points so that the far hills do not come out speckled.
            let mut c = [0.0f32; 3];
            let mut of = [0.0f32; 4];
            let mats = world.mats(x, z, &world.land(x, z));
            let taps: &[(f32, f32)] = if level >= 2 { &[(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] } else { &[(0.0, 0.0)] };
            for (dx, dz) in taps {
                let (px, pz) = (x + dx * s, z + dz * s);
                let g = world.land(px, pz);
                let k = world.under(px, pz, &g);
                for a in 0..3 {
                    c[a] += k[a] / taps.len() as f32;
                }
                of.iter_mut().zip(made_of(&g)).for_each(|(sum, k)| *sum += k / taps.len() as f32);
            }
            colours.push([to_linear(c[0]), to_linear(c[1]), to_linear(c[2]), of[3]]);
            stuff[0].push([of[0], of[1]]);
            stuff[1].push([of[2], mats]);
        }
    }
    RingData { level, centre, positions, normals, colours, stuff }
}

/// What `soil.wgsl` lays over the ground's own colour.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Texture {
    #[uniform(100)]
    pub air: Air,
    #[texture(101)]
    #[sampler(102)]
    grain: Handle<Image>,
    #[texture(103)]
    #[sampler(104)]
    cloud: Handle<Image>,
    #[texture(105)]
    #[sampler(106)]
    cover: Handle<Image>,
    #[storage(107, read_only)]
    plots: Handle<ShaderStorageBuffer>,
    #[storage(108, read_only)]
    near: Handle<ShaderStorageBuffer>,
    #[storage(109, read_only)]
    stretches: Handle<ShaderStorageBuffer>,
    #[storage(110, read_only)]
    holes: Handle<ShaderStorageBuffer>,
    #[uniform(111)]
    seed: u32,
}

impl MaterialExtension for Texture {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub type Earth = ExtendedMaterial<StandardMaterial, Texture>;

/// The one material all the ground is drawn with: rain darkens it.
#[derive(Resource)]
pub struct Soil(pub Handle<Earth>);

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Earth>::default());
    let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(SHADER.id(), Shader::from_wgsl(include_str!("soil.wgsl"), "soil.wgsl"));
    app.add_systems(Startup, setup).add_systems(Update, follow.in_set(crate::Stage::Surroundings));
}

fn setup(
    mut commands: Commands,
    world: Res<crate::Island>,
    grain: Res<Grain>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Earth>>,
    mut buffers: ResMut<Assets<ShaderStorageBuffer>>,
) {
    let (ask, asked) = channel::<Plan>();
    let (send, done) = channel();
    let shared: Arc<World> = world.0.clone();
    std::thread::spawn(move || {
        // The ground last sampled for each ring, and the hole last cut in it.
        let mut sampled: [Option<RingData>; LEVELS] = Default::default();
        let mut cut: [Option<Vec2>; LEVELS] = [None; LEVELS];
        while let Ok(plan) = asked.recv() {
            let mut meshes = Vec::new();
            for level in 0..LEVELS {
                let moved = sampled[level].as_ref().is_none_or(|d| d.centre != plan[level]);
                if moved {
                    sampled[level] = Some(build_ring(&shared, level, plan[level]));
                }
                let hole = (level > 0).then(|| plan[level - 1]);
                if let (Some(data), true) = (&sampled[level], moved || cut[level] != hole) {
                    meshes.push((level, mesh_for(data, hole)));
                    cut[level] = hole;
                }
            }
            if send.send((plan, meshes)).is_err() {
                break;
            }
        }
    });
    let roads = Roads::of(&world.0);
    let material = materials.add(Earth {
        base: StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.12, double_sided: true, cull_mode: None, ..default() },
        extension: Texture {
            air: default(),
            grain: grain.ground.clone(),
            cloud: grain.cloud.clone(),
            cover: grain.cover.clone(),
            plots: buffers.add(ShaderStorageBuffer::from(roads.plots)),
            near: buffers.add(ShaderStorageBuffer::from(roads.near)),
            stretches: buffers.add(ShaderStorageBuffer::from(roads.stretches)),
            holes: buffers.add(ShaderStorageBuffer::from(roads.holes)),
            seed: world.0.seed,
        },
    });
    commands.insert_resource(Soil(material.clone()));
    for level in 0..LEVELS {
        let mesh = meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()));
        commands.spawn((
            Ring { level, mesh: mesh.clone() },
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NoFrustumCulling,
        ));
    }
    commands.insert_resource(Ground { ask, done: std::sync::Mutex::new(done), plan: None, ready: 0, busy: false });
}

fn snapped(level: usize, focus: Vec2) -> Vec2 {
    let unit = cell(level) * 32.0;
    (focus / unit).round() * unit
}

/// Cuts the triangles for a ring, leaving a hole where the finer ring sits,
/// and hangs a skirt from every open edge so no gap shows between rings.
fn mesh_for(data: &RingData, hole: Option<Vec2>) -> Mesh {
    let s = cell(data.level);
    let n = SIDE as i32;
    let (lo, hi) = match hole {
        Some(inner) => {
            let half = HALF / 4;
            let c = ((inner - data.centre) / s).round().as_ivec2() + IVec2::splat(HALF);
            (c - IVec2::splat(half), c + IVec2::splat(half))
        }
        None => (IVec2::splat(-1), IVec2::splat(-1)),
    };
    // After a jump the finer ring can land outside this one for a moment.
    let hole = hole.filter(|_| lo.min_element() >= 0 && hi.max_element() <= n - 1);
    let holed = |i: i32, j: i32| hole.is_some() && i >= lo.x && i < hi.x && j >= lo.y && j < hi.y;
    let mut positions = data.positions.clone();
    let mut normals = data.normals.clone();
    let mut colours = data.colours.clone();
    let mut stuff = data.stuff.clone();
    let mut indices: Vec<u32> = Vec::with_capacity((SIDE * SIDE * 6) as usize);
    let v = |i: i32, j: i32| (j * n + i) as u32;
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            if holed(i, j) {
                continue;
            }
            indices.extend([v(i, j), v(i, j + 1), v(i + 1, j), v(i + 1, j), v(i, j + 1), v(i + 1, j + 1)]);
        }
    }
    let drop = s * 3.0;
    let mut skirt = |a: u32, b: u32| {
        let base = positions.len() as u32;
        for k in [a, b] {
            let p = positions[k as usize];
            positions.push([p[0], p[1] - drop, p[2]]);
            normals.push(normals[k as usize]);
            colours.push(colours[k as usize]);
            for pair in &mut stuff {
                pair.push(pair[k as usize]);
            }
        }
        indices.extend([a, b, base, b, base + 1, base]);
    };
    for i in 0..n - 1 {
        skirt(v(i, 0), v(i + 1, 0));
        skirt(v(i, n - 1), v(i + 1, n - 1));
        skirt(v(0, i), v(0, i + 1));
        skirt(v(n - 1, i), v(n - 1, i + 1));
    }
    if hole.is_some() {
        for i in lo.x..hi.x {
            skirt(v(i, lo.y), v(i + 1, lo.y));
            skirt(v(i, hi.y), v(i + 1, hi.y));
        }
        for j in lo.y..hi.y {
            skirt(v(lo.x, j), v(lo.x, j + 1));
            skirt(v(hi.x, j), v(hi.x, j + 1));
        }
    }
    let [ground, loose] = stuff;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, ground)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, loose)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(indices))
}

pub fn follow(focus: Res<Focus>, mut ground: ResMut<Ground>, mut rings: Query<(&Ring, &mut Visibility)>, mut meshes: ResMut<Assets<Mesh>>) {
    // Take in whatever the worker has finished: every ring that changed, at once.
    let arrived = ground.done.lock().ok().and_then(|rx| rx.try_recv().ok());
    if let Some((plan, built)) = arrived {
        for (level, mesh) in built {
            if let Some((ring, _)) = rings.iter().find(|(ring, _)| ring.level == level) {
                let _ = meshes.insert(&ring.mesh, mesh);
            }
        }
        for (_, mut visibility) in &mut rings {
            visibility.set_if_neq(Visibility::Visible);
        }
        ground.plan = Some(plan);
        ground.ready = LEVELS;
        ground.busy = false;
    }
    if ground.busy {
        return;
    }
    // Ask for new ground once the focus has strayed far enough from a ring's middle.
    let mut want = ground.plan.unwrap_or([Vec2::NAN; LEVELS]);
    for (level, centre) in want.iter_mut().enumerate() {
        let unit = cell(level) * 32.0;
        if !((focus.0 - *centre).abs().max_element() <= unit * 0.6) {
            *centre = snapped(level, focus.0);
        }
    }
    if ground.plan != Some(want) && ground.ask.send(want).is_ok() {
        ground.busy = true;
    }
}

pub fn all_ready(ground: &Ground) -> bool {
    ground.ready == LEVELS
}
