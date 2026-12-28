// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A drive that is working hard shows it on the machine. Every cooler has a
//! louvred vent low on its tail where the drive electronics breathe. Warm,
//! the air above it wavers; hot, it pours off; and when the machine is wet
//! from rain or a ford, the same heat comes off it as steam. Parked, the
//! vapour thins as the drive cools, so the driver can watch it recover.
//!
//! The rule is one for any machine with a drive (`vapour`): the player's
//! rover and the depot's cooler both follow it from their own temperature
//! and their own weather. Nothing here changes how the drive behaves.

use crate::bot_view::BotBody;
use crate::rover_view::RoverBody;
use crate::scene::srgb;
use bevy::prelude::*;
use tango_core::rover::Rover;
use tango_core::world::Surface;

/// The air over the vent starts to waver above this, deg C.
const HAZE: f32 = tango_core::rover::Drive::HAZE;
/// A wet machine starts to steam above this, deg C.
const STEAM: f32 = 40.0;
/// A ford leaves the tail wet for about this long, s.
const DRIES: f32 = 50.0;
/// Where the vent sits on the tail, from the middle of the tub, m.
const VENT: Vec3 = Vec3::new(0.075, -0.045, 0.0);

/// What a drive at this temperature gives off: wisps a second, and how much
/// of that is steam (0 dry haze .. 1 all steam). `wet` is how wet the
/// machine is, 0 dry .. 1 streaming.
pub fn vapour(celsius: f32, wet: f32) -> (f32, f32) {
    let haze = if celsius > HAZE { 1.5 + 12.5 * ((celsius - HAZE) / 30.0).min(1.0).powf(1.5) } else { 0.0 };
    let steam = if celsius > STEAM { wet.clamp(0.0, 1.0) * (5.0 + 16.0 * ((celsius - STEAM) / 40.0).min(1.0)) } else { 0.0 };
    let all = haze + steam;
    (all, if all > 0.0 { steam / all } else { 0.0 })
}

/// How wet a machine is: rain on it, spray off a wet road, or a recent ford.
fn wetness(rover: &Rover, sky: &tango_core::weather::Sky, soaked: f32) -> f32 {
    let rain = if sky.rain > 0.02 { 0.45 + 0.55 * sky.rain } else { 0.0 };
    let splash = 0.3 * sky.wet * (rover.speed().abs() / 2.0).min(1.0);
    rain.max(splash).max(soaked)
}

/// One machine's vent: what is owed to the air, and how wet the tail is.
#[derive(Default, Clone, Copy)]
struct Breath {
    carry: f32,
    soaked: f32,
}

impl Breath {
    /// Advance by `dt` and say how many wisps leave the vent, and how much
    /// of them is steam.
    fn step(&mut self, rover: &Rover, sky: &tango_core::weather::Sky, dt: f32) -> (usize, f32) {
        if rover.damp > 0.0 || rover.flooded || rover.wheels.iter().any(|w| w.grounded && w.surface == Surface::Water) {
            self.soaked = 1.0;
        } else {
            self.soaked = (self.soaked - dt / DRIES).max(0.0);
        }
        // A drowned drive makes no heat, and under water there is no air to waver.
        if rover.flooded {
            self.carry = 0.0;
            return (0, 0.0);
        }
        let (rate, steam) = vapour(rover.drive.temperature(), wetness(rover, sky, self.soaked));
        if rate == 0.0 {
            self.carry = 0.0;
            return (0, 0.0);
        }
        self.carry += rate * dt;
        let n = self.carry as usize;
        self.carry -= n as f32;
        (n, steam)
    }
}

#[derive(Resource, Default)]
struct Vents {
    seed: u32,
    /// The player's rover, then the depot's cooler.
    breath: [Breath; 2],
}

impl Vents {
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }
}

/// A body that has had its vent fitted.
#[derive(Component)]
struct Vented;

#[derive(Component)]
struct Wisp {
    velocity: Vec3,
    age: f32,
    life: f32,
    size: f32,
    steam: bool,
    turn: f32,
}

/// How many steps a wisp fades through.
const FADE: usize = 6;

#[derive(Resource)]
struct Air {
    mesh: Handle<Mesh>,
    haze: [Handle<StandardMaterial>; FADE],
    steam: [Handle<StandardMaterial>; FADE],
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Vents>().add_systems(Startup, setup).add_systems(Update, (fit, breathe).in_set(crate::Stage::Show));
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut fade = |hex: u32, peak: f32| {
        std::array::from_fn(|i| {
            materials.add(StandardMaterial {
                base_color: srgb(hex).with_alpha(peak * (i as f32 + 0.6) / FADE as f32),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                ..default()
            })
        })
    };
    let air = Air { haze: fade(0xf3efe2, 0.28), steam: fade(0xffffff, 0.5), mesh: meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap()) };
    commands.insert_resource(air);
}

