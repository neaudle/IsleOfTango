// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a playtester is told about the game besides the picture.
//!
//! The rover's own readings sit at the top of the report. Everything else is
//! a named section with a function of its own: a new feature adds a function
//! and one line to `SECTIONS`.
//!
//! Whatever is close to the rover is told in full. Further off than `CLOSE`,
//! people out of doors get a short line, and people indoors and things lying
//! about are left out, so that the report stays readable however many people
//! come to live here.

use crate::{CamMode, Play};
use serde_json::{Value, json};
use tango_core::glam::Vec3Swizzles;

/// How far off somebody or something is still worth every detail, m.
const CLOSE: f32 = 60.0;

type Section = fn(&Play) -> Value;

const SECTIONS: &[(&str, Section)] = &[
    ("arm", arm),
    ("cargo", cargo),
    ("trailer", trailer),
    ("drays", drays),
    ("face", face),
    ("otters", otters),
    ("leaps", leaps),
    ("people", people),
    ("cold", cold),
    ("fences", fences),
    ("gleaning", gleaning),
    ("peats", peats),
    ("supper", supper),
    ("gifts", gifts),
    ("berries", berries),
    ("sky", sky),
    ("cinema", cinema),
    ("map", map),
    ("look", look),
];

/// What the glass says about whatever is being looked at.
fn look(play: &Play) -> Value {
    let Some(on) = play.look.on else { return Value::Null };
    let card = crate::look::words::card(&play.game, on);
    let lines: Vec<_> = card.lines.iter().map(|l| format!("{} ({})", l.text, l.when)).collect();
    json!({ "on": format!("{on:?}"), "title": card.title, "under": card.under, "now": card.now, "lines": lines, "foot": card.foot })
}

fn map(play: &Play) -> Value {
    let (atlas, chart, world) = (&play.game.atlas, &play.chart, &play.game.world);
    json!({
        "open": chart.open, "in_the_corner": chart.folded,
        "names": world.places.iter().map(|p| p.name).filter(|n| atlas.knows(n)).collect::<Vec<_>>(),
        "stops": atlas.stops.iter().map(|s| s.to_array()).collect::<Vec<_>>(),
    })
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
        "lamps_burning": play.game.lamplight.len(),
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
        "strain": game.arm.strain,
        "chompy": json!({
            "task": format!("{:?}", game.arm.chompy.task), "bend_m": game.arm.bow, "balked": game.arm.chompy.balked,
            "means": play.chomp.item.map(|(i, balk)| json!([game.items[i].kind.name(), balk.map(|b| format!("{b:?}"))])),
            "would_put": play.chomp.spot.map(|s| s.to_array()),
            "hold": game.arm.plant.map(|p| json!({"at": p.at.to_array(), "firm": p.firm})),
        }),
    })
}

fn cargo(play: &Play) -> Value {
    let (game, r) = (&play.game, &play.game.rover);
    let nailed = game.fences.nailed(game.items.len());
    game.items
        .iter()
        .enumerate()
        // What is bolted on is under "parts", and what is up in a fence is under "fences".
        .filter(|&(i, it)| !it.fitted && !nailed[i] && it.pos.distance(r.pos) < CLOSE)
        .map(|(i, it)| {
            json!({
                "kind": it.kind.name(), "kg": it.mass, "position": [it.pos.x, it.pos.y, it.pos.z], "aboard": game.aboard(i),
                "reach": game.arm.solve(r, it.pos).map(|s| s.2),
            })
        })
        .collect()
}

fn trailer(play: &Play) -> Value {
    let game = &play.game;
    let Some(t) = &game.trailer else { return Value::Null };
    json!({
        "position": t.body.pos.to_array(), "heading_deg": t.body.heading().to_degrees().rem_euclid(360.0),
        "hitched": t.hitched, "over": t.body.tipped(), "at_rest": t.body.at_rest(),
        // From the ball on the rover to the cup it goes in, and how far the bar is out.
        "gap_m": t.cup().distance(tango_core::trailer::ball(&game.rover)), "bar_m": t.bar,
        "folded_deg": t.folded(&game.rover).0.to_degrees(),
        "speed_kmh": t.body.vel.length() * 3.6, "wheels_down": t.body.grounded_wheels(),
        "on_it": (0..game.items.len()).filter(|&i| game.on_trailer(i)).map(|i| game.items[i].kind.name()).collect::<Vec<_>>(),
    })
}

