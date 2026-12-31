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
//! Rings are rebuilt on other threads as the focus moves, heights and
//! triangles both, so driving never waits on the ground being meshed. The
//! rings that change together are swapped in on the same frame: a ring and
//! the hole cut for it in the next one out never disagree. Each goes over
//! to the shape and the look of the next before its edge (`rings.wgsl`), so
//! there is no line where the ground gets finer and nothing jumps when a
//! ring moves.

use crate::focus::Focus;
use crate::grain::{Air, Grain};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::math::Vec3Swizzles;
use bevy::mesh::{Indices, MeshTag, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues, VertexFormat};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::render::storage::ShaderStorageBuffer;
use bevy::shader::ShaderRef;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use std::sync::Arc;
use tango_core::world::plots::TROD;
use tango_core::world::{Ground as Land, Surface, WORLD_D, WORLD_W, World};

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("d5b81f36-2c9e-4a75-b1d8-7e30a94c5f12");
const RINGS: Handle<Shader> = bevy::asset::uuid_handle!("b8e04c71-6a2d-4f95-9c13-41d7f2a8e560");

/// Cells from a ring's centre to its edge.
const HALF: i32 = 96;
const LEVELS: usize = 5;
const SIDE: usize = (HALF * 2 + 1) as usize;
/// How far a ring's middle may be left behind, in steps of 32 cells.
const STRAY: f32 = 0.6;

pub fn cell(level: usize) -> f32 {
    0.25 * 4f32.powi(level as i32)
}

/// One corner of the ground.
#[derive(Clone, Copy)]
struct Point {
    position: [f32; 3],
    normal: [f32; 3],
    /// Rock is the fourth number.
    colour: [f32; 4],
    /// Turf and stones. The roads are not in it: the shader has those
    /// from `Roads`.
    ground: [f32; 2],
    /// Sand, and how freely the mats grow.
    loose: [f32; 2],
    coarse: [f32; 4],
    coarse_colour: [u8; 4],
    coarse_stuff: [u8; 4],
}

struct RingData {
    level: usize,
    centre: Vec2,
    points: Vec<Point>,
}

#[derive(Component)]
pub struct Ring {
    level: usize,
    mesh: Handle<Mesh>,
}

/// Where each ring is centred, finest first.
type Plan = [Vec2; LEVELS];

/// Lies on the rings, and is told where they are finest (`attend`).
#[derive(Component)]
#[require(MeshTag)]
pub struct Stood;

#[derive(Clone)]
struct Laid {
    plan: Plan,
    rings: Vec<Arc<RingData>>,
}

#[derive(Resource, Default)]
pub struct Ground {
    /// What is drawn now.
    laid: Option<Laid>,
    work: Option<Task<(Laid, Vec<(usize, Mesh)>)>>,
    /// Finished, and waiting for the camera to get there.
    ready: Option<(Laid, Vec<(usize, Mesh)>)>,
}

