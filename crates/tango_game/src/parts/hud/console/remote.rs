// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Camera bearing around a nose-up axle diagram. Read the rendered view so
//! panning, chase lag and the automatic turn towards a trailer all register.
use super::*;
use bevy::prelude::Vec3;
use tango_core::rover::DriveMode;

fn bearing(view: Vec3, heading: f32) -> Option<f32> {
    (view.x.hypot(view.z) > 0.01).then(|| (view.x.atan2(-view.z) - heading).to_degrees())
}


pub(super) fn draw(b: &Board, play: &Play, view: Vec3) {
    let rover = &play.game.rover;
    let phosphor = Color32::from_rgb(183, 255, 186);
    let dim = Color32::from_rgb(91, 149, 115);
    let shade = Color32::from_rgba_unmultiplied(4, 22, 20, 222);
    let c = (52., 52.);
    b.p.rect_filled(b.rect(52., 7., 296., 97.), 4., shade);
    b.dot(c, 52., shade);
    b.arc(c, 40., 0., 360., 1., dim);
    for angle in (0..360).step_by(45) {
        b.line(spoke(c, 38., angle as f32), spoke(c, 43., angle as f32), 1.5, dim);
    }
    if let Some(a) = bearing(view, rover.heading()) {
        b.arc(c, 45., a - 19., a + 19., 8., phosphor.gamma_multiply(0.18));
        b.arc(c, 45., a - 19., a + 19., 2., phosphor);
        b.fill(&[spoke(c, 39., a - 9.), spoke(c, 39., a + 9.), spoke(c, 51., a)], phosphor);
    }
    play.traction.draw(b, c, rover);

    let speed = rover.speed() * 3.6;
    let reading = if speed.abs() < 0.05 { "0.0".into() } else { format!("{speed:.1}") };
    b.word((182., 31.), Align2::RIGHT_CENTER, &reading, 27., if speed < -0.05 { AMBER } else { phosphor });
    b.word((189., 34.), Align2::LEFT_CENTER, "km/h", 13., phosphor);
    let mode = match rover.drive.mode {
        DriveMode::Crawl => "CRAWL",
        DriveMode::Normal => "DRIVE",
        DriveMode::Boost => "BOOST",
    };
    let limited = rover.drive.limited();
    b.word((261., 32.), Align2::CENTER_CENTER, if limited { "LIMIT" } else { mode }, 15., if limited { AMBER } else { phosphor });
    let tyres = rover.tyres;
    let status = if tyres.pressure() != tyres.target() {
        format!("{:.0}→{:.0} kPa", tyres.pressure(), tyres.target())
    } else if let Some(hold) = &play.cruise {
        format!("HOLD {}", hold.display())
    } else if play.held.handbrake {
        "BRAKE".into()
    } else {
        traction::footing(rover)
    };
    b.word((197., 56.), Align2::CENTER_CENTER, &status, if status.len() > 15 { 12. } else { 14. }, phosphor);
    if tyres.soft || tyres.pressure() != tyres.target() {
        icon::tyre(b, (116., 55.), 7., 0.55 + 0.45 * tyres.pressure() / 90., phosphor);
    }
    let lit = rover.lamps(play.game.light()).0;
    if lit || play.game.lights_asked() {
        icon::lamp(b, (277., 55.), 8., lit, if lit { phosphor } else { AMBER });
    }
    b.line((106., 68.), (288., 68.), 1., dim);
    let charge = rover.charge();
    let temp = rover.drive.temperature();
    let battery = if charge < 0.2 || play.switches.sagging() { AMBER } else { phosphor };
    let heat = if limited || temp >= 65. { AMBER } else { phosphor };
    icon::battery(b, (116., 82.), 8., battery);
    b.word((205., 82.), Align2::RIGHT_CENTER, &format!("{:.1}V", rover.volts), 14., battery);
    icon::heat(b, (220., 82.), 8., heat);
    for (x, cells, level, ink) in [(130., 5, charge, battery), (233., 9, temp / Drive::TRIP, heat)] {
        for i in 0..cells {
            let left = x + i as f32 * 6.;
            let on = i < (cells as f32 * level).ceil() as i32;
            b.p.rect_filled(b.rect(left, 77., left + 4.5, 87.), 0., if on { ink } else { dim.gamma_multiply(0.45) });
        }
    }
}

#[test]
fn camera_marker_follows_pan_across_north_and_vanishes_overhead() {
    let marker = |view, nose: f32| spoke((0., 0.), 1., bearing(view, nose.to_radians()).unwrap());
    assert!(marker(Vec3::X, 0.).0 > 0.99);
    assert!(marker(Vec3::NEG_Z, 90.).0 < -0.99);
    assert!(marker(Vec3::Z, -179.).1 < -0.99);
    assert_eq!(bearing(Vec3::NEG_Y, 0.), None);
}