/// The vent itself: a pressed frame, a dark throat and four slats, bolted
/// to the tail of the tub beside the lamps.
fn fit(
    mut commands: Commands,
    play: Res<crate::Play>,
    bodies: Query<(Entity, Has<BotBody>), (Or<(With<RoverBody>, With<BotBody>)>, Without<Vented>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if bodies.is_empty() {
        return;
    }
    let paint = |materials: &mut Assets<StandardMaterial>, hex: u32, rough: f32, metal: f32| {
        materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, metallic: metal, ..default() })
    };
    let frame = paint(&mut materials, 0x4b5340, 0.75, 0.3);
    let throat = paint(&mut materials, 0x101211, 0.95, 0.0);
    let slat = paint(&mut materials, 0x8b8f84, 0.6, 0.5);
    let bolt = paint(&mut materials, 0x2b2d30, 0.5, 0.6);
    for (body, bot) in &bodies {
        let spec = if bot { play.game.bot.as_ref().map(|b| &b.rover.spec) } else { Some(&play.game.rover.spec) };
        let Some(spec) = spec else { continue };
        let face = spec.body_offset + VENT + Vec3::Z * spec.body_half.z;
        let mut part = |mesh: Mesh, material: &Handle<StandardMaterial>, at: Transform| {
            let child = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), at)).id();
            commands.entity(body).add_child(child);
        };
        let (w, t) = (0.108, 0.068);
        part(Cuboid::new(w, t, 0.006).into(), &frame, Transform::from_translation(face + Vec3::Z * 0.003));
        part(Cuboid::new(w - 0.016, t - 0.016, 0.004).into(), &throat, Transform::from_translation(face + Vec3::Z * 0.0055));
        for k in 0..4 {
            let y = (k as f32 - 1.5) * 0.013;
            part(Cuboid::new(w - 0.018, 0.003, 0.013).into(), &slat, Transform::from_translation(face + Vec3::new(0.0, y, 0.009)).with_rotation(Quat::from_rotation_x(-0.75)));
        }
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            part(Cuboid::new(0.006, 0.006, 0.003).into(), &bolt, Transform::from_translation(face + Vec3::new(sx * (w * 0.5 - 0.005), sy * (t * 0.5 - 0.005), 0.007)));
        }
        commands.entity(body).insert(Vented);
    }
}

