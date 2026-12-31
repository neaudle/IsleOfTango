// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Everybody takes up room, whatever they are doing. Two who would walk into
//! one another each lean a little to their own right and go by without
//! breaking step. Whoever is stood still is gone round. Two who touch all the
//! same are solid, and the lighter of them gives more. Run into somebody and
//! what the pair of you were carrying has to go somewhere: `balance` says
//! who keeps their feet.
//!
//! No activity needs a rule of its own for this. One that has its feet doing
//! something new only has to say so in [`on_the_move`].

use super::way::over_rail;
use super::*;

/// How far off anybody looks out for the next person, m, and how long
/// before they would meet, s.
pub(super) const LOOKS_OUT: f32 = 3.5;
const SOON: f32 = 1.8;
/// Daylight they like to leave between them, m.
const DAYLIGHT: f32 = 0.12;
/// Nearer to dead ahead than this and they keep to the right, m.
const DEAD_AHEAD: f32 = 0.06;
/// How fast two who are touching come apart, m/s.
const PARTS: f32 = 2.6;
/// Coming together faster than this is a collision, if one of them is
/// running, and a change of pace of this much takes some catching, m/s.
const RUNS_INTO: f32 = 2.2;
const STAGGERS: f32 = 1.3;
/// Held up this long, s, they turn sideways and squeeze by. However many are
/// in the way, nobody is kept from their own front door.
const SQUEEZES: std::ops::Range<f32> = 1.0..3.5;
/// How fast somebody lying across somebody else is rolled off them, m/s.
const ROLLS_OFF: f32 = 0.9;

impl Resident {
    /// Half as wide as they are, elbows and all, m.
    pub fn girth(&self) -> f32 {
        0.19 * self.build.height * self.build.bulk
    }

    fn going(&self) -> Vec2 {
        dir(self.heading) * self.speed
    }
}

/// There to be bumped into.
fn solid(p: &Resident) -> bool {
    p.outdoors() && p.doing != Doing::Riding && !(p.doing == Doing::Swinging && p.body.is_some())
}

/// Going somewhere on their own feet, so that they can go round. Everybody
/// else is planted where they are.
fn on_the_move(p: &Resident) -> bool {
    if p.body.is_some() {
        return false;
    }
    let going = matches!(p.doing, Doing::Walking | Doing::Carrying | Doing::Fetching | Doing::Football | Doing::Kicking(_) | Doing::Chasing | Doing::Boarding | Doing::ToRover | Doing::ToPush);
    going || matches!(p.doing, Doing::Cheering(_)) && p.game.is_some()
}

/// What two of them take up between them, less when one has been held up long
/// enough to turn sideways.
fn room(a: &Resident, b: &Resident) -> f32 {
    let held_up = (a.stuck.max(b.stuck) - SQUEEZES.start) / (SQUEEZES.end - SQUEEZES.start);
    (a.girth() + b.girth()) * (1.0 - held_up.clamp(0.0, 1.0))
}

/// Every two people out of doors within `far` of one another, where at least
/// one of them has their turn now.
pub(super) fn pairs(people: &[Resident], far: f32) -> Vec<(usize, usize)> {
    let square = |p: &Resident| ((p.pos.x / far).floor() as i32, (p.pos.z / far).floor() as i32);
    let about: Vec<(usize, (i32, i32))> = people.iter().enumerate().filter(|(_, p)| p.outdoors()).map(|(i, p)| (i, square(p))).collect();
    let mut out = Vec::new();
    for (n, &(i, at)) in about.iter().enumerate() {
        for &(k, to) in &about[n + 1..] {
            let (a, b) = (&people[i], &people[k]);
            let due = a.turn.lives > 0.0 || b.turn.lives > 0.0;
            if due && at.0.abs_diff(to.0) <= 1 && at.1.abs_diff(to.1) <= 1 && a.pos.distance_squared(b.pos) < far * far {
                out.push((i, k));
            }
        }
    }
    out
}

