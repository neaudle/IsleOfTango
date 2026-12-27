//! The match itself: a ball with weight and up to ten people who each decide
//! for themselves, thirty times a second. Nothing here is scripted. A goal
//! is a ball that crossed the line between the posts.
//!
//! The island steps this a minute at a time; the picture steps a copy of the
//! same state between minutes, so what is seen is what the island records.
use serde::{Deserialize, Serialize};
use std::ops::{Add, Mul, Sub};

mod contact;
mod end_kick;
mod passing;
mod rite;
mod throw_in;
pub use contact::{Claim, Habit, How, IN_GOAL, Ways};
pub use rite::{Act, Beat, End, Rite, HANDS, HELD};

pub const TICKS: u32 = 30;
/// Ticks in one island minute.
pub const MINUTE: u32 = 60 * TICKS;
const DT: f32 = 1. / TICKS as f32;
pub const HALF_LENGTH: f32 = 18.;
pub const HALF_WIDTH: f32 = 11.;
pub const GOAL_HALF: f32 = 2.;
pub const GOAL_HEIGHT: f32 = 2.;
pub const GOAL_DEPTH: f32 = 1.7;
/// Radius of the ball.
pub const BALL: f32 = 0.12;
pub const MOST: usize = 10;
/// How far the rough ground round the pitch lets a ball or a player go.
pub const APRON: P2 = P2::new(5., 4.);
const REACH: f32 = 0.8;
const G: f32 = 9.81;
/// What turf takes off a rolling ball, m/s².
const TURF: f32 = 2.4;
const BOX: P2 = P2::new(5.5, 6.);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct P2 {
    pub x: f32,
    pub z: f32,
}

