// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a playtester is told about the game besides the picture.
//!
//! The rover's own readings sit at the top of the report. Everything else is
//! a named section listed with its reporting function in `SECTIONS`.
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
    ("face", face),
    ("otters", otters),
    ("flock", flock),
    ("leaps", leaps),
    ("people", people),
    ("supper", supper),
    ("paint", paint),
    ("berries", berries),
    ("swing", swing),
    ("fling", fling),
    ("sitting", sitting),
    ("makings", makings),
    ("asking", asking),
    ("talk", talk),
    ("boats", boats),
    ("sky", sky),
    ("cinema", cinema),
    ("map", map),
    ("look", look),
    ("workshop", workshop),
    ("outings", outings),
];

/// What is where on the picture, for `keys AT50x40`.
fn workshop(play: &Play) -> Value {
    play.workshop.as_ref().map_or(Value::Null, |w| w.report(&play.game))
}

/// Who is off to see what, and whose stones are where.
fn outings(play: &Play) -> Value {
    let game = &play.game;
    let name = |i: usize| game.people[i].name;
    let place = |at| game.view_at(at).map(|v| v.name);
    json!({
        "now": game.outings.now.map(|o| json!({"who": name(o.who), "to": place(o.to), "bench": o.to.to_array(), "stage": format!("{:?}", o.stage), "crouch": game.people[o.who].crouch})),
        "stones": game.outings.cairns.iter().map(|c| json!({"at": place(c.by), "of": c.stones.iter().map(|&i| name(i)).collect::<Vec<_>>()})).collect::<Vec<_>>(),
    })
}

/// Who is after the rover for something.
fn asking(play: &Play) -> Value {
    let game = &play.game;
    let one = |a: tango_core::asking::Ask| {
        let p = &game.people[a.who];
        let plea = p.plea.map(|plea| json!({"what": plea.what.name(), "goes": plea.goes.to_array(), "seen": plea.seen.map(|at| at.to_array()), "brought": plea.brought, "makes_of_it": plea.shown.map(|s| format!("{:?}", s.sense))}));
        json!({"who": p.name, "telling": a.telling, "showing": format!("{:?}", p.beat()), "plea": plea, "position": p.pos.to_array()})
    };
    game.asking.now.map_or(Value::Null, one)
}

/// What is being said to the rover, what is in the notebook and which hints there are.
fn talk(play: &Play) -> Value {
    let game = &play.game;
    json!({
        "now": game.talk.now.as_ref().map(|s| json!({"who": game.people[s.who].name, "says": s.text})),
        "notebook": game.notebook().iter().map(|(head, rest, done)| format!("{head}: {rest}{}", if *done { " (crossed off)" } else { "" })).collect::<Vec<_>>(),
        "hints": crate::hints::wanted(play, false).iter().map(|h| format!("{}: {}", h.key, h.does)).collect::<Vec<_>>(),
    })
}

/// What the glass says about whatever is being looked at.
fn look(play: &Play) -> Value {
    let Some(on) = play.look.on else { return Value::Null };
    let card = crate::look::inspection_card(play, on);
    let lines: Vec<_> = card.lines.iter().map(|l| format!("{} ({})", l.text, l.when)).collect();
    json!({ "on": format!("{on:?}"), "title": card.title, "under": card.under, "now": card.now, "lines": lines, "foot": card.foot, "action": card.action })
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
        "kolikko": play.game.wallet.balance(),
        "odometer_m": r.odometer,
        // How tight the spring of a wind-up motor is, 0..1.
        "wound": play.game.rover.tightness(),
        // The pulsejets: how hot, 0..1, how much of a fire, and whether they are out until they cool.
        "jets": json!({"heat": r.heat(), "fire": r.alight(), "choked": r.choked()}),
        // The spring legs: how tight the tightest is, 0..1, and whether one is shoving.
        "legs": json!({"tight": r.coiled(), "kicks": r.kicks()}),
        "parts": tango_core::rover::parts::fitted(&play.game.items).map(|(_, slot, kind)| if kind.has_a_choice() { format!("{} {}", kind.name(), slot.name()) } else { kind.name().into() }).collect::<Vec<_>>(),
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
            "spotted_coin": game.arm.chompy.spotted_coin,
            "means": play.chomp.item.map(|(i, balk)| json!([game.items[i].kind.name(), balk.map(|b| format!("{b:?}"))])),
            "would_put": play.chomp.spot.map(|s| s.to_array()), "would_fit": play.chomp.slot.map(|s| s.name()),
            "hold": game.arm.plant.map(|p| json!({"at": p.at.to_array(), "firm": p.firm})),
        }),
    })
}

