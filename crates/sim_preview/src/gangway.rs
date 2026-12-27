//! Somebody left standing over the water at a landing, as it is seen.
//!
//! The island decides and records a gap whole (`sim_core::gangway`): who
//! was last off the launch, how far she eased off under them, who took
//! the line and after how long, and how it ended. This plays it at the
//! pace of people, whatever speed the island's clock is running at. The
//! last one off hangs back while the others file ashore, comes down the
//! gangway, and puts a foot on the pier; the launch goes the other way
//! (`drift`, which the fleet adds to her hull) and the two feet stay
//! where they were put, one on the pier and one on the gangway, with the
//! legs solved between them (`astride`). Whoever the island says took
//! the line comes to it when the island says they did and walks her back
//! in, hand over hand. With nobody there she comes back on the swell, or
//! the one in the middle goes for it and the pier has them at the speed
//! the island gave (`tumble`).
//!
//! She is kept at the berth until it is over (`kept`), however fast the
//! island's own minute went by.
//!
//! Nothing here decides anything.
use crate::bridge::*;
use crate::labour::{self, Acted};
use bevy::prelude::*;
use sim_core::gangway::{Came, Gap, HAUL};
use std::collections::HashMap;
use std::sync::Mutex;

/// Real seconds one island minute lasts while stories play.
const SECONDS_A_MINUTE: f64 = 6.;
/// A gap older than this many island minutes is over, seen or not.
const STALE: f64 = 6.;
/// How long the last one off lets the others go first, seconds.
const QUEUE: f32 = 1.0;
/// Seconds for the first foot to reach the pier, and for her to ease off.
const REACH: f32 = 0.45;
const EASE: f32 = 1.0;
/// The widest the legs are drawn apart, metres.
const SPLIT: f32 = 0.8;
/// Feet are put exactly where this says (`playing`), with nothing added.
const SOLE: f32 = 0.;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Letting the others off.
    Queue,
    /// Over the deck and down the gangway.
    Down,
    /// One foot out onto the pier: seconds.
    Reach(f32),
    /// Astride: seconds since she began to go.
    Astride(f32),
    /// She is coming back in: seconds.
    Closing(f32),
    /// Going for it: seconds.
    Leap(f32),
    /// On the pier, however they arrived: seconds.
    Landed(f32),
    /// Both feet on the pier, and a word for whoever hauled: seconds.
    Ashore(f32),
    Back,
    Released,
}

#[derive(Clone)]
struct Run {
    serial: u32,
    seen: f64,
    behind: f32,
    gap: Gap,
    phase: Phase,
    /// Where the one in the middle is, the way they face, and their feet
    /// forward of that spot, metres (lead and trailing).
    at: Vec3,
    face: Vec3,
    walking: bool,
    feet: Option<[f32; 2]>,
    /// Metres she has eased off the pier.
    drift: f32,
    /// Island minutes she has been kept past her landing.
    kept: f32,
    freed: bool,
    /// The one ashore: where, facing, walking, and how far through a
    /// heave on the line (0 with no hands on it).
    helper: Option<(Vec3, Vec3, bool)>,
    hauling: f32,
    /// The line, pier end and launch end, while there are hands on it.
    line: Option<(Vec3, Vec3)>,
    /// A shove still to be given.
    pushes: Vec<(usize, Vec3, Vec3)>,
    wobble: f32,
    /// Seconds the launch has not been where she was.
    lost: f32,
    done: bool,
}

static RUNS: Mutex<Option<HashMap<u32, Run>>> = Mutex::new(None);
static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// Hold every gap at this many seconds in, for a rehearsed still.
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

/// How far she has come back in, `u` of the way through: two heaves on a
/// line, or one slow swell.
fn closing(u: f32, hauled: bool) -> f32 {
    if hauled {
        0.5 * ss(0., 0.42, u) + 0.5 * ss(0.5, 0.95, u)
    } else {
        ss(0., 1., u)
    }
}

