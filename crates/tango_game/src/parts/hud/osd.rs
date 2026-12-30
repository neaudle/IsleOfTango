// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Plain telemetry lettered over the bottom left of the picture, the way a
//! cheap camera board does it: how fast, on what, how much charge at what
//! voltage, how hot the drive is and what time it is, with the tyres'
//! pressure once there is a gauge for it. The speed is counted at the wheels.
//! A reading turns amber as it means trouble. What can be worked is in the
//! menu (`osd/menu.rs`).

pub(super) mod menu;
mod traction;

use super::*;
use tango_core::gearing::Gearbox;
use tango_core::rover::{Drive, DriveMode, Rover};

/// How far the readings reach from the corner, before scaling.
const SIZE: V2 = V2::new(330.0, 84.0);

/// A bigger window gets bigger lettering.
pub(super) fn scale(ctx:&egui::Context) -> f32 {
    let view = ctx.content_rect();
    (view.height() / 900.0).min(view.width() / 1440.0).clamp(0.8, 1.6)
}

/// The space the readings keep to themselves, for whatever stands beside them.
pub(super) fn space(ctx: &egui::Context, play: &Play) -> Rect {
    // A gearbox has a dial of its own.
    let gears = if play.game.rover.spec.gearbox == Gearbox::Fixed { 0.0 } else { 40.0 };
    let extra = if play.game.rover.spec.survey_osd { 21.0 } else { 0.0 };
    let size = (SIZE + V2::new(gears, extra)) * scale(ctx);
    Rect::from_min_size(ctx.content_rect().left_bottom() + V2::new(18.0, -14.0 - size.y), size)
}

/// What the wheels stand on. Both sides of a verge, even while the first
/// wheel is still on the road.
fn footing(rover: &Rover) -> String {
    let mut surfaces = rover.wheels.iter().filter(|w| w.grounded).map(|w| w.surface);
    let Some(first) = surfaces.next() else { return "AIR".into() };
    match surfaces.find(|&s| s != first) {
        Some(other) => format!("{} / {}", first.name(), other.name()),
        None => first.name().into(),
    }
}

/// Letters standing on `pos`, giving back how wide they are. A black edge
/// keeps them legible over snow and sky alike.
pub(super) fn letter(p: &egui::Painter, pos: Pos2, size: f32, s: f32, text: &str, ink: Color32) -> f32 {
    for (dx, dy) in [(-1.2, -1.2), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2), (0.0, 1.6), (0.0, -1.6)] {
        p.text(pos + V2::new(dx, dy) * s, Align2::LEFT_BOTTOM, text, mono(size * s), Color32::BLACK);
    }
    p.text(pos, Align2::LEFT_BOTTOM, text, mono(size * s), ink).width()
}

pub(super) fn osd(ctx: &egui::Context, play: &Play) {
    let rover = &play.game.rover;
    let (at, s) = (space(ctx, play).min, scale(ctx));
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("osd")));
    let slipping = traction::draw(&p, at, s, rover);
    let at = at + V2::X * 60.0 * s;
    // Lettered at `x`, giving back where the word ends.
    let word = |x: f32, y: f32, size: f32, text: &str, warn: bool| {
        x + letter(&p, at + V2::new(x, y) * s, size, s, text, if warn { AMBER } else { GLOW }) / s
    };
    let row = |y: f32, items: &[(String, bool)]| {
        items.iter().fold(0.0, |x, (text, warn)| word(x, y, 15.0, text, *warn) + 16.0);
    };

    let crawl = rover.drive.mode == DriveMode::Crawl;
    // A rover at rest still trembles on its springs.
    let kmh = Some(rover.counted_kmh()).filter(|kmh| kmh.abs() >= 0.05).unwrap_or(0.0);
    let speed = if crawl { format!("{kmh:.1}") } else { format!("{:>2}", kmh.round() as i32) };
    word(0.0, 40.0, 32.0, &speed, false);
    // Clear of three figures, so it never moves.
    word(66.0, 36.0, 15.0, "km/h", false);
    if let Some(cruise) = &play.cruise {
        let mode = if cruise.kmh().is_some() { "SET" } else { "THR" };
        let x = word(126.0, 36.0, 15.0, mode, false);
        word(x + 8.0, 36.0, 15.0, &cruise.display(), false);
    }

    let limited = rover.drive.limited();
    let mode = match rover.drive.mode {
        _ if !rover.spec.motor_on => "NO MOTOR",
        _ if limited => "LIMIT",
        DriveMode::Crawl => "CRAWL",
        DriveMode::Normal => "DRIVE",
        DriveMode::Boost => "BOOST",
    };
    // Which gear, how fast the motor is turning in it, and whether it changes by itself.
    if rover.spec.gearbox != Gearbox::Fixed {
        let gears = &rover.gears;
        let x = word(216.0, 40.0, 32.0, &if gears.changing() { "-".to_owned() } else { format!("{}", gears.gear + 1) }, false) + 7.0;
        let by_itself = gears.minds_itself(rover.spec.gearbox);
        word(x, 23.0, 11.0, if by_itself { "AUTO" } else { "GEAR" }, false);
        for k in 0..8 {
            let bar = Rect::from_min_size(at + V2::new(x + k as f32 * 6.5, 29.0) * s, V2::new(4.5, 9.0) * s);
            let lit = gears.revs * 8.0 > k as f32 + 0.5;
            // Past the last but one there is little pull left in this gear.
            let ink = if k >= 6 { AMBER } else { GLOW };
            p.rect_filled(bar.expand(1.2 * s), 0.0, Color32::BLACK);
            p.rect_filled(bar, 0.0, if lit { ink } else { ink.gamma_multiply(0.18) });
        }
    }
    let mut drive = vec![(mode.to_owned(), limited || !rover.spec.motor_on)];
    if rover.locked() {
        drive.push(("LOCK".to_owned(), false));
    }
    drive.push((footing(rover), slipping));
    row(62.0, &drive);

    let (charge, hot) = (rover.charge() * 100.0, rover.drive.temperature());
    let mut state = vec![
        (format!("{charge:.0}%"), charge < 20.0),
        (format!("{:.1}V", rover.volts), play.supply.sagging()),
        (format!("{hot:.0}\u{b0}C"), hot > Drive::TRIP - 10.0),
    ];
    // There is room for one more.
    if rover.spec.gauge {
        state.push((format!("{:.0}kPa", rover.tyres.pressure()), false));
    } else if rover.spec.generator {
        state.push((format!("FUEL {:.0}%", rover.engine.fuel() * 100.0), false));
    }
    state.push((tango_core::ferry::hhmm(play.game.minute_of_day()), false));
    row(82.0, &state);
    if let Some(windows) = survey_windows(rover) {
        row(103.0, &windows);
    }
}

