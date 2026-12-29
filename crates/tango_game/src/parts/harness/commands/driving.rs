// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's own controls, its setup, and a stand-in driver.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use bevy::prelude::*;
use tango_core::engine::Lever;
use tango_core::game::Driver;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "stop" => {
            if let Some(a) = &mut play.assist {
                a.active = false;
            }
            hands_off(play);
            play.reach = None;
            Ok(("Controls released.".into(), 0.3))
        }
        "throttle" => throttle(play, cmd),
        "steer" => steer(play, cmd),
        "brake" => {
            play.held.handbrake = true;
            play.held.throttle = 0.0;
            Ok(("Handbrake on.".into(), 0.2))
        }
        "recover" => {
            play.game.recover();
            Ok(("Called for recovery.".into(), 1.0))
        }
        "lights" => {
            play.game.toggle_lights();
            Ok(("Headlights switched.".into(), 0.2))
        }
        "gear" => {
            let drive = &mut play.game.rover.drive;
            drive.cycle();
            Ok((format!("Drive set to {:?}.", drive.mode), 0.2))
        }
        "tyres" if !play.game.rover.spec.pump => Err("fit the tyre pump first".into()),
        "tyres" => {
            let tyres = &mut play.game.rover.tyres;
            tyres.toggle();
            Ok((format!("Tyres set to {} kPa.", tyres.target()), 0.2))
        }
        "setup" => setup(play, cmd),
        "bench" => bench(play, cmd),
        "wire" => wire(play, cmd),
        "feed" => feed(play, cmd),
        "flip" => flip(play, cmd),
        "relay" => relay(play, cmd),
        "dial" => dial(play, cmd),
        // Its lever, wherever the rover is, and what is in its tank.
        "engine" if !play.game.rover.spec.generator => Err("there is no generator on the rover: try kit generator".into()),
        "engine" => match Lever::ALL.into_iter().find(|l| l.name().eq_ignore_ascii_case(&cmd.rest)) {
            Some(lever) => {
                play.game.rover.engine.set(lever);
                Ok((format!("Generator set to {}.", lever.name()), 0.2))
            }
            None => Err("engine off, low or full".into()),
        },
        "fuel" => cmd.number(1).ok_or("fuel needs a percentage".into()).map(|n| {
            play.game.kit.fuel_ml = n.clamp(0.0, 100.0) * 0.01 * tango_core::engine::TANK_ML;
            (format!("Generator tank at {n:.0}%."), 0.1)
        }),
        "battery" => {
            // A tool: the pack run down (or up) to this many percent.
            let percent = match cmd.number(1) {
                Some(n) => n.clamp(0.0, 100.0),
                None => return Some(Err("battery needs a percentage".into())),
            };
            let rover = &mut play.game.rover;
            rover.battery_wh = rover.spec.battery_wh * percent / 100.0;
            Ok((format!("Battery at {percent:.0}%."), 0.2))
        }
        "at" => at(play, cmd),
        "climb" => climb(play, cmd),
        "charge" => charge(play, cmd),
        "tip" => {
            // A tool: the rover rolled onto its side where it stands.
            hands_off(play);
            let rover = &mut play.game.rover;
            rover.rot = Quat::from_rotation_z(1.5) * rover.rot;
            rover.pos.y += 0.1;
            Ok(("The rover is on its side.".into(), 1.0))
        }
        "heat" => heat(play, cmd),
        "creep" => creep(play, cmd),
        "drive" => drive(play, cmd),
        "pace" => pace(play, cmd),
        _ => return None,
    })
}

/// `pace KMH`: how fast the stand-in driver goes from here on.
fn pace(play: &mut Play, cmd: &Cmd) -> Reply {
    let kmh = cmd.number(1).ok_or("pace needs a speed in km/h")?.clamp(1.0, 40.0);
    play.driver.as_mut().ok_or("nobody is driving: drive PLACE first")?.cruise = kmh / 3.6;
    Ok((format!("The stand-in driver is keeping to {kmh:.0} km/h."), 0.3))
}

/// A tool: the drive as hot as a hard climb would leave it. `heat C [auklet]`.
fn heat(play: &mut Play, cmd: &Cmd) -> Reply {
    let celsius = cmd.number(1).ok_or("heat needs a temperature in deg C")?.clamp(20.0, 110.0);
    match (cmd.word(2), &mut play.game.bot) {
        (Some("auklet"), Some(bot)) => bot.rover.drive.heat_to(celsius),
        _ => play.game.rover.drive.heat_to(celsius),
    }
    Ok((format!("The drive is at {celsius:.0} C."), 0.2))
}

