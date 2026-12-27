//! Two people passing on the lane, as it is seen.
//!
//! The island says who comes level with whom, where, and what each of
//! them does about it (`sim_core::passing`): nothing, a look, a nod, a
//! hand lifted, stopping in the road, or a sudden interest in the far
//! side of it. This plays those few seconds at the pace of people. The
//! two are taken up some metres apart, each keeps to their own side, the
//! head turns and the hand goes up when the other is near enough to see
//! it, and whoever stops turns to face the one they stopped for. A hand
//! that nobody answered stays up a moment too long and its owner looks
//! back over a shoulder. Then both are walked on to where the island has
//! them.
//!
//! Nothing here decides anything: the manners are the island's.
use crate::bridge::*;
use crate::cast::acting::{Cue, Part, Tone};
use crate::labour::{self, Acted};
use bevy::prelude::*;
use sim_core::passing::{Manner, Pass, Turn};
use std::collections::HashMap;
use std::sync::Mutex;

/// Metres each is from the meeting place when the picture takes them up,
/// and their pace.
const LEAD: f32 = 7.5;
const PACE: f32 = 1.3;
/// How far apart two who stop for each other come to stand.
const HALT: f32 = 1.35;
/// How far to their own side each keeps, and how far someone goes round
/// a person they are not speaking to.
const SIDE: f32 = 0.42;
const WIDE: f32 = 1.05;
/// Seconds two who stopped stand together, and one who stopped alone
/// stands after the other has gone by.
const STAND: f32 = 5.2;
const LEFT: f32 = 1.5;
/// Metres past each other at which the island has them back.
const PAST: f32 = 3.2;
/// A pass this many island minutes old is over, seen or not.
const STALE: f64 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Walk,
    /// Stopped in the road: seconds stood.
    Halt(f32),
    /// Walking on after stopping.
    On,
    /// Going after where the island has them.
    Back,
    Released,
}

#[derive(Clone, Copy, Debug)]
struct Actor {
    who: usize,
    manner: Manner,
    at: Vec3,
    face: Vec3,
    walking: bool,
    /// Metres along the line from where the first was taken up, and to
    /// their own side of it.
    along: f32,
    side: f32,
    phase: Phase,
    /// How far the head is turned to the other (1) or from them (-1),
    /// how far it is dipped, and how far the hand is up.
    look: f32,
    dip: f32,
    arm: f32,
    /// Seconds into a nod, once begun.
    nod: Option<f32>,
}

#[derive(Clone)]
struct Run {
    serial: u32,
    seen: f64,
    clock: f32,
    origin: Vec3,
    way: Vec3,
    /// When they came level.
    met: Option<f32>,
    turn: Option<Turn>,
    actors: [Actor; 2],
    behind: f32,
    held: bool,
    done: bool,
}

static RUNS: Mutex<Option<HashMap<u32, Run>>> = Mutex::new(None);
static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// Hold every pass at this many seconds in, for a rehearsed still.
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

fn ground(feed: &Feed, p: Vec3) -> Vec3 {
    crate::roadbed::stand(feed, crate::ground_walker(feed, p))
}

fn ease(from: f32, to: f32, rate: f32, h: f32) -> f32 {
    from + (to - from) * (rate * h).min(1.)
}

/// The minute, and the part of it, at which the two come level.
fn meets(p: &Pass) -> f64 {
    p.at as f64 + f64::from(p.frac)
}

impl Run {
    fn new(feed: &Feed, p: &Pass, began: f64, held: bool) -> Option<Self> {
        let poses = &feed.view.poses;
        if p.who.iter().any(|&i| i >= poses.len()) {
            return None;
        }
        let place = crate::scene::world(p.place);
        let way = Vec3::new(p.heading[0] as f32, 0., p.heading[1] as f32).normalize_or(Vec3::X);
        // Where the island has them, if that is on the lane and near; in a
        // still, where they would have been.
        // Come upon late, with either of them already there or by, it
        // is left alone: nobody is walked backwards to be shown.
        let stood = |k: usize, dir: f32| {
            if held {
                return Some(place - way * (dir * LEAD));
            }
            let at = flat(crate::island_base(feed, p.who[k]).0);
            let off = at - flat(place);
            (off.length() <= LEAD * 2.2 && off.dot(way) * dir < -0.5).then_some(at.with_y(place.y))
        };
        let (a, b) = (stood(0, 1.)?, stood(1, -1.)?);
        let gap = flat(b - a);
        let far = gap.length();
        if far < 1. {
            return None;
        }
        let way = gap / far;
        let actor = |k: usize, at: Vec3, along: f32, dir: f32| Actor {
            who: p.who[k],
            manner: p.manner[k],
            at: ground(feed, at),
            face: way * dir,
            walking: true,
            along,
            side: 0.,
            phase: Phase::Walk,
            look: 0.,
            dip: 0.,
            arm: 0.,
            nod: None,
        };
        Some(Run {
            serial: p.serial,
            seen: began,
            clock: 0.,
            origin: flat(a).with_y(a.y),
            way,
            met: None,
            turn: p.turn,
            actors: [actor(0, a, 0., 1.), actor(1, b, far, -1.)],
            behind: 0.,
            held,
            done: false,
        })
    }

