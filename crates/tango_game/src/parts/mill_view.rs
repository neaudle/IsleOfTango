// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The timber yard at Stavewick: logs between stakes, and the long saw. The
//! saw goes back and forth while there is somebody on each end of it with
//! nothing else to attend to, and stops where it is when one of them has. The
//! hands on it (`people_view`) follow the same [`Stroke`].

use crate::scene::{paint, part};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};
use tango_core::island::SAW_REACH;
use tango_core::people::{Act, Resident};
use tango_core::world::{Look, Obstacle};

/// How long a stroke takes there and back, s, and how far it goes each way, m.
const BEAT: f32 = 1.9;
const THROW: f32 = 0.2;
/// From the middle of the log to either handle, m.
const HANDLE: f32 = 0.86;
/// Off the ground to the log's middle, and how thick it is, m.
const LOG: Vec2 = Vec2::new(0.66, 0.2);

/// How far the saw is towards its own east end, m.
#[derive(Resource, Default)]
pub struct Stroke {
    out: f32,
    phase: f32,
}

#[derive(Component)]
struct Blade;

pub fn plugin(app: &mut App) {
    app.init_resource::<Stroke>().add_systems(Startup, setup).add_systems(Update, saw.in_set(crate::Stage::Show));
}

fn sawhorse(world: &tango_core::world::World) -> Option<&Obstacle> {
    world.obstacles.iter().find(|o| o.look == Look::Sawhorse)
}

/// Somebody at one end of it who is not stopping for a word.
fn working(p: &Resident) -> bool {
    p.act() == Some(Act::Saw) && p.talk.is_none_or(|t| t.passing) && p.wave <= 0.0
}

impl Stroke {
    /// Where the hands of somebody at the saw are, in the world.
    pub fn hands(&self, world: &tango_core::world::World, p: &Resident) -> Option<[Vec3; 2]> {
        let ob = sawhorse(world).filter(|_| working(p))?;
        let near = p.pos.distance(ob.centre) < SAW_REACH + 1.0;
        let side = ob.to_local(p.pos).x.signum();
        let foot = ob.centre - Vec3::Y * ob.half.y;
        let floor = world.height(ob.centre.x, ob.centre.z).max(foot.y);
        let at = |up: f32| Vec3::new(ob.centre.x, floor + LOG.x + up, ob.centre.z) + ob.dir_to_world(Vec3::X) * (side * HANDLE + self.out);
        near.then(|| [at(0.12), at(0.27)])
    }
}

