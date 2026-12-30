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
use tango_core::game::Game;

/// How far off somebody or something is still worth every detail, m.
const CLOSE: f32 = 60.0;

type Section = fn(&Play) -> Value;

const SECTIONS: &[(&str, Section)] = &[
    ("arm", arm),
    ("cargo", cargo),
    ("drift", drift),
    ("drops", drops),
    ("errands", errands),
    ("face", face),
    ("ferry", ferry),
    ("flock", flock),
    ("otters", otters),
    ("holes", holes),
    ("logged", logged),
    ("look", look),
    ("wait", wait),
    ("pad", pad),
    ("map", map),
    ("people", people),
    ("runs", runs),
    ("signposted", signposted),
    ("sky", sky),
    ("stores", stores),
    ("truck", truck),
    ("cinema", cinema),
    ("wagon", wagon),
    ("wear", wear),
];

/// The wait that is on, and how long the last one took to go by.
fn wait(play: &Play) -> Value {
    json!({
        "going": play.wait.going.map(|g| json!({"until": g.until.map(crate::waiting::hhmm)})),
        "usual": crate::waiting::hhmm(crate::waiting::usual(play)),
        "last": play.wait.last.map(|(real, island)| json!({"real_s": real, "island_min": island / 60.0})),
        "moments": crate::waiting::moments(play).into_iter().map(|(at, what)| json!([crate::waiting::hhmm(at), what])).collect::<Vec<_>>(),
    })
}

/// The controller, and what the hands are on.
fn pad(play: &Play) -> Value {
    json!({
        "in_hand": play.pad.active,
        "chart": play.pad.chart.map(|p| p.to_array()),
        "manual_arm": play.mouse_arm,
    })
}

/// Where the map is open and how many of its sheets are still being drawn.
fn map(play: &Play) -> Value {
    json!({"centre": play.chart.centre.to_array(), "across_m": play.chart.across, "owed": play.chart.owed, "flag": play.way.as_ref().map(|w| json!({"at": w.flag.to_array(), "left_m": w.left(), "ferry": w.ferry}))})
}

/// The stores book.
fn stores(play: &Play) -> Value {
    let game = &play.game;
    let fitted: Vec<_> = tango_core::kit::PARTS.iter().filter(|p| game.parts.has(p)).map(|p| p.key).collect();
    json!({"credit": game.stores.credit, "fitted": fitted, "in_bay": game.in_bay(), "kg": game.rover.spec.mass})
}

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
        "{did} {}. Rover at {:.1},{:.1} ({:.0} m up) heading {:.0} deg, {:.1} km/h on {under}, {} wheels down{}{}, battery {:.0}%. {} logged.",
        crate::hud::clock_text(play),
        r.pos.x,
        r.pos.z,
        r.pos.y,
        r.heading().to_degrees().rem_euclid(360.0),
        r.vel.length() * 3.6,
        r.grounded_wheels(),
        if r.tipped() { ", OVER" } else { "" },
        if r.flooded { ", FLOODED" } else { "" },
        r.charge() * 100.0,
        play.game.found_count(),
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
        "bent": r.wheels.iter().map(|w| w.bent).collect::<Vec<_>>(),
        "sliding_wheels": r.wheels.iter().filter(|w| w.slip > 0.35).count(),
        "upright": !r.tipped(),
        "flooded": r.flooded,
        "drive_damp": r.damp,
        // Seconds spent spinning its wheels and getting nowhere.
        "bogged": play.game.bogged,
        "battery": r.charge(),
        "power_w": r.power_w, "budget_w": r.budget(), "volts": r.volts, "rail": r.rail,
        "counted_kmh": r.counted_kmh(),
        "odometer_m": r.odometer,
        "drive": r.drive,
        "charging": play.game.charging,
        "jetty_powered": play.game.jetty_powered(),
        "held": {"throttle": play.held.throttle, "steer": play.held.steer, "handbrake": play.held.handbrake},
        "driver": play.driver.is_some(),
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
            "would_put": play.chomp.spot.map(|s| s.point.to_array()),
        })),
    })
}

fn wagon(play: &Play) -> Value {
    let game = &play.game;
    let Some(gear) = game.hitch.gear.iter().min_by(|a, b| {
        let away = |i: usize| game.items[i].pos.distance(game.rover.pos);
        away(a.item).total_cmp(&away(b.item))
    }) else { return Value::Null };
    let it = &game.items[gear.item];
    let to = game.rover.rot.inverse() * (it.pos - game.rover.pos);
    json!({
        "hitched": game.towing() == Some(gear.item),
        "pull_n": game.hitch.pull,
        "towed_kg": game.towed_kg(),
        "position": it.pos.to_array(),
        "right_ahead_m": [to.x, -to.z],
        "bend_deg": (it.rot * bevy::math::Vec3::NEG_Z).angle_between(game.rover.forward()).to_degrees(),
        "level": (it.rot * bevy::math::Vec3::Y).y,
        "ring_to_hook_m": tango_core::wagon::ring(it).distance(tango_core::wagon::hook(&game.rover)),
        "springs_m": gear.give,
        "load": game.wagon_load(gear.item).iter().map(|&i| game.items[i].kind.name()).collect::<Vec<_>>(),
    })
}

