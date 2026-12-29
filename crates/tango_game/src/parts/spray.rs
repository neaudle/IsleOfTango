// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Loose material thrown by slipping tyres. Sample at suspension frequency,
//! then advance the airborne pieces together once per displayed frame.

use bevy::prelude::*;
use tango_core::rover::{GRAVITY, Rover, STEP};
use tango_core::world::Surface;

#[derive(Resource, Default)]
pub struct Spray {
    elapsed: f32,
    carry: [f32; 6],
    seed: u32,
    launches: Vec<(Surface, Clod)>,
}

#[derive(Component)]
pub struct Clod {
    pos: Vec3,
    velocity: Vec3,
    size: f32,
    age: f32,
}

impl Spray {
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }

    pub fn step(&mut self, rover: &Rover) {
        self.elapsed += STEP;
        for (i, w) in rover.wheels.iter().enumerate() {
            let Some(skid) = w.skid else { continue };
            let density = match w.surface {
                Surface::Asphalt | Surface::Rock | Surface::Water | Surface::Deck => continue,
                Surface::Grass | Surface::Gravel => 0.55,
                Surface::Dirt | Surface::Sand => 0.8,
                Surface::Mud | Surface::Snow => 1.0,
            };
            if w.slip <= 0.35 || w.load <= 0.0 {
                continue;
            }
            // A lightly loaded wheel can spin fast without digging much up.
            let speed = w.slip.min(6.0);
            self.carry[i] += STEP * density * (w.load / 60.0).min(1.0) * (14.0 + speed * 11.0);
            if self.carry[i] < 1.0 {
                continue;
            }
            self.carry[i] -= 1.0;
            let dir = skid.velocity / w.slip;
            let side = dir.cross(skid.normal);
            let spread = self.random() * 2.0 - 1.0;
            let kick = (0.75 + speed * 0.29) * (0.65 + self.random() * 0.55);
            let clod = Clod {
                pos: skid.surface_point + skid.normal * 0.02 + side * spread * 0.05,
                velocity: dir * speed * (0.32 + self.random() * 0.42) + (skid.normal + side * spread * 0.68) * kick,
                size: (0.008 + self.random() * 0.016) * density.sqrt(),
                // Only integrate the time since this particular contact.
                age: -self.elapsed,
            };
            self.launches.push((w.surface, clod));
        }
    }
}

#[derive(Resource)]
pub struct Grit {
    mesh: Handle<Mesh>,
    palette: Vec<(Surface, Handle<StandardMaterial>)>,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Spray>().add_systems(Startup, setup).add_systems(Update, draw.in_set(crate::Stage::Show));
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let colours = [
        (Surface::Mud, 0x493125), (Surface::Grass, 0x788344),
        (Surface::Gravel, 0x867765), (Surface::Dirt, 0x74462d),
        (Surface::Sand, 0x756a61), (Surface::Snow, 0xeaf6ff),
    ];
    commands.insert_resource(Grit {
        mesh: meshes.add(Sphere::new(1.0).mesh().ico(0).unwrap()),
        palette: colours.into_iter().map(|(s, c)| (s, materials.add(crate::scene::srgb(c)))).collect(),
    });
}

pub fn draw(
    mut commands: Commands,
    play: Res<crate::Play>,
    mut spray: ResMut<Spray>,
    grit: Res<Grit>,
    mut flying: Query<(Entity, &mut Clod, &mut Transform)>,
) {
    let dt = std::mem::take(&mut spray.elapsed);
    if dt == 0.0 {
        return;
    }
    let pose = |clod: &mut Clod| {
        clod.age += dt;
        let t = clod.age;
        let p = clod.pos + clod.velocity * t - Vec3::Y * (0.5 * GRAVITY * t * t);
        let rover = &play.game.rover;
        let local = rover.rot.inverse() * (p - rover.pos) - rover.spec.body_offset;
        if t > 1.0 || local.abs().cmplt(rover.spec.body_half).all() || p.y < play.game.world.height(p.x, p.z) {
            return None;
        }
        Some(Transform::from_translation(p)
            .with_rotation(Quat::from_rotation_x(t * 28.0) * Quat::from_rotation_y(clod.size * 230.0))
            .with_scale(Vec3::new(1.0, 0.66, 1.24) * clod.size))
    };
    for (entity, mut clod, mut transform) in &mut flying {
        if let Some(at) = pose(&mut clod) {
            *transform = at;
        } else {
            commands.entity(entity).despawn();
        }
    }
    for (surface, mut clod) in spray.launches.drain(..) {
        if let Some(at) = pose(&mut clod) {
            let (_, mat) = grit.palette.iter().find(|(s, _)| *s == surface).unwrap();
            commands.spawn((Mesh3d(grit.mesh.clone()), MeshMaterial3d(mat.clone()), at, clod));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::{game::Game, rover::Controls, world::World};

    #[test]
    fn wheelspin_throws_mud_opposite_travel_and_stops_when_parked() {
        for throttle in [-1.0, 1.0] {
            let mut game = Game::in_world(World::bench(Surface::Mud, 0.0, 0.0).into(), Vec2::splat(1000.0), 0.0);
            let mut spray = Spray::default();
            let idle = Controls::default();
            game.tick(&idle, 0.25);
            let drive = Controls { throttle, ..idle };
            game.tick_with(&drive, 0.25, |r| spray.step(r));
            assert!(!spray.launches.is_empty());
            for (surface, clod) in spray.launches.drain(..) {
                assert_eq!(surface, Surface::Mud);
                assert!(clod.pos.y >= game.world.height(clod.pos.x, clod.pos.z));
                assert!(clod.velocity.z * throttle > 0.0 && clod.velocity.y > 0.0);
            }
            for _ in 0..16 {
                game.tick(&idle, 0.25);
            }
            game.tick_with(&idle, 0.25, |r| spray.step(r));
            assert!(spray.launches.is_empty());
        }
    }
}
