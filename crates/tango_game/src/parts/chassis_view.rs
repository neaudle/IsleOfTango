// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a cooler rides on, drawn so that it could work: two frame rails
//! with a skid plate under them, bearers and a tray the tub is strapped
//! down to, and at each corner a pair of wishbones out to the hub motor
//! with a laid-down spring between them. The front pair are turned by a
//! servo through a rack and two tie rods, and a hoop off the rail ends
//! stands in front of the nose to carry whatever goes on top (an arm, a
//! beacon), so nothing heavy is bolted to a plastic lid.
//!
//! Every link is put between its two ends from the same wheel travel and
//! steering the physics has, so a spring closes up under a load and the
//! rack runs across as the wheels turn. Both coolers are built on it.

use crate::rest::Settle;
use crate::scene::srgb;
use bevy::prelude::*;
use tango_core::rover::{Rover, RoverSpec};

/// How much of the bottom of the body box is running gear. The tub sits
/// on top of this.
pub const DECK: f32 = 0.09;

/// Rails run this far out from the middle.
const RAIL_X: f32 = 0.095;
/// Where the wishbones hinge on the frame.
const PIVOT_X: f32 = 0.112;
/// The hub carrier stands this far inboard of the middle of the tyre.
const CARRIER: f32 = 0.052;
/// The steering arm reaches this far back from the kingpin.
const STEER_ARM: f32 = 0.058;
const COILS: usize = 4;

pub struct Look {
    pub frame: Handle<StandardMaterial>,
    pub steel: Handle<StandardMaterial>,
    pub rubber: Handle<StandardMaterial>,
    pub spring: Handle<StandardMaterial>,
    pub strap: Handle<StandardMaterial>,
}

impl Look {
    pub fn new(materials: &mut Assets<StandardMaterial>, frame: u32, spring: u32, strap: u32) -> Self {
        let mut paint = |hex: u32, rough: f32, metal: f32| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, metallic: metal, ..default() });
        Look { frame: paint(frame, 0.75, 0.3), steel: paint(0x2b2d30, 0.5, 0.6), rubber: paint(0x1b1b1d, 0.95, 0.0), spring: paint(spring, 0.5, 0.2), strap: paint(strap, 0.9, 0.0) }
    }
}

#[derive(Clone, Copy)]
enum Piece {
    /// One leg of the lower wishbone: -1 ahead of the axle, 1 behind.
    Lower(f32),
    Upper,
    /// The plate on the rail the wishbones and spring hang from.
    Tower,
    Damper,
    Coil(usize),
    /// The motor's lead, from the carrier up into the tray.
    Lead,
    TieRod,
    /// The bar the servo pushes across.
    Rack,
}

/// Something that moves with a wheel (or, for the rack, with both fronts).
#[derive(Component)]
pub struct Link {
    wheel: usize,
    bot: bool,
    piece: Piece,
    /// Thickness across and along, kept while the length changes.
    girth: Vec2,
}

/// The centre of a hub in the body's own frame, where the tyre is drawn.
pub fn hub(rover: &Rover, i: usize) -> Vec3 {
    let (spec, w) = (&rover.spec, &rover.wheels[i]);
    spec.wheels[i].attach - Vec3::Y * (spec.strut - w.compression + crate::tyre_view::sag(rover, i))
}

/// A unit-long piece laid from `a` to `b`.
fn between(a: Vec3, b: Vec3, girth: Vec2) -> Transform {
    let d = b - a;
    let len = d.length().max(1e-4);
    Transform { translation: (a + b) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Y, d / len), scale: Vec3::new(girth.x, len, girth.y) }
}

fn floor(spec: &RoverSpec) -> f32 {
    spec.body_offset.y - spec.body_half.y
}

/// Where the tip of a front wheel's steering arm is.
fn steer_tip(rover: &Rover, i: usize) -> Vec3 {
    let sx = rover.spec.wheels[i].attach.x.signum();
    hub(rover, i) + Quat::from_rotation_y(-rover.wheels[i].steer) * Vec3::new(-sx * CARRIER, 0.0, STEER_ARM)
}