    /// Whether `k`'s greeting gets nothing back.
    fn unanswered(&self, k: usize) -> bool {
        self.actors[k].manner >= Manner::Wave && !self.actors[1 - k].manner.greets()
    }

    fn step(&mut self, feed: Option<&Feed>, h: f32) {
        let stand = |p: Vec3| feed.map_or(p, |feed| ground(feed, p));
        self.clock += h;
        let across = Vec3::new(-self.way.z, 0., self.way.x);
        let gap = self.actors[1].along - self.actors[0].along;
        if gap <= 0. && self.met.is_none() {
            self.met = Some(self.clock);
        }
        let since = self.met.map(|met| self.clock - met);
        let both = self.actors[0].manner == Manner::Stop && self.actors[1].manner == Manner::Stop;
        for k in 0..2 {
            let dir = if k == 0 { 1. } else { -1. };
            let other = self.actors[1 - k];
            let unanswered = self.unanswered(k);
            let a = &mut self.actors[k];
            let before = since.is_none();
            // The feet.
            match a.phase {
                Phase::Walk => {
                    let wide = if a.manner == Manner::Away { WIDE } else { SIDE };
                    a.side = ease(a.side, wide, 1.6, h);
                    if a.manner == Manner::Stop && before && gap <= HALT {
                        a.phase = Phase::Halt(0.);
                        a.walking = false;
                    } else {
                        a.along += dir * PACE * h;
                        a.walking = true;
                        a.face = self.way * dir;
                        if since.is_some() && -gap >= PAST {
                            a.phase = Phase::Back;
                        }
                    }
                }
                Phase::Halt(t) => {
                    let t = t + h;
                    a.phase = Phase::Halt(t);
                    a.walking = false;
                    let to = flat(other.at - a.at).normalize_or(a.face);
                    a.face = (a.face + (to - a.face) * (5. * h).min(1.)).normalize_or(to);
                    let gone = (other.along - a.along) * dir < -LEFT;
                    let over = if both { t >= STAND } else { gone && t >= 1.4 || t >= STAND + 2. };
                    if over {
                        a.phase = Phase::On;
                    }
                }
                Phase::On => {
                    a.along += dir * PACE * h;
                    a.walking = true;
                    a.face = (a.face + (self.way * dir - a.face) * (6. * h).min(1.)).normalize_or(self.way * dir);
                    if since.is_some() && -gap >= PAST {
                        a.phase = Phase::Back;
                    }
                }
                Phase::Back => {
                    let Some(feed) = feed.filter(|_| !self.held) else {
                        a.along += dir * PACE * h;
                        continue;
                    };
                    {
                        let (home, heading, _) = crate::island_base(feed, a.who);
                        let off = flat(home - a.at);
                        let far = off.length();
                        let rate = match feed.view.speed {
                            0 | u32::MAX => 1.,
                            speed => speed.min(20) as f32,
                        };
                        let pace = if far > 6. { 2.3 } else { 1.45 } * rate;
                        if far <= 0.25 {
                            if let Some(heading) = heading {
                                a.face = Vec3::new(heading.cos() as f32, 0., heading.sin() as f32);
                            }
                            a.phase = Phase::Released;
                            a.walking = false;
                        } else {
                            let way = off / far;
                            a.face = way;
                            a.at = stand(a.at + way * (pace * h).min(far));
                            a.walking = true;
                        }
                    }
                }
                Phase::Released => {}
            }
            if !matches!(a.phase, Phase::Back | Phase::Released) || self.held {
                let at = self.origin + self.way * a.along + across * (dir * a.side);
                a.at = stand(at);
            }
            // The head and the hand.
            let after = since.unwrap_or(0.);
            let halted = matches!(a.phase, Phase::Halt(_));
            let (look, arm, slow) = match a.manner {
                Manner::Blank => (0., 0., false),
                Manner::Glance => (if before && (1.6..4.8).contains(&gap) { 0.75 } else { 0. }, 0., false),
                Manner::Nod => {
                    if before && gap < 3.4 && a.nod.is_none() {
                        a.nod = Some(0.);
                    }
                    (if before && gap < 5.5 { 0.85 } else { 0. }, 0., false)
                }
                Manner::Wave => {
                    let hang = if unanswered { 1.5 } else { 0.35 };
                    let up = before && gap < 6.8 || !before && after < hang;
                    (if up { 1. } else { 0. }, if up { 1. } else { 0. }, unanswered && !before)
                }
                Manner::Stop => {
                    let greeting = a.phase == Phase::Walk && before && gap < 6.2;
                    let stood = match a.phase {
                        Phase::Halt(t) if both => t < 1.1,
                        // Stopped alone: the hand comes down as they go by.
                        Phase::Halt(_) => (other.along - a.along) * dir > 0.4,
                        _ => false,
                    };
                    (if halted || greeting { 1. } else { 0. }, if greeting || stood { 1. } else { 0. }, halted && !both)
                }
                Manner::Away => (if before && gap < 8.5 || !before && after < 1.6 { -0.85 } else { 0. }, 0., false),
            };
            a.look = ease(a.look, look, if look.abs() > a.look.abs() { 6. } else { 3.5 }, h);
            a.arm = ease(a.arm, arm, if arm > a.arm { 7. } else if slow { 1.3 } else { 4.5 }, h);
            if let Some(t) = a.nod {
                let t = t + h;
                a.nod = Some(t);
                a.dip = 0.34 * (std::f32::consts::PI * (t / 0.6).min(1.)).sin();
            }
        }
        self.done = self.actors.iter().all(|a| a.phase == Phase::Released);
    }

