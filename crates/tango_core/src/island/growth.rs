// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What stands on the island that nobody built. Which plants come up where
//! is for `World::habitat` to say. This only puts them there.

use super::{bridle, clear_of_things, elbow, latch, mantel, pocket, sleeve, stitch, tumble};
use crate::noise::{fbm, mix, smoothstep};
use crate::world::cover::Habitat;
use crate::world::{Growth, Look, Obstacle, Surface, Tuft, WORLD_D, WORLD_W, World};
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// How likely a rock is at a spot: ribs of bedrock come in bands and show
/// most where the land is steep or high.
fn rockiness(world: &World, x: f32, z: f32, slope: f32, h: f32) -> f32 {
    let rib = fbm(x / 95.0, z / 95.0, 3, world.seed ^ 81);
    (0.012 + 0.11 * smoothstep(0.35, 0.85, slope) + 0.17 * smoothstep(0.2, 0.5, rib) * smoothstep(0.08, 0.3, slope) + 0.05 * smoothstep(140.0, 300.0, h)).min(0.3)
}

/// How likely a willow thicket is: it wants damp soil out of the wind, and
/// takes the edge of a wood and leaves the middle to the trees.
fn willows(here: &Habitat, h: f32, slope: f32) -> f32 {
    if !(4.0..190.0).contains(&h) || slope > 0.55 {
        return 0.0;
    }
    0.6 * smoothstep(0.3, 0.6, here.wet) * smoothstep(0.4, 0.65, here.lee) * (1.0 - smoothstep(0.3, 0.7, here.wood))
}

/// Boulders and ribs of rock wherever the ground is steep or broken, willow
/// in the hollows and trees in the sheltered valleys. All of it is solid.
pub fn wild(world: &World) -> Vec<Obstacle> {
    let mut all = strew(world, 9.0, 0, |x, z, r, out| {
        let h = world.landform(x, z);
        if h < 0.8 {
            return;
        }
        let slope = world.slope_at(x, z);
        // Where a road was cut into the hill, the bank shows the bedrock.
        let shaped = world.road_shaped(x, z);
        let cutting = if shaped > 0.0 { smoothstep(0.6, 3.0, h - world.height(x, z)) * smoothstep(0.0, 0.25, shaped) } else { 0.0 };
        let rock = r(85) < rockiness(world, x, z, slope, h) + 0.3 * cutting;
        if !rock && r(87) >= willows(&world.habitat(x, z), h, slope) {
            return;
        }
        let Some((height, surface)) = room_for(world, Vec2::new(x, z), 3.2) else { return };
        let (yaw, tint) = (r(92) * TAU, (r(93) * 255.0) as u8);
        if rock {
            if on_a_crest(world, Vec2::new(x, z)) {
                return;
            }
            // Mostly stones a wheel can find; now and then a real boulder.
            let s = (0.16 + 1.5 * r(88).powi(4)) * (1.0 + 0.5 * smoothstep(0.5, 0.9, slope));
            let half = Vec3::new(s * (0.8 + 0.5 * r(89)), s * (0.5 + 0.4 * r(90)), s * (0.8 + 0.5 * r(91)));
            out.push(Obstacle { building: None, look: Look::Rock, centre: Vec3::new(x, height + half.y * 0.45, z), half, yaw, tint });
        } else if matches!(surface, Surface::Grass | Surface::Mud) {
            let half = Vec3::new(0.8 + 0.7 * r(89), 0.55 + 0.45 * r(90), 0.8 + 0.7 * r(91));
            out.push(Obstacle { building: None, look: Look::Willow, centre: Vec3::new(x, height + half.y * 0.8, z), half, yaw, tint });
        }
    });
    all.extend(strew(world, 6.5, 300, |x, z, r, out| {
        if !(5.0..150.0).contains(&world.landform(x, z)) {
            return;
        }
        let here = world.habitat(x, z);
        if r(85) >= 0.8 * smoothstep(0.35, 0.8, here.wood) {
            return;
        }
        // (A trunk needs no more room by a road than a post does, but its
        // boughs do.)
        let Some((height, Surface::Grass)) = room_for(world, Vec2::new(x, z), 4.0) else { return };
        // Alder has the wet feet, and the edge where the light gets in.
        let alder = r(86) < smoothstep(0.35, 0.65, here.wet) * 0.8 + 0.5 * (1.0 - smoothstep(0.5, 0.95, here.wood));
        // The better the shelter the taller they get.
        let grown = (0.55 + 0.45 * r(88)) * mix(0.6, 1.0, smoothstep(0.4, 0.9, here.lee));
        let (look, tall) = if alder { (Look::Alder, 5.5 * grown) } else { (Look::Spruce, 13.0 * grown) };
        let trunk = tall * if alder { 0.017 } else { 0.0135 };
        let half = Vec3::new(trunk, tall * 0.5, trunk);
        out.push(Obstacle { building: None, look, centre: Vec3::new(x, height + half.y - 0.1, z), half, yaw: r(92) * TAU, tint: (r(93) * 255.0) as u8 });
    }));
    all
}