/// How far the servo has pushed the rack to one side.
fn rack_shift(rover: &Rover) -> f32 {
    let fronts = (0..4).filter(|&i| rover.spec.wheels[i].steers);
    let (mut sum, mut n) = (0.0, 0.0);
    for i in fronts {
        let sx = rover.spec.wheels[i].attach.x.signum();
        sum += steer_tip(rover, i).x - (rover.spec.wheels[i].attach.x - sx * CARRIER);
        n += 1.0;
    }
    if n > 0.0 { sum / n } else { 0.0 }
}

fn front_axle(spec: &RoverSpec) -> f32 {
    spec.wheels.iter().filter(|w| w.steers).map(|w| w.attach.z).fold(0.0, f32::min)
}

/// The two ends of a link this frame.
fn ends(rover: &Rover, link: &Link) -> (Vec3, Vec3) {
    let spec = &rover.spec;
    let w = spec.wheels[link.wheel].attach;
    let sx = w.x.signum();
    // Towards the nearer end of the rover: springs stand there, to be seen.
    let e = w.z.signum();
    let b = floor(spec);
    let hub = hub(rover, link.wheel);
    let carrier = Vec3::new(hub.x - sx * CARRIER, hub.y, hub.z);
    let lower = |leg: f32| (Vec3::new(sx * PIVOT_X, b + 0.016, w.z + leg * 0.034), carrier + Vec3::new(0.0, -0.022, leg * 0.012));
    match link.piece {
        Piece::Lower(leg) => lower(leg),
        Piece::Upper => (Vec3::new(sx * PIVOT_X, b + 0.056, w.z), carrier + Vec3::Y * 0.03),
        Piece::Tower => (Vec3::new(sx * (PIVOT_X + 0.004), b, w.z), Vec3::new(sx * (PIVOT_X + 0.004), b + 0.07, w.z)),
        Piece::Damper | Piece::Coil(_) => {
            let (inner, outer) = lower(e);
            let top = Vec3::new(sx * (PIVOT_X + 0.006), b + 0.062, w.z + e * 0.036);
            let foot = inner.lerp(outer, 0.78) + Vec3::Y * 0.006;
            match link.piece {
                Piece::Coil(k) => {
                    // A coil is a short ring partway down, square to the damper.
                    let at = top.lerp(foot, 0.3 + 0.62 * k as f32 / (COILS - 1) as f32);
                    let half = (foot - top).normalize_or_zero() * 0.003;
                    (at - half, at + half)
                }
                _ => (top, foot),
            }
        }
        Piece::Lead => (carrier + Vec3::new(0.0, 0.036, -e * 0.012), Vec3::new(sx * (RAIL_X - 0.01), b + 0.068, w.z - e * 0.07)),
        Piece::TieRod => (Vec3::new(rack_shift(rover) + sx * 0.062, b + 0.05, front_axle(spec) + STEER_ARM + 0.004), steer_tip(rover, link.wheel)),
        Piece::Rack => {
            let at = Vec3::new(rack_shift(rover), b + 0.05, front_axle(spec) + STEER_ARM + 0.004);
            (at - Vec3::X * 0.066, at + Vec3::X * 0.066)
        }
    }
}

