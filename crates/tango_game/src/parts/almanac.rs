// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The almanac: a strip of the day that runs past a needle while time is
//! being let by, or for a moment when somebody wants to know the time. The
//! sun goes over the top of it, the sea comes and goes along the bottom, and
//! rain that is on its way hangs in between. A gale is a bar of orange along the
//! top, the rain driven slantwise under it and the sea stood up in points. Where the sea is drawn in the
//! colour of sand, the Strand is dry.

use crate::{Play, Stage, harness, roadside::glyph};
use bevy::asset::RenderAssetUsages;
use bevy::camera::{ScalingMode, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use tango_core::game::{DAY, Game};

/// Its size in dots, and dots to the hour.
const WIDE: usize = 480;
const TALL: usize = 128;
const HOUR: usize = 16;
/// Where the needle stands, and where the picture stops and the figures start.
const NOW: usize = 5 * HOUR;
const FLOOR: usize = 74;
/// How long it takes to fade, s.
const FADES: f32 = 0.5;

const GLASS: [f32; 3] = [9.0, 18.0, 23.0];
const DAYLIGHT: [f32; 3] = [38.0, 66.0, 70.0];
const SUN: [f32; 3] = [255.0, 196.0, 90.0];
const SEA: [f32; 3] = [62.0, 138.0, 146.0];
const SAND: [f32; 3] = [206.0, 178.0, 128.0];
const RAIN: [f32; 3] = [150.0, 190.0, 205.0];
/// The storm lantern's.
const GALE: [f32; 3] = [240.0, 122.0, 36.0];
const INK: [f32; 3] = [255.0, 243.0, 214.0];
const RIM: [f32; 3] = [92.0, 106.0, 104.0];

#[derive(Component)]
struct Lens;

#[derive(Resource)]
struct Strip(Handle<Image>, Handle<StandardMaterial>);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, show.in_set(Stage::Show));
}