impl Run {
    fn new(feed: &Feed, gap: &Gap) -> Option<Self> {
        let poses = &feed.view.poses;
        if gap.who >= poses.len() || gap.helper.is_some_and(|j| j >= poses.len()) {
            return None;
        }
        let berth = feed.fleet.alongside(gap.berth)?;
        let (at, _, _) = crate::island_base(feed, gap.who);
        // Come upon with the island already past the landing, they are
        // taken up at the head of the gangway.
        let at = if flat(at - berth.head).length() > 9. { berth.head } else { at };
        let helper = gap.helper.map(|j| {
            let (p, heading, _) = crate::island_base(feed, j);
            // Whoever hauls is on the pier, not still aboard.
            let p = if flat(p - berth.lip).dot(berth.away) > 0. { berth.lip - berth.away * 3.2 + berth.across() * 1.6 } else { p };
            // And near enough to get to the line in the time the island gave.
            let post = berth.post();
            let p = post + flat(p - post).clamp_length_max(1.5 + 2.4 * gap.wait);
            let face = heading.map_or(berth.away, |h| Vec3::new(h.cos() as f32, 0., h.sin() as f32));
            (p.with_y(berth.lip.y), face, false)
        });
        Some(Self {
            serial: gap.serial,
            seen: 0.,
            behind: 0.,
            gap: gap.clone(),
            phase: Phase::Queue,
            at: at.with_y(at.y - SOLE),
            face: -berth.away,
            walking: false,
            feet: None,
            drift: 0.,
            kept: 0.,
            freed: false,
            helper,
            hauling: 0.,
            line: None,
            pushes: vec![],
            wobble: 0.,
            lost: 0.,
            done: false,
        })
    }

    /// The gap as it is drawn: no wider than the legs are.
    fn wide(&self) -> f32 {
        self.gap.wide.min(SPLIT)
    }

    fn walk(&mut self, to: Vec3, pace: f32, h: f32) -> bool {
        let gap = to - self.at;
        let far = gap.length();
        if far <= 0.03 {
            self.walking = false;
            return true;
        }
        self.face = flat(gap).normalize_or(self.face);
        self.at += gap / far * (pace * h).min(far);
        self.walking = true;
        false
    }