    fn actor(&self, who: usize) -> Option<(usize, &Actor)> {
        self.actors.iter().enumerate().find(|(_, a)| a.who == who && a.phase != Phase::Released)
    }
}

/// Play every pass the island has under way. Runs before anything asks
/// where anybody is.
pub fn run(feed: Res<Feed>) {
    play(&feed, crate::tempo::seconds());
}

fn play(feed: &Feed, now: f64) {
    let speed = feed.view.speed;
    let clock = feed.view.visual_time();
    let frozen = held();
    let Ok(mut runs) = RUNS.lock() else { return };
    let runs = runs.get_or_insert_with(HashMap::new);
    if frozen.is_none() && (speed == u32::MAX || speed > 20) {
        runs.clear();
        return;
    }
    let passes = &feed.view.passes;
    runs.retain(|serial, run| !run.done && passes.iter().any(|p| p.serial == *serial));
    // The picture takes them up this long before they come level.
    let lead = f64::from(LEAD / PACE) / 60.;
    for p in passes.iter().filter(|p| p.settled) {
        let age = clock - meets(p);
        if !runs.contains_key(&p.serial) {
            let due = match frozen {
                Some(_) => age.abs() < 1.5,
                None => (-lead..STALE).contains(&age) && now > 0.,
            };
            // Nobody is in two at once.
            let busy = runs.values().any(|r| !r.done && r.actors.iter().any(|a| p.who.contains(&a.who)));
            if !due || busy {
                continue;
            }
            let Some(mut run) = Run::new(feed, p, now, frozen.is_some()) else { continue };
            run.behind = frozen.unwrap_or(0.).min(40.);
            runs.insert(p.serial, run);
        }
        let run = runs.get_mut(&p.serial).unwrap();
        if run.behind > 0. {
            while run.behind > 0. {
                let step = run.behind.min(1. / 60.);
                run.step(Some(feed), step);
                run.behind -= step;
            }
        } else if frozen.is_none() && speed != 0 && !run.done {
            let dt = ((now - run.seen) as f32).clamp(0., 0.1);
            let n = (dt * 120.).ceil().max(1.) as usize;
            for _ in 0..n {
                run.step(Some(feed), dt / n as f32);
            }
        }
        run.seen = now;
    }
}