/// Whether the land falls away on both sides of here. A loose stone would
/// have rolled off, and from far away, where the ground is drawn too coarsely
/// to come to so thin a top, it would hang in the sky.
fn on_a_crest(world: &World, at: Vec2) -> bool {
    let top = world.landform(at.x, at.y) - 3.0;
    [Vec2::X, Vec2::Y, Vec2::new(0.7, 0.7), Vec2::new(0.7, -0.7)].into_iter().any(|way| {
        [at + way * 22.0, at - way * 22.0].into_iter().all(|p| world.landform(p.x, p.y) < top)
    })
}

/// One spot in every `step` by `step` square of the world, somewhere in it,
/// with numbers of its own to go by. No spot knows about any other, so
/// they are shared out and then put back in order.
fn strew(world: &World, step: f32, salts: u32, at: impl Fn(f32, f32, &dyn Fn(u32) -> f32, &mut Vec<Obstacle>) + Sync) -> Vec<Obstacle> {
    let rows: Vec<i32> = (0..(WORLD_D / step) as i32).collect();
    let share = |rows: &[i32]| {
        let mut out = Vec::new();
        for &iz in rows {
            for ix in 0..(WORLD_W / step) as i32 {
                let r = |salt: u32| world.scatter(ix, iz, salt + salts);
                at((ix as f32 + r(83)) * step, (iz as f32 + r(84)) * step, &r, &mut out);
            }
        }
        out
    };
    std::thread::scope(|all| {
        let hands: Vec<_> = rows.chunks(24).map(|rows| all.spawn(|| share(rows))).collect();
        hands.into_iter().flat_map(|hand| hand.join().unwrap()).collect()
    })
}

/// How high the ground is and what it is, if something solid may stand
/// there without being in anybody's way.
fn room_for(world: &World, at: Vec2, verge: f32) -> Option<(f32, Surface)> {
    if !world.off_road(at.x, at.y, verge) || world.settled(at) || super::concertina::chute(at) || super::plumage::threads(at) || super::pales::threads(at) || super::mirror::threads(at) || super::west::on_spur(at) || bridle::threads(at) || super::bite::threads(at) || super::collar::threads(at) || super::fan::threads(at) || super::choir::threads(at) || super::bellows::threads(at) || super::chimes::threads(at) || super::clasp::threads(at) || elbow::threads(at) || latch::threads(at) || pocket::threads(at) || tumble::threads(at) || mantel::threads(at) || sleeve::threads(at) || stitch::threads(at) || world.places.iter().any(|p| p.pos.distance(at) < p.radius + 6.0) {
        return None;
    }
    let g = world.ground(at.x, at.y);
    (g.water.is_none() && g.surface != Surface::Water && clear_of_things(world, at, 4.0)).then_some((g.height, g.surface))
}

/// The low growth for one patch of the island. A wheel goes straight over
/// all of it. Asking for neighbouring patches gives growth that meets
/// without a seam.
pub fn cover_in(world: &World, min: Vec2, max: Vec2) -> Vec<Tuft> {
    const STEP: f32 = 2.8;
    let mut out = Vec::new();
    for iz in (min.y / STEP).floor() as i32 - 1..=(max.y / STEP).ceil() as i32 {
        for ix in (min.x / STEP).floor() as i32 - 1..=(max.x / STEP).ceil() as i32 {
            let r = |salt: u32| world.scatter(ix, iz, salt);
            let (x, z) = ((ix as f32 + r(94)) * STEP, (iz as f32 + r(95)) * STEP);
            if x < min.x || x >= max.x || z < min.y || z >= max.y {
                continue;
            }
            let h = world.landform(x, z);
            if !(2.5..380.0).contains(&h) {
                continue;
            }
            let here = world.habitat(x, z);
            // Each sort where it does well, in the order they get the light.
            // Lupine and putchki keep company with their own kind.
            let company = |salt: u32, size: f32| smoothstep(-0.05, 0.3, fbm(x / size, z / size, 2, world.seed ^ salt));
            let sorts = [
                (Growth::Fern, 0.8 * here.wood),
                (Growth::Putchki, 0.4 * here.meadow * smoothstep(0.25, 0.6, here.lee) * company(103, 26.0)),
                (Growth::Lupine, 0.8 * here.meadow * company(102, 21.0)),
                (Growth::Heath, 0.65 * here.heath + 0.1 * here.fell),
                (Growth::Tussock, 0.5 * (1.0 - here.fell) * (1.0 - here.wood) * (1.0 - 0.5 * here.meadow) * (0.35 + 0.65 * company(104, 15.0)) + 0.35 * here.bog),
            ];
            let mut left = r(97);
            let Some((kind, _)) = sorts.into_iter().find(|(_, share)| {
                left -= share;
                left < 0.0
            }) else {
                continue;
            };
            if !world.off_road(x, z, 0.7) || world.settled(Vec2::new(x, z)) && r(101) < 0.8 {
                continue;
            }
            let g = world.ground(x, z);
            // Marram is a tussock as well, and what holds a dune together.
            let holds = g.surface == Surface::Mud || g.surface == Surface::Sand && world.drift(x, z) > 0.3 && g.height > 3.2;
            let rooted = g.surface == Surface::Grass || holds && kind == Growth::Tussock;
            if !rooted || g.water.is_some() || world.under_house(x, z, 0.3) {
                continue;
            }
            out.push(Tuft { kind, pos: Vec3::new(x, g.height, z), size: 0.7 + 0.6 * r(100) });
        }
    }
    out
}
