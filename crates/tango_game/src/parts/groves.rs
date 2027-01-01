// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The trees, the willow thickets and the salmonberry bushes. Of a tree the world's own obstacle is
//! only the trunk, as tall as the tree: a rover can drive in under the
//! boughs, and what stops it is what it can see. A thicket is solid through.
//!
//! The whole island's wood stands all the time, gathered up by the square
//! like the rocks in `wild.rs`, and casts the shadows. What is within reach
//! of the eye gets its leaf as well (`leaves`), which `turf` hangs on the
//! same boughs and keeps moving. A leaf goes back into its bough with
//! distance, so a wood thins into its own shape.

use crate::wild::{ALOFT, Ball, Batch, CHUNK, Root, ball, blend, hex};
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::TAU;
use tango_core::world::{Look, Obstacle, World};

/// The squares the leaf is grown in, m.
pub const PATCH: f32 = 32.0;

/// How far over a tree has been blown for each metre up it.
const LEAN: f32 = 0.045;

type Colour = [f32; 3];

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

fn dim(c: Colour, by: f32) -> Colour {
    c.map(|v| v * by)
}

/// Out from the middle, and across that.
fn ways(a: f32) -> (Vec3, Vec3) {
    (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(-a.sin(), 0.0, a.cos()))
}

/// One tree or thicket, and its own dice.
struct Plant<'a> {
    world: &'a World,
    id: i32,
    ob: &'a Obstacle,
}

impl<'a> Plant<'a> {
    fn new(world: &'a World, id: usize) -> Self {
        let ob = &world.obstacles[id];
        // The claw goes for individual berries. Keep their original spread
        // when a signpost or a boat is added elsewhere. Brambles are planted
        // in one run, formerly starting at obstacle 1281 on the starter island.
        let seed = if ob.look == Look::Salmonberry {
            1281 + world.obstacles[..id].iter().rev().take_while(|o| o.look == Look::Salmonberry).count()
        } else {
            id
        };
        Self { world, id: seed as i32, ob }
    }

    fn r(&self, k: i32, salt: u32) -> f32 {
        self.world.scatter(k, self.id, salt)
    }

    fn tint(&self) -> f32 {
        self.ob.tint as f32 / 255.0
    }

    fn tall(&self) -> f32 {
        self.ob.half.y * 2.0
    }

    fn foot(&self) -> Vec3 {
        self.ob.centre - Vec3::Y * self.ob.half.y
    }

    /// Any way at all, evenly.
    fn any(&self, k: i32, salt: u32) -> Vec3 {
        let up = self.r(k, salt) * 2.0 - 1.0;
        ways(self.r(k, salt + 1) * TAU).0 * (1.0 - up * up).sqrt() + Vec3::Y * up
    }
}

/// A tapering five-sided stem.
fn stem(batch: &mut Batch, foot: Vec3, top: Vec3, wide: f32, bark: Colour) {
    for k in 0..5 {
        let (a, b) = (ways(k as f32 / 5.0 * TAU).0, ways((k + 1) as f32 / 5.0 * TAU).0);
        for (at, normal) in [(foot + a * wide, a), (top + a * wide * 0.35, a), (foot + b * wide, b), (foot + b * wide, b), (top + a * wide * 0.35, a), (top + b * wide * 0.35, b)] {
            batch.put(at, normal, bark);
        }
    }
}

/// A clump of leaf: where its middle is and how far it goes each way.
#[derive(Clone, Copy)]
struct Clump {
    middle: Vec3,
    half: Vec3,
}

impl Clump {
    fn at(&self, way: Vec3) -> Vec3 {
        self.middle + way * self.half
    }

    fn ground(&self, world: &World) -> f32 {
        world.height(self.middle.x, self.middle.z)
    }

    /// The clump seen from afar: a lump, shaded as one round thing, dark
    /// underneath.
    fn lump(&self, batch: &mut Batch, p: &Plant, n: i32, shape: &Ball, leaf: Colour, floor: f32) {
        let rough: Vec<f32> = (0..shape.points.len()).map(|k| 0.50 + 0.28 * p.r(n + k as i32, 285)).collect();
        for (f, face) in shape.faces.iter().enumerate() {
            // Sprays catch the light here and there, and leave gaps.
            let vary = 0.72 + 0.46 * p.r(n + f as i32, 287);
            for &i in face {
                let way = shape.points[i];
                let mut at = self.at(way * rough[i]);
                at.y = at.y.max(floor);
                // What stands proud is in the light, what lies back is not.
                let lit = vary * (0.62 + 0.28 * way.y + 0.6 * (rough[i] - 0.50));
                batch.put(at, way + Vec3::Y * 0.35, dim(leaf, lit));
            }
        }
    }