/// Look out for each other, and stay out of each other.
pub(super) fn step(people: &mut [Resident], world: &World) {
    for p in people.iter_mut().filter(|p| p.turn.lives > 0.0) {
        (p.behind, p.gives) = (None, Vec2::ZERO);
    }
    for (i, k) in pairs(people, LOOKS_OUT) {
        let (head, tail) = people.split_at_mut(k);
        let (a, b) = (&mut head[i], &mut tail[0]);
        if !solid(a) || !solid(b) {
            continue;
        }
        let (gone_a, gone_b) = (make_way(a, b, world), make_way(b, a, world));
        a.gives += gone_a;
        b.gives += gone_b;
        let deep = room(a, b) - a.at().distance(b.at());
        if deep > 0.0 && !run_into(a, b, world) {
            come_apart(a, b, deep, world);
        }
    }
}

/// How `p` leans to go by `q`, as a pace to one side, m/s.
fn make_way(p: &mut Resident, q: &Resident, world: &World) -> Vec2 {
    // In a game they are after the same ball, and get in the way on purpose,
    // until it is in: then whoever is making something of it is left the room.
    let made_up = |p: &Resident| matches!(p.doing, Doing::Cheering(_) | Doing::Sunk(_));
    let tussle = p.game.is_some() && q.game.is_some() && !made_up(p) && !made_up(q);
    if p.turn.lives == 0.0 || !on_the_move(p) || tussle {
        return Vec2::ZERO;
    }
    let (rel, on) = (q.at() - p.at(), dir(p.heading));
    let wants = room(p, q) + DAYLIGHT;
    // Stood on the next corner of the way: that is corner enough.
    if let [next, then, ..] = p.path[..]
        && !on_the_move(q)
        && next.distance(q.at()) < wants
        && rel.length() < wants + 0.6
        && !over_rail(world, p.at(), then)
    {
        p.path.remove(0);
    }
    if rel.dot(on) <= 0.0 {
        return Vec2::ZERO;
    }
    let theirs = if on_the_move(q) { q.going() } else { Vec2::ZERO };
    let v = on * p.speed.max(0.5 * p.pace()) - theirs;
    if v.length() < 0.3 {
        return Vec2::ZERO;
    }
    let t = rel.dot(v) / v.length_squared();
    let miss = rel - v * t;
    let short = wants - miss.length();
    if !(0.0..SOON).contains(&t) || short <= 0.0 {
        return Vec2::ZERO;
    }
    // It comes out the same for both of them, so they go to opposite sides.
    let right = on.perp();
    let off = miss.dot(right);
    let side = if off > DEAD_AHEAD { -1.0 } else { 1.0 };
    // Half of it is the other's to do, if they can see it coming.
    let both = theirs.length() > 0.2 && rel.dot(dir(q.heading)) < 0.0;
    let near = short * if both { 0.5 } else { 1.0 };
    let ways = [(side, near), (-side, wants + off.abs())];
    let open = |by: f32| p.can_stand(world, p.at() + right * by) && !over_rail(world, p.at(), p.at() + right * by);
    let way = ways.into_iter().find(|(side, by)| open(side * by.max(0.15)));
    way.map_or(Vec2::ZERO, |(side, by)| right * side * (by / t.max(0.3)).min(0.6 * p.pace()))
}

/// Two who came together at a run. True if that put either off balance.
fn run_into(a: &mut Resident, b: &mut Resident, world: &World) -> bool {
    let out = (a.at() - b.at()).normalize_or(Vec2::X);
    let closing = (b.going() - a.going()).dot(out);
    if a.body.is_some() || b.body.is_some() || closing < RUNS_INTO || a.hurry.max(b.hurry) < 1.5 {
        return false;
    }
    let (ma, mb) = (balance::mass(&a.build), balance::mass(&b.build));
    let (at_a, at_b) = (a.pos, b.pos);
    let mut any = false;
    for (p, out, share, other) in [(a, out, mb / (ma + mb), at_b), (b, -out, ma / (ma + mb), at_a)] {
        let shove = closing * share;
        // Whoever has their hands full of something keeps hold of it.
        if shove < STAGGERS || !(on_the_move(p) || matches!(p.doing, Doing::At(_) | Doing::Pause(_))) {
            continue;
        }
        let next = p.game.is_some().then_some(Doing::Football);
        let on = p.going() + out * shove;
        balance::unbalance(p, world, Vec2::ZERO, on, balance::Culprit::Neighbour(other));
        p.after = next;
        any = true;
    }
    any
}