impl Ground {
    /// The finest of the first two rings that covers all of a square, once
    /// the camera is where it is going.
    pub fn level_over(&self, corner: Vec2, side: f32) -> Option<usize> {
        let plan = self.ready.as_ref().map(|r| &r.0).or(self.laid.as_ref())?.plan;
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
        // Clods, with the odd stone and a few blades of something.
        Surface::Dirt => [0.25, 0.3, 0.0, 0.0],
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
        // A bar of sand looks like the sand it is.
        for road in world.roads.iter().filter(|r| r.kind != Surface::Sand) {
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

/// How the next coarser ring has this point: height, the normal's x and z,
/// then which ring it is in and, after the point, how near its edge (0..0.5).
pub const COARSE: MeshVertexAttribute = MeshVertexAttribute::new("Coarse", 0x7a6e_0001, VertexFormat::Float32x4);
/// What it has for colour, as the square root of the light, and for stuff.
const COARSE_COLOUR: MeshVertexAttribute = MeshVertexAttribute::new("CoarseColour", 0x7a6e_0002, VertexFormat::Unorm8x4);
const COARSE_STUFF: MeshVertexAttribute = MeshVertexAttribute::new("CoarseStuff", 0x7a6e_0003, VertexFormat::Unorm8x4);

/// Cells from the middle of attention at which a ring begins to go over to
/// the next, and at which it has. The same as in `rings.wgsl`.
#[cfg(test)]
const FROM: f32 = 52.0;
#[cfg(test)]
const DONE: f32 = 74.0;

/// Four cells of one ring make one of the next.
const FOUR: usize = 4;

/// How a square of ground lies, a cell to a step, and how it lies when only
/// every fourth step is kept.
pub struct Lie {
    from: Vec2,
    cell: f32,
    /// Points to a side, and with the ones sampled beyond the edge for slopes.
    side: usize,
    span: usize,
    heights: Vec<f32>,
}

impl Lie {
    /// `cells` along each side and `from` have to be whole numbers of the
    /// next ring's cells.
    pub fn of(world: &World, from: Vec2, cell: f32, cells: usize) -> Lie {
        let (side, span) = (cells + 1, cells + 1 + 2 * FOUR);
        let at = |k: usize| (k as f32 - FOUR as f32) * cell;
        // Marks are narrower than a cell: `marks_view` lays them on top.
        let heights = (0..span * span).map(|k| world.untrodden(from.x + at(k % span), from.y + at(k / span))).collect();
        Lie { from, cell, side, span, heights }
    }

    pub fn spot(&self, i: usize, j: usize) -> Vec2 {
        self.from + Vec2::new(i as f32, j as f32) * self.cell
    }

    pub fn height(&self, i: usize, j: usize) -> f32 {
        self.heights[(j + FOUR) * self.span + i + FOUR]
    }

    /// Which way the ground faces, measured `step` cells to either side.
    fn faces(&self, i: usize, j: usize, step: usize) -> Vec3 {
        let h = |i: usize, j: usize| self.heights[j * self.span + i];
        let (i, j) = (i + FOUR, j + FOUR);
        Vec3::new(h(i - step, j) - h(i + step, j), 2.0 * step as f32 * self.cell, h(i, j - step) - h(i, j + step)).normalize()
    }

    pub fn normal(&self, i: usize, j: usize) -> Vec3 {
        self.faces(i, j, 1)
    }

    /// The same point on the next coarser ring's triangles, for `COARSE`.
    pub fn coarse(&self, i: usize, j: usize, level: usize, edge: f32) -> [f32; 4] {
        let level = level as f32 + edge.clamp(0.0, 1.0) * 0.5;
        let [y, x, z] = between(i, j, self.side, |i, j| {
            let n = self.faces(i, j, FOUR);
            [self.height(i, j), n.x, n.z]
        });
        [y, x, z, level]
    }
}

/// What a coarse triangle has at point `i j` of the fine ring, given what
/// there is at its corners.
fn between<const N: usize>(i: usize, j: usize, side: usize, corner: impl Fn(usize, usize) -> [f32; N]) -> [f32; N] {
    let start = |k: usize| (k / FOUR * FOUR).min(side - 1 - FOUR);
    let (a, b) = (start(i), start(j));
    let (fx, fz) = ((i - a) as f32 / FOUR as f32, (j - b) as f32 / FOUR as f32);
    if fx == 0.0 && fz == 0.0 {
        return corner(a, b);
    }
    // Cut the way `mesh_for` cuts a cell.
    let (along, down) = (corner(a + FOUR, b), corner(a, b + FOUR));
    if fx + fz <= 1.0 {
        let near = corner(a, b);
        std::array::from_fn(|k| near[k] + (along[k] - near[k]) * fx + (down[k] - near[k]) * fz)
    } else {
        let far = corner(a + FOUR, b + FOUR);
        std::array::from_fn(|k| far[k] + (down[k] - far[k]) * (1.0 - fx) + (along[k] - far[k]) * (1.0 - fz))
    }
}

/// What a point on ring `level` is made of. The colour as light, with rock
/// fourth. Then turf, stones, sand and how freely the mats grow.
fn made(world: &World, at: Vec2, level: usize) -> [f32; 8] {
    // Far cells are wider than most patches of anything: average a
    // few points so that the far hills do not come out speckled.
    let taps: &[(f32, f32)] = if level >= 2 { &[(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] } else { &[(0.0, 0.0)] };
    let (mut c, mut of) = ([0.0f32; 3], [0.0f32; 4]);
    let mats = world.mats(at.x, at.y, &world.ground(at.x, at.y));
    for (dx, dz) in taps {
        let (x, z) = (at.x + dx * cell(level), at.y + dz * cell(level));
        let g = world.ground(x, z);
        c.iter_mut().zip(world.under(x, z, &g)).for_each(|(sum, k)| *sum += k / taps.len() as f32);
        of.iter_mut().zip(made_of(&g)).for_each(|(sum, k)| *sum += k / taps.len() as f32);
    }
    [to_linear(c[0]), to_linear(c[1]), to_linear(c[2]), of[3], of[0], of[1], of[2], mats]
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn build_ring(world: &World, level: usize, centre: Vec2) -> RingData {
    let s = cell(level);
    let lie = Lie::of(world, centre - HALF as f32 * s, s, HALF as usize * 2);
    // What the next ring makes of its own corners. There is none past the last.
    let last = level + 1 == LEVELS;
    let few = (SIDE - 1) / FOUR + 1;
    let corners: Vec<[f32; 8]> = if last { Vec::new() } else { (0..few * few).map(|k| made(world, lie.spot(k % few * FOUR, k / few * FOUR), level + 1)).collect() };
    let points = (0..SIDE * SIDE)
        .map(|k| {
            let (i, j) = (k % SIDE, k / SIDE);
            let (at, y, normal) = (lie.spot(i, j), lie.height(i, j), lie.normal(i, j));
            let own = made(world, at, level);
            let edge = (i as f32 - HALF as f32).abs().max((j as f32 - HALF as f32).abs());
            let (coarse, there) = if last {
                ([y, normal.x, normal.z, level as f32], own)
            } else {
                (lie.coarse(i, j, level, (edge - (HALF - 12) as f32) / 11.0), between(i, j, SIDE, |i, j| corners[j / FOUR * few + i / FOUR]))
            };
            Point {
                position: [at.x, y, at.y],
                normal: normal.to_array(),
                colour: [own[0], own[1], own[2], own[3]],
                ground: [own[4], own[5]],
                loose: [own[6], own[7]],
                coarse,
                coarse_colour: [byte(there[0].max(0.0).sqrt()), byte(there[1].max(0.0).sqrt()), byte(there[2].max(0.0).sqrt()), byte(there[3])],
                coarse_stuff: [there[4], there[5], there[6], there[7]].map(byte),
            }
        })
        .collect();
    RingData { level, centre, points }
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
    /// How far the camera goes over the ground while the eye takes in a frame, m.
    #[uniform(112)]
    pub slide: Vec2,
}

impl MaterialExtension for Texture {
    fn vertex_shader() -> ShaderRef {
        RINGS.into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        RINGS.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn specialize(_: &MaterialExtensionPipeline, to: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, _: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        stood_up(to, layout, &[Mesh::ATTRIBUTE_UV_1, Mesh::ATTRIBUTE_COLOR, COARSE_COLOUR, COARSE_STUFF])
    }
}

/// Hands `rings.wgsl` its points: what it always needs, then these.
fn stood_up(to: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, more: &[MeshVertexAttribute]) -> Result<(), SpecializedMeshPipelineError> {
    let all = [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL, Mesh::ATTRIBUTE_UV_0, COARSE];
    let places: Vec<_> = all.iter().chain(more).enumerate().map(|(k, a)| a.at_shader_location(k as u32)).collect();
    to.vertex.buffers = vec![layout.0.get_layout(&places)?];
    Ok(())
}

/// Something thin lying on the rings, that goes wherever they go.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Draped {}

impl MaterialExtension for Draped {
    fn vertex_shader() -> ShaderRef {
        RINGS.into()
    }
    fn specialize(_: &MaterialExtensionPipeline, to: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, _: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        to.vertex.shader_defs.push("DRAPED".into());
        stood_up(to, layout, &[Mesh::ATTRIBUTE_TANGENT])
    }
}

pub type Earth = ExtendedMaterial<StandardMaterial, Texture>;

/// The one material all the ground is drawn with: rain darkens it.
#[derive(Resource)]
pub struct Soil(pub Handle<Earth>);

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Earth>::default());
    let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
    let _ = shaders.insert(SHADER.id(), Shader::from_wgsl(include_str!("soil.wgsl"), "soil.wgsl"));
    let _ = shaders.insert(RINGS.id(), Shader::from_wgsl(include_str!("rings.wgsl"), "rings.wgsl"));
    app.init_resource::<Ground>().add_systems(Startup, setup).add_systems(Update, (follow, attend).chain().in_set(crate::Stage::Surroundings));
}

fn setup(
    mut commands: Commands,
    world: Res<crate::Island>,
    grain: Res<Grain>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Earth>>,
    mut buffers: ResMut<Assets<ShaderStorageBuffer>>,
) {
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
            slide: Vec2::ZERO,
        },
    });
    commands.insert_resource(Soil(material.clone()));
    for level in 0..LEVELS {
        let mesh = meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()));
        commands.spawn((
            Ring { level, mesh: mesh.clone() },
            Stood,
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NoFrustumCulling,
        ));
    }
}

