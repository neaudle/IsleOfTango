//! A tail coming round into somebody, as it is seen.
//!
//! The island decides and records a sweep whole (`sim_core::sweep`): whose
//! tail, who was behind it, how heavy and how fast, where it landed, what
//! that body made of it and what its owner did. This plays it at the pace
//! of people, whatever speed the island's clock is running at. The owner
//! comes along behind the other on the way out, remembers the door, and
//! spins on one heel; the hips come round first and the tail after them,
//! left behind and then thrown past the stop. Where its far half crosses
//! the place the other is standing, that body is pushed by exactly what
//! the island says (`tumble`), along the way the tail was going: it rocks,
//! steps, or has its legs taken and lies there. Someone who saw it coming
//! steps out from under it.
//!
//! Then the owner does what the island says they did: walks on out, or
//! stops, looks back, comes over and stands by until the other is up.
//!
//! Nothing here decides anything. A tail with a rag tied to it is drawn
//! with the rag (`rags`).
use crate::bridge::*;
use crate::labour::{self, Acted};
use bevy::prelude::*;
use sim_core::sweep::{Manner, Sweep, Took, Where};
use std::collections::HashMap;
use std::sync::Mutex;

/// Real seconds one island minute lasts while stories play.
const SECONDS_A_MINUTE: f64 = 6.;
/// Metres the owner is seen to walk before turning, and their pace.
const LEAD: f32 = 2.4;
const PACE: f32 = 1.3;
/// How far round the hips go, radians, and how far round they are when
/// the far half of the tail crosses the other body.
const ROUND: f32 = 2.7;
const CROSS: f32 = 1.85;
/// A sweep older than this many island minutes is over, seen or not.
const STALE: f64 = 8.;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Coming along behind the other.
    Come,
    /// On one heel: radians round so far.
    Turn(f32),
    /// The steps taken before anything is noticed.
    Away(f32),
    /// Stopped, looking back: seconds.
    Check(f32),
    /// Going over to them.
    Return,
    /// Standing by them: seconds.
    Tend(f32),
    /// Walking after where the island has them.
    Back,
    Released,
}

#[derive(Clone)]
struct Run {
    serial: u32,
    seen: f64,
    clock: f32,
    who: usize,
    other: usize,
    /// Where the owner is, and which way they face.
    at: Vec3,
    face: Vec3,
    walking: bool,
    phase: Phase,
    /// The spot behind the other where the turn is made, the way the owner
    /// comes along to it, and which way round they go (+1 turns `along`
    /// toward +z by way of... the island's own sense of a heading).
    spot: Vec3,
    along: Vec3,
    sense: f32,
    /// Where the other stood when it began.
    stood: Vec3,
    turn: f32,
    took: Took,
    landed: Where,
    manner: Manner,
    jolt: f32,
    /// When the tail crossed, once it has.
    hit: Option<f32>,
    /// How far the tail is thrown off its line this frame, radians, in
    /// the island's sense of a heading.
    lash: f32,
    /// A push and a step aside still to be given.
    pushes: Vec<(usize, Vec3, Vec3)>,
    hops: Vec<(usize, Vec3)>,
    /// Feet still to be taken from under somebody: who, and how far.
    trips: Vec<(usize, Vec3)>,
    behind: f32,
    done: bool,
}