fn saw(play: Res<crate::Play>, time: Res<Time>, mut stroke: ResMut<Stroke>, mut blades: Query<&mut Transform, With<Blade>>) {
    if play.paused || play.waiting {
        return;
    }
    let dt = play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1);
    // It takes two, and between strokes it can be left anywhere.
    if play.game.people.iter().filter(|p| working(p)).count() == 2 {
        stroke.phase = (stroke.phase + dt / BEAT).fract();
        stroke.out = THROW * (stroke.phase * TAU).sin();
    }
    for mut at in &mut blades {
        at.translation.x = stroke.out;
    }
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let world = &play.game.world;
    let bark = [paint(&mut materials, 0x5e4a38, 1.0), paint(&mut materials, 0x6d5641, 1.0), paint(&mut materials, 0x4f4034, 1.0)];
    let (cut, heart) = (paint(&mut materials, 0xd9b27a, 0.9), paint(&mut materials, 0xb98a52, 0.9));
    let wood = paint(&mut materials, 0x8f7a5c, 0.95);
    for ob in &world.obstacles {
        if !matches!(ob.look, Look::Sawhorse | Look::Logs) {
            continue;
        }
        let root = commands.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
        let floor = world.height(ob.centre.x, ob.centre.z) - ob.centre.y;
        let h = ob.half;
        let mut put = |shape: Mesh, of: &Handle<StandardMaterial>, at: Transform| part(&mut commands, &mut meshes, root, shape, of.clone(), at);
        if ob.look == Look::Logs {
            // Laid along local x, each row in the hollows of the last.
            let thick = if ob.tint == 0 { 0.21 } else { 0.15 };
            let rows = ((h.y - floor) / (thick * 1.75)).floor().max(1.0) as i32;
            let lying = Quat::from_rotation_z(FRAC_PI_2);
            for row in 0..rows {
                let count = (h.z / thick) as i32 - row;
                for k in 0..count {
                    let odd = world.scatter(k * 7 + row, row * 13 + ob.tint as i32, 640);
                    let r = thick * (0.84 + 0.16 * odd);
                    let at = Vec3::new((odd - 0.5) * 0.35, floor + thick + row as f32 * thick * 1.74, (k as f32 - (count - 1) as f32 * 0.5) * thick * 2.0);
                    let long = h.x * 2.0 - 0.4;
                    put(Mesh::from(Cylinder::new(r, long)), &bark[(k + row * 2) as usize % 3], Transform::from_translation(at).with_rotation(lying));
                    for end in [-1.0, 1.0] {
                        let face = |out: f32| Transform::from_translation(at + Vec3::X * end * (long * 0.5 + out)).with_rotation(lying);
                        put(Mesh::from(Cylinder::new(r * 0.9, 0.012)), &cut, face(0.004));
                        put(Mesh::from(Cylinder::new(r * 0.32, 0.012)), &heart, face(0.008));
                    }
                }
            }
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                put(Mesh::from(Cuboid::new(0.09, h.y - floor + 0.1, 0.09)), &wood, Transform::from_xyz(sx * h.x * 0.6, (h.y + floor) * 0.5, sz * (h.z + 0.03)));
            }
            continue;
        }
        // Two crossed trestles with a log along them.
        let log = floor + LOG.x;
        for z in [-0.62, 0.62] {
            for lean in [-1.0, 1.0] {
                let leg = Transform::from_xyz(0.0, floor + 0.44, z * h.z + lean * 0.035).with_rotation(Quat::from_rotation_z(lean * 0.55));
                put(Mesh::from(Cuboid::new(0.08, 1.08, 0.07)), &wood, leg);
            }
        }
        put(Mesh::from(Cuboid::new(0.05, 0.06, h.z * 1.24)), &wood, Transform::from_xyz(0.0, floor + 0.28, 0.0));
        let along = Quat::from_rotation_x(FRAC_PI_2);
        put(Mesh::from(Cylinder::new(LOG.y, h.z * 2.0)), &bark[1], Transform::from_xyz(0.0, log, 0.0).with_rotation(along));
        for end in [-1.0, 1.0] {
            put(Mesh::from(Cylinder::new(LOG.y * 0.92, 0.012)), &cut, Transform::from_xyz(0.0, log, end * (h.z + 0.004)).with_rotation(along));
        }
        // What has come out of the cut so far, on the grass either side of it.
        for (x, wide) in [(-0.3, 0.34), (0.32, 0.28), (0.0, 0.42)] {
            put(Mesh::from(Sphere::new(1.0)), &cut, Transform::from_xyz(x, floor, x * 0.3).with_scale(Vec3::new(wide, 0.07, wide * 0.8)));
        }
        let steel = paint(&mut materials, 0xaeb4b6, 0.35);
        let blade = commands.spawn((Blade, Transform::IDENTITY, Visibility::Inherited, ChildOf(root))).id();
        part(&mut commands, &mut meshes, blade, Mesh::from(Cuboid::new(HANDLE * 2.0, 0.13, 0.006)), steel, Transform::from_xyz(0.0, log + 0.1, 0.0));
        for side in [-1.0, 1.0] {
            part(&mut commands, &mut meshes, blade, Mesh::from(Cylinder::new(0.019, 0.32)), wood.clone(), Transform::from_xyz(side * HANDLE, log + 0.2, 0.0));
        }
    }
}