    /// The same close by: sprays of leaf standing out all over it, but for
    /// where it runs into another of `all`.
    fn sprays(&self, batch: &mut Batch, p: &Plant, n: i32, spray: &Spray, all: &[Clump], floor: f32) {
        // As thick on a big clump as on a small one.
        let round = (self.half.x * self.half.z + 2.0 * self.half.x.max(self.half.z) * self.half.y) / 3.0;
        let count = ((spray.count * round) as i32).min(EACH);
        for i in 0..count {
            let k = n + i;
            // Wound round it from top to bottom and shaken a little. Thrown on
            // anyhow, they leave a bald patch on nearly every bush.
            let up = 1.0 - 2.0 * (i as f32 + p.r(k, 500)) / count as f32;
            let turn = (i as f32 * 0.618_034).fract() * TAU + (p.r(k, 501) - 0.5) * 0.12;
            let way = ways(turn).0 * (1.0 - up * up).max(0.0).sqrt() + Vec3::Y * up;
            let from = self.at(way * (0.80 + 0.22 * p.r(k, 502)));
            let buried = all.iter().any(|c| c.middle != self.middle && ((from - c.middle) / c.half).length() < 0.48);
            if buried || from.y < floor {
                continue;
            }
            // Laid over the clump like shingles, more than standing off it, so
            // that whichever way it is looked at there is leaf to see.
            let any = p.any(k, 503);
            let on = (any - way * any.dot(way) + way * (0.25 + 0.55 * p.r(k, 504)) + Vec3::new(0.25, -0.15, 0.0)).normalize_or(Vec3::Y);
            let long = spray.long * (0.7 + 0.6 * p.r(k, 505));
            batch.root = Some(Root { at: from - Vec3::Y * spray.long * 0.8, own: 0.5 + 0.5 * p.r(k, 506), limp: ALOFT + 0.42 });
            let across = on.cross(way).normalize_or(Vec3::Z);
            let over = across.cross(on).normalize_or(Vec3::Y);
            // Brighter where the sky gets at it.
            let c = dim(blend(spray.leaf, spray.new, 0.65 * p.r(k, 507) * (0.4 + 0.6 * way.y.max(0.0))), 0.80 + 0.22 * way.y + 0.22 * p.r(k, 508));
            for j in 0..spray.leaves {
                let u = 0.15 + 0.85 * j as f32 / spray.leaves as f32;
                let sign = if j % 2 == 0 { 1.0 } else { -1.0 };
                let base = from + on * long * u;
                let to = (on * 0.75 + across * sign * 0.75 * (1.1 - u) + over * 0.25).normalize_or(on);
                let size = spray.size * (1.15 - 0.4 * u);
                let edge = to.cross(over).normalize_or(across) * size * spray.wide;
                // Now and then one is blown over and shows its silver side.
                let turned = p.r(k * 8 + j, 509) < spray.silver;
                let c = if turned { blend(c, hex(0xa7b08a), 0.6) } else { c };
                batch.leaf(base, base + to * size, edge, way + Vec3::Y * 0.45, dim(c, 0.80), dim(c, 1.08));
            }
        }
    }
}

/// The most sprays on one clump.
const EACH: i32 = 720;

struct Spray {
    /// How many on a clump a metre from middle to edge.
    count: f32,
    leaves: i32,
    long: f32,
    size: f32,
    /// Of a leaf: half its width over its length.
    wide: f32,
    leaf: Colour,
    new: Colour,
    silver: f32,
}

/// The boughs of a spruce, in whorls: where each leaves the trunk, its tip,
/// the middle of it, and how far it reaches.
fn boughs(p: &Plant, mut each: impl FnMut(i32, f32, Vec3, Vec3, Vec3, f32)) {
    let (tall, foot) = (p.tall(), p.foot());
    let along = |y: f32| foot + Vec3::new(y * LEAN, y, 0.0);
    let whorls = 7 + (tall * 0.3) as i32;
    for w in 0..whorls {
        let u = (w as f32 + 0.5 * p.r(w, 271)) / whorls as f32;
        // Clear below for as high as an islander walks, on a grown tree.
        let y = tall * (0.17 + 0.8 * u);
        let reach = tall * 0.23 * (1.0 - u).powf(0.8) + 0.1;
        let count = if u < 0.6 { 8 } else { 6 };
        for k in 0..count {
            let n = w * 16 + k;
            let a = p.ob.yaw + w as f32 * 2.4 + (k as f32 + 0.5 * p.r(n, 272)) / count as f32 * TAU;
            let (out, _) = ways(a);
            // Shorter to windward.
            let far = reach * (0.70 + 0.50 * p.r(n, 273)) * (1.0 + 0.3 * out.x);
            let tip = along(y) + out * far - Vec3::Y * far * (0.28 + 0.2 * p.r(n, 274));
            each(n, a, along(y + far * 0.18), along(y) + out * far * 0.58 - Vec3::Y * far * 0.02, tip, far);
        }
    }
}