fn with<T>(i: usize, f: impl FnOnce(&Run, usize, &Actor) -> Option<T>) -> Option<T> {
    let runs = RUNS.lock().ok()?;
    let run = runs.as_ref()?.values().filter(|r| !r.done).find(|r| r.actor(i).is_some())?;
    let (k, a) = run.actor(i)?;
    f(run, k, a)
}

/// Where someone passing somebody is, the way they face (the island's
/// convention) and whether they are walking; `base_pose` asks first.
pub fn pose(_feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    with(i, |_, _, a| Some((a.at, Some(f64::from(a.face.z.atan2(a.face.x))), a.walking)))
}

/// Whether they have stopped in the road for somebody.
pub fn stood(_feed: &Feed, i: usize) -> bool {
    with(i, |_, _, a| matches!(a.phase, Phase::Halt(_)).then_some(())).is_some()
}

/// Where the head goes: the place it turns to (or from), how far, and
/// how far it dips.
pub struct Gaze {
    pub toward: Vec3,
    pub turn: f32,
    pub dip: f32,
}

pub fn gaze(_feed: &Feed, i: usize) -> Option<Gaze> {
    with(i, |run, k, a| {
        (a.look.abs() > 0.01 || a.dip > 0.005).then(|| Gaze {
            toward: run.actors[1 - k].at + Vec3::Y * 1.5,
            turn: a.look,
            dip: a.dip,
        })
    })
}

const LOOSE: Vec3 = Vec3::new(0.4, -0.92, 0.04);
const RAISED: Vec3 = Vec3::new(0.6, 0.46, 0.24);

/// The arms of someone with a hand up for somebody.
pub fn body(feed: &Feed, i: usize) -> Option<Acted> {
    if crate::tumble::busy(feed, i) {
        return None;
    }
    let person = &feed.data.people[i];
    if person.machine.is_some() || crate::figure::resident_kind(&feed.data, person) == crate::figure::FigureKind::Dragon {
        return None;
    }
    with(i, |run, _, a| {
        if a.arm < 0.02 {
            return None;
        }
        let beat = run.clock * 5.4 + i as f32;
        // The hand that is up, a little side to side while it is; the
        // other swings with the walk or hangs.
        let side = crate::cast::acting::hand(i).signum();
        let sway = if a.arm > 0.8 { (run.clock * 9.).sin() * 0.07 } else { 0. };
        let up = LOOSE.lerp(RAISED + Vec3::X * sway, ss(0., 1., a.arm));
        let swing = if a.walking { beat.sin() * 0.22 } else { 0. };
        let down = LOOSE + Vec3::Z * swing;
        let mirror = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
        let (left, right) = if side > 0. { (mirror(down), up) } else { (mirror(up), down) };
        Some(labour::posed(0., 0., left, right))
    })
}

/// What two who have stopped for each other are doing with their faces,
/// tails and feet: the lines they would be saying.
pub(crate) fn cues(stage: &mut [Option<Cue>]) {
    let Ok(runs) = RUNS.lock() else { return };
    let Some(runs) = runs.as_ref() else { return };
    for run in runs.values().filter(|r| !r.done) {
        let both = run.actors.iter().all(|a| matches!(a.phase, Phase::Halt(_)));
        for (k, a) in run.actors.iter().enumerate() {
            let Phase::Halt(t) = a.phase else { continue };
            let Some(slot) = stage.get_mut(a.who).filter(|slot| slot.is_none()) else { continue };
            let with = Some(run.actors[1 - k].who);
            *slot = Some(if both {
                // One greets, the other answers, and so on by turns.
                let turn = (t / 1.7) as usize;
                let mine = turn % 2 == k;
                let tone = match (turn, run.turn) {
                    (0 | 1, _) => Tone::Greet,
                    (_, Some(Turn::PickedUp | Turn::LongTime)) => Tone::Warm,
                    _ => Tone::Merry,
                };
                Cue { part: if mine { Part::Speaking } else { Part::Hearing }, tone, age: t % 1.7, with }
            } else if t < 1.3 {
                Cue { part: Part::Speaking, tone: Tone::Greet, age: t, with }
            } else {
                // Left standing.
                Cue { part: Part::Spoke, tone: Tone::Shrug, age: t - 1.3, with }
            });
        }
    }
}