static RUNS: Mutex<Option<HashMap<u32, Run>>> = Mutex::new(None);
static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// Hold every sweep at this many seconds in, for a rehearsed still.
pub(crate) fn hold(seconds: f32) {
    HELD.store(seconds.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

fn held() -> Option<f32> {
    let held = f32::from_bits(HELD.load(std::sync::atomic::Ordering::Relaxed));
    (!held.is_nan()).then_some(held)
}

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn flat(v: Vec3) -> Vec3 {
    v.with_y(0.)
}

/// `v` turned `a` radians on the ground, in the island's sense of a
/// heading (x toward z).
fn round(v: Vec3, a: f32) -> Vec3 {
    let (s, c) = a.sin_cos();
    Vec3::new(v.x * c - v.z * s, 0., v.x * s + v.z * c)
}

fn ground(feed: &Feed, p: Vec3) -> Vec3 {
    crate::roadbed::stand(feed, crate::ground_walker(feed, p))
}

impl Run {
    fn new(feed: &Feed, s: &Sweep, began: f64) -> Option<Self> {
        let poses = &feed.view.poses;
        if s.who >= poses.len() || s.other >= poses.len() {
            return None;
        }
        let (theirs, heading, _) = crate::island_base(feed, s.other);
        let stood = ground(feed, theirs);
        let mine = ground(feed, crate::island_base(feed, s.who).0);
        // The way the other faces; with none known, away from the owner.
        let fore = heading
            .map(|h| Vec3::new(h.cos() as f32, 0., h.sin() as f32))
            .unwrap_or_else(|| flat(stood - mine).normalize_or(Vec3::X));
        // Near enough behind them that the far half of the tail arrives.
        let off = (s.reach * 0.72).clamp(0.6, 1.7);
        let spot = ground(feed, stood - fore * off);
        // Along behind their back, from whichever side the owner was on.
        let across = Vec3::new(-fore.z, 0., fore.x);
        let along = if flat(mine - spot).dot(across) > 0. { -across } else { across };
        // Round by way of facing away from them, so the tail goes through
        // where they are.
        let sense = if round(along, 1.).dot(-fore) > 0. { 1. } else { -1. };
        Some(Run {
            serial: s.serial,
            seen: began,
            clock: 0.,
            who: s.who,
            other: s.other,
            at: ground(feed, spot - along * LEAD),
            face: along,
            walking: true,
            phase: Phase::Come,
            spot,
            along,
            sense,
            stood,
            turn: s.turn,
            took: s.took,
            landed: s.landed,
            manner: s.manner,
            jolt: s.jolt,
            hit: None,
            lash: 0.,
            pushes: vec![],
            hops: vec![],
            trips: vec![],
            behind: 0.,
            done: false,
        })
    }

    /// Where the other is now: wherever a push has taken them.
    fn theirs(&self, feed: &Feed) -> Vec3 {
        match crate::tumble::body(feed, self.other) {
            Some(b) => {
                let root = b.root();
                Vec3::new(root.x, self.stood.y, root.y)
            }
            None => self.stood,
        }
    }

    fn walk(&mut self, feed: &Feed, to: Vec3, pace: f32, stop: f32, h: f32) -> bool {
        let gap = flat(to - self.at);
        let far = gap.length();
        if far <= stop + 0.02 {
            self.walking = false;
            return true;
        }
        let way = gap / far;
        self.face = way;
        self.at = ground(feed, self.at + way * (pace * h).min(far - stop));
        self.walking = true;
        false
    }

    /// The tail crosses where the other stands.
    fn strike(&mut self, feed: &Feed) {
        self.hit = Some(self.clock);
        if self.took == Took::Hopped {
            return;
        }
        // Someone the island has since walked off is not there to be hit.
        let now = ground(feed, crate::island_base(feed, self.other).0);
        if flat(now - self.stood).length() > 1.2 {
            return;
        }
        // The far half is going the way the owner came along, and carries
        // a body it meets above the knee with it. Behind the knees it
        // takes the feet that way instead, and the rest sits down where
        // the feet were.
        let floored = self.took == Took::Floored;
        let swept = floored && self.landed == Where::Knees;
        let way = if swept { -self.along } else { self.along };
        if swept {
            self.trips.push((self.other, self.along * 0.3));
        }
        let mut dv = way
            * match self.took {
                Took::Floored => self.jolt.max(1.6),
                Took::Stepped => self.jolt.clamp(0.75, 1.5),
                _ => self.jolt.clamp(0.2, 0.4),
            };
        // The island has said whether this puts them down; the push is
        // made hard or soft enough to agree.
        for _ in 0..14 {
            if crate::tumble::would_fall(feed, self.other, dv) == floored {
                break;
            }
            dv *= if floored { 1.2 } else { 0.82 };
        }
        self.pushes.push((self.other, dv, self.at));
    }

    fn step_once(&mut self, feed: &Feed, h: f32) {
        self.clock += h;
        // The tail's own motion: left behind as the hips go, thrown past
        // the stop, and settling.
        self.lash = match (self.phase, self.hit) {
            (Phase::Turn(a), _) => -self.sense * 1.05 * ss(0., 0.5, a) * (1. - 0.75 * ss(CROSS - 0.5, ROUND, a)),
            (_, Some(hit)) => {
                let t = self.clock - hit - (ROUND - CROSS) / self.turn;
                if t > 0. { self.sense * 0.6 * (-3.2 * t).exp() * (8. * t).cos() } else { 0. }
            }
            _ => 0.,
        };
        match self.phase {
            Phase::Come => {
                if self.walk(feed, self.spot, PACE, 0.02, h) {
                    self.face = self.along;
                    self.phase = Phase::Turn(0.);
                }
            }
            Phase::Turn(a) => {
                let b = (a + self.turn * h).min(ROUND);
                self.face = round(self.along, self.sense * b);
                self.walking = false;
                // Whoever saw it coming is already stepping out from under.
                if self.took == Took::Hopped && a < 0.5 && b >= 0.5 {
                    let fore = flat(self.stood - self.spot).normalize_or(self.along);
                    self.hops.push((self.other, fore * 0.55 + self.along * 0.2));
                }
                if a < CROSS && b >= CROSS {
                    self.strike(feed);
                }
                self.phase = if b >= ROUND { Phase::Away(0.) } else { Phase::Turn(b) };
            }
            Phase::Away(far) => {
                let step = PACE * h;
                self.at = ground(feed, self.at + self.face * step);
                self.walking = true;
                // Somebody on the floor behind is noticed at once.
                let enough = match (self.manner, self.took) {
                    (Manner::Oblivious, _) => 1.6,
                    (_, Took::Floored) => 0.5,
                    _ => 0.9,
                };
                if far + step >= enough {
                    self.walking = false;
                    self.phase = if self.manner == Manner::Oblivious { Phase::Back } else { Phase::Check(0.) };
                } else {
                    self.phase = Phase::Away(far + step);
                }
            }
            Phase::Check(t) => {
                self.walking = false;
                // The head comes round first; the rest follows.
                if t > 0.35 {
                    let to = flat(self.theirs(feed) - self.at).normalize_or(self.face);
                    self.face = self.face.lerp(to, (6. * h).min(1.)).normalize_or(to);
                }
                self.phase = if t < 1.1 {
                    Phase::Check(t + h)
                } else if self.manner == Manner::Brazen {
                    Phase::Tend(0.)
                } else {
                    Phase::Return
                };
            }
            Phase::Return => {
                let to = self.theirs(feed);
                let near = if crate::tumble::floored(feed, self.other) { 1.0 } else { 0.85 };
                if self.walk(feed, to, PACE, near, h) {
                    self.phase = Phase::Tend(0.);
                }
            }
            Phase::Tend(t) => {
                self.walking = false;
                let to = flat(self.theirs(feed) - self.at).normalize_or(self.face);
                self.face = self.face.lerp(to, (5. * h).min(1.)).normalize_or(to);
                let down = crate::tumble::floored(feed, self.other);
                let long = if self.manner == Manner::Brazen { 2.2 } else { 3.2 };
                self.phase = if down && t < 14. {
                    Phase::Tend((t + h).min(long - 1.2))
                } else if t >= long {
                    Phase::Back
                } else {
                    Phase::Tend(t + h)
                };
            }
            Phase::Back => {
                // The island has had them walking on all this while.
                let (home, heading, _) = crate::island_base(feed, self.who);
                let far = flat(home - self.at).length();
                let rate = match feed.view.speed {
                    0 | u32::MAX => 1.,
                    speed => speed.min(20) as f32,
                };
                let pace = if far > 8. { 2.4 } else { 1.4 } * rate;
                if far > 40. || self.walk(feed, home, pace, 0.2, h) {
                    if let Some(heading) = heading {
                        self.face = Vec3::new(heading.cos() as f32, 0., heading.sin() as f32);
                    }
                    self.phase = Phase::Released;
                }
            }
            Phase::Released => {}
        }
        self.done = self.phase == Phase::Released;
    }

    fn step(&mut self, feed: &Feed, dt: f32) {
        let n = (dt * 120.).ceil().max(1.) as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            self.step_once(feed, h);
        }
    }
}

fn play(feed: &Feed) {
    let speed = feed.view.speed;
    let now = crate::tempo::seconds();
    let clock = feed.view.visual_time();
    let sweeps = &feed.view.sweeps;
    let frozen = held().is_some();
    let mut first = true;
    // Nothing that asks where anybody is drawn may be called with the runs
    // held, since the answer is in them: pushes are given between passes.
    loop {
        let (mut pushes, mut hops, mut trips) = (vec![], vec![], vec![]);
        let mut more = false;
        let h = 1. / 60.;
        {
            let Ok(mut runs) = RUNS.lock() else { return };
            let runs = runs.get_or_insert_with(HashMap::new);
            if speed != u32::MAX && speed > 20 {
                runs.clear();
                return;
            }
            if first {
                runs.retain(|serial, _| sweeps.iter().any(|s| s.serial == *serial));
            }
            for s in sweeps.iter() {
                let age = clock - s.at as f64;
                if age < 0. {
                    // A scene being shown again from before it happened.
                    runs.remove(&s.serial);
                    continue;
                }
                if !runs.contains_key(&s.serial) {
                    if age > STALE || now == 0. && !frozen {
                        continue;
                    }
                    let Some(mut run) = Run::new(feed, s, now) else { continue };
                    // Come upon late, it is as far along as it would be.
                    run.behind = held().unwrap_or((age * SECONDS_A_MINUTE) as f32).min(60.);
                    runs.insert(s.serial, run);
                }
                let run = runs.get_mut(&s.serial).unwrap();
                if run.behind > 0. {
                    let step = run.behind.min(h);
                    run.step(feed, step);
                    run.behind -= step;
                    more |= run.behind > 0.;
                    run.seen = now;
                } else if first && !run.done && !frozen && speed != u32::MAX && speed != 0 {
                    let dt = ((now - run.seen) as f32).clamp(0., 0.1);
                    run.step(feed, dt);
                    run.seen = now;
                } else {
                    run.seen = now;
                }
                pushes.append(&mut run.pushes);
                hops.append(&mut run.hops);
                trips.append(&mut run.trips);
            }
        }
        for (who, by) in hops {
            crate::tumble::step_aside(feed, who, by);
        }
        for (who, dv, from) in pushes {
            crate::tumble::push(feed, who, dv, from);
        }
        for (who, by) in trips {
            crate::tumble::trip(feed, who, by);
        }
        if !more {
            break;
        }
        if frozen {
            crate::tumble::advance(feed, h);
        }
        first = false;
    }
}

/// Play every sweep the island has under way. Runs before anything asks
/// where anybody is.
pub fn run(feed: Res<Feed>) {
    play(&feed);
}

fn with<T>(i: usize, f: impl Fn(&Run) -> T) -> Option<T> {
    let runs = RUNS.lock().ok()?;
    runs.as_ref()?.values().find(|r| !r.done && r.who == i).map(f)
}

/// Where the owner of a tail in a sweep is, the way they face (the
/// island's convention) and whether they are walking; `base_pose` asks
/// first. The one behind them stands where the island has them until the
/// tail arrives, and after that is wherever the push put them.
pub fn pose(_feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    with(i, |r| (r.at, Some(f64::from(r.face.z.atan2(r.face.x))), r.walking))
}

/// How far a tail is thrown off its line this frame, radians about the
/// spine in the figure's own frame (positive is a turn to the left).
pub fn lash(_feed: &Feed, i: usize) -> f32 {
    // A heading grows from x toward z, which is the other way round from
    // a turn about the figure's upright.
    with(i, |r| -r.lash).unwrap_or(0.)
}

/// What the back and arms of the owner are doing: a paw down to somebody
/// on the ground.
pub fn body(feed: &Feed, i: usize) -> Option<Acted> {
    let (t, other, manner) = with(i, |r| match r.phase {
        Phase::Tend(t) => Some((t, r.other, r.manner)),
        _ => None,
    })??;
    if manner == Manner::Brazen || !crate::tumble::floored(feed, other) {
        return None;
    }
    let person = &feed.data.people[i];
    if person.machine.is_some() || crate::figure::resident_kind(&feed.data, person) == crate::figure::FigureKind::Dragon {
        return None;
    }
    let f = ss(0., 0.6, t);
    let rest = Vec3::new(-0.4, -0.92, 0.04);
    Some(labour::posed(0.5 * f, 0., rest, Vec3::new(0.4, -0.92, 0.04).lerp(Vec3::new(0.22, -1.5, 0.5), f)))
}

/// What is going on, in a line for under the picture.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let runs = RUNS.lock().ok()?;
    let r = runs.as_ref()?.values().filter(|r| !r.done).find(|r| r.who == i || r.other == i)?;
    let first = |who: usize| feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
    let (who, other) = (first(r.who), first(r.other));
    let down = crate::tumble::floored(feed, r.other);
    Some(match (r.phase, r.took) {
        (Phase::Come, _) => format!("{who} is on the way out, behind {other}."),
        (Phase::Turn(_), _) => format!("{who} turns round."),
        (_, Took::Hopped) => format!("{other} was not there when it arrived."),
        _ if down => format!("{other} is on the ground."),
        (Phase::Away(_) | Phase::Back, _) if r.manner == Manner::Oblivious => format!("{who} never felt a thing."),
        (Phase::Check(_), _) => format!("{who} looks back."),
        (Phase::Return | Phase::Tend(_), _) if r.manner != Manner::Brazen => format!("{who} goes back to {other}."),
        _ => format!("{who}'s tail found {other}."),
    })
}

