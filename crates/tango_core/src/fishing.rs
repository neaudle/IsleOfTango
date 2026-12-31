// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rod and line. Whoever stands at a [`Mark`] with one casts, waits for a
//! bite, plays what takes it and swings it on to the bank, where it is a
//! loose thing like any other. Who goes, and what becomes of the fish, is
//! `supper.rs`.
//!
//! What is on the hook runs and rests. Running, it takes line, goes off to
//! one side and pulls the rod right over. Resting, it is brought in. A big
//! one takes longer to tire, and is likelier to get off.
//!
//! They bite best early, late, and while the tide is on its way in, and not
//! at all with a rover blundering about within hearing of them (`hearing.rs`).

use crate::cargo::{ADRIFT, Item, ItemKind};
use crate::game::{DAY, Game, TIME_RATE, sun_height};
use crate::people::{Act, Bearing, Doing, Resident, Spot, heading_to};
use crate::rover::{Rover, STEP};
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

/// Seconds under water before one is away.
const TAKEN: f32 = 8.0;
/// How far apart two people fish: elbow room, and near enough for a word, m.
const APART: f32 = 2.9;
/// How far out anybody casts, m. The nearest that is deep enough will do.
const CASTS: [f32; 4] = [8.0, 11.0, 14.0, 17.0];
/// Water at the float with the tide right out, m.
const DEEP: f32 = 0.8;
/// How high above the water anybody fishes from, m.
const HIGH: f32 = 3.0;
/// Seconds of getting the line out, and how far into it the float leaves.
pub const CAST: f32 = 1.7;
pub const FLICK: f32 = 0.7;
/// Seconds before a bite, at the least and at the most, when they are biting middling well.
const WAIT: (f32, f32) = (14.0, 95.0);
/// Seconds of swinging it in to the bank, and of looking at the end of a slack line.
pub const SWING: f32 = 1.5;
const SLACK: f32 = 2.4;
/// How far from the bank the end of it is, m.
const IN: f32 = 2.2;
/// The smallest and the largest there are, kg.
const SPRAT: f32 = 1.4;
const WHOPPER: f32 = 8.0;

/// Somewhere to fish from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: Vec2,
    /// Where the float goes.
    pub out: Vec2,
}

impl Mark {
    /// Dry, level, close to water and a cast from where that is deep.
    fn look(world: &World, someone: &Resident, at: Vec2) -> Option<Mark> {
        // The cheap questions first: nearly everywhere is not by the water.
        let high = world.height(at.x, at.y);
        let fresh = world.fresh(at.x, at.y);
        if high < 0.05 || high - fresh.unwrap_or(0.0) > HIGH || world.slope_at(at.x, at.y) > 0.5 || !someone.can_stand(world, at) {
            return None;
        }
        // At its lowest, whichever water it is.
        let level = |p: Vec2| world.fresh(p.x, p.y).unwrap_or(-crate::tide::RANGE);
        let depth = |p: Vec2| level(p) - world.height(p.x, p.y);
        let ways = (0..16).map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0));
        let reach = |way: Vec2| {
            // The edge of it is right there in front of them at high water.
            let edge = at + way * 4.5;
            let wet = world.height(edge.x, edge.y) < world.fresh(edge.x, edge.y).unwrap_or(0.0);
            // And there is room for a fish to run about in all round.
            let room = |p: &Vec2| [Vec2::ZERO, way * 2.5, way.perp() * 2.5, -way.perp() * 2.5].iter().all(|by| depth(*p + *by) > DEEP);
            CASTS.iter().map(|far| at + way * *far).filter(|_| wet).find(room)
        };
        ways.filter_map(reach).min_by(|a, b| (a.distance(at) - 0.3 * depth(*a).min(4.0)).total_cmp(&(b.distance(at) - 0.3 * depth(*b).min(4.0)))).map(|out| Mark { at, out })
    }

    /// Everywhere to fish from within `far` of any of these doors.
    pub fn all(world: &World, people: &[Resident], doors: &[Vec2], far: f32) -> Vec<Mark> {
        const GRID: f32 = 3.0;
        // Anybody will fit where the broadest does.
        let Some(broad) = people.iter().max_by(|a, b| a.build.bulk.total_cmp(&b.build.bulk)) else { return Vec::new() };
        let n = (far / GRID) as i32;
        let near = |d: &Vec2| {
            let c = (*d / GRID).round().as_ivec2();
            (-n..=n).flat_map(move |x| (-n..=n).map(move |z| (x, z))).filter(move |(x, z)| x * x + z * z <= n * n).map(move |(x, z)| (c.x + x, c.y + z))
        };
        let squares: std::collections::BTreeSet<(i32, i32)> = doors.iter().flat_map(near).collect();
        let mut all: Vec<Mark> = Vec::new();
        for (x, z) in squares {
            let at = Vec2::new(x as f32, z as f32) * GRID;
            if let Some(mark) = Mark::look(world, broad, at).filter(|m| all.iter().all(|o| o.at.distance(m.at) >= APART)) {
                all.push(mark);
            }
        }
        all
    }

    pub fn spot(&self) -> Spot {
        Spot { at: self.at, face: heading_to(self.out - self.at), act: Act::Fish }
    }
}

