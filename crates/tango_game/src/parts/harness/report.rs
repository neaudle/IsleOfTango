// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a playtester is told about the game besides the picture.
//!
//! The rover's own readings sit at the top of the report. Everything else is
//! a named section with a function of its own: a new feature adds a function
//! and one line to `SECTIONS`.
//!
//! Whatever is close to the rover is told in full. Everybody and everything
//! further off than `CLOSE` gets a short line saying what and where, so that
//! the report stays readable however many people come to live here.

use crate::{CamMode, Play};
use serde_json::{Value, json};

/// How far off somebody or something is still worth every detail, m.
const CLOSE: f32 = 60.0;

type Section = fn(&Play) -> Value;

const SECTIONS: &[(&str, Section)] = &[
    ("arm", arm),
    ("cargo", cargo),
    ("face", face),
    ("otters", otters),
    ("people", people),
    ("sky", sky),
    ("cinema", cinema),
    ("map", map),
];

pub fn state(play: &Play) -> Value {
    let mut state = rover(play);
    for (name, section) in SECTIONS {
        state[*name] = section(play);
    }
    tidy(&mut state);
    state
}

/// Thousandths are as fine as anybody reads.
fn tidy(value: &mut Value) {
    match value {
        Value::Number(n) if n.is_f64() => {
            if let Some(v) = n.as_f64() {
                *value = json!((v * 1000.0).round() / 1000.0);
            }
        }
        Value::Array(all) => all.iter_mut().for_each(tidy),
        Value::Object(all) => all.values_mut().for_each(tidy),
        _ => {}
    }
}

pub fn summary(play: &Play, did: &str) -> String {
    let r = &play.game.rover;
    let under = r.wheels.iter().find(|w| w.grounded).map(|w| w.surface.name()).unwrap_or("AIR");
    format!(
        "{did} {}. Rover at {:.1},{:.1} ({:.0} m up) heading {:.0} deg, {:.1} km/h on {under}, {} wheels down{}{}.",
        clock_text(play),
        r.pos.x,
        r.pos.z,
        r.pos.y,
        r.heading().to_degrees().rem_euclid(360.0),
        r.vel.length() * 3.6,
        r.grounded_wheels(),
        if r.tipped() { ", OVER" } else { "" },
        if r.swimming() { ", SWIMMING" } else { "" },
    )
}

/// The rover itself and who is at its controls.
fn rover(play: &Play) -> Value {
    let r = &play.game.rover;
    json!({
        "position": [r.pos.x, r.pos.y, r.pos.z],
        "heading_deg": r.heading().to_degrees().rem_euclid(360.0),
        "speed_kmh": r.vel.length() * 3.6,
        "surface": r.wheels.iter().find(|w| w.grounded).map(|w| w.surface.name()),
        "wheels_down": r.grounded_wheels(),
        "sliding_wheels": r.wheels.iter().filter(|w| w.slip > 0.35).count(),
        "upright": !r.tipped(),
        "swimming": r.swimming(),
        "throttle": r.throttle, "steer": r.steer, "braking": r.braking,
        "knock": r.knock, "headlamps": r.lamps(play.game.light()).0,
        // Seconds spent spinning its wheels and getting nowhere.
        "bogged": play.game.bogged,
        "odometer_m": r.odometer,
        "parts": tango_core::rover::parts::fitted(&play.game.items).map(|(_, kind)| kind.name()).collect::<Vec<_>>(),
    })
}

fn arm(play: &Play) -> Value {
    let (game, r) = (&play.game, &play.game.rover);
    json!({
        "wrist_deg": game.arm.wrist.to_degrees(), "swing_deg": game.arm.swing.to_degrees(), "lift_deg": game.arm.elev.to_degrees(), "boom_m": game.arm.len,
        "claw": game.arm.grip(r).to_array(), "closed": game.arm.closed,
        "holding": game.arm.held.and_then(|h| game.items.get(h.item)).map(|it| it.kind.name()),
        "strain": game.arm.strain, "pressing": game.arm.pressing,
        "bite": game.arm.bite.map(|b| json!({ "at": b.at, "holds_n": b.hold })),
        "chompy": play.chomping().then(|| json!({
            "task": format!("{:?}", game.arm.chompy.task), "bend_m": game.arm.bow, "balked": game.arm.chompy.balked,
            "means": play.chomp.item.map(|(i, balk)| json!([game.items[i].kind.name(), balk.map(|b| format!("{b:?}"))])),
            "would_put": play.chomp.spot.map(|s| s.to_array()),
        })),
    })
}