    fn advance(&mut self, feed: &Feed, clock: f32, h: f32) {
        let Some(berth) = feed.fleet.alongside(self.gap.berth) else {
            // Between one look at the fleet and the next she may not be
            // there for a moment.
            self.lost += h;
            if self.lost < 0.6 && !matches!(self.phase, Phase::Back | Phase::Released) {
                return;
            }
            // She has gone: whatever was left of it went with her.
            self.drift = 0.;
            self.feet = None;
            self.line = None;
            self.freed = true;
            if !matches!(self.phase, Phase::Back | Phase::Released) {
                self.phase = Phase::Back;
            }
            self.back(feed, h);
            return;
        };
        self.lost = 0.;
        // Where each foot is: on the pier's edge, and on the gangway's end.
        let pier = berth.lip - berth.away * 0.06;
        let plank = berth.lip + berth.away * (self.drift + 0.06);
        let wide = self.wide();
        let hauled = self.gap.came == Came::Hauled;
        self.wobble = 0.;
        self.hauling = 0.;
        match self.phase {
            Phase::Queue => {
                self.walking = false;
                if clock >= QUEUE {
                    self.phase = Phase::Down;
                }
            }
            Phase::Down => {
                // Across the deck to the head of the gangway, then down it.
                let over = flat(self.at - berth.lip).dot(berth.away);
                let head_far = flat(berth.head - berth.lip).dot(berth.away);
                let to = if over > head_far + 0.1 { berth.head.with_y(berth.head.y - SOLE) } else { (plank + berth.away * 0.02).with_y(berth.lip.y - SOLE) };
                if self.walk(to, 1.5, h) && to.y < berth.head.y - SOLE - 0.01 || flat(self.at - plank).length() < 0.06 {
                    self.walking = false;
                    self.face = -berth.away;
                    self.phase = Phase::Reach(0.);
                }
            }
            Phase::Reach(t) => {
                let u = ss(0., REACH, t);
                self.at = (plank - berth.away * 0.06 * u).with_y(berth.lip.y - SOLE);
                self.feet = Some([0.12 * u, 0.]);
                self.phase = if t >= REACH { Phase::Astride(0.) } else { Phase::Reach(t + h) };
            }
            Phase::Astride(t) => {
                self.drift = wide * ss(0., EASE, t);
                self.wobble = ss(0.3, EASE, t);
                // The one ashore looks, and then goes for the line.
                if let Some((p, face, walking)) = &mut self.helper {
                    let post = berth.post();
                    let go = (self.gap.wait - flat(post - *p).length() / 2.6).max(0.25);
                    if t >= go {
                        let gap = flat(post - *p);
                        let far = gap.length();
                        if far > 0.05 {
                            *face = gap / far;
                            *p += gap / far * (2.6 * h).min(far);
                            *walking = true;
                        } else {
                            *walking = false;
                            *face = berth.away;
                        }
                    } else if t > 0.2 {
                        let to = flat(self.at - *p).normalize_or(*face);
                        *face = face.lerp(to, (5. * h).min(1.)).normalize_or(to);
                    }
                }
                let until = if hauled { self.gap.wait.max(EASE) } else { self.gap.held.max(EASE + 0.6) };
                if t >= until {
                    if let Some((p, face, walking)) = &mut self.helper
                        && hauled
                    {
                        *p = berth.post();
                        *face = berth.away;
                        *walking = false;
                    }
                    self.phase = match self.gap.came {
                        Came::Hauled | Came::Swell => Phase::Closing(0.),
                        _ => Phase::Leap(0.),
                    };
                } else {
                    self.phase = Phase::Astride(t + h);
                }
            }
            Phase::Closing(t) => {
                let long = if hauled { HAUL } else { 1.8 };
                let u = (t / long).min(1.);
                self.drift = wide * (1. - closing(u, hauled));
                self.wobble = 1. - u;
                if hauled {
                    self.hauling = u.max(0.001);
                }
                self.phase = if u >= 1. { Phase::Ashore(0.) } else { Phase::Closing(t + h) };
            }
            Phase::Leap(t) => {
                // Down onto the back leg, and off it.
                let u = ss(0.28, 0.62, t);
                let from = pier.midpoint(plank);
                let to = pier - berth.away * 0.75;
                self.at = from.lerp(to, u).with_y(berth.lip.y - SOLE + 0.22 * (std::f32::consts::PI * u).sin() - 0.1 * ss(0., 0.28, t) * (1. - u));
                self.feet = (u < 0.5).then(|| {
                    let half = (self.drift + 0.12) * 0.5 * (1. - 2. * u);
                    [half, -half]
                });
                // She is pushed off by the foot that left her.
                self.drift = wide + 0.22 * ss(0.28, 0.9, t);
                if t >= 0.62 {
                    self.feet = None;
                    self.pushes.push((self.gap.who, -berth.away * self.gap.leap, self.at + berth.away));
                    self.phase = Phase::Landed(0.);
                } else {
                    self.phase = Phase::Leap(t + h);
                }
            }
            Phase::Landed(t) => {
                self.drift = (wide + 0.22) * (1. - ss(0.6, 3.4, t));
                self.walking = false;
                if let Some((p, face, walking)) = &mut self.helper {
                    // The line is no use now: they come over instead.
                    let gap = flat(self.at - *p);
                    let far = gap.length();
                    *walking = far > 1.3;
                    if far > 1e-3 {
                        *face = gap / far;
                    }
                    if *walking {
                        *p += gap / far * (1.6 * h).min(far - 1.3);
                    }
                }
                let up = !crate::tumble::busy(feed, self.gap.who);
                if t > 3.4 && up || t > 16. {
                    self.phase = Phase::Back;
                } else {
                    self.phase = Phase::Landed(t + h);
                }
            }
            Phase::Ashore(t) => {
                self.drift = 0.;
                // The back foot comes over, and a step in off the edge.
                let u = ss(0., 0.7, t);
                self.at = pier.midpoint(plank).lerp(pier - berth.away * 0.7, u).with_y(berth.lip.y - SOLE);
                self.feet = (u < 1.).then(|| {
                    let half = 0.06 * (1. - u);
                    [half, -half]
                });
                self.walking = u > 0.05 && u < 0.95;
                if u >= 1.
                    && let Some((p, face, _)) = &mut self.helper
                {
                    let to = flat(*p - self.at).normalize_or(self.face);
                    self.face = self.face.lerp(to, (5. * h).min(1.)).normalize_or(to);
                    let back = flat(self.at - *p).normalize_or(*face);
                    *face = face.lerp(back, (5. * h).min(1.)).normalize_or(back);
                }
                let long = if self.helper.is_some() { 3.2 } else { 1.6 };
                self.phase = if t >= long { Phase::Back } else { Phase::Ashore(t + h) };
            }
            Phase::Back | Phase::Released => self.back(feed, h),
        }
        if matches!(self.phase, Phase::Astride(_) | Phase::Closing(_)) {
            let plank = berth.lip + berth.away * (self.drift + 0.06);
            let half = flat(plank - pier).length() * 0.5;
            self.at = pier.midpoint(plank).with_y(berth.lip.y - SOLE);
            self.face = -berth.away;
            self.feet = Some([half, -half]);
        }
        // The line runs from the hands on it to her rail.
        self.line = (self.hauling > 0.).then(|| {
            let (p, _, _) = self.helper.unwrap();
            (p + berth.away * 0.45 + Vec3::Y * 0.95, berth.head + berth.away * self.drift * 0. + berth.across() * 1.1 + Vec3::Y * 0.75)
        });
        if matches!(self.phase, Phase::Back | Phase::Released) {
            self.freed = true;
            self.drift = 0.;
        }
        self.done = self.phase == Phase::Released;
    }

