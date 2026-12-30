// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a neighbour does for a rover with their own two hands: tips it back
//! onto its wheels, winds some charge into it, puts their weight behind it
//! when it is stuck, and fixes something of theirs on it by way of thanks.

use super::*;
use crate::game::events::BotEvent::SetUp;
use crate::game::events::PeopleEvent::{Charged, Gifted, Pushed, Righted};

/// What one winding of a crank pack puts back, Wh, and the seconds at the
/// crank it takes. A fifth of a stock battery: enough to reach a post.
pub const CRANK_WH: f32 = 48.0;
pub const CRANK: f32 = 9.0;
/// How long a rover has to spin its wheels on the spot before somebody
/// nearby takes it for stuck, s, and how near they have to be, m.
pub const BOGGED: f32 = 3.0;
pub const PUSH_RANGE: f32 = 30.0;
/// What an islander of ordinary build puts into a shove without bracing
/// for it, N. They could lift the machine; this is what moves it without
/// throwing it.
pub const PUSH: f32 = 170.0;
/// How far they will walk it before letting it go, m.
const PUSH_FAR: f32 = 5.0;

/// A shove for a stuck rover, from the decision to the last of it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Push {
    /// Which way they are pushing it: 1 from behind, -1 from the nose.
    pub way: f32,
    /// Where it stood when they put their hands on it.
    from: Vec2,
    /// Seconds the driver has left them leaning on a machine that is not trying.
    slack: f32,
}

impl Default for Push {
    fn default() -> Push {
        Push { way: 1.0, from: Vec2::ZERO, slack: 0.0 }
    }
}

/// Where a crank pack's lead plugs in, in the rover's own frame: low on
/// the left flank, between the wheels.
pub fn socket(spec: &crate::rover::RoverSpec) -> Vec3 {
    let h = spec.body_half;
    spec.body_offset + Vec3::new(-h.x, -0.3 * h.y, 0.0)
}

/// The middle of whichever end of the rover a push from `way` lands on,
/// and the level direction the push goes.
fn push_panel(rover: &Rover, way: f32) -> (Vec3, Vec2) {
    let spec = &rover.spec;
    let panel = rover.pos + rover.rot * (spec.body_offset + Vec3::new(0.0, 0.2 * spec.body_half.y, spec.end(if way > 0.0 { crate::kit::End::Tail } else { crate::kit::End::Nose })));
    (panel, (rover.forward().xz() * way).normalize_or_zero())
}

/// Busy with the machine itself, so nothing it does will be news to them.
pub(super) fn hands_on(p: &Resident) -> bool {
    matches!(p.doing, Doing::ToRover | Doing::Righting(_) | Doing::Gifting(_) | Doing::Charging(_) | Doing::Pushing(_))
}

/// Whoever is nearest goes to a rover that is lying over or spinning its wheels.
pub(super) fn call(people: &mut [Resident], a: &Around) {
    let nearest = |people: &[Resident], at: Vec3, fit: &dyn Fn(usize, &Resident) -> bool| {
        let near = |p: &Resident| p.at().distance(at.xz());
        let fit = people.iter().enumerate().filter(|(i, p)| p.free() && p.cross == 0.0 && near(p) < PUSH_RANGE && fit(*i, p));
        fit.min_by(|x, y| near(x.1).total_cmp(&near(y.1))).map(|(i, _)| i)
    };
    // One neighbour goes to a rover lying on its side.
    let downed = if a.over > 1.5 && !a.rover.flooded && !people.iter().any(enough::roused) {
        Some((a.rover.pos, false))
    } else {
        a.bot.as_deref().filter(|b| a.bot_over > 2.5 && !b.flooded).map(|b| (b.pos, true))
    };
    if let Some((at, bot)) = downed
        && !people.iter().any(|p| matches!(p.doing, Doing::ToRover | Doing::Righting(_)))
        && let Some(i) = nearest(people, at, &|_, p| (bot || !p.sour()) && (p.pos.y - at.y).abs() < 6.0)
    {
        people[i].doing = Doing::ToRover;
        people[i].helps_bot = bot;
    }
    // And one puts both hands to a rover that is spinning its wheels on the
    // spot. Nobody who is sore at it over a wall, and not through the rain.
    let r = &*a.rover;
    let stuck = a.bogged > BOGGED && !r.tipped() && !r.flooded && a.arm.bite.is_none() && r.throttle.abs() > 0.3;
    if stuck
        && !people.iter().any(|p| matches!(p.doing, Doing::ToPush | Doing::Pushing(_)))
        && let Some(i) = nearest(people, r.pos, &|i, p| {
            !p.sour() && !p.sheltering && p.put_off == 0.0 && (p.pos.y - r.pos.y).abs() < 4.0 && a.sore.get(i).copied().flatten().is_none()
        })
    {
        let p = &mut people[i];
        p.doing = Doing::ToPush;
        p.push = Push { way: r.throttle.signum(), ..Default::default() };
        p.on_way = 0.0;
    }
}