/// How far they have got with it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Stage {
    /// On their back, there or home again.
    Slung,
    Casting,
    /// The float is out.
    Waiting,
    /// Something has it.
    Playing,
    /// Out of the water and in over the bank.
    Landing,
    /// It got off.
    Lost,
}

/// A rod, and what is going on at the end of it.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Rod {
    pub stage: Stage,
    /// Seconds of that.
    pub t: f32,
    /// Where the float is, or the fish.
    pub end: Vec3,
    /// How far over it is pulled: 0 straight, 1 double.
    pub bend: f32,
    /// What is on the hook, kg.
    pub kg: f32,
    /// Where they mean to fish, and where this cast is going.
    out: Vec2,
    aim: Vec2,
    /// How fast it is going, m/s.
    pub vel: Vec2,
    /// 0 fresh, 1 played out.
    tired: f32,
    /// Seconds until a bite, or how tired it is when it gets off.
    until: f32,
    /// Casts so far, and what the luck of this one hangs on.
    pub casts: u32,
    seed: i32,
    /// The fish, once it is out of the water.
    pub item: Option<usize>,
}

impl Rod {
    pub fn to(mark: &Mark) -> Rod {
        Rod { stage: Stage::Slung, t: 0.0, end: Vec3::ZERO, bend: 0.0, kg: 0.0, out: mark.out, aim: mark.out, vel: Vec2::ZERO, tired: 0.0, until: 0.0, casts: 0, seed: 0, item: None }
    }

    fn turn(&mut self, stage: Stage) {
        (self.stage, self.t) = (stage, 0.0);
    }

    /// Whatever is down there makes up its mind. False if the float is not out.
    pub fn hurry(&mut self) -> bool {
        self.until = if self.stage == Stage::Waiting { 0.0 } else { self.until };
        self.stage == Stage::Waiting
    }

    /// Something has hold of it.
    pub fn fights(&self) -> bool {
        self.stage == Stage::Playing
    }
}

/// How many straight bits a bent rod is made of.
pub const BENDS: usize = 14;

/// How a rod is held.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    /// Where the right hand has it, and where the left one helps.
    pub hands: [Vec3; 2],
    /// Along it from the butt to the tip, bent as it is.
    pub along: [Vec3; BENDS + 1],
    /// On their back.
    pub slung: bool,
}