/// What the survey board adds: the power being drawn, and the nose's angle.
fn survey_windows(rover: &Rover) -> Option<[(String, bool); 2]> {
    rover.spec.survey_osd.then(|| [
        (format!("{:.0}W", rover.power_w), false),
        (format!("TILT {:+}\u{b0}", rover.pitch().round() as i32), false),
    ])
}

#[test]
fn a_verge_reads_as_both_its_surfaces() {
    use tango_core::{rover::RoverSpec, world::Surface};
    let mut rover = Rover::parked(RoverSpec::cooler(), &World::bench(Surface::Mud, 0.0, 0.0), Vec2::splat(1000.0), 0.0);
    for w in &mut rover.wheels {
        (w.grounded, w.surface) = (true, Surface::Mud);
    }
    rover.wheels[1].surface = Surface::Rock;
    assert_eq!(footing(&rover), "MUD / ROCK");
    rover.wheels.iter_mut().for_each(|w| w.grounded = false);
    assert_eq!(footing(&rover), "AIR");
}

#[test]
fn survey_osd_bought_removed_and_refitted() {
    use crate::input::tests::{driving_desk, play, tap};
    use bevy::prelude::{App, KeyCode::*};

    let mut app = driving_desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let hall = game.world.plots.halls[0];
    game.place_rover(hall.centre, hall.yaw);
    game.stores.credit = 4;
    for _ in 0..90 { app.update(); }

    let change = |app: &mut App, key| {
        tap(app, &[KeyU]);
        for _ in 0..play(app).bench_rows() {
            if play(app).bench_on("kit-survey") {
                tap(app, &[key]);
                return;
            }
            tap(app, &[KeyS]);
        }
        panic!("survey OSD missing from workshop");
    };
    let windows = |app: &App| survey_windows(&play(app).game.rover);
    assert!(windows(&app).is_none());
    change(&mut app, KeyD);
    assert_eq!(play(&app).game.stores.credit, 0);
    let [a, b] = windows(&app).unwrap();
    assert!(a.0.ends_with('W') && b.0.starts_with("TILT "));
    tap(&mut app, &[KeyU]);
    change(&mut app, KeyA);
    tap(&mut app, &[KeyU]);
    assert!(windows(&app).is_none());
    change(&mut app, KeyD);
    tap(&mut app, &[KeyU]);
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    game.rover.rot = bevy::prelude::Quat::from_rotation_x(15_f32.to_radians());
    assert_eq!(windows(&app).unwrap()[1].0, "TILT +15\u{b0}");

    let ctx = egui::Context::default();
    let frame = ctx.run(Default::default(), |ctx| osd(ctx, play(&app)));
    let text: Vec<_> = frame.shapes.iter().filter_map(|s| match &s.shape {
        egui::Shape::Text(t) => Some(t.galley.text()),
        _ => None,
    }).collect();
    assert!(text.contains(&"TILT +15\u{b0}"), "{text:?}");
}