/// Something changing between two as they pass on the lane,
/// from a little before they come level until they are by.
pub(crate) fn story_subject(frame: &crate::bridge::Frame, event: &sim_core::Event, serial: u32) -> Option<usize> {
    let live = frame.passes.iter()
        .any(|p| p.serial == serial && frame.minute <= p.at + 2);
    live.then_some(event.actor)
}

/// What is going on between the two, in a line for under the picture;
/// `i` is the one the island's account is about.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    with(i, |run, k, a| {
        let first = |who: usize| feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
        let other = &run.actors[1 - k];
        let (x, y) = (first(a.who), first(other.who));
        let by = run.met.is_some();
        let stood = |a: &Actor| matches!(a.phase, Phase::Halt(_));
        Some(match run.turn? {
            Turn::FirstNod if !by && a.nod.is_none() => format!("{x} and {y} have never so much as nodded."),
            Turn::FirstNod => "A nod, and one back.".to_string(),
            Turn::FirstWord if !by => format!("{x} and {y} only ever nod."),
            Turn::FirstWord => format!("{x} said something."),
            Turn::Unanswered if a.arm < 0.5 && !by => format!("{x} has seen {y} coming."),
            Turn::Unanswered if !by => format!("{x} has a hand up for {y}."),
            Turn::Unanswered => format!("{y} never looked."),
            Turn::GaveUp => format!("{x} keeps the hand down today."),
            Turn::Thawed if !by => format!("{y} lifts a hand first."),
            Turn::Thawed => format!("{x} lifts one back."),
            Turn::Cut if !by => format!("{x} tries a nod."),
            Turn::Cut => format!("{y} looks the other way."),
            Turn::LongTime | Turn::PickedUp if stood(a) && stood(other) => "They have both stopped.".to_string(),
            Turn::LongTime | Turn::PickedUp if by => "And on they go.".to_string(),
            Turn::LongTime | Turn::PickedUp => format!("{x} and {y} have not stopped for each other in a while."),
            Turn::WalkedOn if stood(a) && !by => format!("{x} has stopped in the road."),
            Turn::WalkedOn if by => format!("{y} keeps walking."),
            Turn::WalkedOn => format!("{x} has seen {y} coming."),
        })
    })
}

/// The pass under way nearest `aim`: who is in it, where they meet and
/// the way the first of them walks.
pub fn nearest(aim: Vec3) -> Option<([usize; 2], Vec3, Vec3)> {
    let runs = RUNS.lock().ok()?;
    let mid = |r: &Run| (r.actors[0].at + r.actors[1].at) * 0.5;
    runs.as_ref()?
        .values()
        .min_by(|a, b| mid(a).distance_squared(aim).total_cmp(&mid(b).distance_squared(aim)))
        .map(|r| ([r.actors[0].who, r.actors[1].who], mid(r), r.way))
}

