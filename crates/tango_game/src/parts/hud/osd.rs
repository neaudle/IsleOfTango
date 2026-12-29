// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Plain telemetry lettered over the bottom left of the picture, the way a
//! cheap camera board does it. A stopgap: real instruments that are fitted,
//! wired and upgraded with the rest of the rover should replace it.

mod traction;

use super::*;
use tango_core::face::Sign;
use tango_core::rover::{Drive, DriveMode, Rover};

/// How far the readings reach from the corner, before scaling.
const SIZE: V2 = V2::new(460.0, 84.0);

/// A bigger window gets bigger lettering.
pub(super) fn scale(ctx:&egui::Context) -> f32 {
    let view = ctx.content_rect();
    (view.height() / 900.0).min(view.width() / 1440.0).clamp(0.8, 1.6)
}

/// The space the readings keep to themselves, for whatever stands beside them.
pub(super) fn space(ctx: &egui::Context) -> Rect {
    let size = SIZE * scale(ctx);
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
    let (at, s) = (space(ctx).min, scale(ctx));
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

    let kmh = rover.speed() * 3.6;
    let crawl = rover.drive.mode == DriveMode::Crawl;
    // A rover at rest still trembles on its springs.
    let shown = if kmh.abs() < 0.05 { 0.0 } else { kmh };
    let speed = if crawl { format!("{shown:.1}") } else { format!("{:>2}", shown.round() as i32) };
    word(0.0, 40.0, 32.0, &speed, shown < 0.0);
    // Clear of three figures, so it never moves.
    word(66.0, 36.0, 15.0, "km/h", false);
    if let Some(cruise) = &play.cruise {
        let x = word(126.0,36.0, 15.0, "HOLD", false);
        word(x + 8.0, 36.0, 15.0, &cruise.display(), false);
    }

    let limited = rover.drive.limited();
    let mode = match rover.drive.mode {
        _ if limited => "LIMIT",
        DriveMode::Crawl => "CRAWL",
        DriveMode::Normal => "DRIVE",
        DriveMode::Boost => "BOOST",
    };
    let (kpa, target) = (rover.tyres.pressure(), rover.tyres.target());
    let air = if (kpa - target).abs() < 0.5 { format!("{kpa:.0}kPa") } else { format!("{kpa:.0}>{target:.0}kPa") };
    let mut drive = vec![(mode.to_owned(), limited), (air, kpa + 0.5 < target), (footing(rover), slipping)];
    if play.game.lights_asked() {
        drive.push(("LAMPS".into(), !rover.lamps(play.game.light()).0));
    }
    row(62.0, &drive);

    let celsius = rover.drive.temperature();
    let mut state = vec![
        (format!("{:.0}%", rover.charge() * 100.0), rover.charge() < 0.2),
        (format!("{:.1}V", rover.volts), play.supply.sagging()),
        // Amber when the pack cannot give the motors all they ask for.
        (format!("{:.0}W", rover.power_w), rover.power_w > rover.budget()),
        (format!("{celsius:.0}\u{b0}C"), celsius >= Drive::TRIP - 10.0),
        (tango_core::ferry::hhmm(play.game.minute_of_day()), false),
    ];
    // The screen is on the nose and the driver behind it.
    let sign = match play.game.face.sign {
        Sign::Eyes => None,
        Sign::Hello => Some("HELLO"),
        Sign::Thanks => Some("THANKS"),
        Sign::Ask => Some("WHOSE?"),
        Sign::Low => Some("LOW"),
    };
    if let Some(sign) = sign {
        state.push((format!("SIGN {sign}"), false));
    }
    row(82.0, &state);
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