fn cargo(play: &Play) -> Value {
    let (game, r) = (&play.game, &play.game.rover);
    game.items
        .iter()
        .enumerate()
        // What is bolted on is under "parts".
        .filter(|(_, it)| it.fitted.is_none() && it.pos.distance(r.pos) < CLOSE)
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

/// How well they are biting, and how whoever has a rod out is getting on.
fn paint(play: &Play) -> Value {
    let (game, paint) = (&play.game, &play.game.paint);
    let tins = game.items.iter().filter(|it| it.kind == tango_core::cargo::ItemKind::PaintPot);
    json!({
        "tins": tins.map(|it| json!({ "tag": it.tag, "at": it.pos.to_array(), "full": tango_core::paint::inside(it) })).collect::<Vec<_>>(),
        "puddles": paint.puddles.iter().map(|p| json!({ "at": p.at.to_array(), "r": p.r, "hue": p.hue })).collect::<Vec<_>>(),
        "on_rover": paint.blots[0].len(), "on_trailer": paint.blots[1].len(), "on_walls": paint.smears.len(),
        "wheels": (0..play.game.rover.wheels.len()).map(|i| paint.on_wheel(0, i).much).collect::<Vec<_>>(),
        "on_people": paint.worn.keys().filter_map(|&who| Some(game.people.get(who)?.name)).collect::<Vec<_>>(),
    })
}

fn supper(play: &Play) -> Value {
    let game = &play.game;
    let rods = game.people.iter().filter_map(|p| Some((p, p.rod?)));
    json!({
        "biting": tango_core::fishing::biting(game.clock),
        "pots": game.supper.pots.iter().map(|(&house, pot)| json!({
            "house": game.house_name(house), "kg": pot.kg, "seats": pot.seats(),
            "guests": game.guests(house).map(|i| game.people[i].name).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "outside": game.supper.feast.as_ref().map(|f| json!({
            "house": game.house_name(f.house), "stage": format!("{:?}", f.stage), "bowls": f.bowls, "pot": game.items[f.item].pos.to_array(),
            "cook": game.people[f.cook].name, "had": f.had.iter().map(|(&i, h)| (game.people[i].name, h.0)).collect::<Vec<_>>(),
            "eating": game.people.iter().filter(|p| p.supping().is_some()).map(|p| p.name).collect::<Vec<_>>(),
        })),
        "rods": rods.map(|(p, r)| json!({
            "name": p.name, "at": [p.pos.x, p.pos.z], "door": [p.door.x, p.door.y], "stage": format!("{:?}", r.stage), "seconds": r.t,
            "float": r.end.to_array(), "bend": r.bend, "kg": r.kg,
        })).collect::<Vec<_>>(),
    })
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
                "yawning": p.yawning(), "yawned_at": p.miffed(),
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

/// The sheep, whether the lamb is off by itself and how much wool there is.
fn flock(play: &Play) -> Value {
    let game = &play.game;
    json!(game.flock.as_ref().map(|f| json!({
        "metres_away": f.middle().distance(game.rover.pos.xz()),
        "in_the_fold": f.inside(),
        "stray": f.stray,
        "fleece": f.fleece(game.clock),
        "of": f.there().count(),
        "middle": f.middle().to_array(),
        "running": f.there().filter(|(_, s)| s.doing == tango_core::flock::Doing::Running).count(),
        "bell_ewe": format!("{:?} {:.1} m from the rover", f.all[0].doing, f.all[0].pos.distance(game.rover.pos.xz())),
        "ram": format!("{:?} {:.1} m from the rover", f.all[1].doing, f.all[1].pos.distance(game.rover.pos.xz())),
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

/// Where each boat is, what has been done to it, and what is being done with it.
fn boats(play: &Play) -> Value {
    let game = &play.game;
    game.boats.all.iter().map(|b| json!({
        "at": b.pos.to_array(), "heading": b.heading, "pace": b.pace, "upright": b.upright, "sound": b.sound(),
        "boards": b.boards, "paint": b.paint, "trips": b.trips, "catch": b.catch,
        "engine": b.engine, "abroad": b.abroad, "mate": b.mate.map(|m| game.people[m.who].name),
        "guests": (0..game.people.len()).filter(|&i| game.people[i].guest.is_some() && !game.round(i)).map(|i| game.people[i].name).collect::<Vec<_>>(),
        "crew": b.crew.map(|c| json!({"who": game.people[c.who].name, "leg": format!("{:?}", c.leg)})),
        "painter": b.shift.map(|s| game.people[s.who].name),
    })).collect()
}

/// What people are making, and how far it has got.
fn makings(play: &Play) -> Value {
    let game = &play.game;
    let all = game.makings.all.iter().map(|m| {
        json!({
            "name": m.plan().name, "at": m.plan().at.to_array(), "helped": m.helped,
            "pieces": m.pieces.iter().map(|p| p.map(|i| &*game.items[i].tag)).collect::<Vec<_>>(),
        })
    });
    json!(all.collect::<Vec<_>>())
}

/// How the Fling stands, and where what was thrown has got to.
fn fling(play: &Play) -> Value {
    let f = &play.game.fling;
    json!({
        "stage": format!("{:?}", f.stage), "notches": f.notches, "faces_deg": f.facing().to_degrees(), "winding": play.game.winding(),
        "rover_on_it": play.game.on_the_fling(),
        "thrown": play.game.in_flight().map(|(at, vel, since)| json!({"at": at.to_array(), "speed": vel.length(), "seconds": since})),
    })
}

/// How the swing is going, who is there for a go, and who knows of it.
fn swing(play: &Play) -> Value {
    let (game, s) = (&play.game, &play.game.swing);
    let name = |i: usize| game.people[i].name;
    json!({
        "angle": s.angle, "rate": s.rate,
        "goers": s.goers.iter().map(|g| json!({"name": name(g.who), "leg": format!("{:?}", g.leg).split('(').next(), "doing": format!("{:?}", game.people[g.who].doing)})).collect::<Vec<_>>(),
        "knows": s.knows.iter().map(|&i| name(i)).collect::<Vec<_>>(),
        "been": s.been.iter().map(|&i| name(i)).collect::<Vec<_>>(),
    })
}

/// Who is sitting out of doors or on the way to, and who knows of the bath and the tables.
/// A bench with nobody on it is left out.
fn sitting(play: &Play) -> Value {
    use tango_core::sitting::{Kind, Place};
    let (game, s) = (&play.game, &play.game.sitting);
    let name = |i: &usize| game.people[*i].name;
    let one = |p: &Place| {
        json!({
            "kind": format!("{:?}", p.kind), "at": p.at.to_array(),
            "sitters": p.sitters.iter().map(|b| json!({"name": name(&b.who), "seat": b.seat, "sat_s": b.since.map(|t| game.clock - t), "weary": s.weary.get(b.who)})).collect::<Vec<_>>(),
            "knows": p.mind.knows.iter().map(name).collect::<Vec<_>>(),
            "been": p.mind.been.iter().map(name).collect::<Vec<_>>(),
        })
    };
    s.places.iter().filter(|p| p.kind != Kind::Bench || !p.sitters.is_empty()).map(one).collect()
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