/// Walk to `stand`, off the `out` side of a rover, and face the machine:
/// round the end of it from the far side, and never through it. True once
/// they are there and have turned to `face`.
pub(super) fn round_to(p: &mut Resident, world: &World, rover: &Rover, stand: Vec2, out: Vec2, face: impl Fn(Vec2) -> Vec2, dt: f32) -> bool {
    let at = rover.pos.xz();
    let me = p.at() - at;
    if me.dot(out) < 0.2 {
        let across = Vec2::new(-out.y, out.x);
        let side = if me.dot(across) < 0.0 { -1.0 } else { 1.0 };
        p.walk(world, at + across * side * (p.radius() + 0.75) + out * 0.35, 0.1, dt);
        return false;
    }
    p.walk(world, stand, 0.15, dt) && p.turn(heading_to(face(p.at())), dt).abs() < 0.25
}

/// Go round to something fixed to the rover, on the side of it that faces `out`.
fn beside(p: &mut Resident, a: &Around, spot: Vec3, out: Vec2, dt: f32) -> bool {
    let stand = spot.xz() + out * (p.radius() + 0.3);
    round_to(p, a.world, a.rover, stand, out, |me| spot.xz() - me, dt)
}

/// Down beside it with both hands to one spot on it. How far down that is,
/// and whether they have got there.
fn work_at(p: &mut Resident, spot: Vec3, dt: f32) -> (f32, bool) {
    p.gaze = Some(spot);
    p.turn(heading_to(spot.xz() - p.at()), dt);
    p.reach = Some(spot);
    let crouch = p.stoop(spot.y);
    (crouch, (p.crouch - crouch).abs() < 0.12)
}

