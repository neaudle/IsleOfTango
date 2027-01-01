// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Football on the green. While there is a ball there and light to see it by, the
//! sun's or a street lamp's (`lamps.rs`), the children come out to it (`Act::Football`). Whoever is there falls into two sides and plays with the ball that is really there. A kick
//! gives it a speed; where it goes after that is up to the grass, the slope,
//! the posts, somebody's shins and any rover in the way (`cargo/round.rs`).
//!
//! Nobody here has a word with the rover about it. A goal is a goal whoever
//! touched it last. If the ball goes off on somebody's rack the game stops
//! until it comes back, and it is worth having back.
//!
//! [`Kickabouts::step`] watches each ball and tells everybody playing what to
//! make for. [`step`] is one of them doing it.

use super::*;
use crate::cargo::ItemKind;

/// Somewhere marked out for it.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Pitch {
    /// The ball that lives there, by its tag.
    #[serde(skip_deserializing)]
    pub ball: &'static str,
    pub centre: Vec2,
    /// Unit vector from the first side's goal to the other's.
    pub along: Vec2,
}

/// Half the length and half the width that is played on, m.
pub const HALF: Vec2 = Vec2::new(9.0, 5.6);
/// From the middle of a goal to either post, m.
pub const POST: f32 = 1.4;
/// How tall the posts are. Over them is over, m.
pub const TALL: f32 = 1.3;

/// Further from the middle than this, nobody goes after it, m.
const FAR: f32 = 30.0;
/// Near enough to have a go at goal, m.
const SHOOT: f32 = 7.5;
/// Seconds from the start of a swing to the boot being on it, and to being
/// back on both feet.
pub const STRIKE: f32 = 0.16;
pub const SWING: f32 = 0.44;
/// Seconds of making a fuss about a goal.
const FUSS: f32 = 2.8;
/// Without a touch for this long they hack at it from anywhere, s.
const SCRAMBLE: f32 = 2.5;
/// Seconds it has to be gone before anybody is glad to see it again.
const MISSED: f32 = 6.0;
/// How far off the green a child goes for it, m. Further, and it is for whoever finds it.
const OVERLOOKED: f32 = 80.0;
/// How many can play, and how many goals before they have had enough of it for
/// a while, island seconds.
const PLACES: usize = 6;
const ENOUGH: u32 = 3;
const TIRED: f64 = 3.0 * 3600.0;
/// Nobody waits longer than this for a ball that has gone, s.
const PATIENCE: f32 = 90.0;
/// Hours of the day that children are let out to play. The dark usually sends
/// them in long before the second of them.
const OUT: std::ops::Range<f64> = 9.0..21.5;

impl Pitch {
    /// Along the pitch and across it, from the middle.
    pub fn local(&self, at: Vec2) -> Vec2 {
        let d = at - self.centre;
        Vec2::new(d.dot(self.along), d.dot(self.along.perp()))
    }

    pub fn at(&self, local: Vec2) -> Vec2 {
        self.centre + self.along * local.x + self.along.perp() * local.y
    }

    /// The middle of the goal a side is trying to get it into.
    fn goal(&self, side: usize) -> Vec2 {
        self.at(Vec2::X * HALF.x * way(side))
    }
}

/// A number from 0 to 1: how true a kick is, and what they make up their mind to do.
fn chance(i: usize, k: usize, clock: f64, salt: u32) -> f32 {
    let mut n = (i as u32).wrapping_mul(374_761_393) ^ (k as u32).wrapping_mul(668_265_263) ^ ((clock / 600.0) as u32).wrapping_mul(2_246_822_519) ^ salt.wrapping_mul(3_266_489_917);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

/// Which way a side is playing.
fn way(side: usize) -> f32 {
    if side == 0 { 1.0 } else { -1.0 }
}

/// Who had the last touch.
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Touch {
    Boot(usize),
    Rover,
}

/// What one of them is up to this moment.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Go {
    pub side: usize,
    ball: usize,
    /// Where to be, and how fast to get there.
    to: Vec2,
    hurry: f32,
    /// What the ball will be given, if they are in reach of it.
    kick: Option<Vec3>,
    /// The swing under way.
    swing: Vec3,
    /// It connected.
    struck: bool,
    /// Seconds before they can have another go.
    rest: f32,
}