/// Build the frame under `root` and hang the links for each wheel on it.
pub fn install(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, rover: &Rover, bot: bool, look: &Look) {
    let spec = &rover.spec;
    let (h, o) = (spec.body_half, spec.body_offset);
    let b = floor(spec);
    let mut fixed = |mesh: Mesh, material: &Handle<StandardMaterial>, at: Transform| {
        commands.spawn((ChildOf(root), Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), at));
    };
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    let long = h.z * 2.0 + 0.07;
    // Two rails the length of the machine, and the plate that takes the rocks.
    for sx in [-1.0, 1.0] {
        fixed(block(0.03, 0.04, long), &look.frame, Transform::from_xyz(o.x + sx * RAIL_X, b + 0.02, o.z));
    }
    fixed(block(RAIL_X * 2.0 + 0.03, 0.006, h.z * 1.2), &look.steel, Transform::from_xyz(o.x, b - 0.003, o.z));
    // Bearers across the rails. The middle pair run out past the tub to a
    // side rail between the wheels: something to lash to and to be kicked.
    for z in [-0.045, 0.045] {
        fixed(block(0.5, 0.03, 0.026), &look.frame, Transform::from_xyz(o.x, b + 0.055, o.z + z));
    }
    for z in [-(h.z - 0.04), h.z - 0.04] {
        fixed(block(RAIL_X * 2.0 + 0.05, 0.03, 0.026), &look.frame, Transform::from_xyz(o.x, b + 0.055, o.z + z));
    }
    let lie = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    for sx in [-1.0, 1.0] {
        fixed(Cylinder::new(0.011, 0.13).into(), &look.steel, Transform::from_xyz(o.x + sx * 0.25, b + 0.055, o.z).with_rotation(lie));
    }
    // The tray the tub stands in, with a clip turned up at each corner.
    fixed(block(h.x * 2.0, 0.02, h.z * 2.0), &look.frame, Transform::from_xyz(o.x, b + 0.08, o.z));
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        fixed(block(0.05, 0.05, 0.006), &look.steel, Transform::from_xyz(o.x + sx * (h.x - 0.035), b + 0.095, o.z + sz * (h.z + 0.003)));
        fixed(block(0.012, 0.012, 0.004), &look.frame, Transform::from_xyz(o.x + sx * (h.x - 0.035), b + 0.105, o.z + sz * (h.z + 0.007)));
    }
    // A webbing strap each side, from the side rail up over the moulded grip.
    let grip = o.y + 0.045;
    for sx in [-1.0, 1.0] {
        let top = Vec3::new(o.x + sx * (h.x + 0.02), grip, o.z);
        for sz in [-1.0, 1.0] {
            let foot = Vec3::new(o.x + sx * 0.25, b + 0.062, o.z + sz * 0.05);
            fixed(block(1.0, 1.0, 1.0), &look.strap, between(foot, top, Vec2::new(0.004, 0.02)));
        }
        fixed(block(0.012, 0.012, 0.05), &look.strap, Transform::from_translation(top));
        // The ratchet, a third of the way up the front run.
        let foot = Vec3::new(o.x + sx * 0.25, b + 0.062, o.z - 0.05);
        fixed(block(1.0, 1.0, 1.0), &look.steel, between(foot.lerp(top, 0.3), foot.lerp(top, 0.52), Vec2::new(0.012, 0.028)));
    }
    // A tow eye on the tail.
    fixed(block(0.012, 0.03, 0.03), &look.steel, Transform::from_xyz(o.x, b + 0.02, o.z + h.z + 0.062));
    fixed(block(0.036, 0.008, 0.012), &look.steel, Transform::from_xyz(o.x, b + 0.02, o.z + h.z + 0.08));
    // The steering servo, hung off the front bearer with its label still on.
    let axle = front_axle(spec);
    fixed(block(0.07, 0.034, 0.04), &look.rubber, Transform::from_xyz(o.x, b + 0.052, axle + STEER_ARM + 0.032));
    fixed(block(0.04, 0.016, 0.002), &look.spring, Transform::from_xyz(o.x, b + 0.054, axle + STEER_ARM + 0.053));

    let bar = meshes.add(block(1.0, 1.0, 1.0));
    let rod = meshes.add(Mesh::from(Cylinder::new(0.5, 1.0)));
    let mut link = |wheel: usize, piece: Piece, mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, girth: Vec2| {
        let link = Link { wheel, bot, piece, girth };
        let (a, z) = ends(rover, &link);
        commands.spawn((ChildOf(root), Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), between(a, z, girth), link));
    };
    for (i, w) in spec.wheels.iter().enumerate() {
        link(i, Piece::Tower, &bar, &look.steel, Vec2::new(0.012, 0.1));
        for leg in [-1.0, 1.0] {
            link(i, Piece::Lower(leg), &bar, &look.frame, Vec2::new(0.016, 0.014));
        }
        link(i, Piece::Upper, &bar, &look.frame, Vec2::new(0.014, 0.02));
        link(i, Piece::Damper, &rod, &look.steel, Vec2::splat(0.012));
        for k in 0..COILS {
            link(i, Piece::Coil(k), &rod, &look.spring, Vec2::splat(0.034));
        }
        link(i, Piece::Lead, &rod, &look.rubber, Vec2::splat(0.007));
        if w.steers {
            link(i, Piece::TieRod, &rod, &look.steel, Vec2::splat(0.008));
        }
    }
    if let Some(i) = spec.wheels.iter().position(|w| w.steers) {
        link(i, Piece::Rack, &bar, &look.steel, Vec2::new(0.012, 0.012));
    }
}

