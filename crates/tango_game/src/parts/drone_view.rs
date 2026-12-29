// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The helper drones as you see them: moulded foam rings round four small
//! rotors, a round body with two lenses in front, and a claw that goes down
//! on a cord. The rover's own is a loose thing like any other
//! (`things/kinds/drone.rs`); Auklet's is drawn here in the depot's colours.
//! Each has a bracket at the tail to sit on.

use crate::rest::Settle;
use crate::scene::{paint, part, srgb};
use crate::{CamMode, Play};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};
use tango_core::drone::Drone;
use tango_core::kit::Fitting;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Whose {
    Rover,
    Bot,
}

impl Whose {
    fn drone(self, play: &Play) -> Option<&Drone> {
        match self {
            Whose::Rover => Some(&play.game.drone),
            Whose::Bot => play.game.bot.as_ref().map(|b| &b.drone),
        }
    }
}

/// A pair of blades, and which way round they go.
#[derive(Component)]
struct Rotor(Whose, f32);

/// The blur of them, only there while they turn.
#[derive(Component)]
struct Blur(Whose);

/// The claw folded up under the body.
#[derive(Component)]
struct Folded(Whose);

#[derive(Component)]
struct Cord(Whose);

/// The claw at the end of the cord.
#[derive(Component)]
struct Claw(Whose);

#[derive(Component)]
struct Bracket(Whose);

#[derive(Component)]
struct BotDrone;

/// The mark under a drone being flown: pale, or amber over something its
/// claw can do.
#[derive(Component)]
struct Mark {
    live: bool,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (fly, hang, mark).in_set(crate::Stage::Show));
}

fn prongs(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity) {
    let dark = paint(materials, 0x2b2d30, 0.5);
    for k in 0..3 {
        let round = Quat::from_rotation_y(k as f32 * TAU / 3.0);
        let at = Transform::from_translation(round * Vec3::new(0.0, -0.008, 0.011)).with_rotation(round * Quat::from_rotation_x(-0.5));
        part(commands, meshes, root, Mesh::from(Cuboid::new(0.006, 0.024, 0.004)), dark.clone(), at);
    }
    part(commands, meshes, root, Mesh::from(Cylinder::new(0.012, 0.008)), dark, Transform::from_xyz(0.0, 0.005, 0.0));
}

/// Hang a whole drone on `root`: nose to -Z, 24 cm across.
pub fn quad(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, whose: Whose, foam: u32, shell: u32) {
    let foam = paint(materials, foam, 0.95);
    let shell = paint(materials, shell, 0.8);
    let dark = paint(materials, 0x22252a, 0.6);
    let lens = materials.add(StandardMaterial { base_color: srgb(0x10181c), perceptual_roughness: 0.12, ..default() });
    let blur = materials.add(StandardMaterial { base_color: Color::srgba(0.10, 0.11, 0.12, 0.22), alpha_mode: AlphaMode::Blend, unlit: true, ..default() });
    let lamp = materials.add(StandardMaterial { base_color: srgb(0xff8a2a), emissive: LinearRgba::rgb(3.0, 1.1, 0.15), ..default() });

    let ball = |s: Vec3| Transform::from_scale(s);
    part(commands, meshes, root, Mesh::from(Sphere::new(1.0)), shell.clone(), ball(Vec3::new(0.046, 0.027, 0.062)).with_translation(Vec3::new(0.0, 0.004, 0.0)));
    part(commands, meshes, root, Mesh::from(Cuboid::new(0.05, 0.012, 0.075)), dark.clone(), Transform::from_xyz(0.0, -0.018, 0.0));
    for (k, (x, z)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)].into_iter().enumerate() {
        let hub = Vec3::new(x * 0.07, 0.0, z * 0.07);
        part(commands, meshes, root, Mesh::from(Torus { minor_radius: 0.0085, major_radius: 0.0415 }), foam.clone(), Transform::from_translation(hub).with_scale(Vec3::new(1.0, 1.5, 1.0)));
        // One strut from the body carries the motor.
        let along = Quat::from_rotation_y(f32::atan2(x, z));
        part(commands, meshes, root, Mesh::from(Cuboid::new(0.009, 0.007, 0.075)), foam.clone(), Transform::from_translation(hub * 0.62 - Vec3::Y * 0.006).with_rotation(along));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.008, 0.018)), dark.clone(), Transform::from_translation(hub));
        let way = if k % 2 == 0 { 1.0 } else { -1.0 };
        let blades = commands.spawn((Rotor(whose, way), Transform::from_translation(hub + Vec3::Y * 0.011), Visibility::Inherited)).id();
        commands.entity(root).add_child(blades);
        part(commands, meshes, blades, Mesh::from(Cuboid::new(0.064, 0.002, 0.008)), dark.clone(), Transform::IDENTITY);
        let disc = commands.spawn((Blur(whose), NotShadowCaster, Mesh3d(meshes.add(Cylinder::new(0.033, 0.001))), MeshMaterial3d(blur.clone()), Transform::from_translation(hub + Vec3::Y * 0.012), Visibility::Hidden)).id();
        commands.entity(root).add_child(disc);
    }
    // Two eyes of different sizes, a stub of aerial and a tail lamp.
    let ahead = Quat::from_rotation_x(FRAC_PI_2);
    for (x, r) in [(-0.016, 0.0125), (0.017, 0.0095)] {
        part(commands, meshes, root, Mesh::from(Cylinder::new(r + 0.003, 0.012)), dark.clone(), Transform::from_xyz(x, 0.006, -0.055).with_rotation(ahead));
        part(commands, meshes, root, Mesh::from(Cylinder::new(r, 0.014)), lens.clone(), Transform::from_xyz(x, 0.006, -0.056).with_rotation(ahead));
    }
    part(commands, meshes, root, Mesh::from(Cylinder::new(0.0018, 0.03)), dark, Transform::from_xyz(0.018, 0.034, 0.03).with_rotation(Quat::from_rotation_x(0.5)));
    part(commands, meshes, root, Mesh::from(Sphere::new(0.006)), lamp, Transform::from_xyz(0.0, 0.006, 0.061));
    let claw = commands.spawn((Folded(whose), Transform::from_xyz(0.0, -0.027, 0.0), Visibility::Inherited)).id();
    commands.entity(root).add_child(claw);
    prongs(commands, meshes, materials, claw);
}

