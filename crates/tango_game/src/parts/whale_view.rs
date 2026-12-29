// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The whale on Wrack Sands: the jaw, the backbone and the tail, which are
//! always there. The ribs, the eyes and the bottles are loose things
//! (`things/kinds/`) and are drawn wherever the game has them. Once it is
//! whole there is a lamp in its belly from dusk, and the bottles shine.

use crate::scene::{paint, part, srgb};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::TAU;
use tango_core::drift::{JAW, LONG, PIECES, Part, Yard, ridge};
use tango_core::noise::rand01;

/// How far back from the nose the lamp hangs, m.
const LAMP: f32 = 2.2;

/// The lantern, there when the whale is whole.
#[derive(Component)]
struct Lantern;
#[derive(Component)]
struct Flame;
/// A bottle, by its place in the game's list of things, and its colour.
#[derive(Component)]
pub struct Glass(pub usize, pub LinearRgba);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, glow.in_set(crate::Stage::Surroundings));
}

/// Wood that has been a long time in the sea: a round, knotty length of it
/// along `path`, silver with the grain showing, with a radius at each end.
/// The colour is in the mesh, so its material is plain white.
pub fn limb(path: &[Vec3], from: f32, to: f32, seed: i32) -> Mesh {
    const ROUND: usize = 18;
    const STEPS: usize = 5;
    let (mut at, mut colours, mut index) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 4]>::new(), Vec::<u32>::new());
    let mut middles: Vec<Vec3> = Vec::new();
    for k in 0..path.len() - 1 {
        // A smooth curve through every point of the path.
        let (a, b) = (path[k], path[k + 1]);
        let (before, after) = (path[k.saturating_sub(1)], path[(k + 2).min(path.len() - 1)]);
        let (out, into) = ((b - before) * 0.5, (after - a) * 0.5);
        for n in 0..STEPS {
            let t = n as f32 / STEPS as f32;
            let (t2, t3) = (t * t, t * t * t);
            middles.push(a * (2.0 * t3 - 3.0 * t2 + 1.0) + out * (t3 - 2.0 * t2 + t) + b * (3.0 * t2 - 2.0 * t3) + into * (t3 - t2));
        }
    }
    middles.push(path[path.len() - 1]);
    let last = middles.len() - 1;
    let along = |k: usize| (middles[(k + 1).min(last)] - middles[k.saturating_sub(1)]).normalize_or(Vec3::Z);
    let mut side = along(0).any_orthonormal_vector();
    for (k, mid) in middles.iter().enumerate() {
        let way = along(k);
        side = (side - way * side.dot(way)).normalize_or(way.any_orthonormal_vector());
        let across = way.cross(side);
        let t = k as f32 / last as f32;
        // Rounded off at the ends, with a swelling where a bough was.
        let end = if k == 0 || k == last { 0.62 } else { 1.0 };
        let knot = 0.9 + 0.22 * rand01(seed, k as i32, 11);
        let r = (from + (to - from) * t) * end * knot;
        for n in 0..ROUND {
            let a = n as f32 / ROUND as f32 * TAU;
            // Split along the grain here and there. The splits run a good way
            // and are dark inside.
            let split = rand01(seed, n as i32 + 40 * (k as i32 / 7), 15) > 0.8;
            let worn = if split { 0.86 } else { 0.94 + 0.1 * rand01(seed + n as i32, 3, 12) };
            at.push((*mid + (side * a.cos() + across * a.sin()) * r * worn).to_array());
            let grain = 0.2 + 0.26 * rand01(seed, n as i32, 13) + 0.1 * rand01(k as i32 + seed, n as i32, 14);
            let shade = if split { 0.07 } else { grain };
            colours.push([shade * 1.03, shade * 0.98, shade * 0.89, 1.0]);
        }
    }
    for k in 0..last as u32 {
        for n in 0..ROUND as u32 {
            let (a, b) = (k * ROUND as u32 + n, k * ROUND as u32 + (n + 1) % ROUND as u32);
            let (c, d) = (a + ROUND as u32, b + ROUND as u32);
            index.extend([a, b, c, b, d, c]);
        }
    }
    for (k, turned) in [(0, true), (last, false)] {
        let first = (k * ROUND) as u32;
        let hub = at.len() as u32;
        at.push((middles[k] + along(k) * if turned { -0.012 } else { 0.012 }).to_array());
        colours.push([0.24, 0.2, 0.15, 1.0]);
        for n in 0..ROUND as u32 {
            let (a, b) = (first + n, first + (n + 1) % ROUND as u32);
            index.extend(if turned { [hub, b, a] } else { [hub, a, b] });
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(index))
        .with_computed_smooth_normals()
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let world = &play.game.world;
    let Some(yard) = Yard::find(world) else { return };
    let (c, me, ma) = (&mut commands, &mut *meshes, &mut *materials);
    let nose = Vec3::new(yard.nose.x, world.height(yard.nose.x, yard.nose.y), yard.nose.y);
    let root = c.spawn((Transform::from_translation(nose), Visibility::Visible)).id();
    let out = yard.back.perp();
    // A place on it: how far back, how far to the side, how far up.
    let spot = |s: f32, side: f32, up: f32| {
        let p = yard.along(s) + out * side;
        Vec3::new(p.x, world.height(p.x, p.y) + up, p.y) - nose
    };
    let spine = |s: f32, up: f32| {
        let p = yard.along(s);
        Vec3::new(p.x, world.height(p.x, p.y) + ridge(s) + up, p.y) - nose
    };
    let wood = paint(ma, 0xffffff, 0.95);
    let rope = paint(ma, 0x3f6f8f, 0.95);
    // The jaw: two bowed timbers dug in at the feet and lashed at the top.
    for side in [-1.0, 1.0] {
        let bow = [spot(0.0, side * JAW, -0.15), spot(-0.04, side * JAW * 0.93, 0.45), spot(-0.03, side * JAW * 0.52, 0.93), spine(0.0, 0.05) + Vec3::new(out.x, 0.0, out.y) * -side * 0.05];
        part(c, me, root, limb(&bow, 0.075, 0.055, 40 + side as i32), wood.clone(), Transform::IDENTITY);
    }
    // The backbone, one great spar bleached white, running down to the tail
    // and up again to where the flukes are.
    let fork = spot(LONG + 0.95, 0.0, 1.12);
    let back = [spine(-0.45, -0.1), spine(0.0, 0.05), spine(1.3, 0.05), spine(2.6, 0.05), spine(3.9, 0.04), spine(LONG, -0.05), spot(LONG + 0.6, 0.0, 0.68), fork];
    part(c, me, root, limb(&back, 0.075, 0.045, 51), wood.clone(), Transform::IDENTITY);
    // Crossed legs under the root of the tail.
    for side in [-1.0, 1.0] {
        part(c, me, root, limb(&[spot(LONG, side * 0.3, -0.1), spot(LONG, side * -0.09, ridge(LONG) + 0.08)], 0.045, 0.035, 60 + side as i32), wood.clone(), Transform::IDENTITY);
    }
    // Each fluke is a fan of sticks, longest in front.
    for side in [-1.0, 1.0] {
        for k in 0..5 {
            let f = k as f32 / 4.0;
            let reach = 0.95 - 0.5 * f;
            let tip = fork + (spot(LONG + 0.95 + 0.1 + 0.55 * f, side * reach, 1.12 + 0.24 - 0.12 * f) - fork);
            let mid = fork.lerp(tip, 0.5) + Vec3::Y * 0.05;
            part(c, me, root, limb(&[fork - (tip - fork) * 0.05, mid, tip], 0.034, 0.018, 70 + k + side as i32 * 10), wood.clone(), Transform::IDENTITY);
        }
    }
    // Lashings, in whatever rope came ashore.
    let hoop = |me: &mut Assets<Mesh>, c: &mut Commands, at: Vec3, r: f32| {
        for k in [-1.0, 0.0, 1.0] {
            let turn = Quat::from_rotation_arc(Vec3::Y, Vec3::new(yard.back.x, 0.0, yard.back.y));
            part(c, me, root, Mesh::from(Torus::new(r - 0.008, r + 0.008)), rope.clone(), Transform::from_translation(at + Vec3::new(yard.back.x, 0.0, yard.back.y) * k * 0.015).with_rotation(turn));
        }
    };
    hoop(me, c, spine(0.0, 0.05), 0.092);
    hoop(me, c, spine(LONG, -0.05), 0.066);
    for p in &PIECES {
        if let Part::Rib(s, side) = p.part
            && side > 0.0
        {
            // The spar gets thinner towards the tail, and the rope with it.
            hoop(me, c, spine(s, 0.05), 0.082 - 0.0045 * s);
        }
        // A loop of cord for every bottle there is room for.
        if let Part::Hung(s) = p.part {
            part(c, me, root, Mesh::from(Cuboid::new(0.008, 0.12, 0.008)), rope.clone(), Transform::from_translation(spine(s, -0.04)));
        }
    }
    // The lamp.
    let lantern = c.spawn((Lantern, Transform::from_translation(spine(LAMP, -0.42)), Visibility::Hidden, ChildOf(root))).id();
    let iron = paint(ma, 0x2b3a3f, 0.6);
    part(c, me, lantern, Mesh::from(Cuboid::new(0.006, 0.28, 0.006)), rope, Transform::from_xyz(0.0, 0.26, 0.0));
    part(c, me, lantern, Mesh::from(Cylinder::new(0.062, 0.05)), iron.clone(), Transform::from_xyz(0.0, -0.09, 0.0));
    part(c, me, lantern, Mesh::from(ConicalFrustum { radius_bottom: 0.066, radius_top: 0.025, height: 0.05 }), iron, Transform::from_xyz(0.0, 0.1, 0.0));
    let flame = ma.add(StandardMaterial { base_color: srgb(0xe9dcb8), perceptual_roughness: 0.2, ..default() });
    c.spawn((Flame, Mesh3d(me.add(Cylinder::new(0.046, 0.15))), MeshMaterial3d(flame), NotShadowCaster, ChildOf(lantern)));
    c.spawn((Flame, PointLight { color: Color::srgb(1.0, 0.74, 0.42), intensity: 0.0, range: 11.0, shadows_enabled: false, ..default() }, ChildOf(lantern)));
}