fn needles(p: &Plant) -> Colour {
    blend(hex(0x1f3027), hex(0x34462b), p.tint())
}

/// Whorls of drooping boughs.
fn spruce(batch: &mut Batch, p: &Plant) {
    let (tall, foot) = (p.tall(), p.foot());
    let along = |y: f32| foot + Vec3::new(y * LEAN, y, 0.0);
    stem(batch, foot, along(tall * 0.95), p.ob.half.x * 1.1, blend(hex(0x4e4138), hex(0x74685c), p.r(0, 270)));
    let needles = needles(p);
    boughs(p, |n, a, from, mid, tip, far| {
        let (out, side) = ways(a);
        let dark = dim(needles, 0.5 + 0.15 * p.r(n, 275));
        // This year's growth is the lighter for being at the end.
        let new = blend(needles, hex(0x56663a), 0.1 + 0.4 * p.r(n, 276));
        let light = out * 0.75 + Vec3::Y * 0.8;
        for sign in [-1.0, 1.0] {
            let edge = mid + side * sign * far * 0.34 - Vec3::Y * far * 0.13;
            batch.put(from, light, dark);
            batch.put(edge, light + side * sign * 0.8, dim(needles, 0.86));
            batch.put(tip, light, new);
        }
    });
    // The leader.
    let (a, b) = (along(tall * 0.9), along(tall));
    for side in [Vec3::X, Vec3::Z] {
        for (at, c) in [(a - side * 0.09, needles), (a + side * 0.09, needles), (b, hex(0x4b5a35))] {
            batch.put(at, Vec3::Y + side, c);
        }
    }
}

/// Twigs combed out from the rib of every bough, one lying over the next.
fn needled(batch: &mut Batch, p: &Plant) {
    let needles = needles(p);
    boughs(p, |n, a, from, mid, tip, far| {
        let (out, side) = ways(a);
        let count = if far > 1.0 { 16 } else { 9 };
        for sign in [-1.0, 1.0] {
            for j in 0..count {
                let k = n * 32 + j + if sign > 0.0 { 16 } else { 0 };
                let u = (j as f32 + 0.7 * p.r(k, 520)) / count as f32;
                // Along the rib, which goes over at the middle.
                let at = if u < 0.5 { from.lerp(mid, 0.25 + u * 1.5) } else { mid.lerp(tip, (u - 0.5) * 1.9) };
                let long = far * (0.44 - 0.27 * u) * (0.75 + 0.4 * p.r(k, 521)) * (0.55 + 1.2 * u).min(1.0) + 0.05;
                batch.root = Some(Root { at: at - Vec3::Y * 0.3, own: 0.4 + 0.6 * p.r(k, 522), limp: ALOFT + 0.18 });
                let to = (out * (0.45 + 0.5 * u) + side * sign * (1.0 - 0.45 * u) - Vec3::Y * (0.22 + 0.32 * p.r(k, 523))).normalize();
                let c = dim(needles, 0.72 + 0.45 * p.r(k, 524));
                let new = blend(c, hex(0x5f7440), 0.15 + 0.5 * p.r(k, 525));
                let normal = out * 0.6 + Vec3::Y * 0.9 + side * sign * 0.4;
                let wide = to.cross(Vec3::Y).normalize_or(out) * long * 0.115;
                let start = at + Vec3::Y * 0.025;
                batch.leaf(start, start + to * long, wide, normal, dim(c, 0.7), new);
                // And one hanging under it, for the depth.
                batch.leaf(at, at + to * long * 0.75 - Vec3::Y * long * 0.38, wide * 0.8, normal, dim(c, 0.5), dim(c, 0.85));
            }
        }
    });
}