/// One step of any of it, `gift` being what they mean to give it, if
/// anything. Returns how far down they are.
pub(super) fn step(p: &mut Resident, me: usize, a: &mut Around, gift: Option<Keepsake>, dt: f32, events: &mut Vec<Event>) -> f32 {
    match p.doing {
        Doing::ToRover => {
            let r: &Rover = match a.bot.as_deref() {
                Some(bot) if p.helps_bot => bot,
                _ => a.rover,
            };
            p.gaze = Some(r.pos);
            if !r.tipped() || r.pos.xz().distance(p.at()) > 45.0 || r.flooded {
                p.doing = Doing::Pause(0.0);
            } else if p.walk(a.world, r.pos.xz(), 0.75, dt) {
                p.doing = Doing::Righting(0.0);
            }
            return 0.0;
        }
        Doing::Righting(t) => {
            right(p, me, a, t, dt, events);
            return 0.85;
        }
        _ => {}
    }
    p.target = None;
    p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
    let near = a.rover.pos.xz().distance(p.at());
    let steady = a.rover.vel.length() < 0.6 && !a.rover.flooded;
    match p.doing {
        Doing::ToGift => {
            p.on_way += dt;
            match gift {
                // Something is in the way that they cannot get round. Later, then.
                Some(_) if p.on_way > 14.0 => {
                    p.put_off = 25.0;
                    p.doing = Doing::Pause(0.0);
                }
                Some(k) if a.standing() && near < 14.0 => {
                    // Round to whichever side of it the thing goes on.
                    let spot = a.rover.pos + a.rover.rot * k.mount(&a.rover.spec);
                    if beside(p, a, spot, (spot - a.rover.pos).xz().normalize_or_zero(), dt) {
                        p.doing = Doing::Gifting(0.0);
                    }
                }
                // It drove off before they got there. Another time.
                _ => p.doing = Doing::Pause(0.0),
            }
            0.0
        }
        Doing::Gifting(t) => {
            p.speed = 0.0;
            let Some(k) = gift.filter(|_| a.rover.vel.length() < 0.6 && near < 2.2) else {
                p.doing = Doing::Pause(0.0);
                return 0.0;
            };
            let (crouch, ready) = work_at(p, a.rover.pos + a.rover.rot * k.mount(&a.rover.spec), dt);
            p.doing = Doing::Gifting(t + if ready { dt } else { 0.0 });
            if t > 2.2 {
                events.push(Event::People(Gifted(me)));
                // Stand back and look at it.
                p.doing = Doing::Thanking(0.0);
            }
            crouch
        }
        Doing::ToCharge => {
            p.on_way += dt;
            let spot = a.rover.pos + a.rover.rot * socket(&a.rover.spec);
            if !steady || a.rover.tipped() || near > 20.0 || p.on_way > 20.0 {
                // It drove off, or there is no getting to it.
                p.doing = Doing::Pause(0.0);
            } else if beside(p, a, spot, (a.rover.rot * Vec3::NEG_X).xz().normalize_or_zero(), dt) {
                p.doing = Doing::Charging(0.0);
            }
            0.0
        }
        Doing::Charging(t) => {
            p.speed = 0.0;
            if !steady || near >= 2.2 || t >= CRANK {
                if t > 0.0 {
                    events.push(Event::People(Charged(me)));
                }
                // Stand back and see whether it perks up.
                p.doing = if t >= CRANK { Doing::Thanking(0.0) } else { Doing::Pause(0.0) };
                return 0.0;
            }
            let (crouch, ready) = work_at(p, a.rover.pos + a.rover.rot * socket(&a.rover.spec), dt);
            if ready {
                // What the pack holds goes in at the rate the crank turns.
                a.rover.battery_wh = (a.rover.battery_wh + CRANK_WH * dt / CRANK).min(a.rover.spec.battery_wh);
                p.cranked = Some(a.today());
                p.doing = Doing::Charging(t + dt);
            }
            crouch
        }
        Doing::ToPush => {
            p.on_way += dt;
            let (panel, fwd) = push_panel(a.rover, p.push.way);
            if a.rover.tipped() || a.rover.flooded || near > PUSH_RANGE + 8.0 || a.bogged == 0.0 {
                // It got itself out, or went over: nothing to push.
                p.doing = Doing::Pause(0.0);
            } else if p.on_way > 18.0 {
                // No getting round to it. Leave it a while.
                p.put_off = 25.0;
                p.doing = Doing::Pause(0.0);
            } else if round_to(p, a.world, a.rover, panel.xz() - fwd * (p.radius() + 0.2), -fwd, |_| fwd, dt) {
                // Round at the end it is trying to get away from.
                p.push = Push { from: a.rover.pos.xz(), slack: 0.0, ..p.push };
                p.doing = Doing::Pushing(0.0);
            }
            0.0
        }
        Doing::Pushing(t) => push(p, me, a, t, dt, events),
        _ => 0.0,
    }
}