impl Resident {
    /// Where every part of their rod is, if they are stood where `now` says.
    pub fn holds_rod(&self, now: &Bearing) -> Option<Hold> {
        let rod = self.rod.filter(|_| self.outdoors())?;
        let h = self.build.height;
        let long = 1.45 * h;
        let ahead = Vec3::new(now.heading.sin(), 0.0, -now.heading.cos());
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        // Sat in a boat they have it as high over the seat as they would stood behind it.
        let sat = self.body.filter(|_| self.doing == Doing::Boating);
        let foot = sat.map_or(now.pos, |b| b.pelvis() - Vec3::Y * 0.3 * h);
        if rod.stage == Stage::Slung || self.body.is_some() && sat.is_none() {
            // Down beside the left hip and up past the right ear.
            let (back, up) = match &self.body {
                Some(b) => (-b.front, (b.chest() - b.pelvis()).normalize_or(Vec3::Y)),
                None => (-ahead, (Vec3::Y + ahead * 0.5 * now.crouch).normalize()),
            };
            let mid = self.body.as_ref().map_or(now.pos + Vec3::Y * h * (0.6 - 0.25 * now.crouch), |b| b.chest());
            let side = up.cross(back).normalize_or(right);
            let way = (up + side * 0.32 + back * 0.12).normalize();
            let butt = mid + back * 0.17 * h * self.build.bulk - way * 0.4 * h;
            let along = std::array::from_fn(|k| butt + way * (long * k as f32 / BENDS as f32));
            return Some(Hold { hands: [mid; 2], along, slung: true });
        }
        // Up from pointing at the float, radians.
        let ease = |a: f32, b: f32| {
            let x = ((rod.t - a) / (b - a)).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let raised = match rod.stage {
            // Back over the shoulder, and through.
            Stage::Casting => 0.7 + 1.5 * ease(0.0, FLICK - 0.2) - 1.75 * ease(FLICK - 0.18, FLICK + 0.08) + 0.2 * ease(FLICK + 0.3, CAST),
            Stage::Playing => 0.85 + 0.35 * rod.bend,
            Stage::Landing => 0.95 + 0.6 * ease(0.0, SWING * 0.6),
            _ => 0.62,
        };
        let way = ahead * raised.cos() + Vec3::Y * raised.sin();
        // Tucked in at the waist, and out in front to lean against a pull.
        let fist = foot + (Vec3::Y * (0.5 + 0.06 * rod.bend) + ahead * (0.17 + 0.05 * rod.bend) + right * 0.06) * h;
        let butt = fist - way * 0.16 * h;
        let tip = butt + way * long;
        let pull = (rod.end - tip).normalize_or(ahead);
        // Stiff at the hand, and all the give is towards the tip.
        let along = std::array::from_fn(|k| {
            let s = k as f32 / BENDS as f32;
            butt + (way + (pull - way) * (0.62 * rod.bend * s * s)).normalize_or(way) * (long * s)
        });
        Some(Hold { hands: [fist, fist + way * 0.13 * h], along, slung: false })
    }
}

/// How many times better than middling they are biting just now.
pub fn biting(clock: f64) -> f32 {
    let minute = (clock.rem_euclid(DAY) / 60.0) as f32;
    // The sun on the edge of the sea is the best of it.
    let low = (1.0 - (sun_height(minute) - 0.05).abs() / 0.3).clamp(0.0, 1.0);
    let phase = crate::tide::phase(clock);
    let making = (phase * std::f32::consts::TAU).sin().max(0.0);
    0.7 + 0.8 * low + 0.5 * making
}

/// How big a fish of this weight is, lying down.
pub fn sized(kg: f32) -> Vec3 {
    ItemKind::Fish.build().0 * (kg / ItemKind::Fish.build().1).cbrt()
}

/// Can they hear it from where the float is?
fn scares(rover: &Rover, end: Vec3) -> bool {
    rover.pos.distance(end) < 2.0 + 1.6 * crate::hearing::rolls(rover)
}

impl Game {
    /// A draw that comes out the same for the same cast.
    fn luck(&self, who: usize, rod: &Rod, salt: u32) -> f32 {
        let p = &self.people[who];
        self.world.scatter(p.door.x as i32 * 31 + p.door.y as i32, rod.seed, 1700 + salt)
    }

    /// Whether this one is still in the sea.
    pub fn is_uncaught(it: &Item) -> bool {
        Self::uncaught(it)
    }

    pub(crate) fn uncaught(it: &Item) -> bool {
        it.kind == ItemKind::Fish && it.carried && it.pos == ADRIFT
    }

    /// The next one to bite: any in the sea, or else one that has been left lying
    /// about where nobody is. The gulls have had that.
    fn next_fish(&self) -> Option<usize> {
        let left = |i: &usize| {
            let it = &self.items[*i];
            let seen = it.pos.distance(self.rover.pos) < 60.0 || self.people.iter().any(|p| p.outdoors() && p.pos.distance(it.pos) < 60.0);
            it.kind == ItemKind::Fish && !it.carried && it.asleep && !seen && !self.aboard(*i) && !self.supper.errands.spoken(*i)
        };
        self.items.iter().position(Self::uncaught).or_else(|| (0..self.items.len()).find(left))
    }

    /// A fish that has gone back in the water is another to catch. Anything whose
    /// sums have come out wrong is stood by the depot, where somebody will find it.
    pub(crate) fn lose_the_sunk(&mut self, dt: f32) {
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if it.carried {
                continue;
            }
            let broken = !it.pos.is_finite() || !it.vel.is_finite() || !it.rot.is_finite();
            if !broken && it.kind != ItemKind::Fish {
                continue;
            }
            let deep = !broken && self.world.water_level(it.pos.x, it.pos.z) > it.pos.y - 0.1 && !self.aboard(i);
            let sunk = if deep { it.sunk + dt } else { 0.0 };
            self.items[i].sunk = sunk;
            if !broken && sunk <= TAKEN {
                continue;
            }
            if self.arm.held.is_some_and(|h| h.item == i) {
                self.arm.open();
            }
            if self.items[i].kind == ItemKind::Fish {
                self.eaten(i);
            } else {
                let by = crate::island::START + Vec2::new(1.5, 1.5);
                let lies = Item::on_ground(self.items[i].kind, &self.world, by.x, by.y, 0.0);
                self.items[i].stand(lies.pos, lies.rot);
            }
        }
    }

