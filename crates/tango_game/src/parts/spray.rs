// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Loose material thrown by slipping tyres. Sample at suspension frequency,
//! then advance the airborne pieces together once per displayed frame.

use bevy::prelude::*;
use tango_core::game::Game;
use tango_core::rover::{GRAVITY, Rover, STEP};
use tango_core::world::{Surface, World};

#[derive(Resource, Default)]
pub struct Spray {
    elapsed: f32,
    /// The rover's four wheels, then the trailer's.
    carry: Vec<f32>,
    wet: Vec<f32>,
    /// And whatever is on the end of a line.
    fish: f32,
    /// And whatever goes by engine.
    wash: f32,
    /// Chompy has his teeth in something.
    bitten: bool,
    /// And whatever the pulsejets blow on.
    blown: f32,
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

/// Whatever goes on driven wheels, and which of all the wheels its first is.
fn on_wheels(game: &Game) -> impl Iterator<Item = (&Rover, usize)> {
    let trailer = game.trailer.as_ref().map(|t| (&t.body, game.rover.wheels.len()));
    std::iter::once((&game.rover, 0)).chain(trailer)
}

impl Spray {
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }

    fn room_for(&mut self, wheels: usize) {
        if self.carry.len() < wheels {
            self.carry.resize(wheels, 0.0);
            self.wet.resize(wheels, 0.0);
        }
    }

    pub fn step(&mut self, game: &Game) {
        self.elapsed += STEP;
        for (rover, first) in on_wheels(game) {
            self.dig(rover, first);
        }
        self.bite(game);
        self.blow(game);
    }

    /// Dirt and water off the ground behind lit pulsejets, where they reach it.
    fn blow(&mut self, game: &Game) {
        let r = &game.rover;
        self.blown += STEP * 260.0 * r.roars();
        while self.blown >= 1.0 {
            self.blown -= 1.0;
            let mouths: Vec<_> = r.exhausts().filter(|&(_, _, strength)| strength > 0.0).collect();
            let Some(&(mouth, way, strength)) = mouths.get((self.random() * mouths.len() as f32) as usize) else { break };
            let at = mouth + way * (0.25 + 2.0 * strength * self.random());
            let ground = game.world.ground(at.x, at.z);
            let (top, surface) = ground.water.filter(|w| *w > ground.height).map_or((ground.height, ground.surface), |w| (w, Surface::Water));
            if !(-0.05..0.5).contains(&(at.y - top)) || matches!(surface, Surface::Asphalt | Surface::Rock | Surface::Deck) {
                continue;
            }
            let side = way.cross(Vec3::Y) * (self.random() * 2.0 - 1.0);
            let clod = Clod {
                pos: Vec3::new(at.x, top + 0.02, at.z) + side * 0.12,
                velocity: way.with_y(0.0) * (4.0 + 6.0 * self.random()) + side * 1.6 + Vec3::Y * (0.8 + 2.4 * self.random()) + r.vel * 0.15,
                size: 0.006 + 0.014 * self.random(),
                age: -self.elapsed,
            };
            self.launches.push((surface, clod));
        }
    }

    /// Bits fly where Chompy's jaws go into the ground, and where they come out.
    fn bite(&mut self, game: &Game) {
        let hold = game.arm.plant.filter(|p| p.firm);
        if hold.is_some() == std::mem::replace(&mut self.bitten, hold.is_some()) {
            return;
        }
        let at = hold.map_or(game.arm.grip(&game.rover), |p| p.at);
        let ground = game.world.ground(at.x, at.z);
        if at.y - ground.height > 0.1 || matches!(ground.surface, Surface::Asphalt | Surface::Rock | Surface::Deck) {
            return;
        }
        let surface = if game.world.water_level(at.x, at.z) > at.y { Surface::Water } else { ground.surface };
        for _ in 0..if hold.is_some() { 9 } else { 5 } {
            let round = Vec2::from_angle(self.random() * std::f32::consts::TAU) * (0.25 + 0.6 * self.random());
            let clod = Clod {
                pos: Vec3::new(at.x + round.x * 0.08, ground.height + 0.02, at.z + round.y * 0.08),
                velocity: Vec3::new(round.x, 0.9 + 1.1 * self.random(), round.y),
                size: 0.007 + self.random() * 0.013,
                age: -self.elapsed,
            };
            self.launches.push((surface, clod));
        }
    }