fn setup(mut commands: Commands, play: Res<Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let line = paint(&mut materials, 0x2a2724, 0.9);
    let steel = paint(&mut materials, 0x3c4038, 0.7);
    let rubber = paint(&mut materials, 0x1b1b1d, 0.95);
    for whose in [Whose::Rover, Whose::Bot] {
        if whose.drone(&play).is_none() {
            continue;
        }
        commands.spawn((Cord(whose), Mesh3d(meshes.add(Cylinder::new(0.0022, 1.0))), MeshMaterial3d(line.clone()), Transform::IDENTITY, Visibility::Hidden));
        let claw = commands.spawn((Claw(whose), Transform::IDENTITY, Visibility::Hidden)).id();
        prongs(&mut commands, &mut meshes, &mut materials, claw);
        // A tray on two struts up from the tail, padded where the foam sits.
        let tray = commands.spawn((Bracket(whose), Transform::IDENTITY, Visibility::Hidden)).id();
        part(&mut commands, &mut meshes, tray, Mesh::from(Cuboid::new(0.075, 0.005, 0.085)), steel.clone(), Transform::from_xyz(0.0, -0.05, 0.0));
        part(&mut commands, &mut meshes, tray, Mesh::from(Cuboid::new(0.05, 0.008, 0.06)), rubber.clone(), Transform::from_xyz(0.0, -0.044, 0.0));
        for x in [-0.028, 0.028] {
            part(&mut commands, &mut meshes, tray, Mesh::from(Cuboid::new(0.01, 0.01, 0.12)), steel.clone(), Transform::from_xyz(x, -0.075, -0.075).with_rotation(Quat::from_rotation_x(0.42)));
        }
    }
    if play.game.bot.is_some() {
        let root = commands.spawn((BotDrone, Transform::IDENTITY, Visibility::Visible)).id();
        quad(&mut commands, &mut meshes, &mut materials, root, Whose::Bot, 0x5d6973, 0xe0672a);
    }
    for live in [false, true] {
        let ink = if live { LinearRgba::rgb(1.0, 0.55, 0.06) } else { LinearRgba::rgb(0.85, 0.88, 0.8) };
        let material = materials.add(StandardMaterial { base_color: ink.into(), unlit: true, cull_mode: None, ..default() });
        commands.spawn((Mark { live }, NotShadowCaster, Mesh3d(meshes.add(Annulus::new(0.105, 0.125))), MeshMaterial3d(material), Transform::IDENTITY, Visibility::Hidden));
    }
}

fn shown(yes: bool) -> Visibility {
    if yes { Visibility::Inherited } else { Visibility::Hidden }
}