fn throttle(play: &mut Play, cmd: &Cmd) -> Reply {
    play.driver = None;
    play.held.throttle = cmd.number(1).ok_or("throttle needs a number from -1 to 1")?.clamp(-1.0, 1.0);
    play.held.handbrake = false;
    Ok((format!("Throttle held at {}.", play.held.throttle), 0.2))
}

fn steer(play: &mut Play, cmd: &Cmd) -> Reply {
    play.driver = None;
    play.held.steer = cmd.number(1).ok_or("steer needs a number from -1 (left) to 1 (right)")?.clamp(-1.0, 1.0);
    Ok((format!("Steering held at {}.", play.held.steer), 0.2))
}

/// `setup` is the U key. `setup ride|springs|wheelbase|gearing|width|diameter N` turns one N holes.
/// `setup frame LONG WIDE` marks the frame out that many notches from stock and cuts it.
fn setup(play: &mut Play, cmd: &Cmd) -> Reply {
    use crate::workbench::Angle;
    use tango_core::setup::Dial;
    let dial = match cmd.word(1) {
        None => {
            play.toggle_bench();
            return Ok((if play.bench.is_some() { "The spanners are out.".into() } else { "No spanners in hand.".into() }, 0.2));
        }
        Some(word @ ("frame" | "mark")) => return frame(play, cmd, word == "frame"),
        Some("ride") => Dial::Ride,
        Some("springs") => Dial::Springs,
        Some("wheelbase") => Dial::Wheelbase,
        Some("gearing") => Dial::Gearing,
        Some("width") => Dial::Width,
        Some("diameter") => Dial::Diameter,
        Some(other) => return Err(format!("no setting called {other}")),
    };
    if play.bench.is_none() {
        play.toggle_bench();
    }
    if play.bench.is_none() {
        return Err("the spanners hang on charging posts and in the depot workshop: stop by them first".into());
    }
    play.hand.setting = play.bench_dials().iter().position(|d| *d == dial).ok_or("there is nothing to set until both axles are on")?;
    play.hand.look(Angle::Wheels);
    let holes = cmd.number(2).ok_or("setup needs a number of holes, negative for back")? as i32;
    let moved = (0..holes.abs().min(4)).filter(|_| play.bench_turn(holes.signum() as i8)).count();
    Ok((format!("{} moved {moved} holes: {}.", dial.name(), play.game.setup.word(dial)), 0.2))
}

/// `setup frame LONG WIDE` has the frame cut to that many notches from stock,
/// paid for like any other. `setup mark LONG WIDE` only marks it out.
fn frame(play: &mut Play, cmd: &Cmd, cut: bool) -> Reply {
    use crate::workbench::Angle;
    use tango_core::frame::{Cut, Frame};
    let (long, wide) = cmd.number(2).zip(cmd.number(3)).ok_or("the frame needs LONG WIDE, in notches from stock")?;
    if play.bench.is_none() {
        play.toggle_bench();
    }
    let to = Frame { long: long as i8, wide: wide as i8 }.sound();
    if play.bench.is_none() || to == play.game.setup.frame {
        return Err("it is that size already, or there are no spanners here".into());
    }
    let Some(row) = play.bench_cuts().iter().position(|c| *c == Cut::Length) else {
        return Err("only a workshop has a welder".into());
    };
    play.hand.setting = play.bench_dials().len() + row;
    play.hand.look(Angle::Wheels);
    play.hand.marked = Some(to);
    let (price, size) = (play.game.weld_price(to), |c| to.size(c) * 100.0);
    let size = format!("{:.0} by {:.0} cm", size(Cut::Length), size(Cut::Width));
    if !cut {
        return Ok((format!("Marked out {size} for {price}."), 0.4));
    }
    if play.bench_weld() { Ok((format!("Cut to {size} for {price}."), 0.4)) } else { Err("it would not be cut: see the line across the top".into()) }
}

