// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loom as anybody can see it on the rover (`tango_core::loom`): a cable
//! from each part to what feeds it, in the colour of that supply, and the
//! converter on the tail with its pilot lamp. That is green while it copes,
//! amber when it runs short, and out when its breaker is.

use crate::rover_view::{RoverBody, set_glow};
use crate::scene::srgb;
use bevy::prelude::*;
use tango_core::kit::{Fitting, Layout};
use tango_core::loom::{Feed, Loom, Wire};
use tango_core::rover::RoverSpec;

/// The colour of the cable off each supply, here and in the workshop's
/// diagram (`hud/loom.rs`).
pub fn wire_hex(feed: Feed) -> u32 {
    match feed {
        Feed::Battery => 0xd8563f,
        Feed::Converter => 0xe8c84a,
        Feed::Pack => 0x5aa2d8,
    }
}

const THICK: f32 = 0.0055;
/// Half the size of the converter's case.
const CASE: Vec3 = Vec3::new(0.024, 0.027, 0.014);

/// The middle of the converter: high on the left of the tail, where the
/// driver of a rover seen from behind can keep an eye on its lamp.
pub fn converter(spec: &RoverSpec) -> Vec3 {
    let h = spec.body_half;
    spec.body_offset + Vec3::new(0.034 - h.x, h.y - 0.05, h.z + CASE.z)
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, colours).add_systems(Update, (string, pilot).chain().in_set(crate::Stage::Show));
}

#[derive(Resource)]
struct Reel {
    cables: [Handle<StandardMaterial>; 3],
    cut: Handle<StandardMaterial>,
    case: Handle<StandardMaterial>,
    fins: Handle<StandardMaterial>,
    lamp: Handle<StandardMaterial>,
    rod: Handle<Mesh>,
    knee: Handle<Mesh>,
}

fn colours(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut paint = |hex: u32, rough: f32| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, ..default() });
    commands.insert_resource(Reel {
        cables: Feed::ALL.map(|f| paint(wire_hex(f), 0.7)),
        cut: paint(0x4a4c48, 0.9),
        case: paint(0x3a3f45, 0.6),
        fins: paint(0x9a9d96, 0.5),
        lamp: paint(0x20241f, 0.3),
        rod: meshes.add(Cylinder::new(0.5, 1.0)),
        knee: meshes.add(Sphere::new(0.5)),
    });
}

/// What the cables are strung on, and all that says where they go.
#[derive(Component)]
struct Strung(Key);

#[derive(Clone, Copy, PartialEq)]
struct Key {
    loom: Loom,
    layout: Layout,
    live: [bool; Wire::ALL.len()],
    size: Vec3,
    axle: bool,
}

/// Where a cable leaves its part, in the rover's own frame.
fn leaves(wire: Wire, spec: &RoverSpec) -> Vec3 {
    let foot = |f: Fitting| {
        let (c, half) = f.room(spec);
        c - Vec3::Y * (half.y - THICK)
    };
    match wire {
        Wire::Camera => Fitting::Screen.room(spec).0,
        Wire::Lamps => Fitting::Lamps.room(spec).0,
        Wire::Blower => foot(Fitting::Blower),
        Wire::Pump => Fitting::Pump.room(spec).0,
        Wire::Winch => foot(Fitting::Winch),
        Wire::Generator => foot(Fitting::Generator),
        Wire::Relays => Fitting::Relays.room(spec).0,
        Wire::Converter => converter(spec),
        Wire::Pack => foot(Fitting::Pack),
    }
}

fn arrives(feed: Feed, spec: &RoverSpec) -> Vec3 {
    match feed {
        // Its terminals, on top of the case in the right flank.
        Feed::Battery => Fitting::Battery.room(spec).0 + Vec3::new(0.0, 0.045, 0.045),
        Feed::Converter => converter(spec),
        Feed::Pack => leaves(Wire::Pack, spec),
    }
}