/// Where each dray is, who is on it and how the drive is going.
fn drays(play: &Play) -> Value {
    let game = &play.game;
    let one = |(k, d): (usize, &tango_core::dray::Dray)| {
        let on = game.people.iter().filter(|p| p.berth().is_some_and(|b| b.dray == k));
        json!({
            "position": d.body.pos.to_array(), "heading_deg": d.body.heading().to_degrees().rem_euclid(360.0),
            "speed_kmh": d.body.vel.length() * 3.6, "over": d.body.tipped(), "kg": d.body.spec.mass,
            "metres_away": d.body.pos.distance(game.rover.pos).round(),
            "on_it": on.map(|p| json!({"name": p.name, "drives": p.berth().is_some_and(|b| b.drives()), "doing": format!("{:?}", p.doing), "strain": p.berth().map(|b| b.strain())})).collect::<Vec<_>>(),
            "trip": d.trip.as_ref().map(|t| {
                let (_, _, aside, behind, held, turning, hail) = t.how();
                json!({
                    "to": t.to.to_array(), "road_ends": t.ends().to_array(), "metres_of_road": t.long().round(),
                    // To the right of the middle, and seconds stood behind something or getting nowhere.
                    "aside_m": aside, "behind_s": behind, "held_s": held, "turning_round": turning,
                    "stopping_for": hail.map(|who| game.people[who].name),
                })
            }),
        })
    };
    game.drays.iter().enumerate().map(one).collect()
}

/// Who has no firewood left, and whose house each of them is in if it is not their own.
fn cold(play: &Play) -> Value {
    let game = &play.game;
    let of = |house: usize| game.people.iter().filter(move |p| p.house == Some(house)).map(|p| p.name).collect::<Vec<_>>();
    let out = game.people.iter().filter(|p| p.house.is_some_and(|h| game.woodpiles.cold(h)));
    out.map(|p| json!({"name": p.name, "with": p.guest.map(of)})).collect()
}

/// Who is out on the moss, and how wet everything is that has been cut.
fn peats(play: &Play) -> Value {
    use tango_core::cargo::ItemKind;
    let game = &play.game;
    let out: Vec<Value> = game.peats.out.iter().map(|o| json!({"name": game.people[o.who].name, "seconds_cutting": o.cut, "putting_out": o.load.map(|i| &game.items[i].tag)})).collect();
    let loads: Vec<Value> = game.items.iter().filter(|it| it.kind == ItemKind::Peat && !tango_core::peat::uncut(it)).map(|it| json!({"tag": it.tag, "at": [it.pos.x, it.pos.z], "wet": tango_core::peat::wet(it), "burns": tango_core::peat::burns(it)})).collect();
    json!({"out": out, "loads": loads})
}

/// Who is down on the shore looking for wood, and what they are going by.
fn gleaning(play: &Play) -> Value {
    let game = &play.game;
    let one = |s: &tango_core::gleaning::Search| {
        let p = &game.people[s.who];
        json!({"name": p.name, "yard": s.yard, "knows_of_some": s.beach.is_none(), "bound_for": p.drawn.map(|d| [d.at.x, d.at.y]), "looking": p.act() == Some(tango_core::people::Act::Look)})
    };
    game.gleaning.out.iter().map(one).collect()
}

/// Who has nothing in to eat, and how everybody with a rod is getting on.
fn supper(play: &Play) -> Value {
    let game = &play.game;
    let rods = game.people.iter().filter_map(|p| Some((p, p.rod?)));
    json!({
        "biting": tango_core::fishing::biting(game.clock),
        "bare": game.people.iter().filter(|p| p.house.is_some_and(|h| game.supper.bare(h))).map(|p| p.name).collect::<Vec<_>>(),
        "rods": rods.map(|(p, r)| json!({
            "name": p.name, "at": [p.pos.x, p.pos.z], "door": [p.door.x, p.door.y], "stage": format!("{:?}", r.stage), "seconds": r.t,
            "float": r.end.to_array(), "bend": r.bend, "kg": r.kg,
        })).collect::<Vec<_>>(),
    })
}

/// Which boards are off, and whose fence each is.
fn fences(play: &Play) -> Value {
    let game = &play.game;
    let off = game.fences.bays.iter().zip(&game.fences.rails).filter(|(_, r)| r.board.is_none());
    let of = |house: usize| game.people.iter().filter(move |p| p.house == Some(house)).map(|p| p.name).collect::<Vec<_>>();
    json!({ "boards": game.fences.rails.len(), "off": off.map(|(b, _)| json!({"at": b.put.at.to_array(), "of": of(b.house)})).collect::<Vec<_>>() })
}

fn people(play: &Play) -> Value {
    let r = &play.game.rover;
    let name = |i: usize| play.game.people.get(i).map(|p| p.name);
    let news = |n: &tango_core::people::news::News| json!({"who": name(n.who), "did": format!("{:?}", n.deed), "hours_ago": (play.game.clock - n.when) / 3600.0});
    play.game
        .people
        .iter()
        .filter(|p| p.outdoors() || p.pos.distance(r.pos) < CLOSE)
        .map(|p| {
            let away = p.pos.distance(r.pos);
            if away > CLOSE || !p.outdoors() {
                return json!({"name": p.name, "doing": format!("{:?}", p.doing), "metres_away": away.round()});
            }
            json!({
                "name": p.name, "position": [p.pos.x, p.pos.y, p.pos.z], "doing": format!("{:?}", p.doing),
                "carrying": p.carrying.is_some(), "metres_away": away,
                // Getting a lift: where to, how far that is, and how near they are to coming off.
                "lift": p.lift().map(|l| json!({"to": [l.to.x, l.to.y], "metres_left": l.to.distance(p.at()).round(), "pointing": l.pointing(), "strain": l.strain()})),
                "sheltering": p.sheltering,
                "waving": p.wave > 0.0, "nodding": p.nod > 0.0, "wary": p.wary(),
                // Who they are with and what is being told, and everything they have heard of.
                "talk": p.talk.map(|t| json!({"with": name(t.with), "tale": t.tale.as_ref().map(news), "telling": t.mine})),
                "knows": p.news.iter().map(news).collect::<Vec<_>>(), "shrugging": p.shrug > 0.0,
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
        "metres_away": o.cove.middle.distance(bevy::math::Vec2::new(r.pos.x, r.pos.z)),
        "all": o.all.iter().map(|a| json!({"position": [a.pos.x, a.pos.y], "doing": format!("{:?}", a.doing)})).collect::<Vec<_>>(),
    })))
}