fn setup(mut commands: Commands, target: Res<harness::Target>, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let layer = RenderLayers::layer(2);
    commands.spawn((
        Lens,
        layer.clone(),
        Camera3d::default(),
        Camera { order: 2, clear_color: ClearColorConfig::None, is_active: false, ..default() },
        harness::camera_target(target.windowless),
        Tonemapping::None,
        Projection::Orthographic(OrthographicProjection { scaling_mode: ScalingMode::AutoMin { min_width: 260., min_height: 360. }, ..OrthographicProjection::default_3d() }),
        Transform::from_xyz(0., 0., 10.),
    ));
    let size = Extent3d { width: WIDE as u32, height: TALL as u32, depth_or_array_layers: 1 };
    let mut image = Image::new(size, TextureDimension::D2, vec![0; WIDE * TALL * 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::linear();
    let image = images.add(image);
    let material = materials.add(StandardMaterial { base_color_texture: Some(image.clone()), unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
    commands.spawn((
        layer,
        Mesh3d(meshes.add(Rectangle::new(WIDE as f32 * 0.5, TALL as f32 * 0.5))),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(0., -140., 0.),
    ));
    commands.insert_resource(Strip(image, material));
}

fn show(play: Res<Play>, strip: Res<Strip>, mut lens: Single<&mut Camera, With<Lens>>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let up = play.hurry.shows > 0.0 && !play.paused && play.still != Some(crate::play::Still::Fresh) && !play.chart.open;
    if lens.is_active != up {
        lens.is_active = up;
    }
    if !up {
        return;
    }
    if let Some(image) = images.get_mut(&strip.0) {
        image.data = Some(draw(&play.game, &play.hurry));
    }
    if let Some(material) = materials.get_mut(&strip.1) {
        material.base_color = Color::WHITE.with_alpha((play.hurry.shows / FADES).min(1.0));
    }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t.clamp(0.0, 1.0))
}

/// Stencilled figures `big` dots to the dot, their middle at `x`.
fn letter(dots: &mut [[f32; 3]], text: &str, x: usize, y: usize, big: usize, ink: [f32; 3]) {
    let wide = (text.chars().count() * 6 - 1) * big;
    let left = x as isize - wide as isize / 2;
    for (k, c) in text.chars().enumerate() {
        for (row, bits) in glyph(c).iter().enumerate() {
            for col in (0..5).filter(|col| bits >> (4 - col) & 1 == 1) {
                for (dx, dy) in (0..big * big).map(|n| (n % big, n / big)) {
                    let (px, py) = (left + ((k * 6 + col) * big + dx) as isize, y + row * big + dy);
                    if (0..WIDE as isize).contains(&px) && py < TALL {
                        dots[py * WIDE + px as usize] = ink;
                    }
                }
            }
        }
    }
}

fn name(event: tango_core::game::wait::Event) -> &'static str {
    use tango_core::game::wait::Event::*;
    match event {
        StrandDry => "STRAND DRY",
        LowWater => "LOW TIDE",
        Sunrise => "SUNRISE",
        Sunset => "SUNSET",
        GaleOver => "GALE OVER",
    }
}

fn draw(game: &Game, hurry: &crate::hurry::Hurry) -> Vec<u8> {
    use crate::hurry::Wake;
    use tango_core::game::wait::Call;
    let mut dots = vec![GLASS; WIDE * TALL];
    let at = |x: usize| game.clock + (x as f64 - NOW as f64) / HOUR as f64 * 3600.0;
    for x in 0..WIDE {
        let ahead = game.ahead(at(x));
        let day = mix(GLASS, DAYLIGHT, ahead.sun * 2.5 + 0.35);
        let sun = 40.0 - ahead.sun * 40.0;
        let chop = ((x as i64).rem_euclid(10) - 5).abs() as f32 - 2.5;
        let sea = FLOOR as f32 - 5.0 - (ahead.tide / tango_core::tide::RANGE + 1.0) * 24.0 + chop * 1.7 * ahead.gale;
        // Streaks stay with their hour as the strip goes by.
        let streak = (at(x) / 3600.0 * HOUR as f64).floor() as i64;
        for y in 0..FLOOR {
            let v = y as f32 + 0.5;
            let mut c = day;
            // Blown along, the harder it blows.
            let slant = ((v - 30.0) * 0.55 * ahead.gale) as i64;
            let streak = if ahead.gale > 0.05 { x as i64 + slant } else { streak };
            if ahead.rain > 0.04 && streak.rem_euclid(3) == 0 && (y as i64 + streak * 5).rem_euclid(9) < 1 + (ahead.rain * 6.0) as i64 {
                c = mix(c, RAIN, 0.7);
            }
            let shine = if ahead.sun > 0.0 { 1.0 } else { 0.35 };
            c = mix(c, SUN, (2.0 - (v - sun).abs()) * shine);
            let water = if ahead.strand { SAND } else { SEA };
            c = mix(c, mix(water, GLASS, 0.35), v - sea + 0.5);
            c = mix(c, water, 1.6 - (v - sea).abs());
            if y >= 2 && (y as f32) < 2.0 + 7.0 * ahead.gale {
                c = GALE;
            }
            // What has been is only there to show which way it is all going.
            dots[y * WIDE + x] = if x < NOW { mix(c, GLASS, 0.6) } else { c };
        }
    }
    // The hours, and the time where the needle is.
    let first = (at(0) / 3600.0).ceil() as i64;
    for hour in first..first + (WIDE / HOUR) as i64 + 1 {
        let x = ((hour as f64 * 3600.0 - game.clock) / 3600.0 * HOUR as f64 + NOW as f64).round();
        if !(0.0..WIDE as f64).contains(&x) {
            continue;
        }
        let (x, main) = (x as usize, hour.rem_euclid(6) == 0);
        for y in FLOOR..FLOOR + if main { 5 } else { 2 } {
            dots[y * WIDE + x] = RIM;
        }
        if main && x.abs_diff(NOW) > 68 {
            letter(&mut dots, &format!("{:02}", hour.rem_euclid(24)), x, FLOOR + 10, 2, mix(GLASS, INK, 0.6));
        }
    }
    let minute = (game.clock.rem_euclid(DAY) / 60.0) as u32;
    letter(&mut dots, &format!("{:02}:{:02}", minute / 60, minute % 60), NOW, FLOOR + 6, 3, INK);
    for y in 0..FLOOR + 3 {
        for x in NOW - 1..=NOW {
            dots[y * WIDE + x] = INK;
        }
    }
    let message = if let Some(why) = hurry.wake {
        match why {
            Wake::Reached(event) => name(event),
            Wake::Call(Call::Water) => "WATER AT WHEELS",
            Wake::Call(Call::Neighbour) => "SOMEONE COMING",
            Wake::Moved => "ROVER MOVED",
        }
    } else if let Some(stop) = hurry.stop {
        let x = NOW + ((stop.clock - game.clock) * HOUR as f64 / 3600.0).round() as usize;
        for y in 3..FLOOR {
            for dx in 0..=2 {
                dots[y * WIDE + x + dx] = if dx == 1 { SUN } else { GLASS };
            }
        }
        // A bright tab is still visible when the two needles meet.
        for row in 0..10 {
            let start = (row + 2) * WIDE + x + 1;
            dots[start - (10 - row)..=start + (10 - row)].fill(SUN);
        }
        let m = (stop.clock.rem_euclid(DAY) / 60.0) as usize;
        let target = format!("{} {:02}:{:02}", name(stop.event), m / 60, m % 60);
        letter(&mut dots, &target, 112, 108, 2, SUN);
        let action = if hurry.on() { "RELEASE TO STOP" } else { "TAP NEXT  HOLD TO GO" };
        letter(&mut dots, action, 348, 108, 2, INK);
        ""
    } else if hurry.on() {
        "RELEASE TO STOP"
    } else {
        "TAP AGAIN TO PICK A STOP   HOLD TO WAIT"
    };
    if !message.is_empty() {
        letter(&mut dots, message, WIDE / 2, 108, 2, SUN);
    }
    let mut data = Vec::with_capacity(WIDE * TALL * 4);
    for (k, c) in dots.into_iter().enumerate() {
        let (x, y) = (k % WIDE, k / WIDE);
        let (left, top) = (x.min(WIDE - 1 - x), y.min(TALL - 1 - y));
        let c = if left < 2 || top < 2 || left + top < 7 { RIM } else { c };
        data.extend(c.map(|v| v as u8));
        data.push(if left + top < 5 { 0 } else { 235 });
    }
    data
}