    /// Walked after where the island has them by now.
    fn back(&mut self, feed: &Feed, h: f32) {
        self.feet = None;
        if self.phase == Phase::Released {
            return;
        }
        let rate = match feed.view.speed {
            0 | u32::MAX => 1.,
            speed => speed.min(20) as f32,
        };
        let home = crate::island_base(feed, self.gap.who).0;
        let far = flat(home - self.at).length();
        let mine = far > 40. || self.walk(home.with_y(self.at.y), if far > 8. { 2.6 } else { 1.4 } * rate, h);
        let theirs = match (&mut self.helper, self.gap.helper) {
            (Some((p, face, walking)), Some(j)) => {
                let home = crate::island_base(feed, j).0;
                let gap = flat(home - *p);
                let far = gap.length();
                if far > 40. || far < 0.2 {
                    *walking = false;
                    true
                } else {
                    *face = gap / far;
                    *p += gap / far * (if far > 8. { 2.6 } else { 1.4 } * rate * h).min(far);
                    *walking = true;
                    false
                }
            }
            _ => true,
        };
        if mine && theirs {
            self.phase = Phase::Released;
        }
    }

    fn step(&mut self, feed: &Feed, clock: &mut f32, dt: f32) {
        let n = (dt * 120.).ceil().max(1.) as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            *clock += h;
            self.advance(feed, *clock, h);
        }
    }
}

/// Clocks, kept beside the runs so a run can be stepped with one borrowed.
static CLOCKS: Mutex<Option<HashMap<u32, f32>>> = Mutex::new(None);

