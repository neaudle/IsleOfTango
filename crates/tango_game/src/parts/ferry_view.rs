// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ferry, drawn round the deck the game moves: a blunt steel barge with
//! a ramp at each end, bulwarks down the sides and a wheelhouse on a sponson
//! to port. The floor, the sloped foot of the bulwarks and the raised ramps
//! are where the rover's wheels find them.

use crate::scene::{paint, part, srgb};
use crate::rest::{Settle, unseen};
use bevy::prelude::*;
use tango_core::game::{DUSK, sun_height};
use tango_core::world::BULWARK;

#[derive(Component)]
pub struct Hull;
/// A ramp, hinged at one end of the deck: false west, true east.
#[derive(Component)]
pub struct Ramp(bool);
/// The lamp on the wheelhouse roof.
#[derive(Component)]
pub struct Beacon;
/// Lit windows and the masthead light, for the dark.
#[derive(Component)]
pub struct NightGlass;
/// White water astern of whichever end is the stern just now.
#[derive(Component)]
pub struct Wake;

const NAVY: u32 = 0x1f3550;
const CREAM: u32 = 0xe9e4d6;
const OXIDE: u32 = 0x8a3b2e;
const PLATE: u32 = 0x565b5e;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, sync.in_set(crate::Stage::Show));
}

