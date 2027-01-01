// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy from the driver's seat (`tango_core/src/chompy.rs`). Whatever loose
//! thing is nearest the middle of the ordinary view is what it goes for, so
//! there is no mode to enter and no lining up. One button does it all:
//!
//! - empty, a press sends it out for the thing and back over the rack;
//! - loaded, a tap sets the load down where the view points if in reach;
//! - with a board, by a bridge with planks missing, a tap lays it in the nearest
//!   place, so that the rover goes out over the last one to lay the next;
//! - loaded with a part for the rover, standing still, a tap puts it on
//!   and leaves the old one in its mouth. Looking at somewhere to set it down stows it instead.
//!   What there is more than one place for goes on the side the view is turned to, and with the view ahead in the next that is free;
//! - empty, looking right at a part that is on, a tap takes it off, down to the bare frame;
//! - with an umbrella, a tap puts it up and another takes it down. Shut, it is set down
//!   like anything else (`tango_core/src/canopy.rs`);
//! - loaded, holding it swings the load the way the view faces, and letting
//!   go of the button lets go of the load;
//! - by the swing (`tango_core/src/swing.rs`), a press gives whatever is on the end of the ropes a shove;
//! - at the lever of the Fling (`tango_core/src/fling.rs`), or parked on its platform, holding it
//!   winds the springs and turns the thing the way the view faces, and letting go lets fly;
//! - with nothing loose in reach, it stretches out that way and snaps at the air;
//! - held down with nothing in its mouth, it bites into whatever the island has there and
//!   hauls the rover along the way the view faces, or shoves it off backwards with the
//!   pedal, bite after bite. With the wheels digging a tap is enough for one;
//! - with the rover on its side or its back, a press pushes it up again;
//! - pressed while a load is on the move, it lets go there and then.

use crate::Play;
use crate::sight::sight;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_4;
use tango_core::cargo::ItemKind;
use tango_core::chompy::{self, Balk, Task};
use tango_core::game::Game;
use tango_core::rover::parts::Slot;

/// How far from the middle of the view something can be and still be meant, radians.
const CONE: f32 = 0.5;
/// Nearer the middle of the view than this, a place on the rover itself is meant, radians.
const AIM: f32 = 0.1;
/// The same for a piece of the rover itself, which is nearly always somewhere in sight.
const PIECE: f32 = 0.06;
/// How far off a thing is still worth marking, out of reach, m.
const NOTICE: f32 = 1.7;
/// Held this long, the button swings the load instead of setting it down, s.
const HOLD: f32 = 0.2;
/// Going faster than this, there is no getting hold of anything, m/s.
const SLOW: f32 = 1.5;

#[derive(Default)]
pub struct Chomp {
    /// What it would go for, and what would stop it.
    pub item: Option<(usize, Option<Balk>)>,
    /// Where the load would go.
    pub spot: Option<Vec3>,
    /// Where on the rover it would go, if it is a part that would go on.
    pub slot: Option<Slot>,
    chosen: Option<(usize, Slot, Vec3)>,
    pressed: Option<f32>,
    picking: bool,
    pub cluster: Option<(usize, Vec3)>,
    nearby: Option<Patch>,
    pub approaching_berries: bool,
    /// The button went down on nothing he could fetch, so long ago, s, and
    /// what was out of his reach if that was it.
    reaches: Option<(f32, Option<usize>)>,
}

impl Play {
    /// Chompy is fit to work: the rover is the right way up and out of the water.
    pub fn chomping(&self) -> bool {
        !self.game.rover.tipped() && !self.game.rover.swimming()
    }
}

/// The loose thing the driver most likely means. Anything on the ground comes
/// before the load already aboard, which has to be looked at to be meant while
/// the rover is on its way somewhere.
fn meant(game: &Game, (eye, forward): (Vec3, Vec3)) -> Option<(usize, Option<Balk>)> {
    let shoulder = game.rover.pos + game.rover.rot * game.arm.spec.base;
    let score = |i: usize| {
        let it = &game.items[i];
        let far = it.pos.distance(shoulder);
        if it.carried || far > NOTICE {
            return None;
        }
        let to = it.pos - eye;
        let wide = (it.half.length() * 0.6 / to.length().max(0.1)).atan();
        let off = (to.angle_between(forward) - wide).max(0.0);
        let stowed = game.aboard(i) && off > 0.0;
        if stowed && game.rover.vel.length() > 0.6 {
            return None;
        }
        let aboard = if stowed { 0.3 } else { 0.0 };
        let away = (far - game.arm.spec.max_len).max(0.0);
        (off < CONE).then_some(off + aboard + away)
    };
    if game.bed_passenger() { return None; }
    let loose = (0..game.items.len()).filter_map(|i| score(i).map(|s| (i, s)));
    // The bed covers the powertrain from the driving camera.
    let bolted = game.could_strip()
        .filter(|(i, _)| !game.rover.spec.has_bed() || game.items[*i].fitted != Some(Slot::Motor))
        .map(|(i, at)| (i, (at - eye).angle_between(forward))).filter(|(i, off)| *off < if own(game, *i) { PIECE } else { AIM });
    let i = loose.chain(bolted).min_by(|a, b| a.1.total_cmp(&b.1))?.0;
    if game.items[i].fitted.is_some() {
        return Some((i, None));
    }
    Some((i, chompy::would_balk(&game.arm, &game.world, &game.rover, &game.items, i)))
}

/// It is a wheel, the motor or the bed, and not something extra.
fn own(game: &Game, i: usize) -> bool {
    matches!(game.items[i].fitted, Some(Slot::Wheel(_) | Slot::Twin(_) | Slot::Motor | Slot::Bed))
}

/// Where a thing is, on the rover or off it.
fn lies(game: &Game, i: usize) -> Vec3 {
    let it = &game.items[i];
    it.fitted.map_or(it.pos, |slot| game.bolted_at(slot, it.kind).0)
}

/// The place on the rover the driver is looking at, for the part in the claw.
fn aimed(game: &Game, (eye, forward): (Vec3, Vec3)) -> Option<Slot> {
    let held = game.arm.held?.item;
    let kind = game.items[held].kind;
    if !kind.has_a_choice() && kind != ItemKind::LadderFrame || !game.arm.chompy.eager {
        return None;
    }
    let off = |slot: Slot| (game.bolted_at(slot, kind).0 - eye).angle_between(forward);
    // The hubs are close on either side of the rack, and that has to be left to look at.
    let near = if kind.is_wheel() { PIECE } else { AIM };
    game.slots_for(held).map(|slot| (slot, off(slot))).filter(|(_, off)| *off < near).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(slot, _)| slot)
}

/// The side of the rover the view is turned towards, for the part in the claw. The outside view
/// goes round the rover's middle, so this is how to say the tail without having to get it in the
/// middle of the picture, and in the driver's view there is no seeing it at all.
fn turned(game: &Game, forward: Vec3) -> Option<Slot> {
    let held = game.arm.held?.item;
    let to = game.rover.rot.inverse() * forward;
    if game.items[held].kind.is_wheel() && to.x.atan2(-to.z).abs() > FRAC_PI_4 {
        // Whichever hub is most nearly that way from the middle of it.
        let off = |slot: &Slot| game.rover.spec.place(*slot, ItemKind::RoadWheel).0.xz().angle_to(to.xz()).abs();
        return game.slots_for(held).min_by(|a, b| off(a).total_cmp(&off(b)));
    }
    let side = match to.x.atan2(-to.z) {
        a if a.abs() < FRAC_PI_4 => return None,
        a if a.abs() > 3.0 * FRAC_PI_4 => Slot::Tail,
        a if a < 0.0 => Slot::Left,
        _ => Slot::Right,
    };
    let side = match (game.items[held].kind, side) {
        (ItemKind::GullWing, Slot::Left) => Slot::WingLeft,
        (ItemKind::GullWing, Slot::Right) => Slot::WingRight,
        _ => side,
    };
    game.slots_for(held).find(|slot| *slot == side)
}