/// Lit from dusk for as long as nothing is missing.
fn glow(
    play: Res<crate::Play>,
    mut lantern: Query<&mut Visibility, With<Lantern>>,
    mut lamps: Query<&mut PointLight, With<Flame>>,
    panes: Query<&MeshMaterial3d<StandardMaterial>, With<Flame>>,
    bottles: Query<(&Glass, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut was: Local<Option<(bool, i32, usize)>>,
) {
    let game = &play.game;
    let Some(yard) = game.drift.yard else { return };
    // In steps, so that nothing is touched while the light holds still.
    let dark = 1.0 - ((game.light_at(yard.nose) - 0.12) / 0.3).clamp(0.0, 1.0);
    let hung = bottles.iter().filter(|(g, _)| game.items.get(g.0).is_some_and(|it| it.planted)).count();
    let now = (game.drift.whole, if game.drift.whole { (dark * 24.0).round() as i32 } else { 0 }, hung);
    if *was == Some(now) {
        return;
    }
    *was = Some(now);
    let k = now.1 as f32 / 24.0;
    for mut seen in &mut lantern {
        seen.set_if_neq(if now.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
    for mut lamp in &mut lamps {
        lamp.intensity = 60_000.0 * k;
    }
    for pane in &panes {
        if let Some(m) = materials.get_mut(&pane.0) {
            m.emissive = LinearRgba::rgb(9.0, 5.2, 1.9) * k;
        }
    }
    for (glass, handle) in &bottles {
        let lit = game.items.get(glass.0).is_some_and(|it| it.planted);
        if let Some(m) = materials.get_mut(&handle.0) {
            m.emissive = glass.1 * if lit { 3.0 * k } else { 0.0 };
        }
    }
}