/// A line for the rehearsal's log.
pub fn report() -> String {
    let Ok(runs) = RUNS.lock() else { return String::new() };
    let Some(runs) = runs.as_ref() else { return "no pass is being played".into() };
    runs.values()
        .map(|r| {
            format!(
                "pass {} at {:.1}s (met at {:?}, {:?}): {:?}",
                r.serial,
                r.clock,
                r.met,
                r.turn,
                r.actors.iter().map(|a| (a.who, a.manner, a.phase, a.look, a.arm)).collect::<Vec<_>>()
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(manner: [Manner; 2]) -> Run {
        let actor = |k: usize, along: f32, dir: f32| Actor {
            who: k,
            manner: manner[k],
            at: Vec3::ZERO,
            face: Vec3::X * dir,
            walking: true,
            along,
            side: 0.,
            phase: Phase::Walk,
            look: 0.,
            dip: 0.,
            arm: 0.,
            nod: None,
        };
        Run {
            serial: 0,
            seen: 0.,
            clock: 0.,
            origin: Vec3::ZERO,
            way: Vec3::X,
            met: None,
            turn: None,
            actors: [actor(0, 0., 1.), actor(1, 2. * LEAD, -1.)],
            behind: 0.,
            held: true,
            done: false,
        }
    }

    /// The feet and hands alone, without the ground under them.
    fn play(run: &mut Run, seconds: f32, mut each: impl FnMut(&Run)) {
        for _ in 0..(seconds * 60.) as usize {
            run.step(None, 1. / 60.);
            each(run);
        }
    }

    #[test]
    fn a_wave_nobody_answers_stays_up_after_they_have_gone_by() {
        let (mut seen, mut ignored) = (run([Manner::Wave, Manner::Wave]), run([Manner::Wave, Manner::Blank]));
        let mut up = [0., 0.];
        for (k, r) in [&mut seen, &mut ignored].into_iter().enumerate() {
            play(r, 9., |r| {
                // A second after they came level.
                if r.met.is_some_and(|met| (r.clock - met - 1.).abs() < 0.01) {
                    up[k] = r.actors[0].arm;
                    if k == 1 {
                        // Looking back over a shoulder at someone who never turned.
                        assert!(r.actors[0].look > 0.8 && r.actors[1].look.abs() < 0.01);
                    }
                }
            });
        }
        assert!(up[0] < 0.1 && up[1] > 0.9, "{up:?}");
    }

    #[test]
    fn two_who_stop_stand_apart_and_one_who_stops_alone_is_walked_past() {
        let mut both = run([Manner::Stop, Manner::Stop]);
        let mut nearest = f32::MAX;
        play(&mut both, 6.5, |r| nearest = nearest.min(r.actors[1].along - r.actors[0].along));
        assert!(both.actors.iter().all(|a| matches!(a.phase, Phase::Halt(_))));
        assert!(nearest > HALT - 0.05 && both.met.is_none(), "{nearest}");
        // They go on in the end, and past each other.
        play(&mut both, STAND + 4., |_| {});
        assert!(both.met.is_some() && both.actors.iter().all(|a| !matches!(a.phase, Phase::Halt(_))));

        let mut alone = run([Manner::Stop, Manner::Nod]);
        let mut stood = 0.;
        play(&mut alone, 12., |r| {
            if let Phase::Halt(t) = r.actors[0].phase {
                stood = t;
                assert_eq!(r.actors[1].phase, Phase::Walk);
            }
        });
        assert!(stood > 1.4 && alone.met.is_some(), "{stood}");
        // The one who went by nodded on the way.
        assert!(alone.actors[1].nod.is_some());
    }

    /// On the real island: two walkers about to come level are taken up
    /// where the island has them, moved without a jump, and given back.
    #[test]
    fn two_walkers_are_taken_up_where_they_are_and_given_back() {
        let mut sim = sim_core::Sim::new(42, sim_core::EVERYONE);
        let mut found = None;
        for minute in 300..2 * 1440 {
            sim.advance(minute);
            found = sim.passes().iter().find(|p| p.settled && p.at == minute && (0.2..0.95).contains(&p.frac)).cloned();
            if found.is_some() {
                break;
            }
        }
        // The island's days may be rearranged under this; then there is
        // nothing here to play.
        let Some(p) = found else { return };
        let mut feed = Feed::from_sim(42, sim, p.at);
        {
            let Some(view) = std::sync::Arc::get_mut(&mut feed.view) else { return };
            view.fraction = f64::from(p.frac) - 0.09;
            view.speed = 1;
        }
        hold(f32::NAN);
        if let Ok(mut runs) = RUNS.lock() {
            *runs = None;
        }
        let was = p.who.map(|i| crate::island_base(&feed, i).0);
        let mut last: [Option<Vec3>; 2] = [None; 2];
        let (mut taken, mut given) = (false, false);
        for frame in 0..(40 * 60) {
            super::play(&feed, 1. + frame as f64 / 60.);
            let at = p.who.map(|i| pose(&feed, i).map(|pose| pose.0));
            if at.iter().all(Option::is_none) {
                given = taken;
                if given {
                    break;
                }
                continue;
            }
            for k in 0..2 {
                let Some(at) = at[k] else { continue };
                let from = last[k].unwrap_or(was[k]);
                assert!(flat(at - from).length() < 0.25, "{} jumped {} m at frame {frame}: {}", p.who[k], flat(at - from).length(), report());
                last[k] = Some(at);
            }
            taken = true;
        }
        assert!(taken && given, "taken {taken}, given back {given}: {}", report());
    }

    #[test]
    fn someone_not_speaking_goes_wide_and_looks_the_other_way() {
        let mut cut = run([Manner::Nod, Manner::Away]);
        let mut turned: f32 = 0.;
        play(&mut cut, 5., |r| turned = turned.min(r.actors[1].look));
        assert!(turned < -0.7 && cut.actors[1].side > WIDE - 0.1 && cut.actors[0].side < SIDE + 0.05);
    }
}
