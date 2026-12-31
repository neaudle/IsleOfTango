// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What is printed on the map, all of it read off the island: the lie of the
//! land, the river, the roads, and every house and tree where it stands. It is
//! made once, on another thread, while the game opens. What the driver has
//! learned since, and what changes, is in `margin.rs`.

use super::ink::{ALWAYS, Hand, Ink, On, colour};
use super::view::{TALLER, lie};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::math::Vec3Swizzles;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use tango_core::homes::{Home, Roof};
use tango_core::world::{Look, Obstacle, Road, Surface, WORLD_D, WORLD_W, World};

pub const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("91d4c2be-70a3-4f16-8c5d-2be9047fa638");

/// Between soundings, m, and how many there are across and down (`relief.wgsl`).
const CELL: f32 = 8.0;
const SIDE: usize = (WORLD_W / CELL) as usize + 1;
const DOWN: usize = (WORLD_D / CELL) as usize + 1;
/// How far the sea goes on past the edge of the world, m.
const OCEAN: f32 = 30_000.0;

pub const INK: u32 = 0x24312f;
pub const PAPER: u32 = 0xf6efda;
const EARTH: u32 = 0x6e4526;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Relief {
    #[texture(0, sample_type = "float", filterable = false)]
    pub heights: Handle<Image>,
    #[texture(1)]
    #[sampler(2)]
    pub cover: Handle<Image>,
    /// How high the sea stands, in x.
    #[uniform(3)]
    pub tide: Vec4,
}