fn snapped(level: usize, focus: Vec2) -> Vec2 {
    let unit = cell(level) * 32.0;
    (focus / unit).round() * unit
}

/// Where the rings should be for ground at `spot`, moving only those that
/// have been left too far behind.
fn moved(plan: Option<Plan>, spot: Vec2) -> Plan {
    let mut plan = plan.unwrap_or([Vec2::NAN; LEVELS]);
    for (level, centre) in plan.iter_mut().enumerate() {
        if !((spot - *centre).abs().max_element() <= cell(level) * 32.0 * STRAY) {
            *centre = snapped(level, spot);
        }
    }
    plan
}

/// Cuts the triangles for a ring, leaving a hole where the finer ring sits.
/// A skirt hangs from every open edge: the two surfaces meet there, but not
/// at the same points, and a pixel of sky can show between.
fn mesh_for(data: &RingData, hole: Option<Vec2>) -> Mesh {
    let s = cell(data.level);
    let n = SIDE as i32;
    let (lo, hi) = match hole {
        Some(inner) => {
            let half = HALF / FOUR as i32;
            let c = ((inner - data.centre) / s).round().as_ivec2() + IVec2::splat(HALF);
            (c - IVec2::splat(half), c + IVec2::splat(half))
        }
        None => (IVec2::splat(-1), IVec2::splat(-1)),
    };
    let holed = |i: i32, j: i32| i >= lo.x && i < hi.x && j >= lo.y && j < hi.y;
    let mut points = data.points.clone();
    let mut indices: Vec<u32> = Vec::with_capacity(SIDE * SIDE * 6);
    let v = |i: i32, j: i32| (j * n + i) as u32;
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            if !holed(i, j) {
                indices.extend([v(i, j), v(i, j + 1), v(i + 1, j), v(i + 1, j), v(i, j + 1), v(i + 1, j + 1)]);
            }
        }
    }
    let mut skirt = |a: u32, b: u32| {
        let base = points.len() as u32;
        for k in [a, b] {
            let mut low = points[k as usize];
            low.position[1] -= s * 3.0;
            low.coarse[0] -= s * 3.0;
            points.push(low);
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
    fn each<T>(points: &[Point], f: impl Fn(&Point) -> T) -> Vec<T> {
        points.iter().map(f).collect()
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, each(&points, |p| p.position))
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, each(&points, |p| p.normal))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, each(&points, |p| p.ground))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, each(&points, |p| p.loose))
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, each(&points, |p| p.colour))
        .with_inserted_attribute(COARSE, each(&points, |p| p.coarse))
        .with_inserted_attribute(COARSE_COLOUR, VertexAttributeValues::Unorm8x4(each(&points, |p| p.coarse_colour)))
        .with_inserted_attribute(COARSE_STUFF, VertexAttributeValues::Unorm8x4(each(&points, |p| p.coarse_stuff)))
        .with_inserted_indices(Indices::U32(indices))
}