/// Shoulder to shoulder is as near as they get.
fn come_apart(a: &mut Resident, b: &mut Resident, deep: f32, world: &World) {
    let out = (a.at() - b.at()).normalize_or(Vec2::X);
    // Only just up again, they shuffle clear of whoever is beside them.
    let free = |p: &Resident| on_the_move(p) || matches!(p.doing, Doing::Pause(_));
    let (free_a, free_b) = (free(a), free(b));
    let (ma, mb) = (balance::mass(&a.build), balance::mass(&b.build));
    let share = |free: bool, other: bool, theirs: f32| if !free { 0.0 } else if !other { 1.0 } else { theirs / (ma + mb) };
    // Two going the same way fall into file: whoever is a step behind eases
    // off, or they would shoulder one another along the whole road.
    let on = dir(a.heading);
    if a.doing == Doing::Walking && b.doing == Doing::Walking && on.dot(dir(b.heading)) > 0.7 {
        let (back, ahead) = if out.dot(on) < 0.0 { (&mut *a, &*b) } else { (&mut *b, &*a) };
        let pace = ahead.speed * 0.7;
        if back.turn.lives > 0.0 {
            back.behind = Some(back.behind.map_or(pace, |p| p.min(pace)));
        }
    }
    if a.body.is_some() || b.body.is_some() {
        // On the ground it is the ones who are down who come apart. Somebody
        // on their feet is over the top of them, or steps back.
        for (p, out) in [(&mut *a, out), (&mut *b, -out)] {
            balance::roll(p, world, out * (0.5 * deep).min(ROLLS_OFF * p.turn.lives));
        }
    }
    for (p, out, share) in [(a, out, share(free_a, free_b, mb)), (b, -out, share(free_b, free_a, ma))] {
        // Between turns they are left alone: theirs is coming.
        let lives = p.turn.lives;
        let by = out * (deep * share).min(PARTS * lives);
        if by == Vec2::ZERO {
            continue;
        }
        p.shift(world, by);
        if by.dot(dir(p.heading)) < -0.3 * p.speed * lives && p.game.is_none() {
            // Walking takes one of these off again.
            p.stuck += 2.0 * lives;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_child_who_runs_into_somebody_big_gets_the_worst_of_it() {
        let world = World::bench(crate::world::Surface::Grass, 0.0, 0.0);
        let everybody = crate::island::people(&World::new(42));
        let stand = |p: &Resident, x: f32| {
            let mut p = p.clone();
            (p.doing, p.heading) = (Doing::Walking, std::f32::consts::FRAC_PI_2);
            p.pos = Vec3::new(1000.0 + x, world.height(1000.0 + x, 1000.0), 1000.0);
            p
        };
        let mut big = stand(everybody.iter().max_by(|a, b| balance::mass(&a.build).total_cmp(&balance::mass(&b.build))).unwrap(), 0.3);
        let mut small = stand(everybody.iter().find(|p| p.young).unwrap(), 0.0);
        // At a walk they only touch.
        small.speed = 1.2;
        assert!(!run_into(&mut small, &mut big, &world));
        (small.speed, small.hurry) = (2.6, 2.7);
        assert!(run_into(&mut small, &mut big, &world));
        assert!(balance::loose(&small) && !balance::loose(&big), "{:?} and {:?}", small.doing, big.doing);
        for _ in 0..480 {
            if balance::loose(&small) {
                balance::step(&mut small, &world, &mut [], &mut [], crate::rover::STEP);
            }
        }
        assert!(!balance::loose(&small), "still {:?}", small.doing);
        assert!(small.at().x < big.at().x, "through and out of the other side");
    }
}