/// What turns with a wheel but does not roll: the carrier the wishbones
/// hold, the motor's finned back plate and, on a steered wheel, its arm.
pub fn carrier(commands: &mut Commands, meshes: &mut Assets<Mesh>, wheel: Entity, sx: f32, steers: bool, look: &Look) {
    let side = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let mut fit = |mesh: Mesh, material: &Handle<StandardMaterial>, at: Transform| {
        commands.spawn((ChildOf(wheel), Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), at));
    };
    fit(Cylinder::new(0.046, 0.008).into(), &look.steel, Transform::from_xyz(-sx * 0.04, 0.0, 0.0).with_rotation(side));
    fit(Cylinder::new(0.03, 0.014).into(), &look.frame, Transform::from_xyz(-sx * 0.046, 0.0, 0.0).with_rotation(side));
    fit(Cuboid::new(0.012, 0.082, 0.03).into(), &look.steel, Transform::from_xyz(-sx * CARRIER, 0.003, 0.0));
    if steers {
        fit(Cuboid::new(0.012, 0.012, STEER_ARM + 0.008).into(), &look.steel, Transform::from_xyz(-sx * CARRIER, 0.0, STEER_ARM * 0.5));
    }
}

/// The hoop off the front rail ends: two uprights either side of the
/// screen and a head plate over the front of the lid, clear of it, with
/// its middle at `(0, top, seat)`.
pub fn hoop(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, spec: &RoverSpec, look: &Look) {
    let (h, o) = (spec.body_half, spec.body_offset);
    let b = floor(spec);
    let top = o.y + h.y + 0.022;
    let z = o.z - h.z - 0.026;
    let mut fixed = |mesh: Mesh, material: &Handle<StandardMaterial>, at: Transform| {
        commands.spawn((ChildOf(root), Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), at));
    };
    for sx in [-1.0, 1.0] {
        let x = o.x + sx * 0.107;
        fixed(Cuboid::new(0.02, top - b - 0.02, 0.02).into(), &look.frame, Transform::from_xyz(x, (top + b + 0.02) * 0.5, z));
        // A foot plate onto the rail end, and a brace under the head plate.
        fixed(Cuboid::new(0.034, 0.008, 0.05).into(), &look.steel, Transform::from_xyz(x, b + 0.044, z + 0.012));
        fixed(Cuboid::new(1.0, 1.0, 1.0).into(), &look.frame, between(Vec3::new(x, top - 0.07, z), Vec3::new(x, top - 0.008, z + 0.075), Vec2::new(0.012, 0.012)));
    }
    fixed(Cuboid::new(0.25, 0.012, 0.15).into(), &look.steel, Transform::from_xyz(o.x, top, o.z - h.z + 0.039));
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        fixed(Cuboid::new(0.012, 0.005, 0.012).into(), &look.frame, Transform::from_xyz(o.x + sx * 0.107, top + 0.008, o.z - h.z + 0.039 + sz * 0.06));
    }
}

