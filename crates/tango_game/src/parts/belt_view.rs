// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rubber tracks on the player's rover (`belts.rs` in the core): a run of
//! ribbed links round the two wheels on each side, and the beam between the
//! hubs with the rollers that hold the belt down. The links go by the wheels'
//! own rotation, so a side that slides or stands still is seen to.

use crate::rest::Settle;
use crate::rover_view::Fitted;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use tango_core::kit::Fitting;
use tango_core::rover::Rover;

/// How many links a belt has, and how thick one is with its rib, m.
const LINKS: usize = 44;
const THICK: f32 = 0.017;
/// The tyres are let down to go inside: how much of their height is left.
pub const LET_DOWN: f32 = 0.87;

#[derive(Component)]
enum Piece {
    Link { side: usize, n: usize },
    Beam(usize),
    Roller(usize, f32),
}

/// A place on a loop round two wheels of radius `r`, `along` metres from the
/// top of the front one going back: where, and how far the link there has
/// turned from lying flat on top. `a` is the front hub and `b` the back.
pub fn place(a: Vec2, b: Vec2, r: f32, along: f32) -> (Vec2, f32) {
    let run = b - a;
    let long = run.length().max(1e-4);
    let (d, up) = (run / long, Vec2::new(-run.y, run.x) / long);
    // `y` is up in both, and `x` is back along the rover.
    let tilt = d.y.atan2(d.x);
    let arc = PI * r;
    let s = along.rem_euclid(2.0 * (long + arc));
    let round = |hub: Vec2, turned: f32| (hub + (d * turned.sin() + up * turned.cos()) * r, turned - tilt);
    if s < long {
        (a + d * s + up * r, -tilt)
    } else if s < long + arc {
        round(b, (s - long) / r)
    } else if s < 2.0 * long + arc {
        (b - d * (s - long - arc) - up * r, PI - tilt)
    } else {
        round(a, PI + (s - 2.0 * long - arc) / r)
    }
}

pub fn around(a: Vec2, b: Vec2, r: f32) -> f32 {
    2.0 * (a.distance(b) + PI * r)
}

/// One link lying flat, its rib up and its outside face at nothing.
pub fn link(wide: f32, long: f32) -> Mesh {
    let mut mesh = Mesh::from(Cuboid::new(wide, 0.008, long)).translated_by(Vec3::Y * (0.004 - THICK));
    let rib = Mesh::from(Cuboid::new(wide * 0.98, THICK - 0.008, long * 0.42)).translated_by(Vec3::Y * (0.008 - THICK) * 0.5);
    mesh.merge(&rib).expect("two boxes have the same attributes");
    mesh
}

/// Where a link stands, from where it is on the loop, at this far to a side.
pub fn stand(x: f32, (at, turned): (Vec2, f32)) -> Transform {
    Transform::from_xyz(x, at.y, at.x).with_rotation(Quat::from_rotation_x(turned))
}

/// Build both belts under the rover's body. `rubber` is what the tyres wear,
/// so they get as muddy.
pub fn install(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, rubber: &Handle<StandardMaterial>, frame: &Handle<StandardMaterial>, steel: &Handle<StandardMaterial>) {
    let belts = commands.spawn((Fitted(Fitting::Tracks), Transform::IDENTITY, Visibility::Hidden, ChildOf(root))).id();
    // Made one unit wide and long, and drawn out to suit the wheels.
    let shoe = meshes.add(link(1.0, 1.0));
    let beam = meshes.add(Cuboid::new(0.018, 0.03, 1.0));
    let roller = meshes.add(Cylinder::new(0.024, 1.0));
    for side in 0..2 {
        for n in 0..LINKS {
            commands.spawn((Piece::Link { side, n }, Mesh3d(shoe.clone()), MeshMaterial3d(rubber.clone()), Transform::IDENTITY, ChildOf(belts)));
        }
        commands.spawn((Piece::Beam(side), Mesh3d(beam.clone()), MeshMaterial3d(frame.clone()), Transform::IDENTITY, ChildOf(belts)));
        for along in [0.32, 0.5, 0.68] {
            commands.spawn((Piece::Roller(side, along), Mesh3d(roller.clone()), MeshMaterial3d(steel.clone()), Transform::IDENTITY, ChildOf(belts)));
        }
    }
}

fn hubs(rover: &Rover, side: usize) -> (Vec3, Vec3) {
    (crate::chassis_view::hub(rover, side), crate::chassis_view::hub(rover, side + 2))
}

fn sync(play: Res<crate::Play>, mut pieces: Query<(&Piece, &mut Transform)>) {
    let rover = &play.game.rover;
    let spec = &rover.spec;
    if !spec.belted() {
        return;
    }
    let wide = spec.tyre_half() * 2.0;
    for (piece, mut at) in &mut pieces {
        at.settle(match *piece {
            Piece::Link { side, n } => {
                let (a, b) = hubs(rover, side);
                let (a, b, x) = (Vec2::new(a.z, a.y), Vec2::new(b.z, b.y), a.x);
                let r = spec.wheel_radius - crate::tyre_view::sag(rover, side).min(crate::tyre_view::sag(rover, side + 2));
                let round = around(a, b, r);
                let pitch = round / LINKS as f32;
                // Rolling ahead, the top run goes forward. The wheel's angle
                // starts again every turn, so that is made a whole number of
                // links, which are all alike.
                let links = (TAU * r / pitch).round();
                let gone = (rover.wheels[side].angle / TAU * links).rem_euclid(1.0) * pitch;
                stand(x, place(a, b, r, n as f32 * pitch - gone)).with_scale(Vec3::new(wide, 1.0, pitch * 1.06))
            }
            Piece::Beam(side) => {
                let (a, b) = hubs(rover, side);
                let d = b - a;
                Transform::from_translation((a + b) * 0.5 - Vec3::Y * 0.02).with_rotation(Quat::from_rotation_arc(Vec3::Z, d.normalize_or(Vec3::Z))).with_scale(Vec3::new(1.0, 1.0, d.length()))
            }
            Piece::Roller(side, along) => {
                let (a, b) = hubs(rover, side);
                let y = spec.wheel_radius - THICK - 0.024;
                Transform::from_translation(a.lerp(b, along) - Vec3::Y * y).with_rotation(Quat::from_rotation_z(FRAC_PI_2)).with_scale(Vec3::new(1.0, wide * 0.8, 1.0))
            }
        });
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, sync.in_set(crate::Stage::Show));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_belt_is_one_loop_with_no_gap_in_it() {
        let (a, b, r) = (Vec2::new(-0.22, -0.1), Vec2::new(0.22, -0.13), 0.11);
        let round = around(a, b, r);
        let step = round / 400.0;
        for k in 0..400 {
            let ((p, s), (q, t)) = (place(a, b, r, k as f32 * step), place(a, b, r, (k + 1) as f32 * step));
            assert!((p.distance(q) - step).abs() < step * 0.02, "at {k}: {p} to {q}");
            let turn = (t - s + PI).rem_euclid(2.0 * PI) - PI;
            assert!((-1e-3..step / r + 1e-3).contains(&turn), "at {k}: it kinks by {turn}");
            // The rib faces out, away from the wheels.
            let out = stand(0.0, (p, s)).rotation * Vec3::Y;
            let mid = (a + b) * 0.5;
            assert!(out.z * (p.x - mid.x) + out.y * (p.y - mid.y) > 0.0, "at {k}: inside out");
        }
    }
}