/// The game at one pitch.
#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Match {
    pub pitch: Pitch,
    ball: Option<usize>,
    /// Goals today, and which day that is.
    pub score: [u32; 2],
    day: u32,
    /// How many of today's went in off the rover.
    pub rover_goals: u32,
    /// Who is on which side.
    sides: Vec<(usize, usize)>,
    pub last: Option<Touch>,
    /// Where the ball was and how it was going a step ago.
    was: (Vec3, Vec3),
    /// Seconds since anybody had a touch.
    quiet: f32,
    /// Seconds of fuss left over the last goal, and whether it still has to
    /// come back to the middle.
    fuss: f32,
    restart: bool,
    /// Seconds it has been out of reach.
    missing: f32,
    /// They have had enough of it until then, and goals so far towards that.
    tired: f64,
    goals: u32,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Kickabouts {
    pub all: Vec<Match>,
    /// Who has gone for a ball that got away.
    #[serde(default)]
    fetching: crate::errand::Errands,
}

#[derive(serde::Deserialize)]
pub(crate) struct SavedMatches {
    #[serde(deserialize_with = "crate::game::save::since::legible")]
    all: Vec<Progress>,
}

#[derive(serde::Deserialize)]
struct Ground {
    ball: String,
}

#[derive(serde::Deserialize)]
struct Progress {
    pitch: Ground,
    score: [u32; 2],
    day: u32,
    rover_goals: u32,
    missing: f32,
    tired: f64,
    goals: u32,
}

impl Kickabouts {
    /// Keep the result and the wait for another game. Use today's pitch
    /// and start with a fresh kick-off, without yesterday's teams or errands.
    pub(crate) fn restore(&mut self, saved: SavedMatches, items: &[Item], people: &mut [Resident]) {
        // Game::new already called the children out for a brand new ball.
        // Let gather invite them again once we know which balls are missing.
        for p in people {
            if p.drawn.is_some_and(|s| s.act == Act::Football) {
                p.drawn = None;
            }
        }
        for m in &mut self.all {
            let Some(old) = saved.all.iter().find(|s| s.pitch.ball == m.pitch.ball) else { continue };
            m.ball = items.iter().position(|it| it.tag == m.pitch.ball && it.kind == ItemKind::Ball);
            (m.day, m.score, m.rover_goals) = (old.day, old.score, old.rover_goals);
            (m.missing, m.tired, m.goals) = (old.missing, old.tired, old.goals);
        }
    }

    pub fn new(world: &World, items: &[Item]) -> Kickabouts {
        // Some greens are waiting for a ball when the island first wakes up.
        let fresh = |pitch: Pitch| {
            let ball = items.iter().position(|it| it.tag == pitch.ball && it.kind == ItemKind::Ball);
            let here = ball.is_some_and(|i| items[i].pos.xz().distance(pitch.centre) < FAR);
            Match {
                pitch, ball, score: [0; 2], day: 0, rover_goals: 0, sides: Vec::new(),
                last: None, was: (Vec3::ZERO, Vec3::ZERO), quiet: 0.0, fuss: 0.0,
                restart: true, missing: if here { 0.0 } else { MISSED }, tired: 0.0, goals: 0,
            }
        };
        Kickabouts { all: crate::island::pitches(world).into_iter().map(fresh).collect(), fetching: Default::default() }
    }

    /// The game a ball belongs to.
    pub fn with(&self, items: &[Item], ball: usize) -> Option<&Match> {
        let tag = items.get(ball)?.tag.as_ref();
        self.all.iter().find(|m| m.pitch.ball == tag)
    }

    /// The pitch somebody is at.
    pub fn round(&self, at: Vec2) -> Option<&Match> {
        self.all.iter().find(|m| m.pitch.centre.distance(at) < FAR)
    }