/// The spanners on a part. `bench PART ground|on|steer|front|back|nose|tail` puts one there,
/// `bench PART at X Z [ahead|right|astern|left]` over that hole in the lid,
/// `bench winch bumper front|rear` on that bumper;
/// `bench point X Y` moves the pointer (screen heights from the centre) and
/// `bench click` clicks it. `bench pick PART` goes to a part as the keys would.
fn bench(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::kit::{End, Fitting, Mount, Spot, Turn};
    if play.bench.is_none() {
        play.toggle_bench();
    }
    if play.bench.is_none() {
        return Err("the spanners hang on charging posts and in the depot workshop: stop by them first".into());
    }
    let named = |play: &Play, i: usize| play.game.items[i].tag.trim_start_matches("kit-").to_owned();
    match cmd.word(1) {
        None => Ok(("The spanners are out.".into(), 0.8)),
        Some("view") => {
            play.hand.change_view();
            Ok(("Changed workshop view.".into(), 0.2))
        }
        Some("point") => {
            let (x, y) = (cmd.number(2).ok_or("bench point needs X Y")?, cmd.number(3).ok_or("bench point needs X Y")?);
            play.bench_point(Vec2::new(x, y));
            if play.stringing() {
                return Ok((format!("Pointing at {:?}.", play.loom_tip()), 0.2));
            }
            if play.wiring() {
                return Ok((format!("Pointing at {:?}.", play.wiring_tip()), 0.2));
            }
            let over = play.bench_over().map_or("nothing".into(), |m| format!("{} ({})", named(play, m.item), m.spot.name()));
            Ok((format!("Pointing at {over}."), 0.2))
        }
        Some("pick") => {
            let part = cmd.word(2).ok_or("bench pick needs a PART")?;
            let i = play.game.bench_parts().into_iter().find(|i| named(play, *i) == part).ok_or(format!("no {part} within reach"))?;
            play.bench_choose(i);
            Ok((format!("Went to {part}."), 1.0))
        }
        Some("click") => {
            play.bench_click();
            if play.stringing() {
                return Ok((format!("Wire in hand: {:?}.", play.hand.strand), 0.4));
            }
            if play.wiring() {
                return Ok((format!("Wire in hand: {:?}.", play.hand.wire), 0.4));
            }
            Ok((play.hand.part.map_or("Nothing in hand.".into(), |i| format!("Holding {}.", named(play, i))), 0.4))
        }
        Some(part) => {
            let parts = play.game.bench_parts();
            let i = *parts.iter().find(|&&i| named(play, i) == part).ok_or_else(|| {
                format!("no {part} within reach; there are {}", parts.iter().map(|&i| named(play, i)).collect::<Vec<_>>().join(", "))
            })?;
            let movable = Fitting::of(play.game.items[i].kind).filter(|f| f.movable());
            let end = |end| movable.map(|f| Spot::At(f.at_end(end, &play.game.rover.spec))).ok_or(format!("the {part} goes in only one place"));
            let spot = match cmd.word(2) {
                Some("ground") => Spot::Ground,
                Some("on" | "fixed") => Spot::On,
                Some("steer") => Spot::Steer,
                Some("front") => Spot::Front,
                Some("back") => Spot::Back,
                Some("nose") => end(End::Nose)?,
                Some("tail") => end(End::Tail)?,
                Some("bumper") => Spot::At(Mount::bumper(match cmd.word(3) {
                    Some("front") => End::Nose,
                    Some("rear") => End::Tail,
                    _ => return Err("bench winch bumper needs front or rear".into()),
                })),
                Some("at") => {
                    let (x, z) = cmd.number(3).zip(cmd.number(4)).ok_or("bench PART at needs X Z, in holes right and back from the middle")?;
                    let turn = Turn::ALL.into_iter().find(|t| Some(t.name()) == cmd.word(5)).unwrap_or_default();
                    Spot::At(Mount::new(x as i8, z as i8, turn))
                }
                _ => return Err("bench PART needs ground, on, steer, front, back, nose, tail, bumper front, bumper rear or at X Z [ahead|right|astern|left]".into()),
            };
            if play.bench_put(i, spot) {
                Ok((format!("{part}: {}.", spot.name()), 0.4))
            } else {
                Err(format!("the {part} would not go to {}: see the line across the top", spot.name()))
            }
        }
    }
}