impl P2 {
    pub const fn new(x: f32, z: f32) -> Self {
        Self { x, z }
    }
    pub fn len(self) -> f32 {
        self.x.hypot(self.z)
    }
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.z * o.z
    }
    pub fn unit(self) -> Self {
        let l = self.len();
        if l > 1e-5 { self * (1. / l) } else { Self::default() }
    }
    pub fn angle(self) -> f32 {
        self.z.atan2(self.x)
    }
    pub fn turned(self, by: f32) -> Self {
        let (s, c) = by.sin_cos();
        Self::new(self.x * c - self.z * s, self.x * s + self.z * c)
    }
    pub fn lerp(self, to: Self, t: f32) -> Self {
        self + (to - self) * t
    }
    fn capped(self, most: f32) -> Self {
        let l = self.len();
        if l > most { self * (most / l) } else { self }
    }
}
impl Add for P2 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.z + o.z)
    }
}
impl Sub for P2 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.z - o.z)
    }
}
impl Mul<f32> for P2 {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        Self::new(self.x * k, self.z * k)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Strike {
    #[default]
    Pass,
    Shot,
    Clear,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Man {
    pub on: bool,
    pub side: u8,
    /// Order of arrival. The earliest on a side keeps goal.
    pub order: u8,
    pub at: P2,
    pub vel: P2,
    /// Heading, radians from +x towards +z.
    pub face: f32,
    /// Top speed when fresh, m/s.
    pub pace: f32,
    /// Touch and aim, 0 to 1.
    pub skill: f32,
    /// Readiness to shoot or take someone on, 0 to 1.
    pub nerve: f32,
    /// What is left in the legs, 0 to 1.
    pub wind: f32,
    pub left_footed: bool,
    /// Length of the wind-up now under way and the ticks of it left.
    pub windup: u8,
    pub swing: u8,
    /// Ticks since the boot last swung through.
    pub swung: u8,
    pub kind: Strike,
    /// Whether that swing met the ball.
    pub met: bool,
    aim: P2,
    speed: f32,
    loft: f32,
    err: f32,
    /// Ticks before this player can play the ball again.
    pub wait: u8,
    /// Ticks until they have their feet again after a collision.
    pub dazed: u8,
    /// When they were last knocked, and the change of velocity it gave them.
    pub hit: (u32, P2),
    /// Ticks left of a keeper's dive.
    pub dive: u8,
    pub goals: u8,
    pub saves: u8,
    pub touches: u16,
    target: P2,
    sprint: bool,
    /// How far off the ground other people's hands have them.
    #[serde(default)]
    pub air: f32,
    #[serde(default)]
    climb: f32,
    /// What they are like (`contact.rs`).
    #[serde(default)]
    pub ways: Ways,
    /// Where the end of the tail is.
    #[serde(default)]
    pub tip: P2,
    /// Ticks left of showing one way, signed by the side shown, and the way really meant.
    #[serde(default)]
    pub feint: i8,
    #[serde(default)]
    go: P2,
    /// Ticks left of whipping the hips round to bring the tail through somebody.
    #[serde(default)]
    pub sweep: u8,
    /// Ticks left with the arms up at something.
    #[serde(default)]
    pub appeal: u8,
    #[serde(default)]
    tripped: u8,
    /// Fouls given against them this match.
    #[serde(default)]
    pub fouls: u8,
    /// Whom they owe one, as slot + 1.
    #[serde(default)]
    pub grudge: u8,
    #[serde(default)]
    dives: u8,
    /// Ticks before they try anything clever again.
    #[serde(default)]
    tricks: u8,
    /// Going for the player, not the ball.
    #[serde(default)]
    mean: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Happening {
    Goal { side: u8, scorer: u8, assist: Option<u8>, own: bool },
    Save { keeper: u8, shooter: u8 },
    Post { shooter: u8 },
    Knock { down: u8, by: u8 },
    /// Over somebody's tail (their own, if `over` is `down`).
    Trip { down: u8, over: u8 },
    /// A tail came round and found them.
    Clobber { down: u8, by: u8 },
    /// Shown one way and gone the other.
    Juke { by: u8, on: u8, down: bool },
    /// Someone is down and wants a free kick.
    Foul { by: u8, on: u8, how: How },
    Given { side: u8, by: u8, on: u8, how: How, owned: bool, third: bool },
    PlayOn { by: u8, on: u8, how: How },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Live,
    /// The ball is dead and `side` plays it from wherever it lies. After a
    /// goal, and to begin with, both sides wait in their own halves.
    Out { side: u8, restart: bool, since: u32 },
    Goal { side: u8, scorer: u8, since: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Play {
    pub tick: u32,
    pub men: [Man; MOST],
    pub ball: P2,
    /// Height of the ball's centre.
    pub height: f32,
    pub roll: P2,
    pub rise: f32,
    /// The keeper with the ball in their hands.
    pub held: Option<u8>,
    held_for: u16,
    pub last: Option<u8>,
    before: Option<u8>,
    /// Who struck the shot now on its way.
    pub shot: Option<u8>,
    pub stage: Stage,
    pub score: [u8; 2],
    /// Before the sides are picked: everyone plays towards one goal.
    pub kickabout: bool,
    /// The whistle has gone. People walk in to the middle.
    pub over: bool,
    /// Wind over the pitch, m/s.
    pub wind: P2,
    /// The last thing worth saying, and when.
    pub said: Option<(u32, Happening)>,
    rng: u64,
    /// What the players are doing to one of their own after the whistle.
    #[serde(default)]
    pub rite: Option<Rite>,
    #[serde(default)]
    throw_in: Option<throw_in::ThrowIn>,
    /// The last passer's chosen route past their marker, until the next touch.
    #[serde(default)]
    break_to: Option<P2>,
    #[serde(default)]
    claim: Option<Claim>,
    /// The dead ball is a free kick.
    #[serde(default)]
    pub free: bool,
    #[serde(default)]
    end_kick: Option<end_kick::EndKick>,
    /// Goal kick targets by side, newest first. Slot + 1, zero for nobody.
    #[serde(default)]
    outlets: [[u8; 3]; 2],
}

pub fn dir(side: u8) -> f32 {
    if side == 0 { 1. } else { -1. }
}

/// What a newcomer brings onto the pitch.
#[derive(Clone, Copy, Debug)]
pub struct Legs {
    pub pace: f32,
    pub skill: f32,
    pub nerve: f32,
    pub wind: f32,
    pub left_footed: bool,
    pub ways: Ways,
}

impl Default for Legs {
    fn default() -> Self {
        Self { pace: 5., skill: 0.5, nerve: 0.5, wind: 1., left_footed: false, ways: Ways::default() }
    }
}

impl Play {
    pub fn new(seed: u64) -> Self {
        Self {
            tick: 0,
            men: [Man::default(); MOST],
            ball: P2::new(-4., 0.),
            height: BALL,
            roll: P2::default(),
            rise: 0.,
            held: None,
            held_for: 0,
            last: None,
            before: None,
            shot: None,
            stage: Stage::Live,
            score: [0, 0],
            kickabout: true,
            over: false,
            wind: P2::default(),
            said: None,
            rng: seed | 1,
            rite: None,
            throw_in: None,
            break_to: None,
            claim: None,
            free: false,
            end_kick: None,
            outlets: Default::default(),
        }
    }

    /// Someone steps over the touchline nearest the path.
    pub fn enter(&mut self, slot: usize, side: u8, legs: Legs) {
        let order = self.men.iter().filter(|m| m.on).map(|m| m.order + 1).max().unwrap_or(0);
        let at = P2::new(-dir(side) * (3. + 2. * slot as f32), -HALF_WIDTH - 1.5);
        // Whatever was owed to whoever stood here before is not owed to them.
        for m in &mut self.men {
            if m.grudge == slot as u8 + 1 {
                m.grudge = 0;
            }
        }
        self.men[slot] = Man {
            on: true,
            side,
            order,
            at,
            target: at,
            face: std::f32::consts::FRAC_PI_2,
            pace: legs.pace,
            skill: legs.skill,
            nerve: legs.nerve,
            wind: legs.wind,
            left_footed: legs.left_footed,
            ways: legs.ways,
            tip: at,
            swung: u8::MAX,
            ..Man::default()
        };
    }

    pub fn leave(&mut self, slot: usize) {
        self.forget_outlet(slot);
        self.men[slot].on = false;
        if self.held == Some(slot as u8) {
            self.held = None;
        }
    }

    /// Pick sides and bring a fresh ball to the centre spot.
    pub fn kick_off(&mut self, sides: [u8; MOST]) {
        for (m, side) in self.men.iter_mut().zip(sides) {
            m.side = side;
            m.goals = 0;
            m.saves = 0;
            m.touches = 0;
            m.swing = 0;
            m.fouls = 0;
            m.grudge = 0;
            m.dives = 0;
            m.feint = 0;
            m.sweep = 0;
            m.appeal = 0;
        }
        self.claim = None;
        self.free = false;
        // Slowest goes in goal, as on any green.
        let mut by_pace: Vec<usize> = (0..MOST).filter(|&i| self.men[i].on).collect();
        by_pace.sort_by(|&a, &b| self.men[a].pace.total_cmp(&self.men[b].pace).then(a.cmp(&b)));
        for (order, i) in by_pace.into_iter().enumerate() {
            self.men[i].order = order as u8;
        }
        self.end_kick = None;
        self.throw_in = None;
        self.break_to = None;
        self.outlets = Default::default();
        self.kickabout = false;
        self.score = [0, 0];
        self.said = None;
        self.centre_restart(0);
    }

    fn centre_restart(&mut self, side: u8) {
        self.ball = P2::default();
        self.height = BALL;
        self.roll = P2::default();
        self.rise = 0.;
        self.held = None;
        self.shot = None;
        self.last = None;
        self.before = None;
        self.stage = Stage::Out { side, restart: true, since: self.tick };
    }

    pub fn count(&self, side: u8) -> usize {
        self.men.iter().filter(|m| m.on && m.side == side).count()
    }

    fn rank(&self, i: usize) -> usize {
        let me = &self.men[i];
        self.men.iter().filter(|m| m.on && m.side == me.side && m.order < me.order).count()
    }

    pub fn keeper(&self, i: usize) -> bool {
        !self.kickabout && self.men[i].on && self.rank(i) == 0
    }

    fn roll_die(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Roughly bell shaped about zero, mostly within one either way.
    fn bell(&mut self) -> f32 {
        (self.roll_die() + self.roll_die() + self.roll_die() - 1.5) * 1.3
    }

    fn top(&self, i: usize) -> f32 {
        let m = &self.men[i];
        m.pace * (0.6 + 0.4 * m.wind)
    }

    /// Where the ball will be in `t` seconds if nobody touches it.
    pub fn ball_at(&self, t: f32) -> P2 {
        let v = self.roll.len();
        if self.held.is_some() || v < 0.05 {
            return self.ball;
        }
        let slow = TURF + 0.4;
        let t = t.min(v / slow);
        let p = self.ball + self.roll.unit() * (v * t - 0.5 * slow * t * t);
        P2::new(
            p.x.clamp(-HALF_LENGTH - APRON.x, HALF_LENGTH + APRON.x),
            p.z.clamp(-HALF_WIDTH - APRON.z, HALF_WIDTH + APRON.z),
        )
    }

    /// When and where this player could first meet the ball.
    fn meet(&self, i: usize) -> (f32, P2) {
        let m = &self.men[i];
        let top = self.top(i).max(1.);
        for s in 0..30 {
            let t = s as f32 * 0.1;
            // A cross sailing over the near post belongs to the runner
            // underneath its descent, even if someone can get there first.
            if self.height + t * (self.rise - 0.5 * G * (t + DT)) > 2. {
                continue;
            }
            let p = self.ball_at(t);
            if ((p - m.at).len() - REACH * 0.6).max(0.) / top <= t {
                return (t, p);
            }
        }
        let p = self.ball_at(3.);
        (3. + (p - m.at).len() / top, p)
    }

    fn in_box(&self, p: P2, side: u8) -> bool {
        (p.x + dir(side) * HALF_LENGTH).abs() < BOX.x && p.z.abs() < BOX.z
    }

    /// The player of each side best placed to go for the ball.
    fn chasers(&self) -> [Option<usize>; 2] {
        let mut best: [Option<(f32, usize)>; 2] = [None, None];
        let soon = self.ball_at(0.5);
        for (i, m) in self.men.iter().enumerate() {
            if !m.on || m.dazed > 0 || m.wait > 8 {
                continue;
            }
            if self.keeper(i) && !self.in_box(soon, m.side) {
                continue;
            }
            let t = self.meet(i).0;
            let slot = &mut best[m.side as usize];
            if slot.is_none_or(|(b, _)| t < b) {
                *slot = Some((t, i));
            }
        }
        best.map(|b| b.map(|(_, i)| i))
    }

    fn outfield(&self, i: usize) -> (usize, usize) {
        let m = &self.men[i];
        let keeper = usize::from(!self.kickabout);
        (self.rank(i).saturating_sub(keeper), self.count(m.side).saturating_sub(keeper).max(1))
    }

    /// This player's place in the side's shape, which moves with the ball.
    fn anchor(&self, i: usize, attacking: bool, own_half: bool) -> P2 {
        let m = &self.men[i];
        let d = dir(m.side);
        let (r, n) = self.outfield(i);
        const SHAPES: [&[(f32, f32)]; 4] = [
            &[(0.15, 0.)],
            &[(-0.35, -0.25), (0.4, 0.3)],
            &[(-0.45, 0.), (0.2, -0.6), (0.35, 0.6)],
            &[(-0.5, 0.), (0., -0.65), (0.1, 0.65), (0.55, 0.)],
        ];
        let (depth, width) = if n <= 4 {
            SHAPES[n - 1][r.min(n - 1)]
        } else {
            (-0.5 + 1.05 * r as f32 / (n - 1) as f32, [0., -0.6, 0.6, -0.3, 0.3][r % 5])
        };
        let mut x = depth * 0.62 * HALF_LENGTH;
        if own_half {
            // Spread through the half, the forwards up near the middle line.
            x = (depth * 0.5 - 0.6) * 0.5 * HALF_LENGTH;
        } else {
            x += d * self.ball.x * 0.4 + if attacking { 3. } else { -3. };
        }
        let x = x.clamp(-HALF_LENGTH + 3., HALF_LENGTH - 3.);
        let z = width * HALF_WIDTH * 0.88 + if own_half { 0. } else { self.ball.z * 0.2 };
        P2::new(d * x, z.clamp(-HALF_WIDTH + 1., HALF_WIDTH - 1.))
    }

    fn nearest_foe(&self, p: P2, side: u8) -> Option<(f32, usize)> {
        self.men
            .iter()
            .enumerate()
            .filter(|(_, m)| m.on && m.side != side && m.dazed == 0)
            .map(|(i, m)| ((m.at - p).len(), i))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Where this player means to go, and whether at a run.
    fn plan(&self, i: usize, chasers: [Option<usize>; 2]) -> (P2, bool) {
        let m = &self.men[i];
        let d = dir(m.side);
        let own_goal = P2::new(-d * HALF_LENGTH, 0.);
        if self.over {
            if let Some(r) = &self.rite {
                return self.rite_plan(i, r);
            }
            let a = i as f32 * std::f32::consts::TAU / MOST as f32;
            return (P2::new(a.cos(), a.sin()) * 2.6, false);
        }
        if m.swing > 0 {
            return (self.ball, true);
        }
        let chasing = chasers[m.side as usize] == Some(i);
        match self.stage {
            Stage::Goal { side, scorer, since } => {
                let fresh = self.tick - since < 75;
                if side == m.side && !self.kickabout && fresh {
                    let star = &self.men[scorer as usize];
                    return if scorer as usize == i {
                        (P2::new(d * (HALF_LENGTH - 5.), (HALF_WIDTH - 3.) * m.at.z.signum()), true)
                    } else if self.keeper(i) {
                        (own_goal + P2::new(d * 1.5, 0.), false)
                    } else {
                        (star.at, true)
                    };
                }
                if self.keeper(i) {
                    return (own_goal + P2::new(d * 1.5, 0.), false);
                }
                (self.anchor(i, false, true), false)
            }
            Stage::Out { side, restart, .. } => {
                if let Some(k) = self.end_kick {
                    return self.end_plan(k, i, side);
                }
                if let Some(t) = self.throw_in {
                    return self.throw_plan(t, i, side);
                }
                if side == m.side {
                    // Whoever is nearest fetches it.
                    let taker = self
                        .men
                        .iter()
                        .enumerate()
                        .filter(|&(j, o)| o.on && o.side == side && o.dazed == 0
                            && (!restart || !self.keeper(j)))
                        .min_by(|a, b| {
                            (a.1.at - self.ball).len().total_cmp(&(b.1.at - self.ball).len())
                        })
                        .map(|(j, _)| j);
                    if taker == Some(i) {
                        return (self.ball, (self.ball - m.at).len() > 4.);
                    }
                }
                if self.keeper(i) {
                    return (own_goal + P2::new(d * 1.5, 0.), false);
                }
                let mut to = self.anchor(i, side == m.side, restart);
                let gap = to - self.ball;
                if side != m.side && gap.len() < 4.5 {
                    to = self.ball + (if gap.len() > 0.1 { gap.unit() } else { P2::new(-d, 0.) }) * 4.5;
                }
                (to, false)
            }
            Stage::Live => {
                if self.keeper(i) {
                    return self.keep_goal(i, chasing);
                }
                if chasing {
                    // Someone running at you with the ball is not charged:
                    // get goal side of them first, then go in for it.
                    if let Some(l) = self.last.map(usize::from)
                        && self.held.is_none()
                        && self.men[l].side != m.side
                        && self.men[l].dazed == 0
                        && (self.men[l].at - self.ball).len() < 2.2
                    {
                        if m.mean {
                            return (self.men[l].at + self.men[l].vel * 0.25, true);
                        }
                        let goal_side = (m.at - own_goal).len() < (self.ball - own_goal).len();
                        if !goal_side || (m.at - self.ball).len() > 1.7 {
                            return (self.ball + (own_goal - self.ball).unit() * 1.3, true);
                        }
                    }
                    return (self.meet(i).1, true);
                }
                let ours = self
                    .held
                    .or(self.last)
                    .is_some_and(|l| self.men[l as usize].side == m.side);
                let anchor = self.anchor(i, ours, false);
                if ours {
                    return self.support(i, anchor, chasers[m.side as usize]);
                }
                let near = (self.ball - m.at).len();
                if m.ways.graft > 0.75 && near < 8. && m.wind > 0.4 {
                    // Cannot leave it alone: a second body on the ball.
                    return (self.ball + (own_goal - self.ball).unit() * 0.9, true);
                }
                let to = if self.covers(i, chasers[m.side as usize]) {
                    // The last one back stays between the ball and the goal,
                    // and steps up to meet it when it comes close.
                    let out = self.ball - own_goal;
                    if out.len() < 10. {
                        self.ball + (own_goal - self.ball).unit() * 1.4
                    } else {
                        own_goal + out * 0.45
                    }
                } else if m.ways.graft < 0.32 {
                    // Waits up the pitch for it to come back.
                    let up = (self.ball.x * d + 9.).clamp(1., HALF_LENGTH - 5.);
                    return (P2::new(d * up, anchor.z * 0.5), false);
                } else {
                    self.mark(i, anchor, own_goal, chasers)
                };
                (to, (to - m.at).len() > 6.)
            }
        }
    }

    /// Leave the ball to the presser. Track runs into the channel
    /// on our side, particularly when a cross would beat the cover.
    fn mark(&self, i: usize, anchor: P2, goal: P2, chasers: [Option<usize>; 2]) -> P2 {
        let side = self.men[i].side;
        let mut best = f32::MAX;
        let mut to = anchor;
        for (j, o) in self.men.iter().enumerate() {
            if !o.on || o.side == side || o.dazed > 0 || self.keeper(j)
                || Some(j) == chasers[o.side as usize]
            {
                continue;
            }
            // Read a sprint beyond the ball from movement alone. Step
            // across the return lane while the last back covers the goal.
            let breaking = o.vel.x * dir(o.side) > 2.
                && (self.last == Some(j as u8) || (o.at.x - self.ball.x) * dir(o.side) > 0.)
                && (o.at - self.ball).len() > 2.5;
            let read = if breaking { self.men[i].skill } else { 0. };
            let ahead = o.at + o.vel * (0.45 + 0.55 * read);
            let depth = (ahead - goal).len();
            let across = ahead.z * anchor.z < -3.;
            let cost = (ahead - anchor).len() + depth * 0.55 - 4. * read + if across { 5. } else { 0. };
            if cost < best {
                best = cost;
                let inside = ahead + (goal - ahead).unit() * 0.95;
                let cut = ahead + (self.ball - ahead).unit() * (2.4 * read).min((self.ball - ahead).len() * 0.4);
                let track = inside.lerp(cut, read);
                let danger = ((14. - depth) / 9.).clamp(0., 1.);
                to = anchor.lerp(track, 0.55 + 0.4 * danger.max(read));
            }
        }
        to
    }

    /// Read the next touch while the ball is travelling. The near wing
    /// offers a way out, the far wing attacks the space behind the marker.
    fn support(&self, i: usize, anchor: P2, receiver: Option<usize>) -> (P2, bool) {
        let m = &self.men[i];
        let d = dir(m.side);
        if let Some(to) = self.break_to
            && self.last == Some(i as u8) && m.swung < 2 * TICKS as u8
        {
            return (to, true);
        }
        let (rank, n) = self.outfield(i);
        let next = receiver.map_or(self.ball, |j| self.meet(j).1);
        let mut to = anchor;
        let mut burst = false;
        if n >= 3 && matches!(rank, 1 | 2) {
            let wing = if rank == 1 { -1. } else { 1. };
            let far_side = next.z * wing < -1.5;
            let depth = next.x * d;
            if far_side && depth > -7. && self.held.is_none() {
                // Stay wide until the ball is high enough for a cross.
                let cut = ((depth - 2.) / 7.).clamp(0., 1.);
                to = P2::new(d * (depth + 10.).min(HALF_LENGTH - 3.), wing * (7. - cut * 4.4));
                burst = true;
            } else {
                // Behind a teammate on the byline for a cutback.
                to = P2::new(d * (depth + 5.).clamp(-6., 10.), wing * (HALF_WIDTH - 2.));
            }
        } else if n == 4 && rank == 3 && next.x * d < 3. {
            // Come short inside the ball, drawing a marker off the back line.
            to = P2::new(d * (next.x * d + 6.).max(-3.), next.z * 0.38);
        }
        if let Some((gap, j)) = self.nearest_foe(to, m.side)
            && gap < 3.5
        {
            to = to + (to - self.men[j].at).unit() * (3.5 - gap);
        }
        to.x = to.x.clamp(-HALF_LENGTH + 1., HALF_LENGTH - 1.);
        to.z = to.z.clamp(-HALF_WIDTH + 1., HALF_WIDTH - 1.);
        (to, burst || (to - m.at).len() > 6.)
    }

    /// Lead a run only as far as the runner is going. Allow for the
    /// backswing and the ball slowing on grass before it reaches them.
    fn pass_target(&self, j: usize) -> P2 {
        let o = &self.men[j];
        let run = o.target - o.at;
        let pace = o.vel.dot(run.unit()).max(0.);
        let mut aim = o.at;
        for _ in 0..2 {
            let distance = (aim - self.ball).len();
            let speed = Self::pass_speed(distance);
            let time = 5. * DT + 2. * distance / (speed + 5.);
            aim = o.at + run.unit() * (pace * time).min(run.len()).min(7.);
        }
        P2::new(
            aim.x.clamp(-HALF_LENGTH + 1., HALF_LENGTH - 1.),
            aim.z.clamp(-HALF_WIDTH + 1., HALF_WIDTH - 1.),
        )
    }

    fn pass_speed(distance: f32) -> f32 {
        (25. + 2. * TURF * distance).sqrt().min(17.)
    }

    /// Whether this is the outfielder nearest their own goal, the chaser aside.
    fn covers(&self, i: usize, chaser: Option<usize>) -> bool {
        let m = &self.men[i];
        let goal = P2::new(-dir(m.side) * HALF_LENGTH, 0.);
        let back = self
            .men
            .iter()
            .enumerate()
            .filter(|(j, o)| o.on && o.side == m.side && o.dazed == 0 && Some(*j) != chaser && !self.keeper(*j))
            .min_by(|a, b| (a.1.at - goal).len().total_cmp(&(b.1.at - goal).len()))
            .map(|(j, _)| j);
        back == Some(i)
    }

    fn keep_goal(&self, i: usize, chasing: bool) -> (P2, bool) {
        let m = &self.men[i];
        let d = dir(m.side);
        let goal = P2::new(-d * HALF_LENGTH, 0.);
        // A ball on its way to the goal: get across to where it will arrive.
        let toward = -d * self.roll.x;
        if self.held.is_none() && toward > 5. {
            let line = goal.x + d * 0.7;
            let t = (line - self.ball.x) / self.roll.x;
            let z = self.ball.z + self.roll.z * t;
            if (0. ..1.6).contains(&t) && z.abs() < GOAL_HALF + 1. {
                return (P2::new(line, z.clamp(-GOAL_HALF, GOAL_HALF)), true);
            }
        }
        if chasing {
            return (self.meet(i).1, true);
        }
        let out = self.ball - goal;
        let stand = goal + out.unit() * (0.12 * out.len()).clamp(0.8, 3.);
        (P2::new(stand.x, stand.z.clamp(-GOAL_HALF, GOAL_HALF)), false)
    }

    fn touched(&mut self, i: usize) {
        self.end_kick = None;
        self.throw_in = None;
        self.break_to = None;
        self.free = false;
        let i8 = i as u8;
        if self.last != Some(i8) {
            self.before = self.last;
        }
        self.last = Some(i8);
        self.shot = None;
        self.men[i].touches += 1;
        if let Stage::Out { side, .. } = self.stage
            && side == self.men[i].side
        {
            self.stage = Stage::Live;
        }
    }

    /// How close any opponent stands to the line from `a` to `b`.
    fn lane(&self, a: P2, b: P2, side: u8) -> f32 {
        let ab = b - a;
        let l2 = ab.dot(ab).max(1e-4);
        self.men
            .iter()
            .filter(|m| m.on && m.side != side && m.dazed == 0)
            .map(|m| {
                let t = ((m.at - a).dot(ab) / l2).clamp(0., 1.);
                // Someone beside the passer matters less than someone in the way.
                (m.at - (a + ab * t)).len() + (1. - t) * 0.3
            })
            .fold(f32::MAX, f32::min)
    }

    fn wind_up(&mut self, i: usize, kind: Strike, aim: P2, speed: f32, loft: f32, err: f32, ticks: u8) {
        let m = &mut self.men[i];
        m.kind = kind;
        m.aim = aim;
        m.speed = speed;
        m.loft = loft;
        m.err = err;
        m.windup = ticks;
        m.swing = ticks;
    }

    /// A player with the ball at their feet chooses what to do with it.
    fn decide(&mut self, i: usize) -> Option<Happening> {
        let me = self.men[i];
        let d = dir(me.side);
        let goal = P2::new(d * HALF_LENGTH, 0.);
        let to_goal = goal - self.ball;
        let far = to_goal.len();
        let press = self.nearest_foe(self.ball, me.side).map_or(99., |(f, _)| f);
        let wobble = 0.22 * (1.4 - me.skill);
        let dead = matches!(self.stage, Stage::Out { .. });

        // A first touch on a fast ball can get away from anyone.
        let pace = (self.roll - me.vel).len();
        if !dead && pace > 9. && self.roll_die() > 0.35 + 0.75 * me.skill {
            let off = self.bell();
            // A square block rebounds. A glancing one skids past the boot.
            let normal = (self.ball - me.at).unit();
            let incoming = self.roll - me.vel;
            let closing = incoming.dot(normal).min(0.);
            self.roll = me.vel + (incoming - normal * (1.45 * closing)).turned(off * 0.35) * 0.62;
            self.rise = 1.2;
            self.touched(i);
            self.men[i].wait = 9;
            return None;
        }
        let ways = me.ways;
        let mut said = None;

        // Shoot.
        enum Choice {
            Shield, Shoot, Pass(passing::Delivery), Carry, Clear,
        }
        let mut best = (f32::MIN, Choice::Shield);
        if (!dead || self.free) && far < 17. && to_goal.x * d > 1.5 {
            let crowd = (1.2 - self.lane(self.ball, goal, me.side)).max(0.);
            let open = (to_goal.x.abs() / far).powi(2);
            let q = (1. - far / 17.) * 1.25 + open * 0.3 + me.nerve * 0.35 - crowd * 0.5
                + if far < 8. { 0.2 } else { 0. }
                + if press < 1.5 { 0.15 } else { 0. }
                + (ways.greed - 0.4) * 0.3
                + self.roll_die() * wobble
                - 0.1;
            best = (q, Choice::Shoot);
        }
        // Pass.
        for j in 0..MOST {
            let o = self.men[j];
            if j == i || !o.on || o.side != me.side || o.dazed > 0 {
                continue;
            }
            let Some(pass) = self.delivery(i, j, dead) else { continue };
            let aim = pass.aim;
            let gap = aim - self.ball;
            let l = gap.len();
            let space = self.nearest_foe(aim, me.side).map_or(5., |(f, _)| f.min(5.));
            let back = if self.keeper(j) { if press < 2. { 0.25 } else { 0.7 } } else { 0. };
            // Spot the passer breaking into space. A good reader can play
            // straight back into stride, but not through a covered lane.
            let returning = !dead && self.break_to.is_some() && self.last == Some(j as u8)
                && o.swung < 2 * TICKS as u8 && o.vel.x * d > 1.5 && gap.x * d > 1.;
            let bonus = if returning { me.skill * 0.55 * (space / 3.).min(1.) } else { 0. };
            let q = pass.value + bonus + 0.3 + 0.55 * gap.x * d / HALF_LENGTH + 0.4 * space / 5. - back
                - if l > 20. { 0.4 } else { 0. }
                + (1. - me.nerve) * 0.2
                + if press < 2. { 0.25 } else { 0. }
                + if dead { 1. } else { (0.4 - ways.greed) * 0.75 }
                + self.roll_die() * wobble;
            if q > best.0 {
                best = (q, Choice::Pass(pass));
            }
        }
        // Carry it. Look for the widest gap among a fan of ways forward.
        let mut way = (f32::MIN, to_goal.unit());
        for turn in [0., -0.6, 0.6, -1.2, 1.2] {
            let w = to_goal.unit().turned(turn);
            let ahead = self.ball + w * 3.;
            if ahead.x.abs() > HALF_LENGTH - 0.5 || ahead.z.abs() > HALF_WIDTH - 0.8 {
                continue;
            }
            let room = self.nearest_foe(ahead, me.side).map_or(5., |(f, _)| f.min(5.));
            let s = room - turn.abs() * 1.1;
            if s > way.0 {
                way = (s, w);
            }
        }
        if way.0 > f32::MIN {
            let q = 0.3 + me.nerve * 0.3 + 0.4 * (way.0.max(0.) / 5.)
                - if press < 1.5 { 0.3 * (1. - ways.guile) } else { 0. }
                + (ways.greed - 0.4) * 0.3
                + self.roll_die() * wobble
                - if dead && matches!(best.1, Choice::Pass(_)) { 9. } else { 0. };
            if q > best.0 {
                best = (q, Choice::Carry);
            }
        }
        // Hoof it away from our own goal when hemmed in.
        if !dead && press < 2. && (self.ball.x + d * HALF_LENGTH).abs() < 12. {
            let q = 0.45 + self.roll_die() * wobble;
            if q > best.0 {
                best = (q, Choice::Clear);
            }
        }

        let tired = 1. - me.wind;
        match best.1 {
            Choice::Shoot => {
                // Away from the keeper, low or high as the nerve takes them.
                let keeper = (0..MOST)
                    .find(|&j| self.men[j].side != me.side && self.keeper(j))
                    .map(|j| self.men[j].at);
                // The corner whose line passes the keeper by the wider margin.
                let corner = |side: f32| goal + P2::new(0., side * (GOAL_HALF - 0.45));
                let margin = |side: f32| {
                    keeper.map_or(0., |k| {
                        let way = (corner(side) - self.ball).unit();
                        let off = k - self.ball;
                        (off.x * way.z - off.z * way.x).abs()
                    })
                };
                let gap = margin(1.) - margin(-1.);
                let side = if gap.abs() < 0.3 {
                    if self.roll_die() < 0.5 { 1. } else { -1. }
                } else {
                    gap.signum()
                };
                let aim = corner(side);
                let speed = 14. + 5. * me.nerve + 3. * self.roll_die();
                let hurried = 1. + (2. - press).max(0.) * 0.5;
                let err = self.bell() * (0.07 + 0.18 * (1. - me.skill) + 0.05 * tired) * hurried;
                let height = 0.25 + 1.4 * self.roll_die() + (1. - me.skill) * self.roll_die();
                self.wind_up(i, Strike::Shot, aim, speed, height, err, 8);
            }
            Choice::Pass(pass) => {
                let err = self.bell() * (0.03 + 0.1 * (1. - me.skill) + 0.03 * tired);
                self.wind_up(i, Strike::Pass, pass.aim, pass.speed, pass.loft, err, 5);
            }
            Choice::Carry if press < 2.4 && !dead && me.tricks == 0 && ways.guile > 0.3 && self.roll_die() < ways.guile * 0.6 => {
                said = self.sell(i, way.1);
                if self.men[i].feint == 0 {
                    self.roll = way.1 * (me.vel.len().max(2.5) * 1.15 + 1.2);
                    self.rise = 0.;
                    self.touched(i);
                    self.men[i].wait = 5;
                }
            }
            Choice::Carry => {
                let push = me.vel.len().max(2.5) * 1.15 + 1.2;
                let off = self.bell() * 0.12 * (1.3 - me.skill);
                self.roll = way.1.turned(off) * push;
                self.rise = 0.;
                self.touched(i);
                self.men[i].wait = 5;
            }
            Choice::Clear => {
                let aim = self.ball + P2::new(d * 20., self.bell() * 10.);
                let err = self.bell() * 0.2;
                self.wind_up(i, Strike::Clear, aim, 15., 0., err, 6);
            }
            Choice::Shield => {
                // Nothing on: shield it and turn away from the nearest opponent.
                let away = self.nearest_foe(self.ball, me.side).map_or(P2::new(d, 0.), |(_, j)| {
                    (self.ball - self.men[j].at).unit()
                });
                self.roll = away * 2.5;
                self.touched(i);
                self.men[i].wait = 6;
            }
        }

        // Take pace off a delivery into the next stride. The ball stays
        // loose throughout the wind-up, so a defender can still poke it out.
        let m = self.men[i];
        if !dead && m.swing > 0 && pace > 5. {
            let ahead = (m.aim - self.ball).unit() * 0.38;
            let seconds = f32::from(m.swing) * DT;
            let set = (me.at + ahead - self.ball) * (1. / seconds) + me.vel * 0.6;
            self.roll = set.capped(4.).lerp(self.roll, 0.16 * (1. - me.skill));
            self.rise *= 0.2;
            self.touched(i);
        }
        said
    }

    /// Play around a defender. Choose a shoulder once, at the kick, so a
    /// marker can read the run and beat us there. Don't pull the last back
    /// forward when there are two other outfielders to do the running.
    fn give_and_go(&self, i: usize) -> Option<P2> {
        let m = self.men[i];
        let d = dir(m.side);
        let pass = m.aim - m.at;
        if self.kickabout || self.keeper(i) || m.wind < 0.35 || pass.len() > 12.
            || pass.x * d > 6. || m.at.x * d > HALF_LENGTH - 5.
            || (self.outfield(i).1 >= 3 && self.covers(i, None))
        {
            return None;
        }
        let (gap, j) = self.nearest_foe(m.at + P2::new(d * 2., 0.), m.side)?;
        let marker = self.men[j];
        if gap > 4.5 || (marker.at.x - m.at.x) * d < -1. {
            return None;
        }
        let mut best = None;
        // Cautious players need a cleaner opening to leave their position.
        let mut quality = 3.6 - 1.8 * m.nerve - m.wind;
        for width in [-4., 0., 4.] {
            let to = P2::new(d * (m.at.x * d + 9.).min(HALF_LENGTH - 1.5), m.at.z + width);
            if to.z.abs() > HALF_WIDTH - 1. || (to - m.aim).len() < 4. {
                continue;
            }
            let way = (to - m.at).unit();
            let separation = (m.at + way * 3. - marker.at - marker.vel * 0.4).len();
            let room = self.lane(m.aim, to, m.side).min(3.);
            let q = room + separation.min(3.) * 0.6 + way.dot(m.vel) * 0.25
                - pass.unit().dot(way) - to.z.abs() * 0.08;
            if q > quality {
                best = Some(to);
                quality = q;
            }
        }
        best
    }

    /// The end of a wind-up: the boot comes through, and meets the ball if it is still there.
    fn strike(&mut self, i: usize) {
        let me = self.men[i];
        self.men[i].met = true;
        let gap = me.aim - self.ball;
        let l = gap.len().max(0.5);
        let way = gap.unit().turned(me.err);
        self.roll = way * me.speed;
        let flight = l / me.speed;
        let chip = self.end_kick.map_or(0., |k| k.chip_rise);
        self.rise = match me.kind {
            Strike::Shot => ((me.loft - self.height + 0.5 * G * flight * flight) / flight).clamp(0., 9.),
            // Open-play chips carry their launch velocity in loft.
            Strike::Pass if me.loft > 1. => me.loft,
            Strike::Pass if chip > 0. => chip,
            Strike::Pass if me.loft > 0. && self.end_kick.is_some_and(|k| k.corner) => {
                // Allow for drag and the discrete gravity step. Bring a
                // cross down at head height just as the runner arrives.
                let time = flight * (1. + 0.06 * flight);
                (1.45 - self.height) / time + 0.5 * G * (time + DT)
            }
            Strike::Pass if me.loft > 0. => 0.5 * G * flight * 0.8,
            Strike::Pass => 0.,
            Strike::Clear => 6.,
        };
        self.record_outlet(i);
        self.touched(i);
        self.shot = (me.kind == Strike::Shot).then_some(i as u8);
        self.men[i].wait = 16;
        if me.kind == Strike::Pass {
            self.break_to = self.give_and_go(i);
        }
    }

    /// A keeper gets hands to the ball in their own box.
    fn handle(&mut self, i: usize) -> Option<Happening> {
        let me = self.men[i];
        let d = dir(me.side);
        let speed = self.roll.len().hypot(self.rise);
        let shooter = self.shot.filter(|&s| self.men[s as usize].side != me.side);
        let hold = (1.15 - speed / 26. + 0.3 * me.skill).clamp(0.15, 1.);
        self.touched(i);
        self.shot = None;
        if self.roll_die() < hold {
            self.held = Some(i as u8);
            self.held_for = 0;
        } else {
            let wide = if self.roll_die() < 0.5 { 1. } else { -1. };
            self.roll = P2::new(d * (3. + 4. * self.roll_die()), wide * (3. + 5. * self.roll_die()));
            self.rise = 2. + 3. * self.roll_die();
            self.men[i].wait = 12;
        }
        shooter.map(|shooter| {
            self.men[i].saves += 1;
            Happening::Save { keeper: i as u8, shooter }
        })
    }

    /// The keeper sends the ball out to whoever is in most room.
    fn distribute(&mut self, i: usize) {
        let me = self.men[i];
        let d = dir(me.side);
        let mut best: Option<(f32, P2)> = None;
        for (j, o) in self.men.iter().enumerate() {
            if j == i || !o.on || o.side != me.side {
                continue;
            }
            let l = (o.at - me.at).len();
            let room = self.nearest_foe(o.at, me.side).map_or(5., |(f, _)| f.min(5.));
            let q = room + 0.1 * (o.at.x - me.at.x) * d - if l > 22. { 3. } else { 0. };
            if best.is_none_or(|(b, _)| q > b) {
                best = Some((q, o.at + o.vel * 0.8));
            }
        }
        let aim = best.map_or(me.at + P2::new(d * 14., 0.), |(_, p)| p);
        let gap = aim - me.at;
        let l = gap.len().max(1.);
        let speed = (l * 0.9 + 5.).clamp(8., 16.);
        let off = self.bell() * (0.04 + 0.08 * (1. - me.skill));
        self.held = None;
        self.ball = me.at + gap.unit() * 0.5;
        // Thrown from overhead, clear of anyone standing close.
        self.height = 2.05;
        self.roll = gap.unit().turned(off) * speed;
        self.rise = 0.5 * G * (l / speed) * 0.85;
        self.touched(i);
        let m = &mut self.men[i];
        m.wait = 20;
    }

    /// Feet first: someone nicks it off the player who has it, or is beaten.
    fn tackle(&mut self, i: usize, from: usize) {
        let me = self.men[i];
        let other = self.men[from];
        let wins = 0.58 + 0.5 * (me.skill - other.skill) + 0.2 * (me.ways.bite - 0.3);
        if self.roll_die() < wins {
            let off = self.bell() * 0.7;
            let away = (self.ball - other.at).unit().lerp(P2::new(dir(me.side), 0.), 0.4).unit();
            self.roll = away.turned(off) * (4.5 + 3. * self.roll_die());
            self.rise = 0.;
            self.touched(i);
            self.men[i].wait = 6;
            self.men[from].wait = self.men[from].wait.max(14);
            self.men[from].swing = 0;
        } else {
            self.men[i].wait = 18;
        }
    }

    fn touches(&mut self) -> Option<Happening> {
        // Let the sides run back into shape, including the keepers. A
        // straggler or a player recovering from a knock cannot stall play.
        if let Stage::Out { side, restart: true, since } = self.stage
            && !self.kickabout && !self.over && self.tick - since < 9 * TICKS
        {
            for (i, m) in self.men.iter().enumerate().filter(|(_, m)| m.on) {
                let depth = -dir(m.side) * m.at.x;
                if (self.keeper(i) && depth < HALF_LENGTH - 4.)
                    || (m.side != side && (depth < 0. || m.at.len() < 3.5))
                    || (m.side == side && depth < -1.)
                {
                    return None;
                }
            }
        }
        // Everyone finishes their motion, but only one contact can impart
        // momentum. Compare reach before changing the ball or possession.
        enum Contact {
            Swing,
            Hands,
            Foot,
            Head,
        }
        let mut best = None;
        let mut margin = f32::NEG_INFINITY;
        for k in 0..MOST {
            let i = (k + self.tick as usize) % MOST;
            let me = self.men[i];
            if !me.on || me.dazed > 0 || self.throw_in.is_some_and(|t| t.taker == i) {
                continue;
            }
            if me.swing > 0 {
                self.men[i].swing -= 1;
                if me.swing > 1 {
                    continue;
                }
                self.men[i].swung = 0;
                self.men[i].met = false;
                self.men[i].wait = 10;
            } else if me.wait > 0 || self.over {
                continue;
            }
            if self.held.is_some() {
                continue;
            }
            let dead = match self.stage {
                Stage::Live => false,
                Stage::Out { side, .. } if side == me.side => true,
                _ => continue,
            };
            let far = (self.ball - me.at).len();
            if far >= REACH + 0.3 {
                continue;
            }
            // A fast ball already travelling away is beyond a new trap.
            // A boot already swinging through can still catch it.
            let hands = if me.dive > 0 { 1. } else { 0.7 };
            let (reach, contact) = if me.swing == 1 {
                if self.height >= 1. {
                    continue;
                }
                (REACH + 0.3, Contact::Swing)
            } else if !dead && self.keeper(i) && self.in_box(self.ball, me.side) && self.height < 2.3
                && far < hands
            {
                (hands, Contact::Hands)
            } else if self.height < 1. {
                if !dead && (self.ball - me.at).dot(self.roll - me.vel) > 5. * far {
                    continue;
                }
                (REACH, Contact::Foot)
            } else if !dead && self.height < 2. {
                (0.6, Contact::Head)
            } else {
                continue;
            };
            if far < reach && reach - far > margin {
                best = Some((i, contact));
                margin = reach - far;
            }
        }
        let (i, contact) = best?;
        let me = self.men[i];
        match contact {
            Contact::Swing => self.strike(i),
            Contact::Hands => return self.handle(i),
            Contact::Foot => {
                let holder = self.last.map(usize::from).filter(|&l| {
                    let o = &self.men[l];
                    self.stage == Stage::Live && !self.kickabout && o.side != me.side && o.dazed == 0
                        && (o.at - self.ball).len() < 1.6 && (self.roll - o.vel).len() < 8.
                });
                if let Some(from) = holder {
                    self.tackle(i, from);
                } else {
                    return self.decide(i);
                }
            }
            Contact::Head => self.header(i),
        }
        None
    }

    fn bodies(&mut self, chasers: [Option<usize>; 2]) -> Option<Happening> {
        let mut said = None;
        for i in 0..MOST {
            if !self.men[i].on {
                continue;
            }
            if (self.tick as usize + i) % 5 == 0 || self.men[i].swing > 0 {
                // The red mist comes and goes; a debt does not.
                let me = self.men[i];
                let owes = self.last.is_some_and(|l| me.grudge == l + 1);
                self.men[i].mean = !self.kickabout && chasers[me.side as usize] == Some(i)
                    && (owes || me.ways.bite > 0.62 && (self.tick / 75 + i as u32 * 3) % 4 == 0);
                let (target, sprint) = self.plan(i, chasers);
                self.men[i].target = target;
                self.men[i].sprint = sprint;
                // A keeper throws themselves at a shot they cannot walk to.
                if self.stage == Stage::Live && self.keeper(i) && sprint && self.held.is_none()
                    && -dir(self.men[i].side) * self.roll.x > 9.
                    && (target - self.men[i].at).len() > 0.8
                    && self.men[i].dive == 0
                {
                    self.men[i].dive = 14;
                }
            }
            let ball = self.ball;
            let look_at = self.rite.as_ref().filter(|_| self.over).map(|r| self.rite_look(i, r));
            let whip = self.whip(i);
            // Nobody runs as fast with a ball at their feet.
            let carrying = self.last == Some(i as u8) && (ball - self.men[i].at).len() < 3.;
            let top = self.top(i) * if carrying { 0.8 } else { 1. };
            let m = &mut self.men[i];
            m.wait = m.wait.saturating_sub(1);
            m.swung = m.swung.saturating_add(1);
            if m.dazed > 0 {
                m.dazed -= 1;
                m.vel = m.vel * 0.86;
            } else {
                let diving = m.dive > 0;
                m.dive = m.dive.saturating_sub(1);
                let top = if diving { 5.5 } else if m.sprint { top } else { top * 0.62 };
                let to = m.target - m.at;
                let far = to.len();
                let mut want = if far < 0.05 { P2::default() } else { to.unit() * top.min(far * 3.) };
                if whip.is_some() || m.appeal > 0 {
                    // Planted for the whip; or stood with the arms out.
                    want = want * 0.25;
                }
                let grip = if diving { 11. } else { 8. };
                m.vel = m.vel + (want - m.vel).capped(grip * DT);
            }
            m.at = m.at + m.vel * DT;
            m.at.x = m.at.x.clamp(-HALF_LENGTH - APRON.x, HALF_LENGTH + APRON.x);
            m.at.z = m.at.z.clamp(-HALF_WIDTH - APRON.z, HALF_WIDTH + APRON.z);
            let speed = m.vel.len();
            let effort = speed / m.pace.max(1.);
            m.wind = if effort > 0.7 {
                (m.wind - 0.0035 * effort * effort * DT).max(0.2)
            } else {
                (m.wind + 0.0012 * DT).min(1.)
            };
            let look = if let Some(t) = self.throw_in.filter(|t| t.taker == i && t.winding()) {
                (t.aim - m.at).angle()
            } else if m.swing > 0 {
                (m.aim - m.at).angle()
            } else if speed > 1.2 {
                m.vel.angle()
            } else if let Some(at) = look_at {
                (at - m.at).angle()
            } else {
                (ball - m.at).angle()
            };
            let (look, rate) = whip.unwrap_or((look, 9.));
            let turn = look - m.face;
            let turn = turn.sin().atan2(turn.cos());
            m.face += turn.clamp(-rate * DT, rate * DT);
        }
        // Bodies are solid to one another, and a hard meeting takes someone's feet.
        for i in 0..MOST {
            for j in i + 1..MOST {
                let (a, b) = (self.men[i], self.men[j]);
                if !a.on || !b.on {
                    continue;
                }
                let gap = b.at - a.at;
                let l = gap.len();
                if l >= 0.55 || l < 1e-4 {
                    continue;
                }
                let n = gap * (1. / l);
                let apart = n * ((0.55 - l) * 0.5);
                self.men[i].at = a.at - apart;
                self.men[j].at = b.at + apart;
                let closing = (a.vel - b.vel).dot(n);
                // Teammates can usually pull out of a challenge, unless
                // both have committed to crossing runs at speed.
                let teammates = a.side == b.side;
                if closing < 5.2 || a.dazed > 0 || b.dazed > 0 || self.over
                    || (teammates && (self.kickabout || closing < 6.8 || !a.sprint || !b.sprint))
                {
                    continue;
                }
                let holding = |k: usize| self.held == Some(k as u8);
                let weight = |m: &Man| m.vel.len() * m.ways.mass;
                let (down, by, push) = if holding(i) || (!holding(j) && weight(&a) > weight(&b)) {
                    (j, i, n)
                } else {
                    (i, j, n * -1.)
                };
                let foul = self.charged(down, by);
                let share = 2. * self.men[by].ways.mass / (a.ways.mass + b.ways.mass);
                let dv = push * (closing * 0.6 * share.clamp(0.6, 1.5));
                let m = &mut self.men[down];
                m.dazed = (18. + closing * 4.).min(70.) as u8;
                m.vel = m.vel + dv;
                m.hit = (self.tick, dv);
                m.swing = 0;
                m.feint = 0;
                self.men[by].vel = self.men[by].vel * 0.5;
                if foul {
                    said = Some(self.open_claim(by, down, How::Barge));
                } else if closing > 6.5 {
                    said = Some(Happening::Knock { down: down as u8, by: by as u8 });
                }
            }
        }
        said
    }

    fn in_hands(&mut self, hands: P2) {
        self.ball = P2::new(
            hands.x.clamp(-HALF_LENGTH - APRON.x, HALF_LENGTH + APRON.x),
            hands.z.clamp(-HALF_WIDTH - APRON.z, HALF_WIDTH + APRON.z),
        );
    }

    fn fly(&mut self) -> Option<Happening> {
        if let Some(k) = self.held {
            let m = self.men[k as usize];
            let hands = m.at + P2::new(m.face.cos(), m.face.sin()) * 0.38;
            self.in_hands(hands);
            self.height = 1.1;
            self.roll = m.vel;
            self.rise = 0.;
            self.held_for += 1;
            if self.held_for > 55 && !self.over {
                self.distribute(k as usize);
            }
            return None;
        }
        let before = self.ball;
        let on_pitch = before.x.abs() <= HALF_LENGTH && before.z.abs() <= HALF_WIDTH;
        let in_net = before.x.abs() > HALF_LENGTH && before.z.abs() < GOAL_HALF && self.height < GOAL_HEIGHT;
        self.rise -= G * DT;
        self.height += self.rise * DT;
        let grounded = self.height <= BALL + 0.005;
        if self.height <= BALL {
            self.height = BALL;
            if self.rise < -1.4 {
                self.rise *= if on_pitch { -0.55 } else { -0.3 };
                self.roll = self.roll * 0.82;
            } else {
                self.rise = 0.;
            }
        }
        let speed = self.roll.len();
        if speed > 0. {
            let slow = if !grounded {
                0.12 * speed
            } else if on_pitch {
                TURF + 0.25 * speed
            } else {
                // Tundra: tussocks stop a ball in a few metres.
                12.
            };
            self.roll = self.roll * ((speed - slow * DT).max(0.) / speed);
        }
        self.roll = self.roll + self.wind * (if grounded { 0.03 } else { 0.14 } * DT);
        if in_net {
            self.roll = self.roll * 0.6;
        }
        self.ball = before + self.roll * DT;
        let mut said = None;

        // At a corner the first line crossed determines the restart.
        if self.stage == Stage::Live && before.z.abs() <= HALF_WIDTH && self.ball.z.abs() > HALF_WIDTH {
            let line = HALF_WIDTH * self.ball.z.signum();
            let spot = before.lerp(self.ball, (line - before.z) / (self.ball.z - before.z));
            if spot.x.abs() <= HALF_LENGTH {
                self.dead(self.ball.x.signum(), Some(spot));
            }
        }
        // The goal line.
        let end = self.ball.x.signum();
        if before.x.abs() <= HALF_LENGTH && self.ball.x.abs() > HALF_LENGTH {
            let t = (HALF_LENGTH - before.x.abs()) / (self.ball.x.abs() - before.x.abs()).max(1e-6);
            let z = before.z + (self.ball.z - before.z) * t;
            let low = self.height < GOAL_HEIGHT - BALL;
            let striker = self.shot.or(self.last);
            if z.abs() < GOAL_HALF - BALL && low {
                if self.stage == Stage::Live {
                    if self.throw_in.is_some() {
                        // A throw straight into the net cannot score.
                        self.dead(end, None);
                    } else {
                        said = self.goal(if end > 0. { 0 } else { 1 });
                    }
                }
            } else if (z.abs() - GOAL_HALF).abs() <= BALL + 0.07 && self.height < GOAL_HEIGHT + BALL
                || z.abs() < GOAL_HALF && (self.height - GOAL_HEIGHT).abs() <= BALL + 0.07
            {
                // Woodwork.
                self.ball.x = end * (HALF_LENGTH - 0.02);
                self.roll = P2::new(-self.roll.x * 0.55, self.roll.z + self.bell() * 2.);
                if let Some(shooter) = striker.filter(|_| self.stage == Stage::Live) {
                    said = Some(Happening::Post { shooter });
                }
            } else if self.stage == Stage::Live {
                self.dead(end, None);
            }
        }
        // The net holds what goes in; the banks hold the rest.
        if self.ball.x.abs() > HALF_LENGTH && in_net {
            self.ball.x = self.ball.x.clamp(-HALF_LENGTH - GOAL_DEPTH + BALL, HALF_LENGTH + GOAL_DEPTH - BALL);
            self.ball.z = self.ball.z.clamp(-GOAL_HALF + BALL, GOAL_HALF - BALL);
            self.height = self.height.min(GOAL_HEIGHT - BALL);
        }
        let (far_x, far_z) = (HALF_LENGTH + APRON.x - 0.5, HALF_WIDTH + APRON.z - 0.5);
        if self.ball.x.abs() > far_x || self.ball.z.abs() > far_z {
            self.ball = P2::new(self.ball.x.clamp(-far_x, far_x), self.ball.z.clamp(-far_z, far_z));
            self.roll = P2::default();
        }
        said
    }

    /// The ball has left the pitch: the side that did not put it out plays it.
    fn dead(&mut self, end: f32, touchline: Option<P2>) {
        if self.over {
            self.rite_ball(End::Missed);
            return;
        }
        self.break_to = None;
        let side = match self.last {
            _ if self.kickabout => 0,
            Some(l) => 1 - self.men[l as usize].side,
            // Nobody touched it: the side defending that end.
            None => u8::from(end > 0.),
        };
        self.end_kick = None;
        self.throw_in = None;
        if let Some(spot) = touchline.filter(|_| !self.kickabout) {
            self.start_throw(side, spot);
        } else if !self.kickabout {
            self.start_end_kick(side, end);
        }
        self.shot = None;
        self.stage = Stage::Out { side, restart: false, since: self.tick };
    }

    fn goal(&mut self, side: u8) -> Option<Happening> {
        if self.over {
            self.rite_ball(End::Scored);
            return None;
        }
        let last = self.last?;
        let on_side = |k: u8| self.men[k as usize].side == side;
        let (scorer, own) = if self.kickabout || on_side(last) {
            (last, false)
        } else if let Some(s) = self.shot.or(self.before).filter(|&s| on_side(s)) {
            (s, false)
        } else {
            (last, true)
        };
        let assist = self.before.filter(|&b| !own && scorer == last && b != scorer && on_side(b));
        self.stage = Stage::Goal { side, scorer, since: self.tick };
        self.shot = None;
        if self.kickabout {
            return None;
        }
        self.score[side as usize] = self.score[side as usize].saturating_add(1);
        if !own {
            self.men[scorer as usize].goals += 1;
        }
        Some(Happening::Goal { side, scorer, assist, own })
    }

    /// One thirtieth of a second.
    pub fn step(&mut self) -> Option<Happening> {
        self.tick += 1;
        match self.stage {
            Stage::Goal { side, since, .. } if self.tick - since > 150 => {
                if self.kickabout {
                    self.stage = Stage::Out { side: 0, restart: true, since: self.tick };
                } else {
                    self.centre_restart(1 - side);
                }
            }
            // Nobody has got to it: fetch a spare ball rather than stand about.
            Stage::Out { since, .. } if self.tick - since > 20 * TICKS => {
                self.ball = P2::new(
                    self.ball.x.clamp(-HALF_LENGTH + 1., HALF_LENGTH - 1.),
                    self.ball.z.clamp(-HALF_WIDTH + 1., HALF_WIDTH - 1.),
                );
                self.roll = P2::default();
                self.end_kick = None;
                self.throw_in = None;
                self.stage = Stage::Live;
            }
            _ => {}
        }
        if self.over {
            self.end_kick = None;
            self.throw_in = None;
            self.rite_step();
        }
        let chasers = self.chasers();
        let knock = self.bodies(chasers);
        let (touch, flight) = if let (Some(t), Stage::Out { side, .. }) = (self.throw_in, self.stage) {
            self.take_throw(t, side);
            (None, None)
        } else if let (Some(k), Stage::Out { side, .. }) = (self.end_kick, self.stage) {
            self.take_end_kick(k, side);
            (None, None)
        } else {
            (self.touches(), self.fly())
        };
        let contact = if self.over { None } else { self.contact() };
        // Several players can collide on the tick of a save or a feint.
        // Report the actual pending claim so the later verdict has a cause.
        // A goal still takes precedence and ends the dispute.
        let said = match (flight, self.claim, contact) {
            (Some(Happening::Goal { .. }), _, _) => flight,
            (_, Some(c), _) if c.since == self.tick && self.stage == Stage::Live => {
                Some(Happening::Foul { by: c.by, on: c.on, how: c.how })
            }
            (_, _, Some(Happening::Given { .. } | Happening::PlayOn { .. })) => contact,
            _ => flight.or(touch).or(contact).or(knock),
        };
        if let Some(h) = said {
            self.said = Some((self.tick, h));
        }
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn squad(seed: u64, a_side: usize) -> Play {
        let mut play = Play::new(seed);
        let mut sides = [0u8; MOST];
        for slot in 0..2 * a_side {
            let k = slot as f32;
            sides[slot] = (slot % 2) as u8;
            play.enter(slot, 0, Legs {
                pace: 5.2 + 0.25 * (k * 1.7).sin(),
                skill: 0.55 + 0.25 * (k * 2.9).sin(),
                nerve: 0.5 + 0.3 * (k * 4.1).cos(),
                wind: 0.9,
                left_footed: slot % 4 == 0,
                ..Legs::default()
            });
        }
        for _ in 0..MINUTE {
            play.step();
        }
        play.kick_off(sides);
        play
    }

    #[test]
    fn centre_ball_waits_for_the_keeper_and_returns_after_a_goal() {
        let mut p = squad(5, 5);
        assert_eq!(p.ball, P2::default());
        assert_eq!(p.roll, P2::default());
        let keeper = (0..MOST).find(|&i| p.keeper(i) && p.men[i].side == 1).unwrap();
        p.men[keeper].at = P2::new(-12., 0.);
        for _ in 0..TICKS {
            p.step();
            assert_eq!(p.ball, P2::default());
        }
        for _ in 0..12 * TICKS {
            if p.stage == Stage::Live { break; }
            p.step();
        }
        assert_eq!(p.stage, Stage::Live);
        p.ball = P2::new(HALF_LENGTH + 0.4, 0.);
        p.roll = P2::new(3., 1.);
        p.stage = Stage::Goal { side: 0, scorer: 0, since: p.tick - 150 };
        p.step();
        assert_eq!(p.ball, P2::default());
        assert_eq!(p.roll, P2::default());
        assert!(matches!(p.stage, Stage::Out { side: 1, restart: true, .. }));
    }

    #[test]
    fn short_pass_sends_the_passer_around_the_marker_until_a_turnover() {
        let mut p = squad(9, 3);
        p.stage = Stage::Live;
        let i = (0..6).find(|&i| !p.keeper(i) && p.men[i].side == 0).unwrap();
        for m in &mut p.men[..6] {
            m.at = P2::new(-14., 0.);
            m.vel = P2::default();
            m.dazed = 0;
        }
        p.ball = P2::default();
        p.men[i].at = p.ball;
        p.men[i].wind = 1.;
        p.men[i].swung = 0;
        p.men[1].at = P2::new(2., 0.);
        p.wind_up(i, Strike::Pass, P2::new(0., 6.), 8., 0., 0., 5);
        p.men[i].swing = 0;
        p.strike(i);
        let (to, sprint) = p.plan(i, [None; 2]);
        assert!(sprint && to.x > 6. && to.z < -2., "{to:?}");
        p.touched(1);
        assert_ne!(p.plan(i, [None; 2]).0, to);
        assert!(p.break_to.is_none());
        p.men[i].wind = 0.25;
        assert!(p.give_and_go(i).is_none());
    }

    #[test]
    fn the_other_side_fetches_and_throws_from_the_crossing() {
        for sign in [-1., 1.] {
            let mut p = squad(42, 4);
            p.stage = Stage::Live;
            p.last = Some(0);
            p.ball = P2::new(2., sign * (HALF_WIDTH - 0.1));
            p.height = BALL;
            p.roll = P2::new(8., sign * 12.);
            p.fly();
            assert!(matches!(p.stage, Stage::Out { side: 1, .. }));
            let mut overhead = false;
            for _ in 0..15 * TICKS {
                p.step();
                let t = p.throw_in.expect("restart still belongs to the throwing side");
                let m = p.men[t.taker];
                assert_eq!(m.swing, 0);
                overhead |= p.throw_arms(t.taker).is_some_and(|a| a < -3.) && p.height > 1.8;
                if p.stage == Stage::Live {
                    assert!(overhead);
                    assert_eq!(p.last, Some(t.taker as u8));
                    assert_eq!(m.side, 1);
                    assert!((m.at.x - 2.067).abs() < 0.15 && m.at.z * sign >= HALF_WIDTH);
                    assert!(p.roll.z * sign < 0. && p.rise > 0.);
                    break;
                }
            }
            assert_eq!(p.stage, Stage::Live);
        }
    }

    #[test]
    fn far_wing_breaks_inside_and_the_pass_stops_leading_at_the_post() {
        let mut p = squad(5, 5);
        p.ball = P2::new(10., -8.);
        for m in &mut p.men {
            m.at = P2::default();
        }
        let wing = (0..MOST).find(|&j| p.men[j].side == 0 && p.outfield(j) == (2, 4)).unwrap();
        let (target, sprint) = p.support(wing, p.anchor(wing, true, false), None);
        assert!(sprint && target.x > p.ball.x && (2.0..4.0).contains(&target.z));
        let m = &mut p.men[wing];
        m.at = target - P2::new(2., -1.);
        m.target = target;
        m.vel = (target - m.at).unit() * 5.;
        assert!((p.pass_target(wing) - target).len() < 0.01);
    }

    #[derive(Default, Debug)]
    struct Tally {
        goals: u32,
        saves: u32,
        posts: u32,
        knocks: u32,
        trips: u32,
        clobbers: u32,
        jukes: u32,
        sat: u32,
        fouls: [u32; 3],
        given: u32,
        waved: u32,
        outs: u32,
        dead: u32,
        touches: u32,
        passes: u32,
        /// Mean distance from an outfield player to their nearest teammate, in tenths of a metre.
        spread: u32,
    }

    fn run(play: &mut Play, minutes: u32) -> Tally {
        let mut t = Tally::default();
        let mut live = true;
        let mut last = None;
        let mut spread = 0f64;
        for _ in 0..minutes * MINUTE {
            let event = play.step();
            if let Some(c) = play.claim().filter(|c| c.since == play.tick && play.stage == Stage::Live) {
                assert_eq!(event, Some(Happening::Foul { by: c.by, on: c.on, how: c.how }));
            }
            match event {
                Some(Happening::Goal { .. }) => t.goals += 1,
                Some(Happening::Save { .. }) => t.saves += 1,
                Some(Happening::Post { .. }) => t.posts += 1,
                Some(Happening::Knock { .. }) => t.knocks += 1,
                Some(Happening::Trip { .. }) => t.trips += 1,
                Some(Happening::Clobber { .. }) => t.clobbers += 1,
                Some(Happening::Juke { down, .. }) => {
                    t.jukes += 1;
                    t.sat += u32::from(down);
                }
                Some(Happening::Foul { how, .. }) => t.fouls[how as usize] += 1,
                Some(Happening::Given { .. }) => t.given += 1,
                Some(Happening::PlayOn { .. }) => t.waved += 1,
                None => {}
            }
            let now = play.stage == Stage::Live;
            if live && matches!(play.stage, Stage::Out { .. }) {
                t.outs += 1;
            }
            live = now;
            t.dead += u32::from(!now);
            let (mut sum, mut n) = (0., 0.);
            for (i, m) in play.men.iter().enumerate().filter(|(i, m)| m.on && !play.keeper(*i)) {
                let near = play
                    .men
                    .iter()
                    .enumerate()
                    .filter(|(j, o)| *j != i && o.on && o.side == m.side && !play.keeper(*j))
                    .map(|(_, o)| (o.at - m.at).len())
                    .fold(f32::MAX, f32::min);
                if near < f32::MAX {
                    sum += near;
                    n += 1.;
                }
            }
            if n > 0. {
                spread += f64::from(sum / n);
            }
            if play.last != last {
                if let (Some(a), Some(b)) = (last, play.last)
                    && play.men[a as usize].side == play.men[b as usize].side
                {
                    t.passes += 1;
                }
                last = play.last;
            }
            assert!(play.ball.x.is_finite() && play.ball.z.is_finite() && play.height.is_finite());
            assert!(play.height >= BALL - 1e-3 && play.height < 30.);
            assert!(play.ball.x.abs() <= HALF_LENGTH + APRON.x && play.ball.z.abs() <= HALF_WIDTH + APRON.z);
            for m in play.men.iter().filter(|m| m.on) {
                assert!(m.at.x.is_finite() && m.at.z.is_finite());
                assert!(m.vel.len() < 9., "nobody runs at {}", m.vel.len());
            }
        }
        t.touches = play.men.iter().map(|m| u32::from(m.touches)).sum();
        t.spread = (spread / f64::from(minutes * MINUTE) * 10.) as u32;
        t
    }

    /// cargo test -p sim_core --lib field_game::play -- --nocapture
    #[test]
    fn matches_are_played_not_recited() {
        let mut results = std::collections::BTreeSet::new();
        let mut goals = 0;
        let mut passes = 0;
        for seed in 1..=12u64 {
            for a_side in [2usize, 3, 5] {
                let mut play = squad(seed * 7919 + a_side as u64, a_side);
                let t = run(&mut play, 10);
                println!("{a_side} a side, seed {seed}: {:?} {t:?}", play.score);
                assert_eq!(u32::from(play.score[0] + play.score[1]), t.goals);
                // The ball is in play most of the time and both sides see it.
                assert!(t.dead < 10 * MINUTE * 6 / 10, "mostly dead ball: {t:?}");
                for side in 0..2u8 {
                    let seen: u32 = play.men.iter().filter(|m| m.on && m.side == side).map(|m| u32::from(m.touches)).sum();
                    assert!(seen > 20, "side {side} hardly touched it: {seen}");
                }
                results.insert(play.score);
                goals += t.goals;
                passes += t.passes;
            }
        }
        // Thirty-six matches: goals happen, not by the dozen, and no two days alike.
        assert!((36..=36 * 9).contains(&goals), "{goals} goals in 36 matches");
        assert!(passes > 36 * 20, "{passes} passes in 36 matches");
        assert!(results.len() >= 8, "only {} different scores", results.len());
    }

    /// Ten people as different as islanders are: three with heavy tails,
    /// a hog, a goal-hanger, somebody who cannot leave the ball alone.
    pub(super) fn islanders(seed: u64, a_side: usize) -> Play {
        let mut play = squad(seed, a_side);
        let mut rng = seed | 1;
        let mut die = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng >> 40) as f32 / (1u64 << 24) as f32
        };
        for m in play.men.iter_mut().filter(|m| m.on) {
            let (tail, tail_kg, mass) = match (die() * 5.) as u32 {
                0 => (1.6, 12., 88.),
                1 => (0.75, 10., 62.),
                2 => (0.82, 1., 60.),
                3 => (0.68, 3.6, 80.),
                _ => (0., 0., 66.),
            };
            m.ways = Ways {
                mass, tail, tail_kg,
                greed: 0.15 + 0.75 * die(),
                graft: 0.1 + 0.85 * die(),
                guile: 0.9 * die(),
                bite: 0.05 + 0.9 * die(),
                honest: 0.2 + 0.75 * die(),
            };
        }
        play
    }

    /// cargo test -p sim_core --lib islanders_play -- --nocapture
    #[test]
    fn islanders_play_a_game_with_tails_and_tempers_in_it() {
        let mut sum = Tally::default();
        let mut goals = 0;
        for seed in 1..=12u64 {
            for a_side in [3usize, 5] {
                let mut play = islanders(seed * 104729 + a_side as u64, a_side);
                let t = run(&mut play, 10);
                println!("{a_side} a side, seed {seed}: {:?} {t:?}", play.score);
                assert!(t.dead < 10 * MINUTE * 6 / 10, "mostly dead ball: {t:?}");
                assert!(t.given + t.waved <= 14, "a match of nothing but arguments: {t:?}");
                assert!(t.given + t.waved <= t.fouls.iter().sum::<u32>(), "more verdicts than claims");
                goals += t.goals;
                sum.trips += t.trips;
                sum.clobbers += t.clobbers;
                sum.jukes += t.jukes;
                sum.sat += t.sat;
                sum.given += t.given;
                sum.waved += t.waved;
                for k in 0..3 {
                    sum.fouls[k] += t.fouls[k];
                }
            }
        }
        println!("24 matches: {goals} goals, {sum:?}");
        // Things happen to bodies in most matches, and none of them is the whole match.
        assert!((24..=24 * 9).contains(&goals), "{goals} goals");
        assert!((12..=24 * 7).contains(&(sum.trips + sum.clobbers)), "tails: {sum:?}");
        assert!((24..=24 * 18).contains(&sum.jukes) && sum.sat >= 10, "dummies: {sum:?}");
        assert!((16..=24 * 7).contains(&(sum.given + sum.waved)), "fouls: {sum:?}");
        assert!(sum.fouls.iter().all(|&n| n >= 2), "every kind of foul: {sum:?}");
        assert!(sum.given >= 6 && sum.waved >= 6, "some given, some not: {sum:?}");
    }

    #[test]
    fn nearer_boot_wins_even_when_the_other_swings_last() {
        for tick in [0, 1] {
            let mut p = squad(9, 1);
            p.stage = Stage::Live;
            p.tick = tick;
            p.ball = P2::default();
            p.height = BALL;
            for (i, x) in [(0, -0.4), (1, 0.7)] {
                p.men[i].at = P2::new(x, 0.);
                p.men[i].dazed = 0;
                p.wind_up(i, Strike::Pass, P2::new(-x * 10., 0.), 9., 0., 0., 1);
            }
            p.touches();
            assert_eq!(p.last, Some(0));
            assert!(p.men[0].met && !p.men[1].met);
            assert_eq!(p.men[1].swing, 0);
            assert!(p.roll.x > 0.);
        }
    }

    #[test]
    fn a_pass_can_be_cushioned_but_not_recalled() {
        let mut p = squad(7, 1);
        p.stage = Stage::Live;
        p.ball = P2::new(11., 0.);
        p.height = BALL;
        p.men[1].at = P2::default();
        let m = &mut p.men[0];
        m.at = P2::new(10.5, 0.);
        m.vel = P2::default();
        m.wait = 0;
        m.dazed = 0;
        m.skill = 1.;
        p.roll = P2::new(12., 0.);
        p.touches();
        assert_eq!(p.last, None);
        p.roll.x = -12.;
        p.touches();
        assert_eq!(p.last, Some(0));
        assert!(p.men[0].swing > 0 && p.roll.len() <= 4.01);
        assert!(p.held.is_none());
    }

    /// cargo test -p sim_core --lib how_goals_come -- --ignored --nocapture
    #[test]
    #[ignore]
    fn how_goals_come() {
        let mut play = squad(3, 5);
        let mut struck: Option<(u32, P2, f32)> = None;
        for _ in 0..10 * MINUTE {
            let shot = play.shot;
            let h = play.step();
            if play.shot.is_some() && shot.is_none() {
                struck = Some((play.tick, play.ball, play.roll.len()));
            }
            if let Some(Happening::Save { keeper, shooter }) = h {
                let km = play.men[keeper as usize];
                println!(
                    "t{} save from {shooter}: struck {:?} keeper at ({:.1},{:.1}) dive {} ball ({:.1},{:.1}) h {:.1} held {:?}",
                    play.tick, struck.map(|(t, p, v)| (play.tick - t, (p.x * 10.).round() / 10., (p.z * 10.).round() / 10., v.round())),
                    km.at.x, km.at.z, km.dive, play.ball.x, play.ball.z, play.height, play.held
                );
            }
            if let Some(Happening::Goal { side, scorer, .. }) = h {
                let k = (0..MOST).find(|&j| play.men[j].side != side && play.keeper(j)).unwrap();
                let km = play.men[k];
                let l = play.men[play.last.unwrap() as usize];
                println!(
                    "t{} goal by {scorer}: last at ({:.1},{:.1}) kind {:?} swung {} shot {:?} keeper at ({:.1},{:.1}) dive {} wait {} ball z {:.1} h {:.1}",
                    play.tick, l.at.x, l.at.z, l.kind, l.swung, struck.map(|(t, p, v)| (play.tick - t, (p.x * 10.).round() / 10., (p.z * 10.).round() / 10., v.round())),
                    km.at.x, km.at.z, km.dive, km.wait, play.ball.z, play.height
                );
                struck = None;
            }
        }
    }

    #[test]
    fn the_same_start_gives_the_same_match() {
        let mut a = squad(99, 4);
        let mut b = a;
        run(&mut a, 3);
        run(&mut b, 3);
        assert_eq!(a, b);
    }

    #[test]
    fn a_ball_over_the_line_between_the_posts_is_a_goal() {
        let mut play = squad(5, 2);
        play.stage = Stage::Live;
        play.ball = P2::new(HALF_LENGTH - 0.3, 0.4);
        play.height = 0.5;
        play.roll = P2::new(14., 0.);
        play.rise = 0.;
        play.last = Some(0);
        play.held = None;
        let scored = (0..10).find_map(|_| play.fly());
        assert!(matches!(scored, Some(Happening::Goal { side: 0, scorer: 0, .. })));
        assert_eq!(play.score, [1, 0]);
        // And one that is wide is not.
        let mut wide = squad(5, 2);
        wide.stage = Stage::Live;
        wide.ball = P2::new(HALF_LENGTH - 0.3, GOAL_HALF + 1.);
        wide.roll = P2::new(14., 0.);
        wide.last = Some(0);
        wide.held = None;
        assert!((0..10).all(|_| wide.fly().is_none()));
        assert_eq!(wide.score, [0, 0]);
        assert!(matches!(wide.stage, Stage::Out { side: 1, .. }));
    }
}