fn setup(mut commands: Commands, world: Res<crate::Island>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(deck) = &world.0.deck else {
        return;
    };
    let (hx, hz) = (deck.half.x, deck.half.y);
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    // The root sits on the middle of the floor; -z is towards the east slip
    // and +x to starboard of that course.
    let root = commands.spawn((Hull, Transform::default(), Visibility::Visible)).id();
    let (navy, cream, oxide, plate) = (paint(&mut materials, NAVY, 0.6), paint(&mut materials, CREAM, 0.7), paint(&mut materials, OXIDE, 0.75), paint(&mut materials, PLATE, 0.85));
    let dark = paint(&mut materials, 0x1c2024, 0.4);
    // Hull: navy below, a cream band under the rail, an oxide rubbing strake.
    let beam = hx * 2.0 + 0.3;
    // Below the navy, red lead: what low water shows of her.
    part(&mut commands, &mut meshes, root, block(beam, 1.9, hz * 2.0), navy.clone(), Transform::from_xyz(0.0, -1.0, 0.0));
    part(&mut commands, &mut meshes, root, block(beam - 0.1, 2.2, hz * 2.0 - 0.3), oxide.clone(), Transform::from_xyz(0.0, -2.9, 0.0));
    part(&mut commands, &mut meshes, root, block(beam + 0.04, 0.42, hz * 2.0 + 0.04), cream.clone(), Transform::from_xyz(0.0, -0.26, 0.0));
    part(&mut commands, &mut meshes, root, block(beam + 0.12, 0.1, hz * 2.0 + 0.06), oxide.clone(), Transform::from_xyz(0.0, -0.5, 0.0));
    // The floor, with a worn yellow line down each side of the lane.
    part(&mut commands, &mut meshes, root, block(hx * 2.0, 0.06, hz * 2.0), plate.clone(), Transform::from_xyz(0.0, -0.03, 0.0));
    let line = paint(&mut materials, 0xc9a23a, 0.8);
    for sx in [-1.0, 1.0] {
        part(&mut commands, &mut meshes, root, block(0.07, 0.004, hz * 2.0 - 1.4), line.clone(), Transform::from_xyz(sx * (hx - 0.62), 0.003, 0.0));
        // Bulwark: a wall with a capping rail, and the sloped foot the
        // wheels ride up before they reach it.
        part(&mut commands, &mut meshes, root, block(0.1, BULWARK + 0.45, hz * 2.0), cream.clone(), Transform::from_xyz(sx * (hx + 0.02), (BULWARK + 0.45) * 0.5 - 0.1, 0.0));
        part(&mut commands, &mut meshes, root, block(0.2, 0.07, hz * 2.0 + 0.1), oxide.clone(), Transform::from_xyz(sx * (hx + 0.02), BULWARK + 0.37, 0.0));
        let (run, rise) = (0.37, BULWARK);
        part(
            &mut commands,
            &mut meshes,
            root,
            block((run * run + rise * rise).sqrt(), 0.04, hz * 2.0),
            plate.clone(),
            Transform::from_xyz(sx * (hx - 0.08 - run * 0.5), rise * 0.5, 0.0).with_rotation(Quat::from_rotation_z(sx * (rise / run).atan())),
        );
        // Stanchions, so the wall reads as built and not poured.
        for k in -3..=3 {
            part(&mut commands, &mut meshes, root, block(0.06, BULWARK + 0.4, 0.08), navy.clone(), Transform::from_xyz(sx * (hx - 0.05), (BULWARK + 0.4) * 0.5 - 0.08, k as f32 * (hz - 0.5) / 3.0));
        }
    }
    // A ramp at each end, hinged on the lip of the deck.
    for east in [false, true] {
        let sz = if east { -1.0 } else { 1.0 };
        let hinge = commands.spawn((Ramp(east), Transform::from_xyz(0.0, 0.0, sz * hz), Visibility::Visible, ChildOf(root))).id();
        part(&mut commands, &mut meshes, hinge, block(hx * 2.0 - 0.5, 0.07, 1.9), plate.clone(), Transform::from_xyz(0.0, 0.035, sz * 0.95));
        for k in 0..5 {
            part(&mut commands, &mut meshes, hinge, block(hx * 2.0 - 0.7, 0.025, 0.05), dark.clone(), Transform::from_xyz(0.0, 0.08, sz * (0.25 + k as f32 * 0.37)));
        }
        for sx in [-1.0, 1.0] {
            part(&mut commands, &mut meshes, hinge, block(0.08, 0.16, 1.9), oxide.clone(), Transform::from_xyz(sx * (hx - 0.3), 0.08, sz * 0.95));
            // The posts the ramp is hauled up against.
            part(&mut commands, &mut meshes, root, block(0.16, 1.7, 0.16), navy.clone(), Transform::from_xyz(sx * (hx + 0.02), 0.75, sz * (hz - 0.1)));
        }
    }
    // The wheelhouse, out over the water on the port side.
    let house = commands.spawn((Transform::from_xyz(-(hx + 0.95), 0.0, 0.3), Visibility::Visible, ChildOf(root))).id();
    part(&mut commands, &mut meshes, house, block(1.8, 0.5, 3.4), navy.clone(), Transform::from_xyz(0.0, -0.3, 0.0));
    part(&mut commands, &mut meshes, house, block(1.6, 2.3, 2.6), cream.clone(), Transform::from_xyz(0.0, 1.1, 0.0));
    part(&mut commands, &mut meshes, house, block(1.9, 0.1, 3.0), oxide.clone(), Transform::from_xyz(0.0, 2.3, 0.0));
    let glass = materials.add(StandardMaterial { base_color: srgb(0x22303a), perceptual_roughness: 0.2, ..default() });
    for sz in [-1.0, 1.0] {
        let pane = commands.spawn((NightGlass, Mesh3d(meshes.add(block(1.2, 0.7, 0.06))), MeshMaterial3d(glass.clone()), Transform::from_xyz(0.0, 1.6, sz * 1.3), ChildOf(house))).id();
        let _ = pane;
    }
    commands.spawn((NightGlass, Mesh3d(meshes.add(block(0.06, 0.7, 1.9))), MeshMaterial3d(glass.clone()), Transform::from_xyz(0.8, 1.6, 0.0), ChildOf(house)));
    // A solar panel on the roof, a life ring on the wall and a short mast.
    part(&mut commands, &mut meshes, house, block(1.5, 0.05, 1.9), paint(&mut materials, 0x15233a, 0.25), Transform::from_xyz(0.0, 2.45, 0.35).with_rotation(Quat::from_rotation_x(-0.18)));
    part(&mut commands, &mut meshes, house, Mesh::from(Torus::new(0.2, 0.3)), paint(&mut materials, 0xeb792a, 0.6), Transform::from_xyz(0.82, 0.75, -0.7).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)));
    part(&mut commands, &mut meshes, house, Mesh::from(Cylinder::new(0.04, 1.3)), dark.clone(), Transform::from_xyz(0.0, 3.0, -1.0));
    let lamp = materials.add(StandardMaterial { base_color: srgb(0x6a5a30), ..default() });
    commands.spawn((Beacon, Mesh3d(meshes.add(Mesh::from(Sphere::new(0.13)))), MeshMaterial3d(lamp), Transform::from_xyz(0.0, 3.72, -1.0), ChildOf(house)));
    commands.spawn((Beacon, PointLight { color: srgb(0xffb040), intensity: 0.0, range: 30.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, 3.9, -1.0), ChildOf(house)));
    // White water astern.
    let foam = materials.add(StandardMaterial { base_color: Color::srgba(0.9, 0.95, 0.96, 0.55), alpha_mode: AlphaMode::Blend, unlit: true, ..default() });
    commands.spawn((Wake, Mesh3d(meshes.add(block(beam * 0.9, 0.02, 1.0))), MeshMaterial3d(foam), Transform::default(), Visibility::Hidden, ChildOf(root)));
}