fn cargo(play: &Play) -> Value {
    let (game, r) = (&play.game, &play.game.rover);
    game.items
        .iter()
        .enumerate()
        // What is bolted on is under "parts".
        .filter(|(_, it)| !it.fitted)
        .map(|(i, it)| {
            if it.pos.distance(r.pos) > CLOSE {
                return json!({"kind": it.kind.name(), "position": it.pos.to_array()});
            }
            json!({
                "kind": it.kind.name(), "kg": it.mass, "position": [it.pos.x, it.pos.y, it.pos.z], "aboard": game.aboard(i),
                "reach": game.arm.solve(r, it.pos).map(|s| s.2),
            })
        })
        .collect()
}

fn people(play: &Play) -> Value {
    let r = &play.game.rover;
    play.game
        .people
        .iter()
        .map(|p| {
            let away = p.pos.distance(r.pos);
            if away > CLOSE {
                return json!({"name": p.name, "doing": format!("{:?}", p.doing), "metres_away": away.round()});
            }
            json!({
                "name": p.name, "position": [p.pos.x, p.pos.y, p.pos.z], "doing": format!("{:?}", p.doing),
                "carrying": p.carrying.is_some(), "metres_away": away,
                "sheltering": p.sheltering,
                "waving": p.wave > 0.0, "nodding": p.nod > 0.0, "shrugging": p.shrug > 0.0,
            })
        })
        .collect()
}

fn face(play: &Play) -> Value {
    let game = &play.game;
    json!({
        // What its body last said (Nod, Wiggle or Flash) and how many seconds ago.
        "gesture": game.body.last().map(|(g, ago)| json!({"made": format!("{g:?}"), "seconds_ago": ago})),
    })
}


fn otters(play: &Play) -> Value {
    let r = &play.game.rover;
    json!(play.game.otters.as_ref().map(|o| json!({
        "came": o.came, "metres_away": o.cove.middle.distance(bevy::math::Vec2::new(r.pos.x, r.pos.z)),
        "all": o.all.iter().map(|a| json!({"position": [a.pos.x, a.pos.y], "doing": format!("{:?}", a.doing), "bold": a.bold})).collect::<Vec<_>>(),
    })))
}

fn sky(play: &Play) -> Value {
    let game = &play.game;
    json!({
        "cover": game.sky.cover, "rain": game.sky.rain, "fog": game.sky.fog, "wet": game.sky.wet,
        "wind_ms": game.sky.wind.length(), "visibility_m": game.sky.visibility(), "word": game.sky.word(),
        "forced": game.weather.forced.is_some(),
    })
}

fn cinema(play: &Play) -> Value {
    json!((play.cam == CamMode::Cinema).then(|| play.cinema.as_ref()).flatten().map(|cinema| json!({
        "subject": format!("{:?}", cinema.subject), "chosen_by_viewer": cinema.pinned, "framing": cinema.framing().map(|f| format!("{f:?}")),
        "scene": cinema.now.as_ref().map(|s| format!("{:?}", s.scene)), "seconds_with": cinema.with_for,
        "on_offer": tango_core::cinema::stories(&play.game).iter().take(6).map(|s| json!({"subject": format!("{:?}", s.subject), "pull": s.pull})).collect::<Vec<_>>(),
    })))
}

fn map(play: &Play) -> Value {
    let (chart, way) = (&play.chart, &play.chart.way);
    let pose = chart.now();
    json!({
        "open": chart.open, "in_the_corner": chart.folded, "shows_rover": chart.finds_rover,
        "centre": pose.centre.to_array(), "span_m": pose.span,
        "flags": chart.stops.iter().map(|s| s.to_array()).collect::<Vec<_>>(),
        "journey": (!way.steps.is_empty()).then(|| json!({
            "metres": way.metres, "up": way.up, "down": way.down, "steepest": way.steepest, "off_road_m": way.rough, "water": way.water,
        })),
    })
}

pub fn clock_text(play: &Play) -> String {
    let minute = play.game.clock as u64 / 60;
    format!("DAY {} {:02}:{:02}", minute / 1440, minute / 60 % 24, minute % 60)
}