    /// Follow every ball for a step and give everybody playing something to
    /// do. `aboard` is whether the rover has hold of a thing.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, world: &World, people: &mut [Resident], items: &mut [Item], rover: &Rover, aboard: impl Fn(&[Item], usize) -> bool, lamps: &[Vec2], clock: f64, dt: f32) {
        for m in &mut self.all {
            if m.ball.is_none() || !m.ball_matches(items) {
                m.ball = items.iter().position(|it| it.tag == m.pitch.ball && it.kind == ItemKind::Ball);
            }
            let Some(b) = m.ball else { continue };
            let had = aboard(items, b);
            m.follow(b, world, people, items, rover, had, clock, dt);
        }
        self.call(people, lamps, clock);
    }

    /// Draw the children out to a ball they could be playing with, and let
    /// them go when there is no more of that to be had.
    pub fn call(&mut self, people: &mut [Resident], lamps: &[Vec2], clock: f64) {
        let day = clock.rem_euclid(86_400.0);
        let sun = crate::game::sun_height((day / 60.0) as f32) > crate::game::DUSK;
        for m in &self.all {
            let light = OUT.contains(&(day / 3600.0)) && (sun || crate::lamps::near(lamps, m.pitch.centre));
            let theirs = |p: &Resident| p.drawn.is_some_and(|s| s.act == Act::Football && s.at.distance(m.pitch.centre) < FAR);
            // Finish celebrating the last goal before leaving the green.
            if clock < m.tired && m.fuss > 0.0 {
                continue;
            }
            if !light || clock < m.tired || m.missing > PATIENCE {
                for p in people.iter_mut().filter(|p| theirs(p)) {
                    p.drawn = None;
                }
                continue;
            }
            // Nobody sets out for one that is not there.
            if m.lost() || people.iter().filter(|p| theirs(p)).count() >= PLACES {
                continue;
            }
            for spot in (0..PLACES).map(|k| crate::island::kick_off(&m.pitch, k)) {
                if people.iter().any(|p| p.drawn == Some(spot)) {
                    continue;
                }
                let near = |p: &&mut Resident| p.door.distance(spot.at);
                let free = people.iter_mut().filter(|p| p.young && p.drawn.is_none() && !p.sheltering && p.body.is_none() && crate::island::moor::same_shore(p.door, spot.at));
                if let Some(p) = free.min_by(|a, b| near(a).total_cmp(&near(b))) {
                    p.drawn = Some(spot);
                }
            }
        }
    }
}

impl Match {
    pub(crate) fn ball_matches(&self, items: &[Item]) -> bool {
        self.ball.is_none_or(|b| items.get(b).is_some_and(|it| it.tag == self.pitch.ball && it.kind == ItemKind::Ball))
    }

    /// Whether the ball is out of everybody's reach.
    pub fn lost(&self) -> bool {
        self.missing >= MISSED
    }

    /// Where the ball is.
    pub fn ball(&self, items: &[Item]) -> Option<Vec3> {
        self.ball.and_then(|b| items.get(b)).map(|it| it.pos)
    }

    /// Whatever they were waiting for, the next one counts (tools and tests, not play).
    pub fn play_on(&mut self) {
        (self.restart, self.fuss, self.last) = (false, 0.0, None);
    }

    /// The first of a side to have turned up.
    pub fn captain(&self, side: usize) -> Option<usize> {
        self.sides.iter().find(|(_, s)| *s == side).map(|(i, _)| *i)
    }