pub fn sync(
    play: Res<crate::Play>,
    world: Res<crate::Island>,
    mut hull: Query<&mut Transform, (With<Hull>, Without<Ramp>, Without<Wake>)>,
    mut ramps: Query<(&Ramp, &mut Transform), (Without<Hull>, Without<Wake>)>,
    mut wake: Query<(&mut Transform, &mut Visibility), (With<Wake>, Without<Hull>, Without<Ramp>)>,
    beacons: Query<&MeshMaterial3d<StandardMaterial>, With<Beacon>>,
    mut glow: Query<&mut PointLight, With<Beacon>>,
    glass: Query<&MeshMaterial3d<StandardMaterial>, With<NightGlass>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<(u8, bool)>,
    cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Hull>, Without<Ramp>, Without<Wake>)>,
) {
    let Some(deck) = &world.0.deck else {
        return;
    };
    let ferry = play.game.ferry;
    let (c, axis) = (deck.centre() + ferry.velocity(deck) * play.game.lead(), deck.axis());
    // A slow lift and settle under way, small enough that the wheels do not mind.
    let swell = ferry.way * 0.03 * ((play.game.clock / 30.0 * 1.3) as f32).sin();
    for mut t in &mut hull {
        // Seen from the far shore, the boat crosses in steps too small to see.
        let to = Transform::from_xyz(c.x, deck.height + swell, c.y).looking_to(Vec3::new(axis.x, 0.0, axis.y), Vec3::Y);
        let far = cam.0.translation.distance(to.translation) > 150.0 && play.shot.is_none();
        t.settle_within(to, if far { unseen(cam.0, cam.1, to.translation) } else { 0.0 });
    }
    for (ramp, mut t) in &mut ramps {
        let up = ferry.ramps[ramp.0 as usize] * 1.15;
        // The east ramp lies out along -Z and the west one along +Z: each
        // turns about its hinge the way that lifts its far edge.
        let rotation = Quat::from_rotation_x(if ramp.0 { up } else { -up });
        let now = *t;
        t.settle(Transform { rotation, ..now });
    }
    for (mut t, mut visible) in &mut wake {
        let astern = if ferry.eastbound { 1.0 } else { -1.0 };
        let long = 22.0 * ferry.way;
        t.settle(Transform::from_xyz(0.0, -deck.height + play.game.world.tide() + 0.06, astern * (deck.half.y + long * 0.5)).with_scale(Vec3::new(1.0, 1.0, long.max(0.01))));
        visible.set_if_neq(if ferry.way > 0.05 { Visibility::Inherited } else { Visibility::Hidden });
    }
    // The lamp flashes amber before sailing and burns white after dark.
    let dark = sun_height(play.game.minute_of_day()) - play.game.sky.gloom() < DUSK;
    let flash = ferry.warning() && (play.game.clock / 30.0).rem_euclid(1.0) < 0.5;
    let state = (if flash { 2 } else { dark as u8 }, dark);
    if *last == state {
        return;
    }
    *last = state;
    for handle in &beacons {
        if let Some(m) = materials.get_mut(&handle.0) {
            (m.base_color, m.emissive) = match state.0 {
                2 => (srgb(0xffb040), LinearRgba::rgb(14.0, 6.0, 0.6)),
                1 => (srgb(0xf4f1e6), LinearRgba::rgb(5.0, 4.8, 4.2)),
                _ => (srgb(0x6a5a30), LinearRgba::BLACK),
            };
        }
    }
    for mut light in &mut glow {
        light.intensity = match state.0 {
            2 => 90_000.0,
            1 => 25_000.0,
            _ => 0.0,
        };
    }
    for handle in &glass {
        if let Some(m) = materials.get_mut(&handle.0) {
            m.emissive = if dark { LinearRgba::rgb(2.2, 1.3, 0.45) } else { LinearRgba::BLACK };
        }
    }
}