/// The sweep under way nearest `aim`: whose tail, who was behind it,
/// where, and the way the owner came along.
pub fn nearest(aim: Vec3) -> Option<(usize, usize, Vec3, Vec3)> {
    let runs = RUNS.lock().ok()?;
    runs.as_ref()?
        .values()
        .min_by(|a, b| a.spot.distance_squared(aim).total_cmp(&b.spot.distance_squared(aim)))
        .map(|r| (r.who, r.other, r.stood, r.along))
}

/// A line for the rehearsal's log: where each run has got to.
pub fn report() -> String {
    let Ok(runs) = RUNS.lock() else { return String::new() };
    let Some(runs) = runs.as_ref() else { return "no sweep is being played".into() };
    runs.values()
        .map(|r| format!("sweep {} at {:.2}s: {:?}, crossed at {:?}, {:?} {:?}, lash {:.2}", r.serial, r.clock, r.phase, r.hit, r.took, r.manner, r.lash))
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's own island at the minute a tail puts somebody down,
    /// played to held moments the way a rehearsed still is: the owner
    /// comes along behind them, the tail crosses where they stand, they
    /// go down the way it was going, the owner comes back to them, and
    /// both are given back to the island.
    #[test]
    fn a_floored_neighbour_goes_down_where_the_tail_was_going() {
        let mut sim = sim_core::Sim::new(42, sim_core::EVERYONE);
        let mut found = None;
        for minute in 0..5 * 1440 {
            sim.advance(minute);
            found = sim.sweeps().iter().find(|s| s.at == minute && s.floored() && s.manner == Manner::Sorry).cloned();
            if found.is_some() {
                break;
            }
        }
        // The island's days may be rearranged under this; then there is
        // nothing here to play.
        let Some(s) = found else { return };
        let feed = Feed::from_sim(42, sim, s.at);
        let played = |seconds: f32| {
            if let Ok(mut runs) = RUNS.lock() {
                *runs = None;
            }
            crate::tumble::clear(&feed);
            hold(seconds);
            play(&feed);
            let runs = RUNS.lock().unwrap();
            runs.as_ref().and_then(|runs| runs.get(&s.serial).cloned()).expect("the sweep is being played")
        };
        let stood = crate::island_base(&feed, s.other).0;
        let early = played(1.0);
        assert!(early.phase == Phase::Come && early.hit.is_none(), "{}", report());
        assert!(crate::tumble::body(&feed, s.other).is_none(), "nobody is touched before the tail arrives");
        // The owner turns within reach of them, and not on top of them.
        let gap = flat(early.spot - stood).length();
        assert!((0.55..1.8).contains(&gap), "{gap}");
        let hit = played(early.spot.distance(early.at) / PACE + 1.0 + CROSS / s.turn + 1.6);
        assert!(hit.hit.is_some(), "{}", report());
        let body = crate::tumble::body(&feed, s.other).expect("the tail pushed them");
        assert!(body.floored(), "{} {body:?}", report());
        // They are down about where they stood, not across the room.
        let gone = Vec3::new(body.root().x, 0., body.root().y) - flat(stood);
        assert!(gone.length() < 2.5, "{gone}");
        // How long they stand by depends on who it was; some second after
        // the tail lands finds the owner looking back, coming over or there.
        let tended = (4..=12).any(|t| {
            matches!(played(t as f32).phase, Phase::Tend(_) | Phase::Return | Phase::Check(_))
        });
        assert!(tended, "{}", report());
        let late = played(60.);
        hold(f32::NAN);
        assert!(late.done, "{}", report());
        assert!(!crate::tumble::floored(&feed, s.other), "they are up again by the end");
    }

    #[test]
    fn the_tail_goes_through_where_they_stand() {
        // Coming along +x behind someone who faces +z: the turn goes by
        // way of facing -z, and a quarter of the way round the tail (the
        // opposite of the face) points at them.
        let (along, fore) = (Vec3::X, Vec3::Z);
        let sense = if round(along, 1.).dot(-fore) > 0. { 1. } else { -1. };
        let face = round(along, sense * std::f32::consts::FRAC_PI_2);
        assert!(face.dot(-fore) > 0.99, "{face}");
        assert!((-face).dot(fore) > 0.99);
        // The hips are past that when the far half, left behind, crosses.
        assert!(CROSS > std::f32::consts::FRAC_PI_2 && CROSS < ROUND);
    }
}