fn sync(play: Res<crate::Play>, mut links: Query<(&Link, &mut Transform)>) {
    for (link, mut at) in &mut links {
        let rover = if link.bot {
            let Some(bot) = &play.game.bot else { continue };
            &bot.rover
        } else {
            &play.game.rover
        };
        let (a, b) = ends(rover, link);
        at.settle(between(a, b, link.girth));
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, sync.in_set(crate::Stage::Show));
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::world::Surface;
    use tango_core::{game::Game, rover::Controls, world::World};

    fn parked() -> Rover {
        let mut game = Game::in_world(World::bench(Surface::Asphalt, 0.0, 0.0).into(), Vec2::splat(1000.0), 0.0);
        game.tick(&Controls::default(), 0.5);
        game.rover
    }

    fn span(rover: &Rover, wheel: usize, piece: Piece) -> (Vec3, Vec3) {
        let (a, b) = ends(rover, &Link { wheel, bot: false, piece, girth: Vec2::ONE });
        assert!(a.is_finite() && b.is_finite());
        (a, b)
    }

    fn length(rover: &Rover, wheel: usize, piece: Piece) -> f32 {
        let (a, b) = span(rover, wheel, piece);
        a.distance(b)
    }

    #[test]
    fn a_spring_closes_up_as_its_wheel_comes_up() {
        let mut rover = parked();
        let rest = length(&rover, 2, Piece::Damper);
        let gap = |r: &Rover| span(r, 2, Piece::Coil(1)).0.distance(span(r, 2, Piece::Coil(2)).0);
        let open = gap(&rover);
        let other = length(&rover, 3, Piece::Damper);
        rover.wheels[2].compression += 0.04;
        let loaded = length(&rover, 2, Piece::Damper);
        assert!(loaded < rest - 0.012, "spring {rest} -> {loaded}");
        assert!(gap(&rover) < open, "the coils stand closer together");
        // The other corners are left alone.
        assert_eq!(length(&rover, 3, Piece::Damper), other);
    }

    #[test]
    fn the_rack_runs_across_and_the_tie_rods_keep_their_length() {
        let mut rover = parked();
        for i in 0..2 {
            rover.wheels[i].steer = 0.0;
        }
        let straight = [length(&rover, 0, Piece::TieRod), length(&rover, 1, Piece::TieRod)];
        assert!(rack_shift(&rover).abs() < 1e-4);
        let mut shifts = Vec::new();
        for steer in [-0.6, 0.6] {
            for i in 0..2 {
                rover.wheels[i].steer = steer;
            }
            shifts.push(rack_shift(&rover));
            for i in 0..2 {
                let now = length(&rover, i, Piece::TieRod);
                assert!((now - straight[i]).abs() < straight[i] * 0.12, "tie rod {i} at {steer}: {} -> {now}", straight[i]);
            }
        }
        assert!(shifts[0] * shifts[1] < 0.0 && shifts[0].abs() > 0.02, "rack {shifts:?}");
    }

    #[test]
    fn the_running_gear_stays_under_the_tub_and_off_the_road() {
        let mut rover = parked();
        let deck = floor(&rover.spec) + DECK;
        let road = (0..4).map(|i| hub(&rover, i).y).fold(f32::MAX, f32::min) - rover.spec.wheel_radius;
        for bump in [0.0, 0.04] {
            for w in &mut rover.wheels {
                w.compression += bump;
            }
            for wheel in 0..4 {
                for piece in [Piece::Lower(-1.0), Piece::Lower(1.0), Piece::Upper, Piece::Tower, Piece::Damper, Piece::Lead] {
                    let (a, b) = span(&rover, wheel, piece);
                    for end in [a, b] {
                        // Inboard of the tyre it must be below the tray.
                        assert!(end.x.abs() > rover.spec.body_half.x - 0.005 || end.y <= deck - 0.015, "{wheel}: {end} is up in the tub");
                        assert!(end.y > road + 0.05, "{wheel}: {end} drags on the road at {road}");
                    }
                }
            }
        }
    }
}