    #[allow(clippy::too_many_arguments)]
    fn follow(&mut self, b: usize, world: &World, people: &mut [Resident], items: &mut [Item], rover: &Rover, had: bool, clock: f64, dt: f32) {
        self.fuss = (self.fuss - dt).max(0.0);
        let ball = &items[b];
        let (at, vel) = (ball.pos, ball.vel);
        let (was, went) = std::mem::replace(&mut self.was, (at, vel));
        let here = at.xz();
        let local = self.pitch.local(here);
        let today = (clock / 86_400.0) as u32;
        if self.day != today {
            (self.day, self.score, self.rover_goals) = (today, [0; 2], 0);
        }

        // Whose touch was that?
        self.quiet += dt;
        if at.distance(rover.pos) < 0.85 && (had || vel.distance(went) > 0.5 || rover.vel.length() > 0.3 && vel.distance(rover.vel) < 1.5) {
            self.last = Some(Touch::Rover);
            self.quiet = 0.0;
        }
        for (i, p) in people.iter_mut().enumerate() {
            if let Some(go) = p.game.as_mut().filter(|go| go.ball == b && go.struck) {
                go.struck = false;
                self.last = Some(Touch::Boot(i));
                self.quiet = 0.0;
            }
        }

        // Out of reach, or back in it.
        let reach = !had && !ball.carried && here.distance(self.pitch.centre) < FAR && world.dry(here.x, here.y);
        let was_lost = self.lost();
        if reach {
            // Whoever carried it home for them would have thanked it already.
            if was_lost && std::mem::take(&mut items[b].favour) > 0.0 && at.distance(rover.pos) < 6.0 {
                for p in people.iter_mut().filter(|p| playing_at(p, &self.pitch)) {
                    thanks::say(p);
                }
            }
            self.missing = 0.0;
        } else {
            self.missing += dt;
            if !was_lost && self.lost() {
                self.restart = true;
            }
        }

        // Everybody who is here for it, on the smaller side if they are new.
        let team: Vec<usize> = (0..people.len()).filter(|&i| playing_at(&people[i], &self.pitch)).collect();
        for p in people.iter_mut().filter(|p| p.game.is_some_and(|go| go.ball == b) && !on_it(p) && p.body.is_none()) {
            p.game = None;
        }
        self.sides.retain(|(i, _)| team.contains(i) || people[*i].body.is_some());
        for &i in &team {
            if self.sides.iter().all(|(j, _)| *j != i) {
                let first = self.sides.iter().filter(|(_, s)| *s == 0).count();
                self.sides.push((i, (first * 2 > self.sides.len()) as usize));
            }
        }
        if team.len() < 2 || self.lost() {
            for &i in &team {
                people[i].game = None;
            }
            return;
        }

        // In off a post, a shin or a rover, it is in.
        let end = local.x.abs() > HALF.x && self.pitch.local(was.xz()).x.abs() <= HALF.x;
        let under = local.y.abs() < POST && at.y - world.height(here.x, here.y) < TALL;
        if end && under && !self.restart && !had {
            let side = if local.x > 0.0 { 0 } else { 1 };
            self.score[side] += 1;
            self.goals += 1;
            if self.goals >= ENOUGH {
                (self.goals, self.tired) = (0, clock + TIRED);
            }
            self.fuss = FUSS;
            self.restart = true;
            let ours = self.last == Some(Touch::Rover);
            self.rover_goals += ours as u32;
            // Whoever was nearest to it had it to stop.
            let beaten = team.iter().copied().filter(|&i| !ours && !self.sides.contains(&(i, side))).min_by(|&a, &b| people[a].pos.distance(at).total_cmp(&people[b].pos.distance(at)));
            let mut others = 0.0;
            for &i in &team {
                let mine = self.sides.iter().any(|(j, s)| *j == i && *s == side);
                let p = &mut people[i];
                if ours {
                    thanks::say(p);
                }
                if mine || ours {
                    p.doing = Doing::Cheering(0.0);
                } else if beaten == Some(i) {
                    p.doing = Doing::Sunk(0.0);
                } else {
                    // One after another, as each of them sees that nobody else is going to say anything.
                    others += 1.0;
                    p.shrug = 1.9 + 0.35 * others;
                }
            }
        }
        if self.restart && self.fuss == 0.0 && local.length() < 2.2 && vel.length() < 1.6 {
            self.restart = false;
        }

        // Who gets to it first, on either side, given how it is rolling.
        let out = local.x.abs() > HALF.x || local.y.abs() > HALF.y + 0.8;
        let meet = |p: &Resident| {
            let quick = 0.66 * p.build.height * running(p);
            let t = (p.at().distance(here) / quick).min(1.4);
            here + vel.xz() * t * 0.75
        };
        let mut nearest: [Option<(f32, usize)>; 2] = [None; 2];
        for &(i, side) in &self.sides {
            if !team.contains(&i) {
                continue;
            }
            let far = meet(&people[i]).distance(people[i].at());
            if nearest[side].is_none_or(|(d, _)| far < d) {
                nearest[side] = Some((far, i));
            }
        }
        // Fetching it back is a job for one.
        if self.restart || out {
            let other = nearest[0].map_or(f32::MAX, |n| n.0) > nearest[1].map_or(f32::MAX, |n| n.0);
            nearest[!other as usize] = None;
        }
        let spots: Vec<(usize, usize, Vec2)> = self.sides.iter().map(|&(i, s)| (i, s, people[i].at())).collect();
        let mut idle = [0usize; 2];
        for &(i, side) in &self.sides {
            if !team.contains(&i) {
                continue;
            }
            let chasing = nearest[side].is_some_and(|(_, j)| i == j);
            let to_goal = way(side);
            let slot = idle[side];
            idle[side] += !chasing as usize;
            let p = &mut people[i];
            let mut go = p.game.unwrap_or(Go { side, ball: b, to: here, hurry: 1.0, kick: None, swing: Vec3::ZERO, struck: false, rest: 0.0 });
            go.side = side;
            if chasing && self.fuss == 0.0 {
                let roll = |salt| chance(i, side, clock, salt + (clock / 45.0) as u32);
                let gap = self.pitch.goal(side) - here;
                let strong = 0.55 + 0.45 * p.build.height;
                let (aim, pace, lift) = if self.restart || out {
                    let back = self.pitch.centre - here;
                    (back, (0.7 + 0.45 * back.length()).clamp(1.4, 7.5), 0.3)
                } else if gap.length() < SHOOT {
                    let wide = self.pitch.along.perp() * (roll(1) - 0.5) * 2.7 * POST;
                    (gap + wide, 6.2 * strong, 0.4 + 2.0 * roll(2))
                } else {
                    // To somebody further up with nobody by them, or on ahead for themselves.
                    let mate = spots.iter().find(|(j, s, q)| {
                        let ahead = (*q - here).dot(self.pitch.along) * to_goal;
                        *j != i && *s == side && ahead > 1.5 && spots.iter().all(|(_, o, r)| *o == side || r.distance(*q) > 1.6)
                    });
                    match mate.filter(|_| roll(3) < 0.6) {
                        Some((_, _, q)) => (*q + self.pitch.along * to_goal - here, (1.6 + 0.5 * q.distance(here)).min(6.0), 0.3),
                        None => (gap + self.pitch.along.perp() * (roll(4) - 0.5) * 7.0, 3.1 * strong, 0.2),
                    }
                };
                let aim = aim.normalize_or(self.pitch.along * to_goal);
                go.kick = Some(Vec3::new(aim.x * pace, lift, aim.y * pace));
                let ball = meet(p);
                let behind = p.at() - ball;
                go.hurry = running(p);
                go.to = if behind.dot(aim) < 0.0 || self.quiet > SCRAMBLE {
                    ball - aim * 0.25
                } else {
                    // The wrong side of it: round, by the nearer way.
                    let side = if behind.dot(aim.perp()) < 0.0 { -1.0 } else { 1.0 };
                    ball + aim.perp() * side * 0.75 - aim * 0.45
                };
            } else {
                go.kick = None;
                go.hurry = 1.5;
                // Back to their own half for the restart, back to the goal if
                // it is coming that way, and otherwise up for a pass.
                let lane = if (slot + side).is_multiple_of(2) { 1.0 } else { -1.0 };
                let spot = if self.restart || out {
                    Vec2::new(-to_goal * (2.6 + 2.0 * slot as f32), lane * 1.6)
                } else if slot == 0 && local.x * to_goal < 0.5 {
                    Vec2::new(-to_goal * (HALF.x - 0.9), (local.y * 0.3).clamp(-POST, POST))
                } else {
                    Vec2::new(local.x + to_goal * 4.0, lane * 3.2)
                };
                go.to = self.pitch.at(spot.clamp(-HALF, HALF));
            }
            p.game = Some(go);
            if p.doing == Doing::At(Act::Football) {
                p.doing = Doing::Football;
                p.target = None;
                p.path.clear();
            }
            p.gaze = Some(at);
        }
    }
}