fn play(feed: &Feed) {
    let speed = feed.view.speed;
    let now = crate::tempo::seconds();
    let clock = feed.view.visual_time();
    let gaps = &feed.view.gangways;
    let frozen = held().is_some();
    let mut pushes = vec![];
    let mut waiting = vec![];
    {
        let (Ok(mut runs), Ok(mut clocks)) = (RUNS.lock(), CLOCKS.lock()) else { return };
        let runs = runs.get_or_insert_with(HashMap::new);
        let clocks = clocks.get_or_insert_with(HashMap::new);
        if speed != u32::MAX && speed > 20 {
            runs.clear();
            clocks.clear();
            return;
        }
        runs.retain(|serial, _| gaps.iter().any(|g| g.serial == *serial));
        clocks.retain(|serial, _| runs.contains_key(serial));
        for g in gaps.iter() {
            let age = clock - g.at as f64;
            if age < 0. {
                // A scene being shown again from before it happened.
                runs.remove(&g.serial);
                continue;
            }
            if !runs.contains_key(&g.serial) {
                if age > STALE || now == 0. && !frozen {
                    continue;
                }
                let Some(mut run) = Run::new(feed, g) else {
                    // Come upon in the moment she would be backing away:
                    // she is asked to lie there, and it begins next frame.
                    if age <= 2.2 {
                        waiting.push((g.berth, g.at + 1, (age - 1.).max(0.) as f32 + 0.05));
                    }
                    continue;
                };
                // Come upon late, it is as far along as it would be.
                run.behind = held().unwrap_or((age * SECONDS_A_MINUTE) as f32).min(40.);
                run.seen = now;
                runs.insert(g.serial, run);
                clocks.insert(g.serial, 0.);
            }
            let run = runs.get_mut(&g.serial).unwrap();
            let t = clocks.get_mut(&g.serial).unwrap();
            if run.behind > 0. {
                let behind = std::mem::take(&mut run.behind);
                run.step(feed, t, behind);
            } else if !run.done && !frozen && speed != u32::MAX && speed != 0 {
                let dt = ((now - run.seen) as f32).clamp(0., 0.1);
                run.step(feed, t, dt);
            }
            run.seen = now;
            // She lies where she is until it is over.
            if !run.freed {
                run.kept = ((clock - (g.at + 1) as f64).max(0.) as f32).min(4.);
            }
            pushes.append(&mut run.pushes);
        }
    }
    if let Ok(mut asked) = WAITING.lock() {
        *asked = waiting;
    }
    for (who, dv, from) in pushes {
        crate::tumble::push(feed, who, dv, from);
    }
}

/// Landings where a gap is about to be played and the launch is asked to
/// lie as she came in: the landing, the minute she landed, and how long
/// past it.
static WAITING: Mutex<Vec<(usize, u64, f32)>> = Mutex::new(Vec::new());

/// Play every gap the island has under way. Runs before anything asks
/// where anybody is.
pub fn run(feed: Res<Feed>) {
    play(&feed);
}

fn runs<T>(f: impl FnOnce(&HashMap<u32, Run>) -> Option<T>) -> Option<T> {
    let runs = RUNS.lock().ok()?;
    f(runs.as_ref()?)
}

/// Metres the launch at this landing has eased off its pier.
pub(crate) fn drift(berth: usize) -> f32 {
    runs(|r| r.values().filter(|r| r.gap.berth == berth).map(|r| r.drift).reduce(f32::max)).unwrap_or(0.)
}

/// Island minutes the launch at this landing is kept there past the
/// minute she would have backed away.
pub(crate) fn kept(berth: usize) -> Option<(u64, f32)> {
    // A little over while it lasts, so that she is never caught leaving
    // between one frame's clock and the next.
    runs(|r| r.values().find(|r| r.gap.berth == berth).map(|r| (r.gap.at + 1, if r.freed { r.kept } else { r.kept + 0.05 })))
        .or_else(|| WAITING.lock().ok()?.iter().find(|w| w.0 == berth).map(|w| (w.1, w.2)))
}