/// Every ring for a plan, and a mesh for each that is not as it was.
fn lay_out(world: &World, was: Option<Laid>, plan: Plan) -> (Laid, Vec<(usize, Mesh)>) {
    let world = &world;
    let was = &was;
    let done: Vec<(Arc<RingData>, Option<Mesh>)> = std::thread::scope(|s| {
        let work: Vec<_> = (0..LEVELS)
            .map(|level| {
                s.spawn(move || {
                    let kept = was.as_ref().filter(|w| w.plan[level] == plan[level]).map(|w| w.rings[level].clone());
                    let same = kept.is_some() && was.as_ref().is_some_and(|w| level == 0 || w.plan[level - 1] == plan[level - 1]);
                    let ring = kept.unwrap_or_else(|| Arc::new(build_ring(world, level, plan[level])));
                    let mesh = (!same).then(|| mesh_for(&ring, (level > 0).then(|| plan[level - 1])));
                    (ring, mesh)
                })
            })
            .collect();
        work.into_iter().map(|w| w.join().expect("the ground can be sampled anywhere")).collect()
    });
    let (rings, meshes): (Vec<_>, Vec<_>) = done.into_iter().unzip();
    (Laid { plan, rings }, meshes.into_iter().enumerate().filter_map(|(level, mesh)| Some((level, mesh?))).collect())
}