/// The stems of an alder, several crooked ones from one root, and the clumps
/// of leaf they hold up.
fn crown(p: &Plant) -> (Vec<(Vec3, Vec3, f32)>, Vec<Clump>) {
    let (tall, foot) = (p.tall(), p.foot());
    let (mut stems, mut clumps) = (Vec::new(), Vec::new());
    for s in 0..3 {
        let (way, _) = ways(p.ob.yaw + (s as f32 + 0.6 * p.r(s, 281)) / 3.0 * TAU);
        let out = way * tall * (0.13 + 0.12 * p.r(s, 282));
        let high = tall * (0.62 + 0.2 * p.r(s, 283));
        let fork = foot + out * 0.45 + Vec3::Y * high * 0.5 + Vec3::X * high * LEAN;
        let top = foot + out + Vec3::Y * high + Vec3::X * high * LEAN * 2.5;
        stems.extend([(foot, fork, 0.9), (fork, top, 0.5)]);
        for (l, (middle, size)) in [(top + Vec3::Y * tall * 0.04, 0.21), (fork.lerp(top, 0.55) + out * 0.65, 0.18), (fork.lerp(top, 0.2) + out * 0.8, 0.13)].into_iter().enumerate() {
            let size = tall * size * (0.8 + 0.4 * p.r(s * 3 + l as i32, 284));
            clumps.push(Clump { middle, half: Vec3::new(1.12, 0.86, 1.12) * size });
        }
    }
    (stems, clumps)
}

fn alder(p: &Plant) -> Colour {
    blend(hex(0x40562c), hex(0x647a3a), p.tint())
}

/// The lumps of a thicket, pushed over to the east by years of westerlies.
/// On a hillside they go down it with the ground.
fn thicket(p: &Plant) -> [Clump; 7] {
    let ob = p.ob;
    let foot = ob.centre.y - ob.half.y * 0.8;
    // Only the canes stop anybody: whoever picks from one is in among the leaf.
    let broad = if ob.look == Look::Salmonberry { 1.62 } else { 1.0 };
    std::array::from_fn(|l| {
        let l = l as i32;
        let size = if l == 0 { 0.72 } else { 0.36 + 0.24 * p.r(l, 220) };
        let (out, _) = ways((l as f32 + 0.6 * p.r(l, 221)) / 6.0 * TAU);
        let mut middle = ob.centre + ob.dir_to_world(if l == 0 { Vec3::ZERO } else { out * 0.55 + Vec3::Y * (-0.35 + 0.75 * p.r(l, 222)) } * ob.half);
        middle.x += (middle.y - foot).max(0.0) * 0.3;
        let ground = p.world.height(middle.x, middle.z);
        // As high as it would stand on the level, and full to the ground.
        let high = (middle.y - p.world.height(ob.centre.x, ob.centre.z) + 0.9 * ob.half.y * size).max(0.2);
        middle.y = ground + high * 0.42;
        Clump { middle, half: Vec3::new(ob.half.x * size * broad, high * 0.58, ob.half.z * size * broad) }
    })
}

fn willow(p: &Plant) -> Colour {
    blend(hex(0x4a5e33), hex(0x71834a), p.tint())
}

/// Salmonberry: a fresher green than anything round it.
fn bramble(p: &Plant) -> Colour {
    blend(hex(0x3d5c2a), hex(0x587a35), p.r(0, 290))
}

/// Where the fruit hangs on this bush, up to so many, and how big each is, 0 to 1.
pub fn fruiting(world: &World, id: usize, most: usize) -> Vec<(Vec3, f32)> {
    let p = Plant::new(world, id);
    let all = thicket(&p);
    let hung = |k: i32| {
        let clump = &all[k as usize % all.len()];
        let way = p.any(k, 540);
        // Out past the leaf, where a hand can find it.
        let at = clump.at(way * (1.10 + 0.14 * p.r(k, 542)));
        let hidden = all.iter().any(|c| c.middle != clump.middle && ((at - c.middle) / c.half).length() < 1.0);
        (way.y > -0.35 && !hidden && at.y > world.height(at.x, at.z) + 0.1).then(|| (at, p.r(k, 543)))
    };
    (0..most as i32 * 8).filter_map(hung).take(most).collect()
}