fn breathe(
    mut commands: Commands,
    time: Res<Time>,
    play: Res<crate::Play>,
    mut vents: ResMut<Vents>,
    air: Res<Air>,
    bodies: Query<(&Transform, Has<BotBody>), (Or<(With<RoverBody>, With<BotBody>)>, Without<Wisp>)>,
    mut wisps: Query<(Entity, &mut Wisp, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let dt = if play.paused || play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    if dt == 0.0 {
        return;
    }
    let game = &play.game;
    for (pose, bot) in &bodies {
        let rover = if bot { game.bot.as_ref().map(|b| &b.rover) } else { Some(&game.rover) };
        let Some(rover) = rover else { continue };
        let sky = game.sky_at(Vec2::new(rover.pos.x, rover.pos.z));
        let (n, steam) = vents.breath[bot as usize].step(rover, &sky, dt);
        let mouth = pose.transform_point(rover.spec.body_offset + VENT + Vec3::Z * (rover.spec.body_half.z + 0.015));
        let (out, across) = (pose.rotation * Vec3::Z, pose.rotation * Vec3::X);
        for _ in 0..n {
            let steam = vents.random() < steam;
            let spread = vents.random() * 2.0 - 1.0;
            let wisp = Wisp {
                velocity: rover.vel * 0.25 + out * (0.1 + 0.12 * vents.random()) + across * spread * 0.05 + Vec3::Y * (0.16 + 0.14 * vents.random()),
                age: 0.0,
                life: if steam { 1.5 + 0.9 * vents.random() } else { 1.0 + 0.6 * vents.random() },
                size: if steam { 0.024 + 0.014 * vents.random() } else { 0.017 + 0.01 * vents.random() },
                steam,
                turn: vents.random() * 6.0,
            };
            let palette = if steam { &air.steam } else { &air.haze };
            let at = Transform::from_translation(mouth + across * spread * 0.035).with_scale(Vec3::splat(wisp.size));
            commands.spawn((Mesh3d(air.mesh.clone()), MeshMaterial3d(palette[FADE - 1].clone()), at, bevy::light::NotShadowCaster, wisp));
        }
    }
    for (entity, mut wisp, mut t, mut material) in &mut wisps {
        wisp.age += dt;
        let u = wisp.age / wisp.life;
        if u >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        // Warm air rises and is carried off on what wind there is.
        let wind = game.sky_at(Vec2::new(t.translation.x, t.translation.z)).wind;
        let drift = Vec3::new(wind.x, 0.0, wind.y) * 0.07 + Vec3::Y * if wisp.steam { 0.34 } else { 0.26 };
        let ease = (1.6 * dt).min(1.0);
        wisp.velocity = wisp.velocity.lerp(drift, ease);
        let waver = Vec3::new((wisp.turn + wisp.age * 5.0).sin(), 0.0, (wisp.turn * 1.7 + wisp.age * 4.0).cos()) * 0.035;
        t.translation += (wisp.velocity + waver) * dt;
        let grow = 1.0 + u * if wisp.steam { 2.7 } else { 2.4 };
        t.scale = Vec3::new(1.0, 0.8 + 0.5 * u, 1.0) * wisp.size * grow;
        t.rotation = Quat::from_rotation_y(wisp.turn + wisp.age * 0.8);
        // In quickly, then a long fade.
        let shown = (u * 8.0).min(1.0) * (1.0 - u).powf(1.8);
        let step = ((shown * FADE as f32) as usize).min(FADE - 1);
        let want = if wisp.steam { &air.steam[step] } else { &air.haze[step] };
        if material.0 != *want {
            material.0 = want.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::weather::Sky;
    use tango_core::{game::Game, rover::Controls, world::World};

    fn parked() -> Game {
        let mut game = Game::in_world(World::bench(Surface::Asphalt, 0.0, 0.0).into(), Vec2::splat(1000.0), 0.0);
        game.tick(&Controls::default(), 0.5);
        game
    }

    fn wisps(breath: &mut Breath, rover: &Rover, sky: &Sky, seconds: f32) -> (usize, f32) {
        let (mut n, mut steam) = (0, 0.0);
        for _ in 0..(seconds * 60.0) as usize {
            let (k, s) = breath.step(rover, sky, 1.0 / 60.0);
            n += k;
            steam += k as f32 * s;
        }
        (n, if n > 0 { steam / n as f32 } else { 0.0 })
    }

    #[test]
    fn a_cool_drive_shows_nothing_and_a_hotter_one_shows_more() {
        let mut game = parked();
        let dry = Sky::FAIR;
        // As warm as an empty cooler gets on the mountain road: nothing, even in rain.
        game.rover.drive.heat_to(38.0);
        assert_eq!(wisps(&mut Breath::default(), &game.rover, &dry, 5.0).0, 0);
        assert_eq!(wisps(&mut Breath::default(), &game.rover, &Sky { rain: 0.8, wet: 1.0, ..dry }, 5.0).0, 0);
        // A loaded climb, then the limiter.
        game.rover.drive.heat_to(62.0);
        let (warm, steam) = wisps(&mut Breath::default(), &game.rover, &dry, 5.0);
        assert!(warm > 10 && steam == 0.0, "{warm} wisps, {steam} of them steam");
        game.rover.drive.heat_to(85.0);
        assert!(game.rover.drive.limited());
        let (hot, _) = wisps(&mut Breath::default(), &game.rover, &dry, 5.0);
        assert!(hot > warm * 2, "{hot} at the limiter, {warm} on a climb");
    }

    #[test]
    fn rain_and_a_ford_turn_the_heat_to_steam_and_it_dries_off() {
        let mut game = parked();
        game.rover.drive.heat_to(62.0);
        let (dry, _) = wisps(&mut Breath::default(), &game.rover, &Sky::FAIR, 5.0);
        let (rained, steam) = wisps(&mut Breath::default(), &game.rover, &Sky { rain: 0.8, wet: 1.0, ..Sky::FAIR }, 5.0);
        assert!(rained > dry * 2 && steam > 0.6, "{rained} wisps in rain, {steam} of them steam");
        // Just out of the water under a clear sky, the tail steams until it has dried.
        let mut breath = Breath { soaked: 1.0, ..default() };
        let (first, steam) = wisps(&mut breath, &game.rover, &Sky::FAIR, 5.0);
        assert!(first > dry * 2 && steam > 0.6);
        wisps(&mut breath, &game.rover, &Sky::FAIR, DRIES);
        let (later, steam) = wisps(&mut breath, &game.rover, &Sky::FAIR, 5.0);
        assert!(steam == 0.0 && later.abs_diff(dry) <= 1, "{later} wisps once dry, {dry} for a dry machine");
    }

    #[test]
    fn parked_hot_it_thins_and_stops_as_the_drive_cools() {
        let mut game = parked();
        game.rover.drive.heat_to(85.0);
        let mut breath = Breath::default();
        let brake = Controls { handbrake: true, ..Controls::default() };
        let mut last = usize::MAX;
        let mut seconds = 0.0;
        loop {
            let (n, _) = wisps(&mut breath, &game.rover, &Sky::FAIR, 5.0);
            assert!(n <= last.saturating_add(1), "the vapour thickened while cooling");
            if n == 0 {
                break;
            }
            last = n;
            for _ in 0..300 {
                game.tick(&brake, 1.0 / 60.0);
            }
            seconds += 5.0;
            assert!(seconds < 240.0, "still venting after four minutes parked");
        }
        assert!(game.rover.drive.temperature() <= HAZE && seconds > 10.0);
    }
}