pub fn follow(
    world: Res<crate::Island>,
    mut focus: ResMut<Focus>,
    mut ground: ResMut<Ground>,
    mut rings: Query<(&Ring, &mut Visibility)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let ground = &mut *ground;
    if let Some(done) = ground.work.as_mut().and_then(check_ready) {
        ground.work = None;
        ground.ready = Some(done);
    }
    let shown = ground.laid.as_ref().map(|l| l.plan);
    let spot = focus.coming().at;
    // Finished ground for somewhere the camera is not going after all.
    let away = |plan: Plan| plan[0].distance(spot);
    let fits = |plan: Plan| if focus.waiting() { moved(Some(plan), spot) == plan } else { shown.is_none_or(|s| away(plan) <= away(s)) };
    if ground.ready.as_ref().is_some_and(|(laid, _)| !fits(laid.plan)) {
        ground.ready = None;
    }
    // For a cut it is kept until the camera goes: the picture on screen
    // still stands on the old.
    if !focus.waiting() && let Some((laid, built)) = ground.ready.take() {
        for (level, mesh) in built {
            if let Some((ring, _)) = rings.iter().find(|(ring, _)| ring.level == level) {
                let _ = meshes.insert(&ring.mesh, mesh);
            }
        }
        for (_, mut visibility) in &mut rings {
            visibility.set_if_neq(Visibility::Visible);
        }
        ground.laid = Some(laid);
    }
    let shown = ground.laid.as_ref().map(|l| l.plan);
    let want = moved(shown, spot);
    if shown == Some(want) || ground.ready.is_some() {
        return;
    }
    focus.owe();
    if ground.work.is_none() {
        let (world, was) = (world.0.clone(), ground.laid.clone());
        ground.work = Some(AsyncComputeTaskPool::get().spawn(async move { lay_out(&world, was, want) }));
    }
}