fn cargo(play: &Play) -> Value {
    let (game, r) = (&play.game, &play.game.rover);
    game.items
        .iter()
        .enumerate()
        // The hill's stones are only worth a line while the rover is among them.
        .filter(|(_, it)| !it.tag.starts_with("scree-") || it.pos.distance(r.pos) < 60.0)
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
        .enumerate()
        .map(|(i, p)| {
            let away = p.pos.distance(r.pos);
            if away > CLOSE {
                return json!({"name": p.name, "doing": format!("{:?}", p.doing), "metres_away": away.round()});
            }
            json!({
                "says": play.game.words(i),
                "name": p.name, "position": [p.pos.x, p.pos.y, p.pos.z], "doing": format!("{:?}", p.doing), "met": p.met,
                "cross": p.cross,
                "carrying": p.carrying.is_some(), "metres_away": away,
                "sheltering": p.sheltering,
                "waving": p.wave > 0.0, "nodding": p.nod > 0.0, "shrugging": p.shrug > 0.0, "pointing_at": p.pointing_at().map(|at| [at.x, at.z]),
            })
        })
        .collect()
}

fn face(play: &Play) -> Value {
    let game = &play.game;
    json!({
        "about": game.in_question().map(|i| game.items[i].kind.name()),
        // What its body last said (Nod, Wiggle or Flash) and how many seconds ago.
        "gesture": game.body.last().map(|(g, ago)| json!({"made": format!("{g:?}"), "seconds_ago": ago})),
    })
}

fn errands(play: &Play) -> Value {
    let game = &play.game;
    game.errands
        .iter()
        .map(|e| json!({"for": game.people[e.who].name, "what": e.what, "found": e.find, "known": e.known, "stage": format!("{:?}", e.stage), "progress": e.progress}))
        .collect()
}

fn truck(play: &Play) -> Value {
    let game = &play.game;
    json!(game.truck.as_ref().map(|t| json!({
        "line": tango_core::truck::line(game), "position": t.pos.to_array(), "speed_kmh": t.speed * 3.6, "aside": t.aside,
        "wants": t.wants(), "pause": t.pause.map(|p| format!("{p:?}")), "due_min": t.due(game.clock), "met": t.met,
        "rope": t.rope.map(|r| json!({"nose": r.nose, "newtons": r.tension})),
        "seats": t.seats.iter().map(|s| s.map(|i| game.people[i].name)).collect::<Vec<_>>(), "metres_away": t.pos.distance(game.rover.pos),
    })))
}

fn runs(play: &Play) -> Value {
    let game = &play.game;
    game.runs
        .all
        .iter()
        .map(|r| {
            json!({
                "load": r.route.load, "from": game.people[r.route.from].name, "to": game.people[r.route.to].name,
                "card_up": r.packed, "aboard": game.aboard(r.item), "left": r.store, "brought": r.trips,
                "position": game.items[r.item].pos.to_array(),
            })
        })
        .collect()
}

fn drops(play: &Play) -> Value {
    let game = &play.game;
    game.drops()
        .iter()
        .map(|d| json!({"load": d.what, "for": game.people[d.who].name, "mat": d.at.to_array(), "want": format!("{:?}", game.want(d))}))
        .collect()
}

fn flock(play: &Play) -> Value {
    let r = &play.game.rover;
    json!(play.game.flock.as_ref().map(|f| json!({
        "met": f.met, "followed": f.followed, "penned": f.penned(), "astray": f.astray(),
        "centre": f.centre().to_array(), "metres_away": f.centre().distance(r.pos),
        "sheep": f.sheep.iter().filter(|s| s.astray || s.pos.distance(r.pos) < CLOSE).map(|s| json!({
            "position": [s.pos.x, s.pos.z], "doing": format!("{:?}", s.doing), "dark": s.bold, "lamb": s.mother.is_some(),
            "astray": s.astray, "metres_away": s.pos.distance(r.pos),
        })).collect::<Vec<_>>(),
    })))
}