/// `wire LEAD HOLE` runs a wire to a hole of the panel, counted from 1;
/// `wire LEAD off` takes it off.
fn wire(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::panel::Lead;
    let lead = cmd.word(1).and_then(Lead::of).ok_or_else(|| format!("wire needs one of {}", Lead::ALL.map(Lead::key).join(", ")))?;
    let hole = match (cmd.word(2), cmd.number(2)) {
        (Some("off"), _) => None,
        (_, Some(n)) if n >= 1.0 => Some(n as usize - 1),
        _ => return Err("wire LEAD needs a hole from 1, or off".into()),
    };
    if !play.wiring_put(lead, hole) {
        return Err("it would not go there: see the line across the top".into());
    }
    let place = hole.map_or("off the panel".into(), |h| format!("in hole {}", h + 1));
    Ok((format!("The {} wire is {place}.", lead.key()), 0.2))
}

/// `relay N SENSE over|under MARK LEAD [LEAD ...]` wires a relay and sets its
/// dial, the mark in whatever it senses. A tool: it does not ask for spanners.
fn relay(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::panel::{CLICKS, Lead, Relay};
    const HOW: &str = "relay needs 1 or 2, a reading, over or under, a mark, and what it works";
    let k = cmd.number(1).filter(|n| *n >= 1.0).ok_or(HOW)? as usize - 1;
    let panel = &mut play.game.panel;
    if k >= panel.relays.len() {
        return Err("there is no such relay on the rover: try kit relays".into());
    }
    let sense = cmd.word(2).and_then(Lead::of).filter(|l| !l.switched()).ok_or(HOW)?;
    let below = match cmd.word(3) {
        Some("over") => false,
        Some("under") => true,
        _ => return Err(HOW.into()),
    };
    let mark = cmd.number(4).ok_or(HOW)?;
    let (low, high) = sense.scale();
    let dial = ((mark - low) / (high - low) * CLICKS as f32).round().clamp(0.0, CLICKS as f32) as u8;
    let works = (5..).map_while(|n| cmd.word(n)).map(|w| Lead::of(w).ok_or(format!("no lead called {w}"))).collect::<Result<Vec<_>, _>>()?;
    panel.relays[k] = Relay { sense: Some(sense), dial, below, ..Relay::default() };
    for lead in works {
        panel.wire_relay(lead, k)?;
    }
    Ok((format!("Relay {}: {}.", k + 1, crate::hud::relay_label(&play.game, k)), 0.2))
}

/// `feed PART SUPPLY` wires a part to what is to feed it, `feed PART off`
/// to nothing, and `feed depot` puts the lot back as the depot has it.
fn feed(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::loom::{Feed, Loom, Wire};
    if cmd.word(1) == Some("depot") {
        play.game.kit.loom = Loom::default();
        return Ok(("Wired as the depot has it.".into(), 0.2));
    }
    let wire = cmd.word(1).and_then(Wire::of).ok_or_else(|| format!("feed needs depot or one of {}", Wire::ALL.map(Wire::key).join(", ")))?;
    let to = match cmd.word(2) {
        Some("off") => None,
        Some(key) => Some(Feed::of(key).ok_or("feed PART needs battery, converter, pack or off")?),
        None => return Err("feed PART needs battery, converter, pack or off".into()),
    };
    // A tool: it does not ask for spanners.
    play.game.kit.loom.wire(wire, to)?;
    Ok((format!("The {} is on {}.", wire.name(), to.map_or("nothing", Feed::key)), 0.2))
}

/// `flip HOLE` is the key for that switch on the panel, counted from 1.
fn flip(play: &mut Play, cmd: &Cmd) -> Reply {
    let hole = cmd.number(1).filter(|n| *n >= 1.0).ok_or("flip needs a hole from 1")? as usize - 1;
    play.game.flip_switch(hole);
    let on = play.game.switch_on(hole).ok_or("there is no switch in that hole")?;
    Ok((format!("Switch {} is {}.", hole + 1, if on { "on" } else { "off" }), 0.2))
}

/// The same clicks the E and G keys give.
fn dial(play: &mut Play, cmd: &Cmd) -> Reply {
    let clicks = cmd.number(1).ok_or("dial needs a number of clicks, negative for back")? as i32;
    for _ in 0..clicks.abs().min(8) {
        play.game.face.turn(clicks.signum());
    }
    Ok((format!("The screen's dial rests on {:?}.", play.game.face.sign), 0.2))
}