fn place(game: &Game, view: (Vec3, Vec3)) -> Option<Vec3> {
    let held = game.arm.held?.item;
    let reachable = |p: Vec3| chompy::cannot_reach(&game.arm, &game.world, &game.rover, &game.items, Some(held), p).is_none();
    // Nobody holding a board over a hole in a bridge means anything else.
    let shoulder = game.rover.pos + game.rover.rot * game.arm.spec.base;
    if let Some(put) = game.place_near(game.items[held].kind) {
        let steps = if game.items[held].spans_rack() { 24 } else { 6 };
        // Or as near as it can get to it: the board slides the rest of the way.
        let (grip, back) = (put.at + Vec3::Y * if steps == 6 { 0.12 } else { 0.05 }, (shoulder - put.at).with_y(0.0).normalize_or_zero());
        let near = (0..steps).map(|k| grip + back * (0.07 * k as f32)).find(|&p| reachable(p));
        if near.is_some() {
            return near;
        }
    }
    sight(game, view).filter(|&point| reachable(point))
}

/// What the button would do if it went down now, for the hints: whether it is to be held, and what
/// comes of it. In the order `hands` goes by.
pub fn would(play: &Play) -> Vec<(bool, String)> {
    let game = &play.game;
    if game.rover.toppled() {
        return vec![(false, "push yourself up".into())];
    }
    let task = game.arm.chompy.task;
    if let Task::Pluck { basket, .. } | Task::Pour { basket, .. } = task {
        let kg = tango_core::berries::inside(&game.items[basket]);
        return vec![(true, format!("pick salmonberries  {kg:.1} kg"))];
    }
    if !play.chomping() || game.winding() || !matches!(task, Task::Rest | Task::Carry) || game.rover.vel.length() > SLOW {
        return Vec::new();
    }
    let the = |i: usize| format!("the {}", game.items[i].kind.name().to_lowercase());
    let Some(held) = game.arm.held else {
        let (eye, forward) = driver(play);
        if play.chomp.cluster.is_some() && let Some(i) = game.picking_basket() {
            let kg = tango_core::berries::inside(&game.items[i]);
            return vec![(false, "pick salmonberries".into()), (true, format!("fill basket  {kg:.1} kg"))];
        }
        return match play.chomp.item {
            _ if game.swing_ahead(eye, forward).is_some() => vec![(false, "push the swing".into())],
            _ if lever(play).is_some() => vec![(true, "wind the Fling, then let go".into())],
            Some((i, _)) if game.items[i].fitted.is_some() => vec![(false, format!("take off {}", the(i)))],
            Some((i, None)) if game.items[i].kind == ItemKind::Kolikko => vec![(false, "pick up Kolikko".into())],
            Some((i, None)) if game.items[i].kind == ItemKind::PaddleWheel => vec![(false, "pick up a paddle wheel for the crossing".into())],
            Some((i, None)) if game.items[i].kind == ItemKind::SwivelWheel => vec![(false, "pick up a swivel wheel for tighter turns".into())],
            Some((i, None | Some(Balk::Heavy))) => vec![(false, format!("pick up {}", the(i)))],
            _ => Vec::new(),
        };
    };
    if task != Task::Carry {
        return Vec::new();
    }
    if game.canopy.open {
        return vec![(false, "fold the umbrella".into())];
    }
    let what = the(held.item);
    let tap = match (play.chomp.slot, play.chomp.spot) {
        (Some(Slot::Hat), _) => Some("put it on".to_owned()),
        (Some(slot), _) if game.items[held.item].kind.has_a_choice() => {
            let where_to = match slot {
                Slot::Wheel(2 | 3) if game.rover.spec.links > 0 => slot.name().replace("rear-", "middle "),
                _ => slot.name().replace('-', " "),
            };
            Some(format!("fit {what}, {where_to}"))
        },
        (Some(_), _) => Some(format!("fit {what}")),
        (_, Some(_)) => Some(format!("set down {what}")),
        _ if game.has_umbrella().is_some() => Some("open the umbrella".into()),
        _ => None,
    };
    tap.map(|t| (false, t)).into_iter().chain([(true, "swing it, then let go".into())]).collect()
}

/// A deliberate choice can swap the part just handed back, even when
/// there is no empty hub and Chompy would normally wait to set it down.
pub fn selectable(play: &Play) -> Option<usize> {
    let game = &play.game;
    let i = game.arm.held?.item;
    let kind = game.items[i].kind;
    let swap_back = kind.comes_off() && game.arm.chompy.took_off;
    (game.arm.chompy.task == Task::Carry && !game.canopy.open && (kind.has_a_choice() || swap_back) && game.could_fit(i)).then_some(i)
}

pub fn next_mount(play: &mut Play) {
    let Some(i) = selectable(play) else { return };
    let mut mounts = play.game.slots_for(i);
    let next = if let Some(current) = play.chomp.slot {
        mounts.find(|&slot| slot == current);
        mounts.next().or_else(|| play.game.slots_for(i).next())
    } else {
        play.game.next_slot(i)
    };
    play.chomp.chosen = next.map(|slot| (i, slot, driver(play).1));
    play.chomp.slot = next;
    play.chomp.spot = None;
}

struct Patch {
    centre: Vec3,
    fruit: Vec<(usize, usize, Vec3)>,
}

/// Aim at the same clusters drawn among the leaves. Cache their positions
/// while parked, but check ripeness and the path of the arm on every reach.
fn berry(play: &mut Play, (eye, forward): (Vec3, Vec3)) -> Option<(usize, Vec3)> {
    use crate::berry_view::{EACH, LOTS, ripe_lot};
    let g = &play.game;
    let r = &g.rover;
    if r.vel.length() > 0.55 || g.arm.chompy.task != Task::Rest {
        return None;
    }
    if play.chomp.nearby.as_ref().is_none_or(|patch| patch.centre.distance_squared(r.pos) > 1.0) {
        let mut fruit = Vec::new();
        for (n, t) in g.berries.thickets.iter().enumerate().filter(|(_, t)| t.at.distance_squared(r.pos.xz()) < 100.0) {
            for &id in &t.bushes {
                if g.world.obstacles[id].centre.distance_squared(r.pos) < 25.0 {
                    for (k, (at, _)) in crate::groves::fruiting(&g.world, id, EACH).into_iter().enumerate() {
                        fruit.push((n, k % LOTS, at));
                    }
                }
            }
        }
        play.chomp.nearby = Some(Patch { centre: r.pos, fruit });
    }
    let fruit = &play.chomp.nearby.as_ref()?.fruit;
    let off = |at: Vec3| (at - eye).angle_between(forward);
    // Aiming down at the basket can take it off the bed. A basket in the
    // foreground should never steal the rest of a held picking stroke.
    let limit = play.chomp.item.filter(|(_, why)| why.is_none()).map_or(CONE, |(i, _)| {
        let angle = off(lies(g, i));
        if g.items[i].kind == ItemKind::Basket && g.on_rover(i) && (play.chomp.picking || angle > AIM) {
            CONE
        } else {
            angle.min(CONE)
        }
    });
    let mut targets = Vec::new();
    for &(n, lot, at) in fruit {
        if !ripe_lot(g.berries.ripe[n] / g.berries.thickets[n].holds(), lot) || at.distance_squared(r.pos) > 6.25 {
            continue;
        }
        let angle = off(at);
        if angle < limit {
            play.chomp.approaching_berries = true;
            if g.arm.solve(r, at).is_some() {
                // Prefer fruit in the next lot to disappear.
                targets.push((angle - lot as f32 * 0.012, n, at));
            }
        }
    }
    targets.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut around = None;
    for (_, n, at) in targets {
        let straight = g.arm.clear_sweep(&g.world, r, at);
        if !straight && around.is_some() { continue; }
        if chompy::cannot_reach(&g.arm, &g.world, r, &g.items, None, at).is_none() {
            if straight { return Some((n, at)); }
            around = Some((n, at));
        }
    }
    around
}