    /// Every step, for everybody with a line out.
    pub(crate) fn step_rods(&mut self) {
        for who in 0..self.people.len() {
            let Some(mut rod) = self.people[who].rod else { continue };
            let p = &mut self.people[who];
            if !p.outdoors() {
                // In the corner with it, unless they are just off out.
                p.rod = p.rod.filter(|_| p.drawn.is_some_and(|d| d.act == Act::Fish));
                continue;
            }
            self.step_rod(who, &mut rod);
            self.people[who].rod = Some(rod);
        }
    }

    fn step_rod(&mut self, who: usize, rod: &mut Rod) {
        let p = &self.people[who];
        let boating = p.doing == Doing::Boating;
        let fishing = matches!(p.doing, Doing::At(Act::Fish) | Doing::Hooked) && p.body.is_none();
        // In a boat they stay sat where they are, whatever is on the line.
        let turn_to = |p: &mut Resident, to: Doing| p.doing = if boating { Doing::Boating } else { to };
        if !fishing && !boating {
            // Knocked down or called away: whatever was on it is gone. A fish
            // already in the air comes down where it is.
            if let Some(i) = rod.item.take() {
                self.items[i].carried = false;
                self.items[i].wake();
                self.supper.landed(who, i);
            }
            rod.bend = 0.0;
            rod.turn(Stage::Slung);
            return;
        }
        rod.t += STEP;
        let water = |world: &World, at: Vec2| world.water_level(at.x, at.y);
        match rod.stage {
            Stage::Slung => {
                rod.casts += 1;
                // The very minute they cast.
                rod.seed = (self.clock / 60.0) as i32;
                let luck = [0, 1].map(|k| self.luck(who, rod, k) - 0.5);
                // Never quite the same place twice.
                rod.aim = rod.out + Vec2::from(luck) * 2.4;
                rod.turn(Stage::Casting);
                rod.end = p.pos + Vec3::Y * p.build.height * 1.6;
            }
            Stage::Casting => {
                let h = p.build.height;
                let from = p.pos + p.forward() * 0.9 * h + Vec3::Y * 1.6 * h;
                let to = rod.aim.extend(water(&self.world, rod.aim)).xzy();
                let k = ((rod.t - FLICK) / (CAST - FLICK)).clamp(0.0, 1.0);
                rod.end = if k == 0.0 { from - p.forward() * 0.5 } else { from.lerp(to, k) + Vec3::Y * 2.6 * 4.0 * k * (1.0 - k) };
                rod.bend = if (FLICK - 0.15..FLICK + 0.1).contains(&rod.t) { 0.35 } else { 0.0 };
                if rod.t >= CAST {
                    rod.vel = Vec2::ZERO;
                    rod.until = WAIT.0 + (WAIT.1 - WAIT.0) * self.luck(who, rod, 2).powi(2);
                    rod.turn(Stage::Waiting);
                }
            }
            Stage::Waiting => {
                rod.bend = 0.0;
                rod.end.y = water(&self.world, rod.end.xz());
                if scares(&self.rover, rod.end) {
                    // Gone, and slow to come back.
                    rod.until = (rod.until + 6.0 * STEP).min(WAIT.1);
                } else {
                    rod.until -= STEP * biting(self.clock);
                }
                if rod.until <= 0.0 && self.next_fish().is_some() {
                    let size = self.luck(who, rod, 3);
                    rod.kg = SPRAT + (WHOPPER - SPRAT) * size.powf(2.6);
                    // When it gets off, if it does.
                    let off = self.luck(who, rod, 4) < 0.05 + 0.045 * rod.kg;
                    rod.until = if off { 0.25 + 0.65 * self.luck(who, rod, 5) } else { 2.0 };
                    rod.tired = 0.0;
                    rod.vel = Vec2::ZERO;
                    rod.turn(Stage::Playing);
                    turn_to(&mut self.people[who], Doing::Hooked);
                }
            }
            Stage::Playing => self.play(who, rod),
            Stage::Landing => {
                let Some(i) = rod.item else {
                    rod.turn(Stage::Slung);
                    return;
                };
                let k = (rod.t / SWING).min(1.0);
                let half = self.items[i].half;
                // Down beside them, clear of their feet.
                let right = p.forward().cross(Vec3::Y);
                let bank = p.pos + right * 0.75 - p.forward() * 0.1;
                let lies = Item::on_ground(ItemKind::Fish, &self.world, bank.x, bank.z, p.heading + 0.3);
                let to = if boating { p.pos + p.forward() * 0.5 } else { lies.pos + lies.rot * Vec3::Y * (half.y - lies.half.y) };
                let slap = (rod.t * 17.0).sin() * (1.0 - k);
                // Hung by the lip on the way, and flat at the end of it.
                let hung = Quat::from_rotation_y(-p.heading) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_y(slap * 0.6);
                let ease = k * k * (3.0 - 2.0 * k);
                let it = &mut self.items[i];
                it.pos = rod.end.lerp(to, ease) + Vec3::Y * 1.3 * 4.0 * k * (1.0 - k);
                it.rot = hung.slerp(lies.rot, (k * 2.0 - 1.0).max(0.0));
                rod.bend = 0.45 * (1.0 - k);
                if k >= 1.0 && boating {
                    (rod.item, rod.bend) = (None, 0.0);
                    rod.turn(Stage::Slung);
                    if !self.boat_takes(who, i) {
                        self.eaten(i);
                    }
                    return;
                }
                if k >= 1.0 {
                    it.stand(to, lies.rot);
                    it.carried = false;
                    rod.item = None;
                    rod.turn(Stage::Slung);
                    self.supper.landed(who, i);
                    turn_to(&mut self.people[who], Doing::At(Act::Fish));
                }
            }
            Stage::Lost => {
                rod.bend = 0.0;
                rod.end.y = water(&self.world, rod.end.xz());
                if rod.t > SLACK {
                    rod.turn(Stage::Slung);
                    turn_to(&mut self.people[who], Doing::At(Act::Fish));
                }
            }
        }
    }