fn role(i: usize) -> Option<(Run, bool)> {
    runs(|r| {
        r.values()
            .filter(|r| !r.done)
            .find_map(|r| if r.gap.who == i { Some((r.clone(), true)) } else { (r.gap.helper == Some(i) && r.helper.is_some()).then(|| (r.clone(), false)) })
    })
}

/// Whether this resident's feet are put where this says and not lifted
/// off it the way a figure out of doors is.
pub(crate) fn playing(i: usize) -> bool {
    role(i).is_some_and(|(r, _)| !matches!(r.phase, Phase::Landed(_)))
}

/// Where someone in a gap is, the way they face (the island's
/// convention) and whether they are walking; `base_pose` asks first.
pub fn pose(_feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let (r, mine) = role(i)?;
    let (at, face, walking) = if mine { (r.at, r.face, r.walking) } else { r.helper.map(|(p, f, w)| (p.with_y(p.y - SOLE), f, w))? };
    Some((at, Some(f64::from(face.z.atan2(face.x))), walking))
}

/// The feet of someone astride: metres forward of where they are put,
/// lead foot and trailing.
pub(crate) fn astride(i: usize) -> Option<[f32; 2]> {
    let (r, mine) = role(i)?;
    r.feet.filter(|_| mine)
}

/// What the arms are doing: out for balance over the water, or hand
/// over hand on the line.
pub fn body(feed: &Feed, i: usize) -> Option<Acted> {
    let (r, mine) = role(i)?;
    let person = &feed.data.people[i];
    if person.machine.is_some() || crate::figure::resident_kind(&feed.data, person) == crate::figure::FigureKind::Dragon {
        return None;
    }
    let beat = crate::tempo::beat();
    if mine {
        if r.wobble <= 0. || r.gap.load > 0 {
            return None;
        }
        // Arms out, and never both level at once. With a straight face
        // they are held a good deal stiller.
        let lively = if r.gap.cool { 0.25 } else { 1. } * r.wobble;
        let tip = (beat * 5.3).sin() * 0.22 * lively;
        let out = 0.62 * r.wobble;
        let left = Vec3::new(-0.4 - out, -0.92 + (0.62 + tip) * r.wobble, 0.04 + 0.1 * r.wobble);
        let right = Vec3::new(0.4 + out, -0.92 + (0.62 - tip) * r.wobble, 0.04 + 0.1 * r.wobble);
        let mut acted = labour::posed(0., tip * 0.5, left, right);
        acted.stoop = 0.;
        return Some(acted);
    }
    if r.hauling <= 0. {
        return None;
    }
    // Two heaves: reach out along the line, and lean back on it.
    let heave = (r.hauling * 2.).fract();
    let pull = ss(0.15, 0.85, heave);
    let reach = Vec3::new(0.14, -0.62, 0.62 - 0.38 * pull);
    Some(labour::posed(0.3 - 0.42 * pull, 0., Vec3::new(-reach.x, reach.y - 0.06, reach.z - 0.12), reach))
}

/// What is going on, in a line for under the picture.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let (r, _) = role(i)?;
    let first = |who: usize| feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
    let who = first(r.gap.who);
    let helper = r.gap.helper.map(first);
    Some(match (r.phase, helper) {
        (Phase::Queue | Phase::Down, _) => format!("{who} is last off the launch."),
        (Phase::Reach(_), _) => format!("{who} steps for the pier."),
        (Phase::Astride(t), Some(h)) if t < r.gap.wait => format!("{who} is over the water. {h} has seen."),
        (Phase::Astride(_), _) => format!("{who} is standing over the water."),
        (Phase::Closing(_), Some(h)) => format!("{h} hauls her back in."),
        (Phase::Closing(_), None) => "The swell brings her back.".to_string(),
        (Phase::Leap(_), _) => format!("{who} goes for it."),
        (Phase::Landed(_), _) if crate::tumble::floored(feed, r.gap.who) => format!("{who} is ashore, lying down."),
        (Phase::Landed(_), _) => format!("{who} is ashore."),
        _ => format!("{who} has both feet on the pier."),
    })
}