/// Both hands under the low side, and up it comes.
fn right(p: &mut Resident, me: usize, a: &mut Around, t: f32, dt: f32, events: &mut Vec<Event>) {
    let r: &mut Rover = match a.bot.as_deref_mut() {
        Some(bot) if p.helps_bot => bot,
        _ => a.rover,
    };
    p.speed = 0.0;
    p.gaze = Some(r.pos);
    p.reach = Some(r.pos);
    p.turn(heading_to(r.pos.xz() - p.at()), dt);
    p.doing = Doing::Righting(t + dt);
    let up = r.up();
    if up.y > 0.9 && r.ang.length() < 0.8 {
        // And a boot to the worst of its wheels, while they are down there.
        r.true_wheel(0.09);
        events.push(if p.helps_bot { Event::Bot(SetUp(me)) } else { Event::People(Righted(me)) });
        p.doing = Doing::Pause(-1.0);
    } else if t > 7.0 || r.pos.xz().distance(p.at()) > 1.6 {
        p.doing = Doing::Pause(0.0);
    } else if t > 0.6 {
        // Heave it off its side, then ease it down onto its wheels: let go at
        // the top and it rolls straight over onto the other one.
        let over = up.cross(Vec3::Y);
        let left = if up.y > 0.0 { over.length().min(1.0) } else { 1.0 };
        r.twist += over.normalize_or_zero() * 95.0 * left - r.ang * (9.0 + 24.0 * (1.0 - left));
        r.push += Vec3::Y * 80.0 * left;
    }
}

/// Keep up with it a step at a time, hands on the panel and leaning in.
fn push(p: &mut Resident, me: usize, a: &mut Around, t: f32, dt: f32, events: &mut Vec<Event>) -> f32 {
    let way = p.push.way;
    let (panel, fwd) = push_panel(a.rover, way);
    let stand = panel.xz() - fwd * (p.radius() + 0.2);
    let trying = a.rover.throttle * way > 0.3;
    p.push.slack = if trying { 0.0 } else { p.push.slack + dt };
    let moved = a.rover.pos.xz().distance(p.push.from);
    let off = p.at().distance(stand);
    let along = a.rover.vel.dot(a.rover.forward()) * way;
    if a.rover.tipped() || a.rover.flooded || off > 0.9 || p.push.slack > 2.5 || a.rover.throttle * way < -0.3 {
        // It went over, got away from them or stopped trying: hands off.
        if moved > 1.0 {
            events.push(Event::People(Pushed(me)));
        }
        p.doing = Doing::Pause(0.0);
        return 0.0;
    }
    if (a.bogged == 0.0 && moved > 0.6) || moved > PUSH_FAR {
        // Away it goes. Stand and watch it.
        events.push(Event::People(Pushed(me)));
        p.put_off = 6.0;
        p.doing = Doing::Thanking(0.0);
        // All their weight was on it, and it is not there any more.
        if along > 0.5 {
            balance::unbalance(p, a.world, fwd * 0.07 * p.build.height, fwd * along, balance::Culprit::Nobody);
            p.after = Some(Doing::Thanking(0.0));
        }
        return 0.0;
    }
    if t > 14.0 {
        // It is not coming out this way. Enough.
        if moved > 1.0 {
            events.push(Event::People(Pushed(me)));
        } else {
            p.shrug = 1.9;
        }
        p.put_off = 40.0;
        p.doing = Doing::Pause(0.0);
        return 0.0;
    }
    if off > 0.05 {
        p.walk(a.world, stand, 0.05, dt);
    } else {
        p.speed = (p.speed - 6.0 * dt).max(0.0);
    }
    p.turn(heading_to(fwd), dt);
    p.gaze = Some(panel + Vec3::new(fwd.x, 0.0, fwd.y) * 2.0);
    p.reach = Some(panel);
    let crouch = 0.45;
    if trying && off < 0.45 && (p.crouch - crouch).abs() < 0.12 {
        // As hard as it takes to bring it up to a walk, and no harder.
        let ease = (1.0 - along / (0.8 * p.pace())).clamp(0.0, 1.0);
        let f = a.rover.forward() * way * PUSH * p.build.bulk * ease;
        a.rover.shove(panel, f);
    }
    p.doing = Doing::Pushing(t + dt);
    crouch
}
