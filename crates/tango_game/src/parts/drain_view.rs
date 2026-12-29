// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A drive that has had water in it shows it on the machine. Hauled clear
//! of the water, a drowned cooler pours from the vent on its tail; the
//! stream thins as the box empties, and that is how the driver can tell it
//! is about to wake. Awake but damp, it drips, and each beat the drive
//! misses spits a little more out.
//!
//! The rule (`trickle`) is one for any machine with a drive, so the depot's
//! cooler does the same. Nothing here changes how the drive behaves.

use crate::bot_view::BotBody;
use crate::chassis_view::VENT;
use crate::rover_view::RoverBody;
use crate::scene::srgb;
use bevy::prelude::*;
use tango_core::rover::{GRAVITY, Rover};

/// Drops a second off the tail. `clear` is whether the vent stands out of
/// the water: under it, nothing can run out.
pub fn trickle(rover: &Rover, clear: bool) -> f32 {
    if rover.damp <= 0.0 || !clear || (rover.flooded && !rover.draining) {
        0.0
    } else if rover.flooded {
        // Pouring, and less as it nears the level the drive wakes at.
        10.0 + 60.0 * ((rover.damp - Rover::WAKES) / (1.0 - Rover::WAKES)).clamp(0.0, 1.0)
    } else {
        1.0 + 7.0 * (rover.damp / Rover::WAKES).min(1.0)
    }
}

/// Drops flung out at once when a damp drive misses a beat.
const SPIT: usize = 7;

#[derive(Default, Clone, Copy)]
struct Tail {
    carry: f32,
    coughing: bool,
}

#[derive(Resource, Default)]
struct Drains {
    seed: u32,
    /// The player's rover, then the depot's cooler.
    tails: [Tail; 2],
}

impl Drains {
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }
}

#[derive(Component)]
struct Drop {
    velocity: Vec3,
    size: f32,
}

#[derive(Resource)]
struct Water {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Drains>().add_systems(Startup, setup).add_systems(Update, run.in_set(crate::Stage::Show));
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let material = materials.add(StandardMaterial {
        base_color: srgb(0xdcecf2).with_alpha(0.85),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.15,
        reflectance: 0.6,
        ..default()
    });
    commands.insert_resource(Water { mesh: meshes.add(Sphere::new(1.0).mesh().ico(0).unwrap()), material });
}

fn run(
    mut commands: Commands,
    time: Res<Time>,
    play: Res<crate::Play>,
    mut drains: ResMut<Drains>,
    water: Res<Water>,
    bodies: Query<(&Transform, Has<BotBody>), (Or<(With<RoverBody>, With<BotBody>)>, Without<Drop>)>,
    mut drops: Query<(Entity, &mut Drop, &mut Transform)>,
) {
    let dt = if play.paused || play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    if dt == 0.0 {
        return;
    }
    let game = &play.game;
    for (pose, bot) in &bodies {
        let rover = if bot { game.bot.as_ref().map(|b| &b.rover) } else { Some(&game.rover) };
        let Some(rover) = rover else { continue };
        let mouth = pose.transform_point(rover.spec.body_offset + VENT + Vec3::Z * (rover.spec.body_half.z + 0.012));
        let clear = game.world.ground(mouth.x, mouth.z).water.is_none_or(|level| mouth.y > level + 0.01);
        let mut tail = drains.tails[bot as usize];
        tail.carry += trickle(rover, clear) * dt;
        let mut n = tail.carry as usize;
        tail.carry -= n as f32;
        let spit = rover.coughing && !tail.coughing && clear;
        if spit {
            n += SPIT;
        }
        tail.coughing = rover.coughing;
        drains.tails[bot as usize] = tail;
        let (out, across) = (pose.rotation * Vec3::Z, pose.rotation * Vec3::X);
        for _ in 0..n {
            let spread = drains.random() * 2.0 - 1.0;
            let push = if spit { 0.5 + 0.7 * drains.random() } else { 0.12 + 0.2 * drains.random() };
            let drop = Drop {
                velocity: rover.vel + out * push + across * spread * 0.12 + Vec3::Y * if spit { 0.5 * drains.random() } else { 0.0 },
                size: 0.006 + 0.007 * drains.random(),
            };
            let at = Transform::from_translation(mouth + across * spread * 0.04 + Vec3::Y * 0.02 * drains.random()).with_scale(Vec3::splat(drop.size));
            commands.spawn((Mesh3d(water.mesh.clone()), MeshMaterial3d(water.material.clone()), at, bevy::light::NotShadowCaster, drop));
        }
    }
    for (entity, mut drop, mut t) in &mut drops {
        drop.velocity.y -= GRAVITY * dt;
        t.translation += drop.velocity * dt;
        // Stretched along its fall.
        let fall = (drop.velocity.length() * 0.35).clamp(1.0, 2.6);
        t.scale = Vec3::new(1.0, fall, 1.0) * drop.size;
        let ground = game.world.ground(t.translation.x, t.translation.z);
        if t.translation.y < ground.water.unwrap_or(ground.height).max(ground.height) {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::{game::Game, world::World};

    #[test]
    fn a_drowned_drive_pours_once_clear_thins_as_it_empties_and_stops_when_dry() {
        let mut game = Game::in_world(World::bench(tango_core::world::Surface::Gravel, 0.0, 0.0).into(), Vec2::splat(1000.0), 0.0);
        assert_eq!(trickle(&game.rover, true), 0.0, "a dry machine does not drip");
        game.rover.flooded = true;
        game.rover.damp = 1.0;
        assert_eq!(trickle(&game.rover, false), 0.0, "nothing runs out under water");
        assert_eq!(trickle(&game.rover, true), 0.0, "a raised vent alone cannot empty the tub");
        game.rover.draining = true;
        let full = trickle(&game.rover, true);
        game.rover.damp = 0.6;
        let nearly = trickle(&game.rover, true);
        assert!(full > 40.0 && nearly < full * 0.5 && nearly > 10.0, "{full} then {nearly}");
        game.rover.flooded = false;
        game.rover.damp = Rover::WAKES;
        let damp = trickle(&game.rover, true);
        game.rover.damp = 0.05;
        let last = trickle(&game.rover, true);
        assert!(damp < nearly && last < damp && last > 0.0, "{damp} then {last}");
    }
}