/// Whom a story about this gap should stay with while it plays.
pub(crate) fn story_subject(frame: &Frame, serial: u32) -> Option<usize> {
    let gap = frame.gangways.iter().find(|g| g.serial == serial)?;
    let live = runs(|r| r.get(&serial).map(|r| !r.done)).unwrap_or(frame.minute <= gap.at + 1);
    live.then_some(gap.who)
}

/// The gap under way nearest `aim`: who, who hauls, the pier's edge and
/// the way off it.
pub fn nearest(feed: &Feed, aim: Vec3) -> Option<(usize, Option<usize>, Vec3, Vec3)> {
    let found = runs(|r| r.values().map(|r| (r.gap.who, r.gap.helper, r.gap.berth, r.at)).min_by(|a, b| a.3.distance_squared(aim).total_cmp(&b.3.distance_squared(aim))))?;
    let berth = feed.fleet.alongside(found.2)?;
    Some((found.0, found.1, found.3, berth.away))
}

/// A line for the rehearsal's log: where each run has got to.
pub fn report() -> String {
    runs(|r| {
        Some(
            r.values()
                .map(|r| format!("gap {}: {:?}, drift {:.2}, kept {:.2}, {:?}, helper {:?}", r.serial, r.phase, r.drift, r.kept, r.gap.came, r.helper.map(|h| h.0)))
                .collect::<Vec<_>>()
                .join("; "),
        )
    })
    .unwrap_or_else(|| "no gap is being played".into())
}

/// The line somebody has their hands on.
#[derive(Component)]
pub struct Line;

pub fn draw_line(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut lines: Query<(&mut Transform, &mut Visibility), With<Line>>,
) {
    let ends = runs(|r| r.values().find_map(|r| r.line));
    if lines.is_empty() {
        if ends.is_some() {
            commands.spawn((
                Line,
                Mesh3d(meshes.add(Cuboid::new(1., 1., 1.))),
                MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb(0.2, 0.16, 0.12), perceptual_roughness: 0.95, ..default() })),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
        return;
    }
    for (mut tr, mut vis) in &mut lines {
        match ends {
            Some((a, b)) if a.distance(b) > 0.05 => {
                *tr = Transform::from_translation(a.midpoint(b))
                    .with_rotation(Quat::from_rotation_arc(Vec3::Z, (b - a).normalize()))
                    .with_scale(Vec3::new(0.045, 0.045, a.distance(b)));
                *vis = Visibility::Visible;
            }
            _ => *vis = Visibility::Hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Astride, the feet are as far apart as she has gone and the hips
    /// come down between them; together again, the hips come back up.
    #[test]
    fn the_hips_hang_between_the_feet() {
        let mut body = crate::cast::stance::Body::default();
        body.astride([0.5, -0.5], 0.02);
        let low = body.root().y;
        assert!(low < -0.1, "{low}");
        body.astride([0.05, -0.05], 0.02);
        assert!(body.root().y > -0.01);
        // No leg is asked to be longer than a leg.
        body.astride([2., -2.], 0.02);
        assert!(body.root().y > -0.25);
    }

    /// A haul is two heaves and ends with her alongside; a swell is one
    /// slow return.
    #[test]
    fn she_comes_back_in_two_heaves() {
        assert_eq!((closing(0., true), closing(1., true)), (0., 1.));
        // Between the heaves she hangs where the first one left her.
        assert!((closing(0.44, true) - 0.5).abs() < 0.01 && (closing(0.5, true) - 0.5).abs() < 0.01);
        assert!(closing(0.25, false) < closing(0.25, true));
        let mut last = 0.;
        for k in 0..=20 {
            let now = closing(k as f32 / 20., true);
            assert!(now >= last);
            last = now;
        }
    }
}