/// How far it last flew and who saw, the stakes there are, and who is out about it.
fn leaps(play: &Play) -> Value {
    use tango_core::people::Act;
    let (game, leaps) = (&play.game, &play.game.leaps);
    let watching = game.people.iter().filter(|p| p.drawn.is_some_and(|s| s.act == Act::Watch));
    json!({
        "last": leaps.last.map(|l| json!({"from": l.from.to_array(), "to": l.to.to_array(), "metres": l.long, "seconds": l.air, "flop": l.flop, "seen_by": l.seen})),
        "stakes": leaps.stakes.iter().map(|s| json!({"at": s.at.to_array(), "metres": s.long})).collect::<Vec<_>>(),
        "measuring": leaps.pacing.map(|p| game.people[p.who].name),
        "watching": watching.map(|p| p.name).collect::<Vec<_>>(),
    })
}

fn sky(play: &Play) -> Value {
    let game = &play.game;
    json!({
        "cover": game.sky.cover, "rain": game.sky.rain, "fog": game.sky.fog, "wet": game.sky.wet,
        "wind_ms": game.sky.wind.length(), "visibility_m": game.sky.visibility(), "word": game.sky.word(),
        "forced": game.weather.forced.is_some(),
    })
}

/// Who is out for salmonberries and how far they have got, and what is in every basket that is not at home.
fn berries(play: &Play) -> Value {
    let game = &play.game;
    let near = game.berries.thickets.iter().enumerate().min_by(|a, b| a.1.at.distance(game.rover.pos.xz()).total_cmp(&b.1.at.distance(game.rover.pos.xz())));
    json!({
        "nearest": near.map(|(k, t)| json!({"at": [t.at.x, t.at.y], "ripe": game.berries.ripe[k], "holds": t.holds()})),
        "trips": game.berries.trips.iter().map(|t| json!({"who": game.people[t.who].name, "with": t.with.map(|w| &game.people[w].name), "leg": format!("{:?}", t.leg), "thicket": game.berries.thickets[t.thicket].at.to_array(), "basket": t.basket})).collect::<Vec<_>>(),
        "baskets": game.berries.baskets.iter().filter(|b| game.items[b.item].pos != tango_core::berries::STOWED).map(|b| {
            let it = &game.items[b.item];
            json!({"item": b.item, "of": game.house_name(b.house), "kg": tango_core::berries::inside(it), "at": it.pos.to_array(), "carried": it.carried, "aboard": game.aboard(b.item)})
        }).collect::<Vec<_>>(),
        "spilt": game.berries.spilt.iter().map(|s| s.kg).sum::<f32>(),
    })
}

fn gifts(play: &Play) -> Value {
    let game = &play.game;
    let sent = game.gifts.all.iter().map(|g| {
        let it = &game.items[g.item];
        json!({
            "kind": it.kind.name(), "kg": it.mass, "from": game.house_name(g.from), "to": game.house_name(g.to), "by": game.people[g.who].name,
            "leg": format!("{:?}", g.leg), "doing": format!("{:?}", game.people[g.who].doing), "at": it.pos.to_array(), "aboard": game.aboard(g.item),
        })
    });
    json!({
        "sent": sent.collect::<Vec<_>>(),
        "owed": game.gifts.owed.iter().map(|d| json!([game.house_name(d.by), game.house_name(d.to)])).collect::<Vec<_>>(),
    })
}

fn cinema(play: &Play) -> Value {
    json!((play.cam == CamMode::Cinema).then(|| play.cinema.as_ref()).flatten().map(|cinema| json!({
        "subject": format!("{:?}", cinema.subject), "chosen_by_viewer": cinema.pinned, "framing": cinema.framing().map(|f| format!("{f:?}")),
        "scene": cinema.now.as_ref().map(|s| format!("{:?}", s.scene)), "seconds_with": cinema.with_for,
        "on_offer": tango_core::cinema::stories(&play.game).iter().take(6).map(|s| json!({"subject": format!("{:?}", s.subject), "pull": s.pull})).collect::<Vec<_>>(),
    })))
}

pub fn clock_text(play: &Play) -> String {
    let minute = play.game.clock as u64 / 60;
    format!("DAY {} {:02}:{:02}", minute / 1440, minute / 60 % 24, minute % 60)
}