/// Once a frame, before the hands: what is in sight.
pub fn look(play: &mut Play) {
    let looking = play.chomping() && play.at_the_wheel();
    let view = driver(play);
    play.chomp.item = if looking && play.game.arm.held.is_none() { meant(&play.game, view) } else { None };
    play.chomp.approaching_berries = false;
    play.chomp.cluster = if looking && play.game.arm.held.is_none() { berry(play, view) } else { None };
    let carries = looking && play.game.arm.chompy.task == Task::Carry && !play.game.canopy.open;
    // Ignore tiny camera movements from the suspension or a mouse click.
    play.chomp.chosen = play.chomp.chosen.filter(|&(item, slot, way)| {
        carries && way.dot(view.1) > 0.995 && selectable(play) == Some(item) && play.game.slots_for(item).any(|s| s == slot)
    });
    let aimed = play.chomp.chosen.map(|(_, slot, _)| slot).or_else(|| aimed(&play.game, view).filter(|_| carries));
    play.chomp.spot = if carries && aimed.is_none() { place(&play.game, view) } else { None };
    let next = play.game.arm.held.filter(|_| carries && play.chomp.spot.is_none() && play.game.arm.chompy.eager);
    play.chomp.slot = aimed.or_else(|| turned(&play.game, view.1).filter(|_| next.is_some())).or_else(|| play.game.next_slot(next?.item));
    let game = &play.game;
    // It has an eye on whatever is in its reach, and on anybody close by.
    let shoulder = game.rover.pos + Vec3::Y * 0.3;
    let face = || {
        let near = game.people.iter().filter(|p| p.outdoors()).map(|p| p.pos + Vec3::Y * p.build.height * 0.9);
        near.filter(|at| at.distance(shoulder) < 3.0).min_by(|a, b| a.distance(shoulder).total_cmp(&b.distance(shoulder)))
    };
    let coin = game.items.iter()
        .filter(|it| it.kind == ItemKind::Kolikko && !it.carried)
        .map(|it| it.pos).filter(|p| p.distance_squared(game.rover.pos) <= 9.0)
        .min_by(|a, b| a.distance_squared(shoulder).total_cmp(&b.distance_squared(shoulder)));
    let notice = play.chomp.cluster.map(|(_, at)| at).or_else(|| play.chomp.item.map(|(i, _)| lies(game, i))).or(coin).or_else(|| game.fling_lever().filter(|at| at.distance(shoulder) < 3.0)).or_else(|| game.swing_seat().filter(|at| at.distance(shoulder) < 7.0)).or_else(face);
    play.game.arm.chompy.spotted_coin = notice.is_some() && notice == coin;
    play.game.arm.chompy.notice = notice;
    if !play.at_the_wheel() || play.game.rover.tipped() {
        let_go(play);
    } else if !looking {
        // Afloat he can throw nothing, but may yet get his teeth into the bottom.
        play.chomp.pressed = None;
    }
}

/// Where the driver looks from, and which way. With a test camera up that is
/// not what is on the screen, but about what the usual view would be.
fn driver(play: &Play) -> (Vec3, Vec3) {
    if play.shot.is_none() {
        return play.view;
    }
    let ahead = play.game.rover.forward().with_y(0.0).normalize_or(Vec3::NEG_Z);
    (play.game.rover.pos + Vec3::Y - ahead * 2.4, (ahead - Vec3::Y * 0.19).normalize())
}

/// The button is no longer in anybody's hand.
pub fn let_go(play: &mut Play) {
    play.chomp.picking = false;
    (play.chomp.pressed, play.chomp.reaches) = (None, None);
    play.game.ease_the_fling();
    match play.game.arm.chompy.task {
        Task::Swing(_) => play.game.arm.chompy.start(Task::Draw),
        Task::Haul(way, _) => play.game.haul(way, false),
        _ => {}
    }
}

/// The way the driver wants to be hauled: back if that is what the pedal says,
/// or to what is just out of reach, or the way the view faces.
fn wanted(play: &Play, after: Option<usize>) -> Vec3 {
    let r = &play.game.rover;
    if play.controls.throttle < -0.1 {
        return -r.forward();
    }
    after.map_or_else(|| driver(play).1, |i| play.game.items[i].pos - r.pos)
}

/// The lever, if that is what the driver means by it and not some loose thing beside it.
fn lever(play: &Play) -> Option<Vec3> {
    let (eye, forward) = driver(play);
    let at = play.game.fling_ahead(eye, forward)?;
    let off = |p: Vec3| (p - eye).angle_between(forward);
    let nearer = play.chomp.item.is_some_and(|(i, why)| why.is_none() && off(lies(&play.game, i)) < off(at));
    (!nearer).then_some(at)
}

/// Which way the driver would have it thrown.
fn throws(play: &Play) -> f32 {
    let bearing = |v: Vec3| v.x.atan2(-v.z);
    let view = bearing(driver(play).1);
    if play.cam == crate::CamMode::Mount && play.game.on_the_fling() {
        // The view goes round with the platform then, so it is by how far they look aside.
        return play.game.fling.facing() + view - play.game.rover.heading();
    }
    view
}

/// The button is down, or has just come up, with nothing in his mouth.
fn haul(play: &mut Play, down: bool, dt: f32) {
    let Some((held, after)) = play.chomp.reaches.as_mut() else { return };
    *held += dt;
    let (held, after) = (*held, *after);
    let task = play.game.arm.chompy.task;
    if !down {
        play.chomp.reaches = None;
        if let Task::Haul(way, _) = task {
            play.game.haul(way, false);
        }
        return;
    }
    // Near enough now to what he was after.
    if let Some((i, None)) = play.chomp.item.filter(|(i, _)| Some(*i) == after) {
        play.chomp.reaches = None;
        play.game.arm.plant = None;
        return play.game.arm.chompy.start(Task::Fetch(i));
    }
    // A snap at the air turns into it, but he is let finish one that found nothing.
    let free = task == Task::Rest || (matches!(task, Task::Miss(_)) && held - dt <= HOLD);
    let slow = play.game.rover.vel.length() < SLOW || play.game.rover.swimming();
    if held > HOLD && (matches!(task, Task::Haul(..)) || (free && slow)) {
        play.game.haul(wanted(play, after), true);
    }
}