impl crate::game::Game {
    /// Balls gone from their greens that no child is going to fetch, and where the greens are.
    pub(crate) fn balls_missed(&self) -> Vec<(usize, Vec2)> {
        let missed = |m: &Match| {
            let b = m.ball.filter(|_| m.lost())?;
            let it = &self.items[b];
            let theirs = it.carried || self.kickabouts.fetching.spoken(b) || !self.aboard(b) && it.pos.y > 0.0 && it.pos.xz().distance(m.pitch.centre) < OVERLOOKED;
            (!theirs).then_some((b, m.pitch.centre))
        };
        self.kickabouts.all.iter().filter_map(missed).collect()
    }

    /// One that has gone off the green is fetched back by whichever child is
    /// nearest, if it can be seen from there.
    pub(crate) fn fetch_ball(&mut self, dt: f32) {
        let mut errands = std::mem::take(&mut self.kickabouts.fetching);
        errands.keep(&self.people, &self.items, dt, |e| self.aboard(e.item));
        let hour = self.minute_of_day() / 60.0;
        let day = OUT.contains(&(hour as f64)) && self.light() > crate::game::DUSK;
        for m in &self.kickabouts.all {
            let Some(b) = m.ball else { continue };
            let held = self.people.iter().any(|p| p.carrying == Some(b));
            let spot = m.pitch.centre;
            let it = &mut self.items[b];
            if it.carried && !held {
                // Put down, or let go of on the way.
                it.carried = false;
                it.wake();
            }
            let lying = !it.carried && it.vel.length() < 0.3 && it.pos.y > 0.0 && it.pos.xz().distance(spot) < OVERLOOKED;
            if !day || !m.lost() || !lying || errands.spoken(b) || self.aboard(b) {
                continue;
            }
            let it = &self.items[b];
            let at = Vec3::new(spot.x, self.world.height(spot.x, spot.y) + it.half.y, spot.y);
            let to = Put { at, stand: spot - m.pitch.along * 0.5, lie: it.rot, fix: 0.0 };
            let fit = |p: &Resident| p.young && crate::island::moor::same_shore(p.door, spot) && !p.sheltering && p.body.is_none() && p.carrying.is_none() && p.chase.is_none() && (p.free() || !p.outdoors());
            let near = |i: &usize| self.people[*i].pos.distance(it.pos);
            if let Some(who) = (0..self.people.len()).filter(|&i| fit(&self.people[i]) && !errands.busy(i) && !self.engaged(i)).min_by(|a, b| near(a).total_cmp(&near(b))) {
                errands.all.push(crate::errand::Errand::new(who, b, to));
            }
        }
        self.chores.extend(errands.all.iter().map(crate::errand::Errand::chore));
        self.kickabouts.fetching = errands;
    }
}