fn at(play: &mut Play, cmd: &Cmd) -> Reply {
    let (x, z) = (cmd.number(1).ok_or("at needs X Z [HEADING]")?, cmd.number(2).ok_or("at needs X Z [HEADING]")?);
    play.driver = None;
    play.game.place_rover(Vec2::new(x, z), cmd.number(3).unwrap_or(0.0).to_radians());
    Ok((format!("Rover set down at {x:.0},{z:.0}."), 1.0))
}

/// `climb ROAD` sets the rover down on it a little below its steepest part,
/// nose up the hill.
fn climb(play: &mut Play, cmd: &Cmd) -> Reply {
    // In stretches of about 4 m.
    const PART: usize = 8;
    const RUN_UP: usize = 3;
    let road = play.game.world.roads.iter().find(|r| r.name.eq_ignore_ascii_case(&cmd.rest)).ok_or("climb needs the name of a road")?;
    let rise = |k: usize| {
        let (a, b) = (road.pts[k], road.pts[k + PART]);
        (b.y - a.y) / a.xz().distance(b.xz()).max(1.0)
    };
    let k = (0..road.pts.len().saturating_sub(PART)).max_by(|&a, &b| rise(a).abs().total_cmp(&rise(b).abs())).ok_or("that road is too short to climb")?;
    let grade = rise(k);
    let (from, next) = if grade > 0.0 {
        let from = k.saturating_sub(RUN_UP);
        (from, from + 1)
    } else {
        let from = (k + PART + RUN_UP).min(road.pts.len() - 1);
        (from, from - 1)
    };
    let (at, way) = (road.pts[from].xz(), (road.pts[next] - road.pts[from]).xz());
    hands_off(play);
    play.game.place_rover(at, tango_core::people::heading_to(way));
    Ok((format!("Below the steepest 30 m, a {:.0}% climb.", grade.abs() * 100.0), 1.0))
}

/// A tool: `charge NAME KMH [DEGREES] [METRES]` has the rover already going
/// that fast at somebody's shins, from that many degrees round from in front of
/// them. Left at its 1.3 m they have no time to do anything about it.
fn charge(play: &mut Play, cmd: &Cmd) -> Reply {
    let name = cmd.word(1).unwrap_or_default();
    let p = play.game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).ok_or("charge needs a resident's name, KMH and DEGREES")?;
    let pace = cmd.number(2).unwrap_or(15.0).clamp(0.0, 40.0) / 3.6;
    let round = p.heading + cmd.number(3).unwrap_or(0.0).to_radians();
    let off = cmd.number(4).unwrap_or(1.3).clamp(1.0, 20.0);
    let (at, name) = (p.at() + Vec2::new(round.sin(), -round.cos()) * off, p.name);
    play.driver = None;
    play.game.place_rover(at, round + std::f32::consts::PI);
    let rover = &mut play.game.rover;
    rover.vel = rover.forward() * pace;
    for w in &mut rover.wheels {
        w.spin = pace / rover.spec.wheel_radius;
    }
    Ok((format!("At {name}, {:.0} km/h.", pace * 3.6), 0.2))
}

fn creep(play: &mut Play, cmd: &Cmd) -> Reply {
    let (x, z) = (cmd.number(1).ok_or("creep needs X Z")?, cmd.number(2).ok_or("creep needs X Z")?);
    hands_off(play);
    play.driver = Some(Driver::creep(Vec2::new(x, z)));
    Ok((format!("The stand-in driver is creeping straight to {x:.1},{z:.1}."), 0.3))
}

fn drive(play: &mut Play, cmd: &Cmd) -> Reply {
    let rest = &cmd.rest;
    let target = match (cmd.number(1), cmd.number(2)) {
        (Some(x), Some(z)) => Vec2::new(x, z),
        _ if rest.eq_ignore_ascii_case(tango_core::bot::NAME) => play.game.bot.as_ref().ok_or("no such machine here")?.at(),
        _ => match play.game.people.iter().find(|p| p.name.eq_ignore_ascii_case(rest)) {
            Some(p) => p.at(),
            None => play.game.world.places[play.game.world.place_named(rest).ok_or_else(|| format!("no place called {rest}"))?].pos,
        },
    };
    play.driver = Some(Driver::to(&play.game.world, &play.game.rover, target, 4.5));
    Ok((format!("The stand-in driver is heading for {rest} by road."), 0.3))
}