    /// It wants to be somewhere else.
    fn play(&mut self, who: usize, rod: &mut Rod) {
        let p = &self.people[who];
        let at = rod.end.xz();
        let gap = at - p.at();
        let (far, out) = (gap.length(), gap.normalize_or(Vec2::NEG_Y));
        let heavy = rod.kg / WHOPPER;
        // Runs come every few seconds and get shorter as it tires.
        let beat = rod.t / (3.4 + 2.0 * self.luck(who, rod, 6));
        let fresh = 0.75 * (1.0 - rod.tired);
        let runs = beat.fract() < fresh;
        let side = if (beat as u32 + (self.luck(who, rod, 7) * 2.0) as u32).is_multiple_of(2) { 1.0 } else { -1.0 };
        let want = if runs {
            let line = if far > 21.0 { -0.4 } else { 0.55 };
            (out * line + out.perp() * side) * (1.5 + 1.5 * heavy)
        } else {
            -out * (1.5 - 0.6 * heavy)
        };
        rod.vel += (want - rod.vel) * (1.0 - (-3.5 * STEP).exp());
        let next = at + rod.vel * STEP;
        let depth = self.world.water_level(next.x, next.y) - self.world.height(next.x, next.y);
        // It will not be led into the shallows while it has any fight left.
        let shy = if rod.tired < 1.0 { 0.55 } else { 0.0 };
        if depth > shy {
            rod.end = next.extend(self.world.water_level(next.x, next.y)).xzy();
        } else if rod.tired < 1.0 {
            rod.vel = out * 0.8;
        }
        rod.tired = (rod.tired + STEP * if runs { 0.075 } else { 0.03 } / (0.35 + 1.9 * heavy)).min(1.0);
        let pull = if runs { 0.62 + 0.38 * heavy } else { 0.28 + 0.2 * heavy };
        rod.bend += (pull - rod.bend) * (1.0 - (-6.0 * STEP).exp());
        if rod.tired > rod.until {
            rod.turn(Stage::Lost);
            self.people[who].shrug = 1.9;
            return;
        }
        if rod.tired >= 1.0 && (far < IN || depth <= shy) {
            let Some(i) = self.next_fish() else {
                rod.turn(Stage::Lost);
                return;
            };
            let it = &mut self.items[i];
            (it.half, it.mass) = (sized(rod.kg), rod.kg);
            it.stand(rod.end, Quat::IDENTITY);
            it.carried = true;
            it.favour = 0.0;
            rod.item = Some(i);
            rod.turn(Stage::Landing);
        }
    }
}

/// Island seconds of standing there before anybody has had enough.
pub(crate) const PATIENCE: f64 = 300.0 * TIME_RATE;