/// How hard they run for it. Long legs need less.
fn running(p: &Resident) -> f32 {
    if p.young { 2.7 } else { 1.9 }
}

/// In the middle of a game.
pub(super) fn on_it(p: &Resident) -> bool {
    matches!(p.doing, Doing::Football | Doing::Kicking(_) | Doing::Sunk(_)) || matches!(p.doing, Doing::Cheering(_)) && p.game.is_some()
}

/// There for a game, whether or not there is one.
fn playing_at(p: &Resident, pitch: &Pitch) -> bool {
    (on_it(p) || p.doing == Doing::At(Act::Football) && !p.sheltering) && p.body.is_none() && p.at().distance(pitch.centre) < FAR + 6.0
}

/// One step of playing. `stays` is whether they still mean to be here.
pub(super) fn step(p: &mut Resident, a: &mut Around, stays: bool, dt: f32) {
    let Some(mut go) = p.game.filter(|go| stays && go.ball < a.items.len()) else {
        // Called in, or nothing to play with.
        p.game = None;
        p.target = None;
        p.doing = Doing::Walking;
        return;
    };
    let ball = &mut a.items[go.ball];
    let off = ball.pos.xz() - p.at();
    p.gaze = Some(ball.pos);
    p.hurry = go.hurry;
    go.rest = (go.rest - dt).max(0.0);
    let boot = p.radius() + ball.half.x + 0.14 * p.build.height;
    match p.doing {
        Doing::Football => {
            let low = ball.pos.y - p.pos.y < 0.35 * p.build.height;
            let ready = go.kick.filter(|_| go.rest == 0.0 && low && off.length() < boot);
            if let Some(kick) = ready.filter(|k| off.normalize_or_zero().dot(k.xz().normalize_or_zero()) > 0.3 || off.length() < boot * 0.8 && a.rover.pos.distance(ball.pos) < 1.2) {
                go.swing = kick;
                p.doing = Doing::Kicking(0.0);
            } else if p.walk(a.world, go.to, if go.kick.is_some() { 0.05 } else { 0.35 }, dt) {
                p.turn(heading_to(off), dt);
            }
        }
        Doing::Kicking(t) => {
            // Off the other foot, which is where it was put.
            p.speed = (p.speed - 7.0 * dt).max(0.0);
            p.shift(a.world, dir(p.heading) * p.speed * dt);
            p.turn(heading_to(go.swing.xz()), dt);
            if t < STRIKE && t + dt >= STRIKE && off.length() < boot + 0.2 && ball.pos.y - p.pos.y < 0.45 * p.build.height && !ball.carried {
                ball.kick(go.swing);
                go.struck = true;
            }
            p.doing = if t + dt > SWING { Doing::Football } else { Doing::Kicking(t + dt) };
            go.rest = 0.25;
        }
        Doing::Cheering(t) => {
            let staying = glee::carry_on(p, a.world, t, dt);
            if staying && p.wave > 0.0 {
                // It was the rover's.
                p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
                p.turn(heading_to(a.rover.pos.xz() - p.at()), dt);
            }
            p.doing = if t + dt > glee::LONG { Doing::Football } else { Doing::Cheering(t + dt) };
        }
        Doing::Sunk(t) => {
            p.speed = (p.speed - 7.0 * dt).max(0.0);
            p.shift(a.world, dir(p.heading) * p.speed * dt);
            p.gaze = None;
            p.doing = if t + dt > glee::SULK { Doing::Football } else { Doing::Sunk(t + dt) };
        }
        _ => {}
    }
    p.game = Some(go);
}