/// The leaf on whatever stands in one square, measured from its corner.
pub fn leaves(world: &World, at: (i32, i32)) -> Option<Mesh> {
    let min = Vec2::new(at.0 as f32, at.1 as f32) * PATCH;
    let mut batch = Batch::default();
    for (id, ob) in world.obstacles.iter().enumerate() {
        if !matches!(ob.look, Look::Spruce | Look::Alder | Look::Willow | Look::Salmonberry) || ob.centre.x < min.x || ob.centre.z < min.y || ob.centre.x >= min.x + PATCH || ob.centre.z >= min.y + PATCH {
            continue;
        }
        let p = Plant::new(world, id);
        match ob.look {
            Look::Spruce => needled(&mut batch, &p),
            Look::Alder => {
                let leaf = alder(&p);
                let spray = Spray { count: 330.0, leaves: 5, long: 0.34, size: 0.18, wide: 0.42, leaf, new: blend(leaf, hex(0x9bac52), 0.6), silver: 0.03 };
                let all = crown(&p).1;
                for (n, clump) in all.iter().enumerate() {
                    clump.sprays(&mut batch, &p, n as i32 * EACH, &spray, &all, f32::MIN);
                }
            }
            Look::Salmonberry => {
                let leaf = bramble(&p);
                // Broad leaves in threes, and not so many that the fruit is lost in them.
                let spray = Spray { count: 900.0, leaves: 3, long: 0.19, size: 0.13, wide: 0.38, leaf, new: blend(leaf, hex(0x9fb452), 0.6), silver: 0.0 };
                let all = thicket(&p);
                for (n, clump) in all.iter().enumerate() {
                    clump.sprays(&mut batch, &p, n as i32 * EACH, &spray, &all, clump.ground(world));
                }
            }
            _ => {
                let leaf = willow(&p);
                let spray = Spray { count: 900.0, leaves: 7, long: 0.28, size: 0.125, wide: 0.22, leaf, new: blend(leaf, hex(0xa3b063), 0.6), silver: 0.16 };
                let all = thicket(&p);
                for (n, clump) in all.iter().enumerate() {
                    clump.sprays(&mut batch, &p, n as i32 * EACH, &spray, &all, clump.ground(world));
                }
            }
        }
    }
    batch.settle(min)
}

fn setup(mut commands: Commands, world: Res<crate::Island>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let world = &world.0;
    let (plain, fine) = (ball(false), ball(true));
    let mut squares: HashMap<(i32, i32), Batch> = HashMap::new();
    for (id, ob) in world.obstacles.iter().enumerate().filter(|(_, ob)| matches!(ob.look, Look::Spruce | Look::Alder | Look::Willow | Look::Salmonberry)) {
        let batch = squares.entry(((ob.centre.x / CHUNK) as i32, (ob.centre.z / CHUNK) as i32)).or_default();
        let p = Plant::new(world, id);
        match ob.look {
            Look::Spruce => spruce(batch, &p),
            Look::Alder => {
                let bark = blend(hex(0x77716a), hex(0xa09a8e), p.r(0, 280));
                let (stems, clumps) = crown(&p);
                for (foot, top, wide) in stems {
                    stem(batch, foot, top, ob.half.x * wide, bark);
                }
                for (n, clump) in clumps.iter().enumerate() {
                    clump.lump(batch, &p, n as i32 * 200, &fine, alder(&p), f32::MIN);
                }
            }
            _ => {
                for (n, clump) in thicket(&p).iter().enumerate() {
                    clump.lump(batch, &p, n as i32 * 200, if n == 0 { &fine } else { &plain }, if ob.look == Look::Salmonberry { bramble(&p) } else { willow(&p) }, f32::MIN);
                }
            }
        }
    }
    let material = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.08, cull_mode: None, ..default() });
    for (_, batch) in squares {
        commands.spawn((Mesh3d(meshes.add(batch.mesh())), MeshMaterial3d(material.clone()), Transform::IDENTITY));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thicket_on_a_hillside_reaches_the_ground_all_the_way_down() {
        let world = crate::test_island::new_world();
        for (id, ob) in world.obstacles.iter().enumerate().filter(|(_, ob)| ob.look == Look::Willow) {
            for clump in thicket(&Plant::new(&world, id)) {
                let under = clump.middle.y - clump.half.y - clump.ground(&world);
                assert!((-0.6..0.0).contains(&under), "thicket at {}: a lump {under} m off the ground", ob.centre);
            }
        }
    }

    #[test]
    fn leaf_hangs_on_the_tree_and_not_in_the_air() {
        let world = crate::test_island::new_world();
        for look in [Look::Spruce, Look::Alder, Look::Willow, Look::Salmonberry] {
            let ob = world.obstacles.iter().find(|ob| ob.look == look).unwrap();
            let at = ((ob.centre.x / PATCH) as i32, (ob.centre.z / PATCH) as i32);
            let mesh = leaves(&world, at).unwrap();
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
            let trees: Vec<_> = world.obstacles.iter().filter(|o| matches!(o.look, Look::Spruce | Look::Alder | Look::Willow | Look::Salmonberry)).collect();
            for p in points.iter().step_by(211) {
                let p = Vec3::new(p[0] + at.0 as f32 * PATCH, p[1], p[2] + at.1 as f32 * PATCH);
                assert!(trees.iter().any(|t| t.centre.distance(p) < t.half.y * 1.6 + 1.6), "{look:?}: a leaf at {p} belongs to nothing");
            }
        }
    }
}