/// The way a cable takes: out to the side its supply is on, along under the
/// edge of the lid beside the others, and in again.
fn route(wire: Wire, feed: Option<Feed>, spec: &RoverSpec) -> Vec<Vec3> {
    let (h, o) = (spec.body_half, spec.body_offset);
    let from = leaves(wire, spec);
    let Some(feed) = feed else {
        // Off everything, a short end of it hangs down the left side.
        let edge = Vec3::new(o.x - h.x - 0.008, o.y + h.y - 0.03, from.z.clamp(o.z - h.z, o.z + h.z));
        return vec![from, edge, edge - Vec3::Y * 0.05];
    };
    let to = arrives(feed, spec);
    let side = if feed == Feed::Battery { 1.0 } else { -1.0 };
    let lane = o.y + h.y - 0.022 - wire as usize as f32 * (THICK + 0.0015);
    let x = o.x + side * (h.x + 0.007);
    let along = |z: f32| Vec3::new(x, lane, z.clamp(o.z - h.z - 0.01, o.z + h.z + 0.01));
    vec![from, along(from.z), along(to.z), to]
}

fn string(
    mut commands: Commands,
    play: Res<crate::Play>,
    reel: Res<Reel>,
    body: Query<Entity, With<RoverBody>>,
    strung: Query<(Entity, &Strung)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let game = &play.game;
    let spec = &game.rover.spec;
    let now = Key { loom: spec.loom, layout: spec.layout, live: Wire::ALL.map(|w| game.wire_live(w)), size: spec.body_half, axle: spec.axle };
    if strung.iter().any(|(_, s)| s.0 == now) {
        return;
    }
    for (old, _) in &strung {
        commands.entity(old).despawn();
    }
    let Ok(body) = body.single() else { return };
    let root = commands.spawn((ChildOf(body), Strung(now), Transform::IDENTITY, Visibility::Inherited)).id();
    for wire in Wire::ALL.into_iter().filter(|w| now.live[*w as usize]) {
        let feed = now.loom.feed(wire);
        let paint = feed.map_or(&reel.cut, |f| &reel.cables[f as usize]);
        let way = route(wire, feed, spec);
        for (k, leg) in way.windows(2).enumerate() {
            let d = leg[1] - leg[0];
            let long = d.length().max(1e-4);
            let at = Transform { translation: (leg[0] + leg[1]) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Y, d / long), scale: Vec3::new(THICK, long, THICK) };
            commands.spawn((ChildOf(root), Mesh3d(reel.rod.clone()), MeshMaterial3d(paint.clone()), at));
            if k > 0 {
                commands.spawn((ChildOf(root), Mesh3d(reel.knee.clone()), MeshMaterial3d(paint.clone()), Transform::from_translation(leg[0]).with_scale(Vec3::splat(THICK))));
            }
        }
    }
    // The converter: a finned case, its breaker's button and its lamp.
    let c = converter(spec);
    let mut block = |size: Vec3, paint: &Handle<StandardMaterial>, at: Vec3| {
        commands.spawn((ChildOf(root), Mesh3d(meshes.add(Cuboid::from_size(size))), MeshMaterial3d(paint.clone()), Transform::from_translation(c + at)));
    };
    block(CASE * 2.0, &reel.case, Vec3::ZERO);
    for k in 0..3 {
        block(Vec3::new(CASE.x * 2.0 + 0.006, 0.004, CASE.z * 2.0 + 0.004), &reel.fins, Vec3::Y * (k as f32 * 0.011 - 0.022));
    }
    block(Vec3::new(0.01, 0.01, 0.006), &reel.cables[0], Vec3::new(-0.012, 0.017, CASE.z + 0.002));
    block(Vec3::new(0.015, 0.011, 0.005), &reel.lamp, Vec3::new(0.009, 0.017, CASE.z + 0.002));
}

fn pilot(play: Res<crate::Play>, reel: Res<Reel>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let r = &play.game.rover;
    let on = r.powered(Wire::Converter) && !r.tripped() && !r.flooded;
    let glow = if r.rail > 0.97 { LinearRgba::rgb(0.5, 3.4, 0.7) } else { LinearRgba::rgb(4.2, 1.5, 0.1) };
    set_glow(&mut materials, &reel.lamp, on, glow);
}