/// What the camera attends to, as `rings.wgsl` reads it: quarter metres
/// from a kilometre outside the corner of the world.
fn tag(at: Vec2) -> MeshTag {
    let [x, z] = ((at + 1024.0) * 4.0).to_array().map(|v| v.clamp(0.0, 65535.0) as u32);
    MeshTag(x | z << 16)
}

/// Tells everything lying on the rings where they are finest.
fn attend(focus: Res<Focus>, mut all: Query<&mut MeshTag, With<Stood>>) {
    let tag = tag(focus.now().at);
    for mut old in &mut all {
        if old.0 != tag.0 {
            *old = tag.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `rings.wgsl`.
    fn gone_over(p: &Point, focus: Vec2) -> f32 {
        let off = (Vec2::new(p.position[0], p.position[2]) - focus).abs().max_element() / cell(p.coarse[3] as usize);
        ((off - FROM) / (DONE - FROM)).max(p.coarse[3].fract() * 2.0).clamp(0.0, 1.0)
    }

    #[test]
    fn where_one_ring_ends_the_next_has_the_same_ground() {
        let world = crate::test_island::new_world();
        // A hillside, with the rings as far behind as they get.
        let spot = Vec2::new(2840.0, 1660.0);
        let plan: Plan = std::array::from_fn(|level| snapped(level, spot));
        let (fine, coarse) = (build_ring(&world, 1, plan[1]), build_ring(&world, 2, plan[2]));
        let stray = plan[1] + cell(1) * 32.0 * STRAY;
        let on = |ring: &RingData, i: usize, j: usize| ring.points[j * SIDE + i];
        let first = ((plan[1] - plan[2]) / cell(2)).round().as_ivec2() + HALF - HALF / FOUR as i32;
        let mut hills = 0.0f32;
        for k in 0..SIDE {
            for (i, j) in [(k, 0), (k, SIDE - 1), (0, k), (SIDE - 1, k)] {
                let p = on(&fine, i, j);
                assert_eq!(gone_over(&p, stray), 1.0, "all the way over at the edge");
                if i % FOUR == 0 && j % FOUR == 0 {
                    let q = on(&coarse, first.x as usize + i / FOUR, first.y as usize + j / FOUR);
                    assert!(q.position[0] == p.position[0] && q.position[2] == p.position[2]);
                    assert_eq!(gone_over(&q, stray), 0.0, "and the next has not begun");
                    assert!((q.position[1] - p.coarse[0]).abs() < 1e-3);
                    assert!((q.normal[0] - p.coarse[1]).abs() < 1e-3 && (q.normal[2] - p.coarse[2]).abs() < 1e-3);
                    for c in 0..3 {
                        assert!((q.colour[c].sqrt() - p.coarse_colour[c] as f32 / 255.0).abs() < 0.003);
                    }
                } else {
                    hills = hills.max((p.position[1] - p.coarse[0]).abs());
                }
            }
        }
        assert!(hills > 0.05, "there was something to hide: {hills}");
        // Close to, nothing is given away.
        assert_eq!(gone_over(&on(&fine, HALF as usize, HALF as usize), stray), 0.0);
    }

    #[test]
    fn only_rings_left_behind_are_moved() {
        let start = moved(None, Vec2::new(2600.0, 2400.0));
        assert_eq!(moved(Some(start), Vec2::new(2601.0, 2400.0)), start);
        let on = moved(Some(start), Vec2::new(2606.0, 2400.0));
        assert!(on[0] != start[0] && on[1..] == start[1..]);
        let world = crate::test_island::new_world();
        let (laid, all) = lay_out(&world, None, start);
        assert_eq!(all.len(), LEVELS);
        let (_, some) = lay_out(&world, Some(laid), on);
        assert_eq!(some.iter().map(|s| s.0).collect::<Vec<_>>(), [0, 1], "the finest, and the hole for it");
    }
}