type Only<T> = (With<T>, Without<Rotor>);

/// The drones themselves, their rotors and what they sit on.
fn fly(
    play: Res<Play>,
    mut rotors: Query<(&Rotor, &mut Transform)>,
    mut blurs: Query<(&Blur, &mut Visibility), Without<Folded>>,
    mut folded: Query<(&Folded, &mut Visibility), Without<Blur>>,
    mut brackets: Query<(&Bracket, &mut Transform, &mut Visibility), (Only<Bracket>, Without<Blur>, Without<Folded>)>,
    mut bird: Query<&mut Transform, (Only<BotDrone>, Without<Bracket>)>,
) {
    let game = &play.game;
    for (rotor, mut t) in &mut rotors {
        if let Some(d) = rotor.0.drone(&play).filter(|d| d.out()) {
            t.rotation = Quat::from_rotation_y((d.turns * rotor.1).fract() * TAU);
        }
    }
    for (blur, mut visible) in &mut blurs {
        visible.set_if_neq(shown(blur.0.drone(&play).is_some_and(|d| d.out() && d.dazed == 0.0)));
    }
    for (claw, mut visible) in &mut folded {
        visible.set_if_neq(shown(claw.0.drone(&play).is_some_and(|d| d.load.is_none())));
    }
    let perch = |whose: Whose| {
        let (rover, (at, rot)) = match whose {
            Whose::Rover => (&game.rover, game.shown_rover()),
            Whose::Bot => {
                let r = &game.bot.as_ref()?.rover;
                (r, game.shown_pose(r.pos, r.rot, r.vel, r.ang))
            }
        };
        Some(Transform::from_translation(at + rot * Fitting::Drone.room(&rover.spec).0).with_rotation(rot))
    };
    for (bracket, mut t, mut visible) in &mut brackets {
        visible.set_if_neq(shown(bracket.0 == Whose::Bot || game.kit.has(Fitting::Drone)));
        if let Some(to) = perch(bracket.0) {
            t.settle(to);
        }
    }
    if let (Ok(mut t), Some(bot)) = (bird.single_mut(), &game.bot) {
        let d = &bot.drone;
        let to = if d.out() {
            Some(Transform::from_translation(game.shown(d.pos, d.vel)).with_rotation(d.rot()))
        } else {
            perch(Whose::Bot)
        };
        if let Some(to) = to {
            t.settle(to);
        }
    }
}

/// The cord, from the belly to whatever is on it.
fn hang(
    play: Res<Play>,
    mut cords: Query<(&Cord, &mut Transform, &mut Visibility), Without<Claw>>,
    mut claws: Query<(&Claw, &mut Transform, &mut Visibility), Without<Cord>>,
) {
    let game = &play.game;
    let ends = |whose: Whose| {
        let d = whose.drone(&play)?;
        let item = &game.items[d.load?.item];
        let belly = d.pos + d.rot() * Vec3::new(0.0, -0.028, 0.0);
        Some((game.shown(belly, d.vel), game.shown(d.hook(&game.items)?, item.vel)))
    };
    for (cord, mut t, mut visible) in &mut cords {
        let ends = ends(cord.0);
        visible.set_if_neq(shown(ends.is_some()));
        if let Some((from, to)) = ends {
            let along = to - from;
            *t = Transform::from_translation((from + to) * 0.5)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y)))
                .with_scale(Vec3::new(1.0, along.length().max(0.001), 1.0));
        }
    }
    for (claw, mut t, mut visible) in &mut claws {
        let ends = ends(claw.0);
        visible.set_if_neq(shown(ends.is_some()));
        if let Some((from, to)) = ends {
            *t = Transform::from_translation(to + Vec3::Y * 0.012).with_rotation(Quat::from_rotation_arc(Vec3::Y, (from - to).normalize_or(Vec3::Y)));
        }
    }
}

/// What is straight below, so height and place can be judged from behind.
fn mark(play: Res<Play>, mut marks: Query<(&Mark, &mut Transform, &mut Visibility)>) {
    let flying = play.cam == CamMode::Drone && play.shot.is_none() && !play.hide_hud;
    let on = flying.then(|| play.game.drone_mark());
    for (mark, mut t, mut visible) in &mut marks {
        let Some((at, normal, live)) = on else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        visible.set_if_neq(shown(live == mark.live));
        t.settle(Transform::from_translation(at + normal * 0.02).with_rotation(Quat::from_rotation_arc(Vec3::Z, normal)));
    }
}