fn drift(play: &Play) -> Value {
    let (game, r) = (&play.game, &play.game.rover);
    let pieces = tango_core::drift::PIECES.iter().zip(&game.drift.bits).filter_map(|(p, b)| {
        let it = &game.items[tango_core::island::tagged(&game.items, p.tag)?];
        Some(json!({"tag": p.tag, "is": format!("{:?}", b.fate), "position": [it.pos.x, it.pos.y, it.pos.z], "metres_away": it.pos.distance(r.pos)}))
    });
    json!({"whole": game.drift.whole, "pieces": pieces.collect::<Vec<_>>()})
}

fn otters(play: &Play) -> Value {
    let r = &play.game.rover;
    json!(play.game.otters.as_ref().map(|o| json!({
        "met": o.met, "came": o.came, "metres_away": o.cove.middle.distance(bevy::math::Vec2::new(r.pos.x, r.pos.z)),
        "all": o.all.iter().map(|a| json!({"position": [a.pos.x, a.pos.y], "doing": format!("{:?}", a.doing), "bold": a.bold})).collect::<Vec<_>>(),
    })))
}

fn sky(play: &Play) -> Value {
    let (game, r) = (&play.game, &play.game.rover);
    json!({
        "cover": game.sky.cover, "rain": game.sky.rain, "fog": game.sky.fog, "wet": game.sky.wet,
        "wind_ms": game.sky.wind.length(), "visibility_m": game.sky.visibility(), "word": game.sky.word(),
        "forced": game.weather.forced.is_some(), "lens_beads": r.glass.spots.iter().filter(|s| s.rain).count(),
    })
}

fn ferry(play: &Play) -> Value {
    let game = &play.game;
    json!({
        "across": game.ferry.across, "berth": game.ferry.berth.map(|east| if east { "east" } else { "west" }),
        "eastbound": game.ferry.eastbound, "ramps": game.ferry.ramps, "leaves_in_min": game.ferry.leaves_in,
        "next_sailing": tango_core::ferry::hhmm(game.ferry.next.1), "warning": game.ferry.warning(), "rover_aboard": game.on_ferry(),
        "position": game.world.deck.as_ref().map(|d| d.centre().to_array()),
    })
}

fn cinema(play: &Play) -> Value {
    json!((play.cam == CamMode::Cinema).then(|| play.cinema.as_ref()).flatten().map(|cinema| json!({
        "subject": format!("{:?}", cinema.subject), "chosen_by_viewer": cinema.pinned, "framing": cinema.framing().map(|f| format!("{f:?}")),
        "scene": cinema.now.as_ref().map(|s| format!("{:?}", s.scene)), "seconds_with": cinema.with_for,
        "on_offer": tango_core::cinema::stories(&play.game).iter().take(6).map(|s| json!({"subject": format!("{:?}", s.subject), "pull": s.pull})).collect::<Vec<_>>(),
    })))
}

fn look(play: &Play) -> Value {
    json!(play.look.map(|s| {
        let card = tango_core::inspect::card(&play.game, s);
        json!({"subject": format!("{s:?}"), "title": card.title, "kind": card.kind, "now": card.now, "about": card.about, "past": card.past, "earlier": card.earlier})
    }))
}

fn signposted(play: &Play) -> Value {
    let game = &play.game;
    game.heard.iter().enumerate().filter(|(i, h)| **h && game.found[*i].is_none()).map(|(i, _)| game.world.places[i].name).collect()
}

fn logged(play: &Play) -> Value {
    let game = &play.game;
    game.found.iter().enumerate().filter(|(_, t)| t.is_some()).map(|(i, _)| game.world.places[i].name).collect()
}

/// What the rover's body shows: dirt, scrapes and keepsakes.
fn wear(play: &Play) -> Value {
    let game: &Game = &play.game;
    let wear = &game.wear;
    json!({
        "mud": wear.mud,
        "scuffs": wear.scuffs.iter().map(|s| json!({"on": tango_core::wear::Wear::side(&game.rover.spec, s), "kmh": s.kmh})).collect::<Vec<_>>(),
        "keepsakes": wear.gifts.iter().map(|g| json!({"from": game.people[g.what.who()].name, "what": g.what.name()})).collect::<Vec<_>>(),
    })
}

fn holes(play: &Play) -> Value {
    let game = &play.game;
    game.holes
        .iter()
        .map(|h| {
            json!({
                "in": tango_core::walls::name(game, h.ob), "kmh": h.kmh,
                "keeper": h.keeper.map(|k| game.people[k].name), "seen_by": h.seen_by.map(|k| game.people[k].name),
                "known": h.known.is_some(), "looked": h.looked.is_some(), "sore": h.sore(), "brought": h.brought,
                "state": match h.fix { tango_core::walls::Fix::Open => "open", tango_core::walls::Fix::Boards { .. } => "boards", tango_core::walls::Fix::Mended { .. } => "mended" },
                "progress": h.progress, "at": h.foot(&game.world).to_array(),
            })
        })
        .collect()
}