impl Material for Relief {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub struct Sheet {
    pub heights: Image,
    pub cover: Image,
    pub land: Mesh,
    /// Houses and trees, with the light already on them.
    pub built: Mesh,
    pub roads: Mesh,
    pub names: Mesh,
}

impl Sheet {
    pub fn print(world: &World) -> Sheet {
        let soundings: Vec<f32> = (0..SIDE * DOWN)
            .map(|k| {
                let (x, z) = ((k % SIDE) as f32 * CELL, (k / SIDE) as f32 * CELL);
                let land = world.landform(x, z);
                // A road along the shore is what the tide covers and clears.
                let shore = (-8.0..1.5).contains(&land) && world.road_shaped(x, z) > 0.0;
                if shore { world.height(x, z) } else { land.max(world.lake_at(x, z).map_or(f32::MIN, |l| l.level)) }
            })
            .collect();
        let size = |w: usize, d: usize| Extent3d { width: w as u32, height: d as u32, depth_or_array_layers: 1 };
        let bytes = soundings.iter().flat_map(|h| h.to_le_bytes()).collect();
        let heights = Image::new(size(SIDE, DOWN), TextureDimension::D2, bytes, TextureFormat::R32Float, RenderAssetUsages::RENDER_WORLD);
        let mut cover = Image::new(size(SIDE - 1, DOWN - 1), TextureDimension::D2, cover(world), TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
        cover.sampler = ImageSampler::linear();
        Sheet { heights, cover, land: land(&soundings), built: built(world), roads: roads(world).mesh(), names: names(world, &soundings).mesh() }
    }
}

/// How deep the nearest lake is here, m, and less than nothing on dry land. It
/// runs smoothly through the shore, so that the map can draw one.
fn wade(world: &World, x: f32, z: f32) -> f32 {
    let deep = world.lakes.iter().map(|l| (l.level - world.landform(x, z)).min(l.reach() - l.centre.distance(Vec2::new(x, z))));
    deep.fold(-4.0, f32::max)
}

/// How much wood, bare rock and bog there is, a cell to a point, and how deep
/// the lakes are: half is the shore. Rock and bog in one place is lava, and
/// rock and wood is dunes.
fn cover(world: &World) -> Vec<u8> {
    let (side, down) = (SIDE - 1, DOWN - 1);
    let mut data = vec![0u8; side * down * 4];
    let rows = down.div_ceil(8);
    std::thread::scope(|s| {
        for (band, part) in data.chunks_mut(rows * side * 4).enumerate() {
            s.spawn(move || {
                for (k, out) in part.chunks_exact_mut(4).enumerate() {
                    let (x, z) = (((k % side) as f32 + 0.5) * CELL, ((k / side + band * rows) as f32 + 0.5) * CELL);
                    if world.landform(x, z) > 0.0 {
                        let here = world.habitat(x, z);
                        let ground = world.ground(x, z);
                        let stone = ground.stone;
                        // Bare rock is never bog, so the two together stand for young lava.
                        let lava = ((world.crust(x, z) - 0.3) * 4.0).clamp(0.0, 1.0);
                        let (stone, bog) = (stone.max(lava), (here.bog * (1.0 - stone)).max(lava));
                        // Nor does much wood stand on bare rock: all of both is dunes.
                        let blown = ground.surface == Surface::Sand && world.drift(x, z) > 0.3;
                        // Clear bog on sand so wet hollows cannot also read as lava.
                        let (wood, stone, bog) = if blown { (1.0, 1.0, 0.0) } else { (here.wood * (1.0 - lava) * (1.0 - 0.5 * stone), stone, bog) };
                        out.copy_from_slice(&[wood, stone, bog, 0.5 + wade(world, x, z) / 8.0].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
                    }
                }
            });
        }
    });
    data
}

fn land(soundings: &[f32]) -> Mesh {
    let mut points: Vec<[f32; 3]> = soundings.iter().enumerate().map(|(k, h)| [(k % SIDE) as f32 * CELL, h.max(0.0) * TALLER, (k / SIDE) as f32 * CELL]).collect();
    let mut order: Vec<u32> = Vec::with_capacity(SIDE * DOWN * 6);
    for z in 0..DOWN - 1 {
        for x in 0..SIDE - 1 {
            let k = (z * SIDE + x) as u32;
            let down = k + SIDE as u32;
            order.extend([k, down, k + 1, k + 1, down, down + 1]);
        }
    }
    // The open sea, in four strips round the edge.
    let (w, d, far) = (WORLD_W, WORLD_D, OCEAN);
    for [x0, z0, x1, z1] in [[-far, -far, w + far, 0.0], [-far, d, w + far, d + far], [-far, 0.0, 0.0, d], [w, 0.0, w + far, d]] {
        let k = points.len() as u32;
        points.extend([[x0, 0.0, z0], [x1, 0.0, z0], [x0, 0.0, z1], [x1, 0.0, z1]]);
        order.extend([k, k + 2, k + 1, k + 1, k + 2, k + 3]);
    }
    let normals = vec![[0.0, 1.0, 0.0]; points.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(order))
}

/// Flat faces, each its own colour with the map's light on it.
#[derive(Default)]
struct Card {
    points: Vec<[f32; 3]>,
    colours: Vec<[f32; 4]>,
}

impl Card {
    /// A flat face with its corners in order round it.
    fn face(&mut self, corners: &[Vec3], from: Vec3, rgb: u32) {
        let mut n = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or_zero();
        if n.dot(corners[0] - from) < 0.0 {
            n = -n;
        }
        let lit = 0.7 + 0.5 * n.dot(Vec3::new(-0.49, 0.75, -0.44)).max(0.0);
        // Printed: a little of the paper is in every colour.
        let paper = colour(PAPER);
        let ink = colour(rgb);
        let c = [0, 1, 2].map(|k| ink[k] * 0.95 + paper[k] * 0.05);
        for k in 1..corners.len() - 1 {
            for p in [corners[0], corners[k], corners[k + 1]] {
                self.points.push(p.to_array());
                self.colours.push([c[0] * lit, c[1] * lit, c[2] * lit, 1.0]);
            }
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; self.points.len()])
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colours)
    }
}

fn built(world: &World) -> Mesh {
    let mut card = Card::default();
    for ob in &world.obstacles {
        let foot = lie(world, ob.centre.xz()) * TALLER;
        match ob.look {
            Look::House => {
                let home = Home::of(world, ob);
                let walls = (ob.centre.y + ob.half.y - world.height(ob.centre.x, ob.centre.z)).clamp(2.4, 5.0);
                house(&mut card, ob, foot, walls, home.rise, home.roof, home.paint, home.tin);
            }
            Look::Depot => house(&mut card, ob, foot, 0.6, ob.half.x, Roof::Round, 0x9aa19c, 0x9aa19c),
            // Twice life size: it is there to be found by.
            Look::Lighthouse if ob.tint == 0 => {
                let at = Vec3::new(ob.centre.x, foot, ob.centre.z);
                let ring = |r: f32, y: f32| -> Vec<Vec3> { (0..8).map(|k| at + Quat::from_rotation_y(k as f32 * std::f32::consts::FRAC_PI_4) * Vec3::X * r + Vec3::Y * y).collect() };
                let rings = [(4.2, 0.0), (3.8, 7.0), (3.4, 13.0), (3.0, 19.0), (2.7, 24.0), (2.2, 28.0), (0.1, 32.0)].map(|(r, y)| ring(r, y));
                for (n, pair) in rings.windows(2).enumerate() {
                    for k in 0..8 {
                        let next = (k + 1) % 8;
                        let middle = at + Vec3::Y * pair[0][k].y.midpoint(pair[1][k].y) - Vec3::Y * at.y;
                        card.face(&[pair[0][k], pair[0][next], pair[1][next], pair[1][k]], middle, if n % 2 == 0 { 0xf0ebdc } else { 0xb23a2c });
                    }
                }
            }
            Look::Spruce | Look::Alder => {
                let (r, tall, rgb) = if ob.look == Look::Spruce { (2.0, 7.5, 0x3f6b4c) } else { (2.3, 5.0, 0x7f9a55) };
                let at = Vec3::new(ob.centre.x, foot, ob.centre.z);
                let ring: Vec<Vec3> = (0..5).map(|k| at + Quat::from_rotation_y(ob.yaw + k as f32 * std::f32::consts::TAU / 5.0) * Vec3::X * r).collect();
                for k in 0..5 {
                    card.face(&[ring[k], ring[(k + 1) % 5], at + Vec3::Y * tall], at, rgb);
                }
            }
            _ => {}
        }
    }
    card.mesh()
}

#[allow(clippy::too_many_arguments)]
fn house(card: &mut Card, ob: &Obstacle, foot: f32, walls: f32, rise: f32, roof: Roof, paint: u32, tin: u32) {
    // A little over life size, as houses on maps are.
    let h = ob.half * 1.15;
    let at = Vec3::new(ob.centre.x, foot, ob.centre.z);
    let p = |x: f32, y: f32, z: f32| at + ob.dir_to_world(Vec3::new(x, y, z));
    let middle = p(0.0, walls * 0.5, 0.0);
    // Across the ridge and along it, whichever way it runs.
    let along_x = matches!(roof, Roof::Long | Roof::Saltbox | Roof::Turf);
    let (across, along) = if along_x { (h.z, h.x) } else { (h.x, h.z) };
    let q = |a: f32, y: f32, l: f32| if along_x { p(l, y, a) } else { p(a, y, l) };
    // The end of the house, from one eave over the ridge to the other.
    let end: Vec<Vec2> = if roof == Roof::Round {
        (0..=6).map(|k| Vec2::from_angle(std::f32::consts::PI * k as f32 / 6.0) * Vec2::new(across, rise) + Vec2::Y * walls).collect()
    } else {
        vec![Vec2::new(across, walls), Vec2::new(0.0, walls + rise), Vec2::new(-across, walls)]
    };
    for side in [-1.0, 1.0] {
        let mut gable = vec![q(-across, -3.0, side * along), q(across, -3.0, side * along)];
        gable.extend(end.iter().map(|e| q(e.x, e.y, side * along)));
        card.face(&gable, middle, paint);
        card.face(&[q(side * across, -3.0, -along), q(side * across, -3.0, along), q(side * across, walls, along), q(side * across, walls, -along)], middle, paint);
    }
    for e in end.windows(2) {
        card.face(&[q(e[0].x, e[0].y, -along), q(e[0].x, e[0].y, along), q(e[1].x, e[1].y, along), q(e[1].x, e[1].y, -along)], middle, tin);
    }
}

/// A point on the map over this one on the island.
pub fn on_the_map(world: &World, p: Vec2) -> Vec3 {
    Vec3::new(p.x, lie(world, p).max(0.4) * TALLER + 0.3, p.y)
}

fn roads(world: &World) -> Ink {
    let mut ink = Ink::default();
    // Paths to front doors, from close to.
    for path in &world.plots.paths {
        for leg in path.windows(2) {
            ink.line(On::Land(on_the_map(world, leg[0])), On::Land(on_the_map(world, leg[1])), 1.0, 0.7, colour(0xb08a5c), [0.0, 0.5]);
        }
    }
    // A stream gets wider than life the further it goes, and the roads go over it.
    for stream in world.river.streams() {
        for (k, leg) in world.river.reaches[stream].windows(2).enumerate() {
            let on = [0, 1].map(|k| On::Land(on_the_map(world, leg[k].at.xz())));
            ink.line(on[0], on[1], 1.0 + 0.005 * k as f32, leg[0].half * 2.0, colour(0x4f94a8), ALWAYS);
        }
    }
    let on = |p: &Vec3| On::Land(on_the_map(world, p.xz()));
    // The least road first, so that the best lies on top where they meet. One
    // over the sands comes and goes.
    let mut order: Vec<&Road> = world.roads.iter().filter(|r| r.kind != Surface::Sand).collect();
    let rank = |r: &Road| match r.kind {
        Surface::Asphalt => 2,
        Surface::Gravel => 1,
        _ => 0,
    };
    order.sort_by_key(|r| rank(r));
    for r in &order {
        let (wide, rim) = [(0.0, 0x6b4a30), (3.4, 0x5b4636), (5.8, 0x472c1e)][rank(r)];
        for leg in r.pts.windows(2).filter(|_| wide > 0.0) {
            ink.line(on(&leg[0]), on(&leg[1]), wide, r.half_width * 2.0 + 0.8, colour(rim), ALWAYS);
        }
    }
    for r in &order {
        let (wide, fill) = [(1.5, 0x6b4a30), (1.8, 0xf7ecd0), (3.8, 0xe27a35)][rank(r)];
        for (k, leg) in r.pts.windows(2).enumerate() {
            // A track is dashes.
            if rank(r) > 0 || k % 2 == 0 {
                ink.line(on(&leg[0]), on(&leg[1]), wide, r.half_width * if rank(r) == 0 { 1.2 } else { 2.0 }, colour(fill), ALWAYS);
            }
        }
    }
    ink
}

/// Hilltops worth a figure: nothing higher for a good way round.
fn tops(soundings: &[f32]) -> Vec<(Vec2, f32)> {
    const ROUND: i32 = 42;
    let at = |x: i32, z: i32| soundings[z.clamp(0, DOWN as i32 - 1) as usize * SIDE + x.clamp(0, SIDE as i32 - 1) as usize];
    let mut all = Vec::new();
    for z in 0..DOWN as i32 {
        for x in 0..SIDE as i32 {
            let h = at(x, z);
            // The nearest few settle it for nearly every spot.
            let highest = |r: i32, step: usize| (-r..=r).step_by(step).all(|dz| (-r..=r).step_by(step).all(|dx| (dx, dz) == (0, 0) || at(x + dx, z + dz) < h));
            if h > 40.0 && highest(1, 1) && highest(ROUND, 1) {
                all.push((Vec2::new(x as f32, z as f32) * CELL, h));
            }
        }
    }
    all
}

fn names(world: &World, soundings: &[f32]) -> Ink {
    let mut ink = Ink::default();
    let over = |p: Vec2| On::Over(on_the_map(world, p));
    let halo = Some(PAPER);

    // Every house by name, once there is room for it.
    for plot in &world.plots.all {
        let top = On::Over(on_the_map(world, plot.centre) + Vec3::Y * 8.0);
        let hand = Hand { halo, shows: [0.0, 0.17], ..Hand::plain(6.2, EARTH) };
        ink.centred(top, Vec2::new(0.0, 9.0), plot.name, hand);
    }
    // Roads, where they are longest from anything else.
    for road in world.roads.iter().filter(|r| r.half_width < 5.0 && r.pts.len() > 8) {
        let hand = Hand { halo, spread: 1.4, shows: [0.0, 0.6], ..Hand::plain(6.6, 0x8a3f1c) };
        let at = road.pts[road.pts.len() * 2 / 5].xz();
        ink.centred(over(at), Vec2::new(0.0, 9.0), road.name, hand);
    }
    for (at, h) in tops(soundings) {
        let on = over(at);
        for (wide, rgb) in [(5.5, PAPER), (1.8, EARTH)] {
            for (a, b) in [((-5.0, -4.0), (5.0, -4.0)), ((5.0, -4.0), (0.0, 5.0)), ((0.0, 5.0), (-5.0, -4.0))] {
                ink.stroke(on, a.into(), b.into(), wide, colour(rgb), ALWAYS);
            }
        }
        ink.write(on, Vec2::new(11.0, -4.0), &format!("{h:.0}"), Hand { halo, ..Hand::plain(8.0, EARTH) });
    }
    let (name, at) = tango_core::island::village();
    ink.centred(over(at), Vec2::new(-10.0, 30.0), name, Hand { halo, spread: 4.5, shows: [0.92, 1.0e6], ..Hand::plain(13.0, INK) });
    ink
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hilltops_are_told_from_shoulders() {
        let world = crate::test_island::new_world();
        let soundings: Vec<f32> = (0..SIDE * DOWN).map(|k| world.landform((k % SIDE) as f32 * CELL, (k / SIDE) as f32 * CELL)).collect();
        let tops = tops(&soundings);
        let highest = soundings.iter().copied().fold(0.0, f32::max);
        assert!((2..14).contains(&tops.len()), "{} of them", tops.len());
        assert!(tops.iter().any(|t| t.1 == highest));
    }
}
