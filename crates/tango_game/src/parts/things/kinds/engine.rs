// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The engine for a small boat: a square green cowl somebody has painted to match, a long
//! leg with the screw at the bottom of it, and a tiller out over the front. The screw
//! only turns while it is in the water on the back of one.

use super::*;

pub struct View;

/// The part of it that goes round.
#[derive(Component)]
struct Screw(usize);

/// Turns a second, flat out.
const TURNS: f32 = 7.0;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let [green, band, iron, grey, rubber, brass] = [(0x2f6b55, 0.6), (0xdca63f, 0.6), (0x3b3d3f, 0.7), (0x8d9698, 0.55), (0x26282a, 0.95), (0xb08d4a, 0.45)].map(|(hex, rough)| paint(materials, hex, rough));
        // Along it: the cowl is at -z and the screw at +z. +y is what faces forward on a boat.
        let mut put = |size: Vec3, at: Vec3, of: &Handle<StandardMaterial>| part(commands, meshes, root, block(size.x, size.y, size.z), of.clone(), Transform::from_translation(at));
        let top = -h.z;
        put(Vec3::new(h.x * 1.62, 0.2, 0.035), Vec3::new(0.0, 0.0, top + 0.017), &green);
        put(Vec3::new(h.x * 2.0, 0.25, 0.15), Vec3::new(0.0, 0.0, top + 0.105), &green);
        put(Vec3::new(h.x * 2.03, 0.254, 0.032), Vec3::new(0.0, 0.0, top + 0.19), &band);
        put(Vec3::new(h.x * 1.8, 0.225, 0.075), Vec3::new(0.0, 0.0, top + 0.24), &iron);
        // Slots down either side of it, for air.
        for side in [-1.0, 1.0] {
            for k in 0..4 {
                put(Vec3::new(0.006, 0.026, 0.085), Vec3::new(side * h.x, -0.07 + 0.045 * k as f32, top + 0.11), &rubber);
            }
            // What it grips the stern with, and the screws that do up.
            put(Vec3::new(0.03, 0.045, 0.2), Vec3::new(side * 0.06, 0.085, -0.14), &iron);
            put(Vec3::new(0.016, 0.07, 0.016), Vec3::new(side * 0.06, 0.13, -0.09), &grey);
            put(Vec3::new(0.05, 0.012, 0.016), Vec3::new(side * 0.06, 0.168, -0.09), &grey);
        }
        let foot = h.z - 0.1;
        put(Vec3::new(0.05, 0.11, foot + 0.2), Vec3::new(0.0, 0.0, (foot - 0.2) * 0.5), &grey);
        put(Vec3::new(0.15, 0.2, 0.012), Vec3::new(0.0, -0.03, foot - 0.12), &grey);
        put(Vec3::new(0.016, 0.1, 0.1), Vec3::new(0.0, 0.01, h.z - 0.05), &grey);
        // The tiller, and what is left of its grip.
        put(Vec3::new(0.026, 0.36, 0.03), Vec3::new(0.02, 0.27, -0.3), &iron);
        put(Vec3::new(0.042, 0.13, 0.042), Vec3::new(0.02, 0.45, -0.3), &rubber);
        // And the cord to start it by.
        put(Vec3::new(0.05, 0.02, 0.018), Vec3::new(-0.04, 0.132, top + 0.13), &band);
        let along = Transform::from_xyz(0.0, 0.0, foot);
        part(commands, meshes, root, Mesh::from(Capsule3d::new(0.036, 0.15)), grey.clone(), along);
        let screw = commands.spawn((Screw(thing.index), Transform::from_xyz(0.0, -0.125, foot), Visibility::Inherited, ChildOf(root))).id();
        part(commands, meshes, screw, Mesh::from(Cylinder::new(0.024, 0.045)), brass.clone(), Transform::IDENTITY);
        for k in 0..3 {
            let round = Quat::from_rotation_y(k as f32 * std::f32::consts::TAU / 3.0);
            let blade = Transform::from_translation(round * Vec3::X * 0.055).with_rotation(round * Quat::from_rotation_x(0.55));
            part(commands, meshes, screw, block(0.075, 0.008, 0.052), brass.clone(), blade);
        }
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, turn.in_set(crate::Stage::Show));
    }
}

fn turn(play: Res<crate::Play>, mut screws: Query<(&Screw, &mut Transform)>) {
    for (screw, mut at) in &mut screws {
        let Some(b) = play.game.boats.all.iter().find(|b| b.engine == Some(screw.0) && b.dipped > 0.5) else { continue };
        let t = (play.game.clock / tango_core::game::TIME_RATE % 600.0) as f32;
        // It turns over even when the boat is only just moving.
        at.rotation = Quat::from_rotation_y(t * TURNS * std::f32::consts::TAU * if b.dipped >= 1.0 { 1.0 } else { 0.5 });
    }
}