/// The one button, as it goes down, stays down and comes up.
pub fn hands(play: &mut Play, tapped: bool, down: bool, dt: f32) {
    play.chomp.picking &= down;
    if play.game.rover.toppled() {
        if tapped {
            play.game.brace();
        }
        return;
    }
    if play.game.winding() {
        if down {
            let bearing = throws(play);
            play.game.work_the_fling(bearing);
        } else {
            play.game.let_fly();
        }
        return;
    }
    if !tapped {
        haul(play, down, dt);
    }
    if !play.chomping() {
        // In the water there is still the bottom, or the bank.
        if tapped && play.game.arm.held.is_none() && !play.game.rover.tipped() {
            play.chomp.reaches = Some((0.0, None));
        }
        return;
    }
    let task = play.game.arm.chompy.task;
    if matches!(task, Task::Pluck { .. } | Task::Pour { .. }) {
        return;
    }
    if (tapped || play.chomp.picking) && let Some((n, at)) = play.chomp.cluster && play.game.picking_basket().is_some() {
        play.chomp.picking = down;
        play.chomp.reaches = None;
        return play.game.pick_cluster(n, at);
    }
    if tapped {
        if play.game.arm.held.is_none() {
            let (eye, forward) = driver(play);
            if let Some(at) = play.game.swing_ahead(eye, forward).filter(|_| !matches!(task, Task::Fetch(_) | Task::Haul(..))) {
                return play.game.arm.chompy.start(Task::Miss(at));
            }
            if lever(play).is_some() && !matches!(task, Task::Fetch(_) | Task::Haul(..)) {
                let bearing = throws(play);
                return play.game.work_the_fling(bearing);
            }
            let at = match play.chomp.item {
                Some((i, _)) if play.game.items[i].fitted.is_some() => return play.game.arm.chompy.start(Task::Strip(i)),
                Some((i, None | Some(Balk::Heavy))) => return play.game.arm.chompy.start(Task::Fetch(i)),
                Some((i, _)) => play.game.items[i].pos,
                None => play.game.rover.pos + driver(play).1.with_y(0.0).normalize_or_zero() * 2.0,
            };
            let after = play.chomp.item.filter(|(_, why)| *why == Some(Balk::Far)).map(|(i, _)| i);
            play.chomp.reaches = Some((0.0, after));
            if play.game.arm.chompy.itches.is_some() {
                let way = wanted(play, None);
                return play.game.haul(way, true);
            }
            if !matches!(task, Task::Fetch(_) | Task::Haul(..)) {
                play.game.arm.chompy.start(Task::Miss(at));
                play.game.arm.chompy.balked = true;
            }
        } else if play.game.arm.chompy.moving() {
            play.game.claw_open();
        } else {
            play.chomp.pressed = Some(0.0);
        }
        return;
    }
    let Some(held) = play.chomp.pressed.as_mut() else { return };
    if down {
        *held += dt;
        let forward = play.view.1;
        let bearing = forward.x.atan2(-forward.z);
        // Use the driver's tilt so a hill or a wall moving the camera
        // cannot change the stroke. Chase has only a quarter radian up.
        let tilt = if play.cam == crate::CamMode::Mount { play.mount.tilt_down() } else { play.chase.orbit.y };
        if let Task::Swing(aim) = &mut play.game.arm.chompy.task {
            // Steer the swing without restarting the stroke.
            *aim = bearing;
        } else if *held > HOLD && task == Task::Carry {
            play.game.arm.chompy.start(Task::Swing(bearing));
        } else {
            return;
        }
        play.game.arm.chompy.loft = (-1.5 * tilt).clamp(-0.65, 0.375);
        return;
    }
    play.chomp.pressed = None;
    if let (Task::Carry, Some(slot)) = (task, play.chomp.slot) {
        return play.game.arm.chompy.start(Task::Fit(slot));
    }
    match (task, play.chomp.spot) {
        (Task::Swing(_), _) => _ = play.game.claw_open(),
        (Task::Carry, _) if play.game.canopy.open => play.game.canopy.open = false,
        (_, Some(spot)) => play.game.arm.chompy.start(Task::Lay(spot)),
        (Task::Carry, None) if play.game.has_umbrella().is_some() => play.game.canopy.open = true,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_island::game_at;
    use std::sync::Arc;
    use tango_core::cargo::Item;
    use tango_core::{island::tagged, rover::Controls, world::World};

    fn wait(game: &mut Game, seconds: f32, throttle: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            game.tick(&Controls { throttle, ..default() }, 1.0 / 60.0);
        }
    }

    #[test]
    fn boards_off_the_rack_mend_the_bridge_one_after_another() {
        let mut game = game_at(Vec2::new(3102.0, 2938.0), 180.0f32.to_radians());
        wait(&mut game, 0.5, 0.0);
        let gap = game.works.iter().position(|w| w.wants == ItemKind::Plank).unwrap();
        let places = game.works[gap].places.clone();
        let boards: Vec<usize> = (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Plank && !game.items[i].carried).take(places.len()).collect();
        let out = (places[1].at - places[0].at).normalize();
        for (k, &i) in boards.iter().enumerate() {
            // Up to the edge of what there is, by hand, with one on the rack.
            let edge = places[0].at + out * (k as f32 * 0.3 - 0.15);
            let up = Vec3::Y * (game.rover.spec.ride_height() + 0.03);
            let r = &mut game.rover;
            // Never twice the same, and never quite in the middle.
            let aside = out.with_y(0.0).cross(Vec3::Y) * [0.0, 0.35, -0.35][k % 3];
            (r.pos, r.vel, r.ang) = (edge - out * [0.52, 0.62, 0.8][k / 3] + aside + up, Vec3::ZERO, Vec3::ZERO);
            r.rot = Quat::from_rotation_arc(Vec3::NEG_Z, out.with_y(0.0).normalize());
            wait(&mut game, 0.5, 0.0);
            assert_eq!(game.rover.grounded_wheels(), 4, "board {k} does not hold it up");
            let at = tango_core::cargo::on_rack(&game.rover, game.items[i].half);
            let across = game.rover.rot * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
            game.items[i].stand(at, across);
            wait(&mut game, 0.4, 0.0);
            game.arm.chompy.start(Task::Fetch(i));
            wait(&mut game, 2.5, 0.0);
            assert_eq!(game.arm.chompy.task, Task::Carry, "board {k}");
            let view = (game.rover.pos + Vec3::Y, game.rover.forward());
            let spot = place(&game, view).expect("nowhere to put it");
            assert!(spot.distance(places[k].at) < 0.45, "board {k} would go to {spot}, not {}", places[k].at);
            game.arm.chompy.start(Task::Lay(spot));
            wait(&mut game, 3.0, 0.0);
            assert_eq!(game.works[gap].board(k, &game.items), Some(i), "{:?} at {}, for {}", game.arm.chompy, game.items[i].pos, places[k].at);
        }
        let from = game.rover.pos;
        wait(&mut game, 4.0, 0.5);
        assert!(game.rover.pos.distance(from) > 6.0 && (game.rover.pos.y - from.y).abs() < 0.6, "{from} to {}", game.rover.pos);
    }

    #[test]
    fn a_board_put_down_short_of_the_hole_slides_into_it() {
        for short in [1.2, 1.7, 2.2] {
            let mut game = game_at(Vec2::new(3102.0, 2938.0), 180.0f32.to_radians());
            wait(&mut game, 0.5, 0.0);
            let gap = game.works.iter().position(|w| w.wants == ItemKind::Plank).unwrap();
            let places = game.works[gap].places.clone();
            let out = (places[1].at - places[0].at).normalize();
            let r = &mut game.rover;
            r.pos = places[0].at - out * (0.15 + short) + Vec3::Y * (r.spec.ride_height() + 0.03);
            r.rot = Quat::from_rotation_arc(Vec3::NEG_Z, out.with_y(0.0).normalize());
            wait(&mut game, 0.5, 0.0);
            let i = tagged(&game.items, "board-p").unwrap();
            let at = tango_core::cargo::on_rack(&game.rover, game.items[i].half);
            game.items[i].stand(at, game.rover.rot * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
            wait(&mut game, 0.4, 0.0);
            game.arm.chompy.start(Task::Fetch(i));
            wait(&mut game, 2.5, 0.0);
            // As the driver sees it, from behind.
            let view = (game.rover.pos + Vec3::Y - out * 2.4, (out - Vec3::Y * 0.19).normalize());
            let spot = place(&game, view).expect("nowhere to put it");
            game.arm.chompy.start(Task::Lay(spot));
            wait(&mut game, 4.0, 0.0);
            assert_eq!(game.works[gap].board(0, &game.items), Some(i), "{short} short, put at {spot}: it is at {}", game.items[i].pos);
        }
    }

    #[test]
    fn chompy_loads_the_trailer_it_is_driven_up_to_and_empties_it_again() {
        use tango_core::trailer::Trailer;
        let mut game = game_at(Vec2::new(2600.0, 2404.0), 1.57);
        // Whoever goes by changes how he picks it up, and one way in 24 it snags on the way off (see DEVELOPMENT.md).
        game.people.clear();
        wait(&mut game, 0.5, 0.0);
        let r = &game.rover;
        // Side on across the nose, with a part on the ground beside it.
        let side = (r.rot * Vec3::X).xz().normalize();
        let ahead = r.forward().xz().normalize();
        let at = r.pos.xz() + ahead * 1.05 + side * 0.25;
        let trailer = Trailer::parked(&game.world, at, r.heading() + std::f32::consts::FRAC_PI_2);
        for it in &mut game.items {
            if game.trailer.as_ref().unwrap().holds(it.pos) {
                it.pos.x += 30.0;
            }
        }
        game.trailer = Some(trailer);
        let i = (0..game.items.len()).find(|&i| game.items[i].kind == ItemKind::RallyMotor).unwrap();
        let by = game.rover.pos.xz() + ahead * 0.35 - side * 0.65;
        let laid = Item::on_ground(ItemKind::RallyMotor, &game.world, by.x, by.y, 0.0);
        game.items[i].stand(laid.pos, laid.rot);
        wait(&mut game, 0.5, 0.0);
        game.arm.chompy.start(Task::Fetch(i));
        wait(&mut game, 3.0, 0.0);
        assert_eq!(game.arm.chompy.task, Task::Carry);
        // Looking at the trailer from behind the wheel.
        let eye = game.rover.pos + Vec3::Y - game.rover.forward();
        let floor = tango_core::cargo::rack_centre(&game.trailer.as_ref().unwrap().body);
        let spot = place(&game, (eye, (floor - eye).normalize())).expect("nowhere to put it");
        game.arm.chompy.start(Task::Lay(spot));
        wait(&mut game, 3.0, 0.0);
        assert!(game.arm.held.is_none() && game.on_trailer(i), "it is at {}, not on the trailer at {}", game.items[i].pos, floor);
        // And it is what is meant when looked at there.
        let view = (eye, (game.items[i].pos - eye).normalize());
        assert_eq!(meant(&game, view), Some((i, None)));
        game.arm.chompy.start(Task::Fetch(i));
        wait(&mut game, 3.0, 0.0);
        assert!(game.arm.held.is_some() && !game.on_trailer(i));
    }

    #[test]
    fn a_tap_stacks_boards_on_the_rack() {
        let mut game = game_at(Vec2::new(2600.0, 2404.0), 1.57);
        // The house alongside has a hole in it, and they would take one off the rack for that.
        game.siding.gaps.clear();
        wait(&mut game, 0.5, 0.0);
        let boards = ["board-f", "board-g", "board-h"].map(|t| tagged(&game.items, t).unwrap());
        // Across the way, end on, and anyhow.
        for (i, lies) in boards.into_iter().zip([1.4, 0.0, 0.7]) {
            let at = game.rover.pos.xz() + game.rover.forward().xz() * 0.95;
            let laid = Item::on_ground(ItemKind::Plank, &game.world, at.x, at.y, game.rover.heading() + lies);
            game.items[i].stand(laid.pos, laid.rot);
            wait(&mut game, 0.3, 0.0);
            game.arm.chompy.start(Task::Fetch(i));
            wait(&mut game, 3.0, 0.0);
            assert_eq!(game.arm.chompy.task, Task::Carry);
            // Looking out ahead, over the top of everything.
            let view = (game.rover.pos + Vec3::Y, game.rover.forward());
            assert!(place(&game, view).is_none());
            let rack = tango_core::cargo::rack_centre(&game.rover);
            let spot = place(&game, (view.0, (rack - view.0).normalize())).expect("nowhere to put a board");
            game.arm.chompy.start(Task::Lay(spot));
            wait(&mut game, 2.5, 0.0);
            assert!(game.arm.held.is_none() && game.aboard(i));
        }
        wait(&mut game, 2.0, 0.4);
        assert!(boards.iter().all(|&i| game.aboard(i)), "shed on pulling away");
    }

    fn fitting_yard() -> Play {
        let mut game = game_at(Vec2::new(2951.0, 2268.0), 0.0);
        game.people.clear();
        Play::new(game, true)
    }

    fn tap(play: &mut Play, target: Option<Vec3>) {
        let r = &play.game.rover;
        let eye = r.pos + Vec3::Y - r.forward() * 2.4;
        let ahead = r.forward() - Vec3::Y * 0.19;
        play.view = (eye, target.map_or(ahead, |p| p - eye).normalize());
        look(play);
        hands(play, true, true, 1.0 / 60.0);
        hands(play, false, false, 1.0 / 60.0);
        wait(&mut play.game, 2.5, 0.0);
    }

    #[test]
    fn kolikko_catches_chompys_eye_before_it_is_in_reach() {
        let mut play = fitting_yard();
        let i = tagged(&play.game.items, "kolikko-a").unwrap();
        let origin = play.game.rover.pos;
        play.view = (origin + Vec3::Y, Vec3::NEG_Z);
        for (distance, spotted) in [(3.2, false), (2.8, true)] {
            play.game.items[i].pos = origin + Vec3::X * distance;
            look(&mut play);
            assert_eq!(play.game.arm.chompy.spotted_coin, spotted);
        }
        assert_eq!(play.game.arm.chompy.notice, Some(play.game.items[i].pos));
        assert_eq!(play.game.wallet.balance(), 0);
        play.game.items[i].carried = true;
        look(&mut play);
        assert!(!play.game.arm.chompy.spotted_coin);
    }

    #[test]
    fn fit_paddles_on_the_button_and_drive_off_the_rock() {
        let mut play = Play::new(game_at(Vec2::new(3001.7, 3086.36), 0.), true);
        for tag in ["float-a", "float-b"] {
            let i = tagged(&play.game.items, tag).unwrap();
            play.game.fit(i);
        }
        wait(&mut play.game, 1., 0.);
        for (tag, hub) in [("paddle-a", 2), ("paddle-b", 3)] {
            let i = tagged(&play.game.items, tag).unwrap();
            let at = play.game.items[i].pos;
            tap(&mut play, Some(at));
            assert_eq!(play.game.arm.held.map(|h| h.item), Some(i), "{tag} at {at} {:?}", play.game.arm.chompy);
            tap(&mut play, None);
            assert_eq!(play.game.items[i].fitted, Some(Slot::Wheel(hub)));
            let r = &play.game.rover;
            // Swing the old road wheel clear before reaching for the next one.
            play.view = (r.pos + Vec3::Y + Vec3::X * 2.4, Vec3::NEG_X);
            for frame in 0..42 {
                look(&mut play);
                hands(&mut play, frame == 0, true, 1. / 60.);
                play.game.tick(&Controls::default(), 1. / 60.);
            }
            hands(&mut play, false, false, 1. / 60.);
            wait(&mut play.game, 1., 0.);
            assert!(play.game.arm.held.is_none(), "{:?}", play.game.arm.chompy);
        }
        wait(&mut play.game, 8., 1.);
        let r = &play.game.rover;
        assert!(r.afloat > 0. && r.speed() > 3. && r.up().y > 0.85, "{} {} {}", r.pos, r.speed(), r.afloat);
    }

    #[test]
    fn pick_up_the_yellow_pair_by_the_tarn_and_turn_on_six_wheels() {
        let mut play = Play::new(game_at(Vec2::new(2758.2, 2062.35), 0.0), true);
        let frame = tagged(&play.game.items, "ladder-frame").unwrap();
        play.game.fit(frame);
        wait(&mut play.game, 0.7, 0.0);
        for (tag, hub) in [("swivel-b", 4), ("swivel-a", 5)] {
            let i = tagged(&play.game.items, tag).unwrap();
            let at = play.game.items[i].pos;
            tap(&mut play, Some(at));
            assert_eq!(play.game.arm.held.map(|h| h.item), Some(i), "{tag} {:?}", play.game.arm.chompy);
            tap(&mut play, None);
            assert_eq!(play.game.items[i].fitted, Some(Slot::Wheel(hub)));
        }
        for _ in 0..35 {
            play.game.tick(&Controls { steer: 1.0, throttle: 0.2, ..default() }, 1.0 / 60.0);
        }
        let wheels = &play.game.rover.wheels;
        assert!(wheels[0].steer > 0.3 && wheels[2].steer == 0.0 && wheels[4].steer < -0.2 && wheels[5].steer < -0.2);
    }

    /// Fitting a part anywhere must not get in the way of packing one for later.
    #[test]
    fn a_part_goes_on_or_on_the_rack_by_where_the_driver_looks() {
        for stows in [false, true] {
            let mut play = fitting_yard();
            wait(&mut play.game, 0.5, 0.0);
            let i = tagged(&play.game.items, "bush-wheel-a").unwrap();
            let at = play.game.rover.pos.xz() + play.game.rover.forward().xz() * 0.85;
            let laid = Item::on_ground(ItemKind::BushWheel, &play.game.world, at.x, at.y, 0.0);
            play.game.items[i].stand(laid.pos, laid.rot);
            wait(&mut play.game, 0.3, 0.0);
            play.game.arm.chompy.start(Task::Fetch(i));
            wait(&mut play.game, 2.5, 0.0);
            assert!(play.game.arm.chompy.eager);
            let r = &play.game.rover;
            let eye = r.pos + Vec3::Y - r.forward() * 2.4;
            let rack = tango_core::cargo::rack_centre(r);
            play.view = (eye, if stows { (rack - eye).normalize() } else { (r.forward() - Vec3::Y * 0.19).normalize() });
            look(&mut play);
            hands(&mut play, true, true, 1.0 / 60.0);
            hands(&mut play, false, false, 1.0 / 60.0);
            wait(&mut play.game, 3.0, 0.0);
            assert_eq!((play.game.items[i].fitted.is_some(), play.game.on_rover(i)), (!stows, stows), "{:?}", play.game.arm.chompy);
        }
    }

    /// The same view as somebody driving has, turned to one side of the rover and then the other.
    #[test]
    fn what_is_bolted_on_goes_where_the_driver_looks_and_comes_off_the_same_way() {
        let mut play = fitting_yard();
        wait(&mut play.game, 0.5, 0.0);
        let i = tagged(&play.game.items, "jet-a").unwrap();
        let at = play.game.rover.pos.xz() + play.game.rover.forward().xz() * 0.85;
        let laid = Item::on_ground(ItemKind::PulseJet, &play.game.world, at.x, at.y, 0.0);
        play.game.items[i].stand(laid.pos, laid.rot);
        wait(&mut play.game, 0.3, 0.0);
        play.game.arm.chompy.start(Task::Fetch(i));
        wait(&mut play.game, 2.5, 0.0);
        let tap = |play: &mut Play, at: Option<Slot>| {
            let r = &play.game.rover;
            let eye = r.pos + Vec3::Y - r.forward() * 2.4;
            let to = at.map_or(eye + r.forward() - Vec3::Y * 0.19, |slot| play.game.bolted_at(slot, ItemKind::PulseJet).0);
            play.view = (eye, (to - eye).normalize());
            look(play);
            hands(play, true, true, 1.0 / 60.0);
            hands(play, false, false, 1.0 / 60.0);
            wait(&mut play.game, 3.0, 0.0);
        };
        for (looks, goes) in [(Some(Slot::Tail), Slot::Tail), (Some(Slot::Right), Slot::Right), (None, Slot::Left)] {
            tap(&mut play, looks);
            assert_eq!(play.game.items[i].fitted, Some(goes), "{:?}", play.game.arm.chompy);
            // Looking ahead, it is not what he is after.
            tap(&mut play, None);
            assert_eq!(play.game.items[i].fitted, Some(goes));
            tap(&mut play, Some(goes));
            assert!(play.game.items[i].fitted.is_none() && play.game.arm.held.is_some_and(|h| h.item == i), "{goes:?} {:?}", play.game.arm.chompy);
        }
    }

    /// A tap picks the frame up, a tap links it on, and after that it is left alone until
    /// the driver turns round and looks at it.
    #[test]
    fn a_frame_links_on_from_the_driving_view_and_comes_off_only_when_looked_at() {
        let mut play = fitting_yard();
        wait(&mut play.game, 0.5, 0.0);
        let i = tagged(&play.game.items, "ladder-frame").unwrap();
        let at = play.game.rover.pos.xz() + play.game.rover.forward().xz() * 0.95;
        let laid = Item::on_ground(ItemKind::LadderFrame, &play.game.world, at.x, at.y, 0.0);
        play.game.items[i].stand(laid.pos, laid.rot);
        wait(&mut play.game, 0.3, 0.0);
        let tap = |play: &mut Play, at_it: bool| {
            let mut chase = tango_core::chase::Chase::behind(&play.game.rover);
            let (mut eye, mut to) = (Vec3::ZERO, Vec3::ZERO);
            for _ in 0..30 {
                chase.follow(&play.game, 1.0 / 60.0);
                (eye, to) = chase.view(&play.game, 1.0 / 60.0);
            }
            if at_it {
                to = play.game.bolted_at(Slot::Frame, ItemKind::LadderFrame).0;
            }
            play.view = (eye, (to - eye).normalize());
            look(play);
            hands(play, true, true, 1.0 / 60.0);
            hands(play, false, false, 1.0 / 60.0);
            wait(&mut play.game, 4.5, 0.0);
        };
        tap(&mut play, false);
        assert!(play.game.arm.held.is_some_and(|h| h.item == i), "{:?}", play.game.arm.chompy);
        tap(&mut play, false);
        assert_eq!(play.game.items[i].fitted, Some(Slot::Frame), "{:?}", play.game.arm.chompy);
        tap(&mut play, false);
        assert_eq!(play.game.items[i].fitted, Some(Slot::Frame), "looking ahead took it off");
        let start = play.game.rover.pos;
        wait(&mut play.game, 1.5, 0.6);
        let distance = play.game.rover.pos.distance(start);
        assert!(distance > 2.0 && play.game.rover.wheels.len() == 6, "drove {distance} m");
        wait(&mut play.game, 6.0, 0.0);
        tap(&mut play, true);
        assert!(play.game.items[i].fitted.is_none() && play.game.arm.held.is_some_and(|h| h.item == i), "{:?}", play.game.arm.chompy);
    }

    /// Every place has to be easy to find from the outside driving view, which turns about the
    /// rover's middle and cannot simply be pointed at its tail.
    #[test]
    fn every_place_can_be_looked_at_from_the_driving_view() {
        let mut play = fitting_yard();
        wait(&mut play.game, 0.5, 0.0);
        // Turned round by so many of 48 steps, and tilted down by so many of 10.
        let see = |play: &mut Play, turn: usize, tilt: usize| {
            let mut chase = tango_core::chase::Chase::behind(&play.game.rover);
            chase.adjust(true, Vec2::new(turn as f32 / 48.0 * std::f32::consts::TAU / 0.005, tilt as f32 * 30.0), 0.0);
            let (mut eye, mut to) = (Vec3::ZERO, Vec3::ZERO);
            for _ in 0..30 {
                chase.follow(&play.game, 1.0 / 60.0);
                (eye, to) = chase.view(&play.game, 1.0 / 60.0);
            }
            play.view = (eye, (to - eye).normalize());
            look(play);
        };
        let letter = |slot: Slot| slot.name().as_bytes()[0] as char;
        let sweep = |play: &mut Play, says: &dyn Fn(&Play) -> char| -> Vec<String> {
            (0..10).map(|tilt| (0..48).map(|turn| (see(play, turn, tilt), says(play)).1).collect()).collect()
        };
        let turns = |rows: &[String], c: char| (0..48).filter(|&k| rows.iter().filter(|r| r.as_bytes()[k] == c as u8).count() >= 2).count();

        let i = tagged(&play.game.items, "jet-a").unwrap();
        let at = play.game.rover.pos.xz() + play.game.rover.forward().xz() * 0.85;
        let laid = Item::on_ground(ItemKind::PulseJet, &play.game.world, at.x, at.y, 0.0);
        play.game.items[i].stand(laid.pos, laid.rot);
        wait(&mut play.game, 0.3, 0.0);
        play.game.arm.chompy.start(Task::Fetch(i));
        wait(&mut play.game, 2.5, 0.0);
        let puts = sweep(&mut play, &|p| p.chomp.slot.map_or(if p.chomp.spot.is_some() { 'o' } else { '.' }, letter));
        println!("{}\n", puts.join("\n"));
        for side in ['l', 'r', 't'] {
            assert!(turns(&puts, side) >= 8, "{side} is hard to say:\n{}", puts.join("\n"));
        }
        assert!(puts.iter().any(|r| r.starts_with('o')), "no way to stow it from behind:\n{}", puts.join("\n"));

        for slot in [Slot::Left, Slot::Right, Slot::Tail] {
            play.game.arm.chompy.start(Task::Fit(slot));
            wait(&mut play.game, 3.0, 0.0);
            assert_eq!(play.game.items[i].fitted, Some(slot));
            let takes = sweep(&mut play, &|p| if p.chomp.item == Some((i, None)) { letter(slot) } else { '.' });
            println!("{}\n", takes.join("\n"));
            assert!(turns(&takes, letter(slot)) >= 4, "it is hard to get off again:\n{}", takes.join("\n"));
            assert!(takes[0].starts_with('.'), "looking ahead should not be asking for it back");
            play.game.arm.chompy.start(Task::Strip(i));
            wait(&mut play.game, 3.0, 0.0);
            assert_eq!(play.game.arm.chompy.task, Task::Carry);
        }
    }

    /// The wheels, the motor and the bed are always somewhere in the picture: each has to be there
    /// for the asking, and none of them asked for by somebody only driving about.
    #[test]
    fn the_rover_comes_to_pieces_only_when_a_piece_is_looked_at() {
        let mut play = fitting_yard();
        wait(&mut play.game, 0.5, 0.0);
        let see = |play: &mut Play, turn: usize, tilt: usize| {
            let mut chase = tango_core::chase::Chase::behind(&play.game.rover);
            chase.adjust(true, Vec2::new(turn as f32 / 48.0 * std::f32::consts::TAU / 0.005, tilt as f32 * 30.0), 0.0);
            let (mut eye, mut to) = (Vec3::ZERO, Vec3::ZERO);
            for _ in 0..30 {
                chase.follow(&play.game, 1.0 / 60.0);
                (eye, to) = chase.view(&play.game, 1.0 / 60.0);
            }
            play.view = (eye, (to - eye).normalize());
            look(play);
        };
        let asks = |play: &Play| play.chomp.item.and_then(|(i, _)| play.game.items[i].fitted);
        // As the view is when nobody has touched it, and turned about on the level.
        for turn in 0..48 {
            see(&mut play, turn, 0);
            assert_eq!(asks(&play), None, "asked for by looking about, {turn}");
        }
        let angles = |play: &mut Play| {
            let mut found = std::collections::BTreeMap::<&str, Vec<(usize, usize)>>::new();
            for (turn, tilt) in (0..48).flat_map(|turn| (0..10).map(move |tilt| (turn, tilt))) {
                see(play, turn, tilt);
                if let Some(slot) = asks(play) {
                    found.entry(slot.name()).or_default().push((turn, tilt));
                }
            }
            found
        };
        let mut found = angles(&mut play);
        assert!(!found.contains_key(Slot::Motor.name()));
        for slot in [Slot::Wheel(0), Slot::Wheel(1), Slot::Wheel(2), Slot::Wheel(3), Slot::Bed, Slot::Motor] {
            if slot == Slot::Motor {
                let bed = play.game.items.iter().position(|it| it.fitted == Some(Slot::Bed)).unwrap();
                assert!(play.game.remove(bed));
                found = angles(&mut play);
            }
            let ways = found.get(slot.name()).cloned().unwrap_or_default();
            assert!(ways.len() >= 3, "the {} is hard to ask for: {ways:?}", slot.name());
            // Off it comes with a tap, and with another back on where it was.
            let (turn, tilt) = ways[ways.len() / 2];
            see(&mut play, turn, tilt);
            let i = play.chomp.item.unwrap().0;
            for on in [false, true] {
                hands(&mut play, true, true, 1.0 / 60.0);
                hands(&mut play, false, false, 1.0 / 60.0);
                wait(&mut play.game, 4.5, 0.0);
                assert_eq!(play.game.items[i].fitted, on.then_some(slot), "{:?}", play.game.arm.chompy);
                see(&mut play, 0, 0);
            }
        }
        let start = play.game.rover.pos;
        wait(&mut play.game, 1.5, 0.6);
        assert!(play.game.rover.pos.distance(start) > 2.0, "it does not go any more");
    }

    /// From the outside driving view, tilted down with the mouse and nothing else.
    #[test]
    fn a_board_can_be_put_on_the_rack_from_the_driving_view() {
        let mut game = game_at(Vec2::new(2600.0, 2404.0), 1.57);
        game.siding.gaps.clear();
        wait(&mut game, 0.5, 0.0);
        let i = tagged(&game.items, "board-f").unwrap();
        let at = game.rover.pos.xz() + game.rover.forward().xz() * 0.95;
        let laid = Item::on_ground(ItemKind::Plank, &game.world, at.x, at.y, game.rover.heading() + 1.4);
        game.items[i].stand(laid.pos, laid.rot);
        wait(&mut game, 0.3, 0.0);
        game.arm.chompy.start(Task::Fetch(i));
        wait(&mut game, 3.0, 0.0);
        assert_eq!(game.arm.chompy.task, Task::Carry);
        let rack = tango_core::cargo::rack_centre(&game.rover);
        let mut chase = tango_core::chase::Chase::behind(&game.rover);
        let mut on_the_rack = |down: f32| {
            chase.adjust(true, Vec2::new(0.0, down), 0.0);
            let (mut eye, mut look) = (Vec3::ZERO, Vec3::ZERO);
            for _ in 0..60 {
                chase.follow(&game, 1.0 / 60.0);
                (eye, look) = chase.view(&game, 1.0 / 60.0);
            }
            place(&game, (eye, (look - eye).normalize())).is_some_and(|p| p.xz().distance(rack.xz()) < 0.3)
        };
        assert!(!on_the_rack(0.0), "looking at the road is not looking at the rack");
        let tilts: Vec<bool> = (0..12).map(|_| on_the_rack(25.0)).collect();
        assert!(tilts.iter().filter(|&&on| on).count() >= 3, "hard to aim at the rack: {tilts:?}");
    }

    #[test]
    fn tilting_mid_swing_changes_a_low_pass_into_a_lob() {
        const DT: f32 = 1.0 / 60.0;
        let throw = |camera, tilt| {
            let world = World::bench(tango_core::world::Surface::Asphalt, 0.0, 0.0);
            let mut play = Play::new(Game::in_world(Arc::new(world), Vec2::splat(1000.0), 0.0), true);
            wait(&mut play.game, 0.5, 0.0);
            let r = &play.game.rover;
            let at = r.pos + r.rot * play.game.arm.spec.base + r.forward() * 0.55;
            let ball = play.game.items.len();
            play.game.items.push(Item::on_ground(ItemKind::Ball, &play.game.world, at.x, at.z, 0.0));
            let step = |play: &mut Play, tap, down| {
                play.chase.follow(&play.game, DT);
                play.view = if play.cam == crate::CamMode::Mount {
                    let r = &play.game.rover;
                    let (aim, _) = play.mount.view(r.rot, DT);
                    (r.pos + r.rot * r.spec.lens(), aim * Vec3::NEG_Z)
                } else {
                    let (eye, target) = play.chase.view(&play.game, DT);
                    (eye, (target - eye).normalize())
                };
                look(play);
                hands(play, tap, down, DT);
                play.game.tick(&Controls::default(), DT);
            };
            step(&mut play, true, true);
            for _ in 0..120 {
                step(&mut play, false, false);
            }
            assert_eq!(play.game.arm.chompy.task, Task::Carry);
            play.cam = camera;
            step(&mut play, true, true);
            for _ in 0..120 {
                step(&mut play, false, true);
                if matches!(play.game.arm.chompy.task, Task::Swing(_)) {
                    break;
                }
            }
            let motion = Vec2::new(0.0, tilt);
            if camera == crate::CamMode::Mount {
                play.mount.look(motion, 0.0);
            } else {
                play.chase.adjust(true, motion, 0.0);
            }
            // Release on the same outward stroke in every case.
            let mut preview = None;
            for frame in 0..38 {
                step(&mut play, false, true);
                if frame == 15 {
                    let forecast = play.game.throw_guide().unwrap();
                    assert!(forecast.wait > 0.3);
                    preview = forecast.contact;
                }
            }
            let guide = play.game.throw_guide().unwrap();
            assert_eq!(guide.wait, 0.);
            let impact = guide.contact.unwrap().0;
            let expected = preview.unwrap().0;
            let from = play.game.rover.pos;
            step(&mut play, false, false);
            assert!(play.game.arm.held.is_none());
            assert!(play.game.throw_guide().is_none());
            let mut peak = 0.0f32;
            let mut landed = None;
            for _ in 0..95 {
                step(&mut play, false, false);
                let it = &play.game.items[ball];
                if it.pos.y <= play.game.world.height(it.pos.x, it.pos.z) + it.half.y { landed.get_or_insert(it.pos); }
                peak = peak.max(it.pos.y - from.y);
            }
            let actual = landed.unwrap().xz();
            assert!(impact.xz().distance(actual) < 0.1);
            assert!(expected.xz().distance(actual) < 0.55);
            (peak, from.z - play.game.items[ball].pos.z)
        };
        for camera in [crate::CamMode::Chase, crate::CamMode::Mount] {
            let low = throw(camera, 125.0);
            let lob = throw(camera, -62.5);
            assert!(lob.0 > low.0 + 0.8 && low.1 > lob.1 + 0.8 && lob.1 > 1.0, "{low:?} {lob:?}");
        }
    }

    /// The one button at the lever: held it winds and turns, let go it throws, and with the
    /// driver called away it does neither.
    #[test]
    fn the_button_winds_the_fling_and_lets_it_go() {
        let mut play = Play::new(game_at(Vec2::new(2300.0, 2300.0), 0.0), true);
        let rig = play.game.fling.rig.unwrap();
        let bag = tagged(&play.game.items, "sandbag-a").unwrap();
        let ahead = play.game.fling.facing();
        let out = Vec3::new(ahead.sin(), 0.0, -ahead.cos());
        let at = rig.post() - out * 0.85;
        play.game.place_rover(Vec2::new(at.x, at.z), ahead);
        wait(&mut play.game, 0.5, 0.0);
        let eye = play.game.rover.pos + Vec3::Y - out * 2.4;
        let level = (out - Vec3::Y * 0.19).normalize();
        let hold = |play: &mut Play, frames: usize, fresh: bool, aside: f32| {
            play.view = (eye, Quat::from_rotation_y(-aside) * level);
            for k in 0..frames {
                look(play);
                hands(play, fresh && k == 0, true, 1.0 / 60.0);
                play.game.tick(&Controls::default(), 1.0 / 60.0);
            }
        };
        hold(&mut play, 150, true, 0.0);
        assert!(play.game.fling.notches >= 3, "{:?}", play.game.arm.chompy);
        let_go(&mut play);
        assert!(!play.game.winding() && play.game.fling.notches == 0 && play.game.in_flight().is_none());
        wait(&mut play.game, 1.0, 0.0);
        hold(&mut play, 240, true, 0.0);
        // Held on, and looking off to the right.
        hold(&mut play, 120, false, 0.5);
        assert!((play.game.fling.yaw - 0.5).abs() < 0.05, "{}", play.game.fling.yaw);
        hands(&mut play, false, false, 1.0 / 60.0);
        wait(&mut play.game, 1.5, 0.0);
        let went = (play.game.items[bag].pos - rig.floor).with_y(0.0);
        assert!(went.length() > 15.0, "{went}");
        assert!(went.angle_between(Quat::from_rotation_y(-0.5) * out) < 0.1, "not where the driver was looking: {went}");
        // Again at once, with the platform still coming down: he has the lever, and not the ground.
        assert!(play.game.fling_lever().is_none());
        let from = play.game.rover.pos;
        hold(&mut play, 360, true, 0.0);
        assert!(play.game.fling.notches > 0 && play.game.rover.pos.distance(from) < 0.1, "{:?}", play.game.arm.chompy);
    }
}