    fn dig(&mut self, rover: &Rover, first: usize) {
        self.room_for(first + rover.wheels.len());
        for (i, w) in (first..).zip(&rover.wheels) {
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

    /// Water thrown up by whatever wheels are going through it. `gone` is how
    /// long they have been, s.
    fn splash(&mut self, world: &World, (rover, first): (&Rover, usize), gone: f32) {
        self.room_for(first + rover.wheels.len());
        for i in 0..rover.wheels.len() {
            let hub = rover.hub(i);
            let level = world.water_level(hub.x, hub.z);
            let radius = rover.spec.wheels[i].radius();
            // The foot of the wheel is in it, and the top of it is not.
            if hub.y - radius > level - 0.02 || hub.y + radius < level {
                continue;
            }
            // Faster than the water goes, or it only drifts.
            let past = rover.point_vel(hub) - world.current(hub.x, hub.z);
            let turning = (rover.wheels[i].spin * radius).abs();
            let speed = past.with_y(0.0).length().max(turning * 0.6);
            if speed < 0.5 {
                continue;
            }
            self.wet[first + i] += gone * (speed * 22.0).min(130.0);
            // A backing drum throws its wash forward, even while the hull
            // is drifting the other way or turning on the spot.
            let way = if rover.spec.wheels[i].paddle && turning > 0.5 {
                -rover.forward().with_y(0.) * rover.wheels[i].spin.signum()
            } else {
                past.with_y(0.0).normalize_or(rover.forward())
            };
            while self.wet[first + i] >= 1.0 {
                self.wet[first + i] -= 1.0;
                let side = way.cross(Vec3::Y) * (self.random() * 2.0 - 1.0);
                let clod = Clod {
                    pos: Vec3::new(hub.x, level, hub.z) + way * radius * 0.6 + side * 0.08,
                    velocity: way * speed * (0.25 + 0.5 * self.random()) + side * speed.min(5.0) * 0.55 + Vec3::Y * (0.5 + speed.min(7.0) * (0.14 + 0.3 * self.random())),
                    size: 0.006 + 0.014 * self.random(),
                    age: 0.0,
                };
                self.launches.push((Surface::Water, clod));
            }
        }
    }

    /// Water off the bow of a boat that is getting along, and up from its screw.
    fn wash(&mut self, b: &tango_core::boats::Boat, level: f32, gone: f32) {
        let pace = b.pace.abs();
        if b.dipped < 1.0 || pace < 1.2 {
            return;
        }
        self.wash += gone * (pace * 42.0).min(230.0);
        while self.wash >= 1.0 {
            self.wash -= 1.0;
            let side = if self.random() < 0.5 { -1.0 } else { 1.0 };
            let (from, way) = if self.random() < 0.6 {
                let back = self.random();
                (Vec3::new(side * (0.3 + 0.4 * back), 0.0, -1.5 + 1.3 * back), Vec3::new(side * (0.5 + 0.5 * self.random()), 0.0, -0.45))
            } else {
                (Vec3::new((self.random() - 0.5) * 0.4, 0.0, 2.35), Vec3::new((self.random() - 0.5) * 0.7, 0.0, 0.1))
            };
            let clod = Clod {
                pos: b.at(from).with_y(level),
                velocity: b.rot() * way * pace * 0.55 + Vec3::Y * pace * (0.16 + 0.26 * self.random()),
                size: 0.012 + 0.024 * self.random(),
                age: 0.0,
            };
            self.launches.push((Surface::Water, clod));
        }
    }

    /// Water thrown up by a fish that would rather not, for `gone` seconds.
    fn thrash(&mut self, rod: &tango_core::fishing::Rod, gone: f32) {
        self.fish += gone * 150.0 * (rod.bend - 0.3).max(0.0) * (1.0 + rod.vel.length());
        while self.fish >= 1.0 {
            self.fish -= 1.0;
            let round = Vec2::from_angle(self.random() * std::f32::consts::TAU);
            let clod = Clod {
                pos: rod.end + Vec3::new(round.x, 0.0, round.y) * 0.15,
                velocity: Vec3::new(rod.vel.x + round.x * 0.6, 1.0 + 1.9 * self.random(), rod.vel.y + round.y * 0.6),
                size: (0.012 + 0.024 * self.random()) * rod.kg.cbrt(),
                age: 0.0,
            };
            self.launches.push((Surface::Water, clod));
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
        (Surface::Water, 0xd3e6ea),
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
    for them in on_wheels(&play.game) {
        spray.splash(&play.game.world, them, dt.min(0.1));
    }
    for rod in play.game.people.iter().filter_map(|p| p.rod.as_ref()).filter(|r| r.fights()) {
        spray.thrash(rod, dt.min(0.1));
    }
    for b in &play.game.boats.all {
        spray.wash(b, play.game.world.tide(), dt.min(0.1));
    }
    let pose = |clod: &mut Clod| {
        clod.age += dt;
        let t = clod.age;
        let p = clod.pos + clod.velocity * t - Vec3::Y * (0.5 * GRAVITY * t * t);
        let within = |(r, _): (&Rover, usize)| (r.rot.inverse() * (p - r.pos) - r.spec.body_offset).abs().cmplt(r.spec.body_half).all();
        if t > 1.0 || on_wheels(&play.game).any(within) || p.y < play.game.world.height(p.x, p.z) {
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
    use tango_core::{rover::Controls, world::World};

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
