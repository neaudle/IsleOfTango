//! One ride along one stretch, worked out as weight on two wheels.
//!
//! Nothing here knows who is riding or why. A `Path` is the stretch as the
//! ground has it: how steep each few metres are and how tightly it bends.
//! A `Rider` is a weight, a pair of legs, a speed they like and how much
//! of the grip they believe they have. `run` takes the one down the other
//! and says how long it took, where they got off to push, and whether the
//! tyres let go.
//!
//! Grip is the whole of it. Tyres hold a bend while the speed squared over
//! the bend's radius stays under the surface's grip times gravity, and
//! they slow the bike no faster than that same grip allows, less whatever
//! the hill is already taking. So the rider who comes down a wet brae
//! meaning to brake for the corner at the bottom finds the brakes have
//! less to give than they counted on, arrives with more speed than the
//! corner will hold, and the wheel goes from under them.
use serde::{Deserialize, Serialize};

/// Metres between samples of a path.
pub const STEP: f64 = 3.;
const G: f64 = 9.81;
/// Below this, on the pedals, it is quicker to get off and push.
const PUSH_BELOW: f64 = 1.3;
/// The pace of someone pushing a bike, metres a second.
const PUSH_PACE: f64 = 1.25;
/// Kilograms of bicycle.
pub const BIKE_KG: f64 = 15.;

/// What is under the tyres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Going {
    Dry,
    Wet,
    Snow,
    Ice,
}

impl Going {
    pub fn words(self) -> &'static str {
        match self {
            Going::Dry => "dry",
            Going::Wet => "wet",
            Going::Snow => "snow",
            Going::Ice => "ice",
        }
    }
}

/// How much sideways or braking force the surface gives, as a share of
/// the weight on it.
pub fn grip(going: Going, paved: bool) -> f64 {
    match (going, paved) {
        (Going::Dry, true) => 0.72,
        (Going::Dry, false) => 0.55,
        (Going::Wet, true) => 0.5,
        (Going::Wet, false) => 0.36,
        (Going::Snow, _) => 0.22,
        (Going::Ice, _) => 0.11,
    }
}

/// What it costs to roll, as a share of weight.
fn drag(going: Going, paved: bool) -> f64 {
    match (going, paved) {
        (Going::Dry, true) => 0.012,
        (Going::Dry, false) => 0.022,
        (Going::Wet, true) => 0.015,
        (Going::Wet, false) => 0.035,
        (Going::Snow, _) => 0.06,
        (Going::Ice, _) => 0.02,
    }
}

/// A stretch as the ground has it, sampled every `STEP` metres.
#[derive(Clone, Debug, Default)]
pub struct Path {
    /// East, north and height of each sample.
    pub at: Vec<[f64; 3]>,
    /// Rise per metre from each sample to the next, smoothed over a bike's
    /// length or two.
    pub grade: Vec<f64>,
    /// Radians of turn per metre, as a rider rounds it; left is positive.
    pub bend: Vec<f64>,
    /// Whether each sample is on made road.
    pub paved: Vec<bool>,
}

impl Path {
    /// A path along `points` (east, north), with `height` the ground's own
    /// and `paved` saying whether a place is on made road.
    pub fn new(points: &[[f64; 2]], height: &dyn Fn(f64, f64) -> f64, paved: &dyn Fn(f64, f64) -> bool) -> Self {
        let mut flat: Vec<[f64; 2]> = Vec::new();
        let mut carry = 0.;
        for w in points.windows(2) {
            let (a, b) = (w[0], w[1]);
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            if len < 1e-6 {
                continue;
            }
            if flat.is_empty() {
                flat.push(a);
            }
            let mut d = STEP - carry;
            while d <= len {
                let u = d / len;
                flat.push([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u]);
                d += STEP;
            }
            carry = len - (d - STEP);
        }
        if let (Some(&last), Some(&end)) = (flat.last(), points.last())
            && (last[0] - end[0]).hypot(last[1] - end[1]) > 0.5
        {
            flat.push(end);
        }
        // A rider does not turn on the spot at a junction: the line taken
        // is the made line with its corners cut.
        let n = flat.len();
        let mut line = flat.clone();
        for _ in 0..2 {
            let prev = line.clone();
            for k in 1..n.saturating_sub(1) {
                line[k] = [
                    (prev[k - 1][0] + 2. * prev[k][0] + prev[k + 1][0]) / 4.,
                    (prev[k - 1][1] + 2. * prev[k][1] + prev[k + 1][1]) / 4.,
                ];
            }
        }
        let at: Vec<[f64; 3]> = line.iter().map(|p| [p[0], p[1], height(p[0], p[1])]).collect();
        let raw_grade: Vec<f64> = (0..n)
            .map(|k| {
                let (a, b) = (k.saturating_sub(1), (k + 1).min(n.saturating_sub(1)));
                let run = (at[b][0] - at[a][0]).hypot(at[b][1] - at[a][1]);
                if run > 1e-6 { (at[b][2] - at[a][2]) / run } else { 0. }
            })
            .collect();
        let grade: Vec<f64> = (0..n)
            .map(|k| {
                let (a, b) = (k.saturating_sub(1), (k + 1).min(n.saturating_sub(1)));
                raw_grade[a..=b].iter().sum::<f64>() / (b - a + 1) as f64
            })
            .collect();
        let heading: Vec<f64> = (0..n)
            .map(|k| {
                let (a, b) = (k.saturating_sub(1), (k + 1).min(n.saturating_sub(1)));
                (at[b][1] - at[a][1]).atan2(at[b][0] - at[a][0])
            })
            .collect();
        let bend: Vec<f64> = (0..n)
            .map(|k| {
                let (a, b) = (k.saturating_sub(1), (k + 1).min(n.saturating_sub(1)));
                let run = (at[b][0] - at[a][0]).hypot(at[b][1] - at[a][1]);
                let d = heading[b] - heading[a];
                let turn = d.sin().atan2(d.cos());
                if run > 1e-6 { turn / run } else { 0. }
            })
            .collect();
        let paved = at.iter().map(|p| paved(p[0], p[1])).collect();
        Self { at, grade, bend, paved }
    }

    pub fn len(&self) -> usize {
        self.at.len()
    }

    pub fn is_empty(&self) -> bool {
        self.at.len() < 2
    }

    /// Metres along the ground from sample `k` to the next.
    fn span(&self, k: usize) -> f64 {
        let (a, b) = (self.at[k], self.at[k + 1]);
        (b[0] - a[0]).hypot(b[1] - a[1]).max(0.05)
    }

    /// Metres from the start to sample `k`.
    pub fn metres(&self, k: usize) -> f64 {
        (0..k.min(self.len().saturating_sub(1))).map(|j| self.span(j)).sum()
    }

    pub fn length(&self) -> f64 {
        self.metres(self.len().saturating_sub(1))
    }

    /// Where `metres` along it is, and the way it runs there (east, north).
    pub fn place(&self, metres: f64) -> ([f64; 3], [f64; 2]) {
        let mut left = metres.max(0.);
        for k in 0..self.len().saturating_sub(1) {
            let span = self.span(k);
            if left <= span || k + 2 == self.len() {
                let u = (left / span).clamp(0., 1.);
                let (a, b) = (self.at[k], self.at[k + 1]);
                let run = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
                return (
                    [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u],
                    [(b[0] - a[0]) / run, (b[1] - a[1]) / run],
                );
            }
            left -= span;
        }
        (self.at.first().copied().unwrap_or_default(), [1., 0.])
    }

    /// The steepest fall and the tightest bend on it.
    pub fn worst(&self) -> (f64, f64) {
        (
            self.grade.iter().copied().fold(0., |m: f64, g| m.min(g)),
            self.bend.iter().copied().fold(0., |m: f64, b| m.max(b.abs())),
        )
    }
}

/// Whoever is on the saddle, as the bike feels them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rider {
    /// Kilograms of rider and whatever is hung on the bars.
    pub kg: f64,
    /// Watts their legs give for as long as a ride lasts.
    pub watts: f64,
    /// The speed they like on the flat, metres a second.
    pub cruise: f64,
    /// The speed past which they hold the brakes on, however straight.
    pub nerve: f64,
    /// How much of the surface's real grip they believe is there: 1 reads
    /// it right, more than 1 thinks there is more than there is.
    pub trust: f64,
    /// The share of the grip they believe in that they are willing to use.
    pub margin: f64,
    /// How far ahead they look for a bend, seconds.
    pub sight: f64,
    /// A weight on the bars, or a tail that will not sit still: this much
    /// less of the grip is theirs to use before the front wheel wanders.
    pub wobble: f64,
}

/// What became of the front wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Slip {
    /// A wander and a foot put down; on they go.
    Dab,
    /// The bike goes from under them and they step or run out of it.
    Slide,
    /// Bike and rider both on the road.
    Down,
}

/// What made the tyres let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    /// Too fast into a bend for what was under the wheels.
    Bend,
    /// Brakes hard on, on a hill that would not hold them.
    Brake,
}

/// Where the tyres let go, and how badly.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lost {
    /// Sample of the path, metres along it and seconds into the ride.
    pub sample: usize,
    pub metres: f32,
    pub seconds: f32,
    /// Metres a second at that moment.
    pub speed: f32,
    /// What the bend asked for over what the surface had.
    pub over: f32,
    /// Which way the bend went: +1 left, -1 right.
    pub side: i8,
    pub grade: f32,
    pub slip: Slip,
    pub why: Why,
}

/// A ride, start to finish.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    /// Seconds into the ride at each sample of the path.
    pub seconds: Vec<f32>,
    /// Metres a second at each.
    pub speed: Vec<f32>,
    /// Whether they were off and pushing from each sample to the next.
    pub pushed: Vec<bool>,
    /// Whether the brakes were on.
    pub braked: Vec<bool>,
    pub lost: Option<Lost>,
    /// Seconds the whole of it took, the time on the road included.
    pub total: f32,
    pub fastest: f32,
}

/// Seconds lost to each kind of slip before the bike is moving again.
pub fn cost(slip: Slip) -> f64 {
    match slip {
        Slip::Dab => 3.,
        Slip::Slide => 14.,
        Slip::Down => 26.,
    }
}

/// How a stretch is ridden, apart from who is riding it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Terms {
    /// Already in the saddle and moving as it begins.
    #[serde(default)]
    pub rolling: bool,
    /// Riding on past the far end without stopping.
    #[serde(default)]
    pub through: bool,
    /// Pushed the whole way: the wheel will not go round.
    #[serde(default)]
    pub walked: bool,
    /// Pushed from wherever bike and rider hit the road.
    #[serde(default)]
    pub walk_after: bool,
    /// Samples of the path the rider knows to take gently: a bend with a
    /// board up, or one that has had them off before.
    #[serde(default)]
    pub heed: Vec<u16>,
}

/// `rider` down `path` in this `going`, on these `terms`.
/// Metres short of where they get off that a rider stops pedalling and
/// rolls, and the most they roll at, metres a second.
const ROLL_IN: f64 = 9.;
const ROLL_PACE: f64 = 2.2;

pub fn run(path: &Path, rider: Rider, going: Going, terms: &Terms) -> Run {
    let n = path.len();
    if n < 2 {
        return Run::default();
    }
    let (rolling, through) = (terms.rolling && !terms.walked, terms.through && !terms.walked);
    if terms.walked {
        let mut out = Run { seconds: vec![0.; n], speed: vec![PUSH_PACE as f32; n], pushed: vec![true; n], braked: vec![false; n], ..Run::default() };
        let mut t = 0.;
        for k in 0..n - 1 {
            out.seconds[k] = t as f32;
            t += path.span(k) / PUSH_PACE;
        }
        out.seconds[n - 1] = t as f32;
        out.total = t as f32;
        out.fastest = PUSH_PACE as f32;
        return out;
    }
    let mass = rider.kg + BIKE_KG;
    // The speed they mean to be doing at each sample: no more than they
    // like, no more than the bend ahead will hold as they read it, and
    // slowed for in the distance they think it takes.
    let mut want = vec![0f64; n];
    for k in 0..n {
        // A bend they know about is read right and taken gently.
        let known = terms.heed.contains(&(k as u16));
        let believed = grip(going, path.paved[k]) * if known { 1. } else { rider.trust };
        // What swings on the bars is only half allowed for.
        let hold = believed * if known { rider.margin.min(0.5) } else { rider.margin } * (1. - rider.wobble * 0.5);
        let bend = path.bend[k].abs();
        let corner = if bend > 1e-4 { (hold * G / bend).sqrt() } else { f64::MAX };
        // Downhill they let it run, up to their nerve, and no faster than
        // they think they could stop from in the road they can see.
        let top = if path.grade[k] < -0.03 {
            let slope = path.grade[k] / (1. + path.grade[k] * path.grade[k]).sqrt();
            let stop = believed * 0.5 * G + G * slope;
            rider.nerve.max(rider.cruise).min((2. * stop * rider.sight).max(1.8))
        } else {
            rider.cruise
        };
        want[k] = top.min(corner);
    }
    let metres: Vec<f64> = {
        let mut m = vec![0.; n];
        for k in 1..n {
            m[k] = m[k - 1] + path.span(k - 1);
        }
        m
    };
    if !through {
        // Nobody rides up to where they are getting off at speed: the last
        // few metres, off the way and in to the wall or the row, are rolled.
        for k in 0..n {
            if metres[n - 1] - metres[k] < ROLL_IN {
                want[k] = want[k].min(ROLL_PACE);
            }
        }
        want[n - 1] = 0.8;
    }
    // The speed to be doing at the next sample so as to be slow enough, by
    // a comfortable stop (about half of the grip they think is there), for
    // everything they have seen coming. Where the stretch ends they know
    // without looking.
    let aim_from = |k: usize, v: f64| -> f64 {
        let believed = grip(going, path.paved[k]) * rider.trust;
        let slow = (believed * 0.5 * G).max(0.6);
        let seen = rider.sight * v.max(2.);
        let mut aim = want[k + 1];
        let mut j = k + 2;
        while j < n && metres[j] - metres[k] <= seen {
            aim = aim.min((want[j] * want[j] + 2. * slow * (metres[j] - metres[k + 1])).sqrt());
            j += 1;
        }
        if !through {
            aim = aim.min((want[n - 1] * want[n - 1] + 2. * slow * (metres[n - 1] - metres[k + 1])).sqrt());
        }
        aim
    };
    let mut out = Run {
        seconds: vec![0.; n],
        speed: vec![0.; n],
        pushed: vec![false; n],
        braked: vec![false; n],
        ..Run::default()
    };
    let mut v: f64 = if rolling { rider.cruise.min(want[0]) } else { 0.5 };
    let mut t = 0f64;
    let mut pushing = false;
    let mut walking = false;
    for k in 0..n - 1 {
        out.seconds[k] = t as f32;
        out.speed[k] = v as f32;
        let span = path.span(k);
        let grade = path.grade[k];
        let slope = grade / (1. + grade * grade).sqrt();
        let mu = grip(going, path.paved[k]);
        let roll = drag(going, path.paved[k]);
        // What the legs could hold here on the pedals.
        let climb = G * (slope + roll);
        let steady = if climb > 0.05 { rider.watts / (mass * climb) } else { f64::MAX };
        if walking {
            out.pushed[k] = true;
            v = PUSH_PACE;
            t += span / PUSH_PACE;
            continue;
        }
        if pushing {
            // Back on once the hill lets them ride faster than they walk.
            if steady > PUSH_BELOW * 1.6 {
                pushing = false;
                v = PUSH_PACE;
            }
        } else if steady < PUSH_BELOW && v < PUSH_BELOW + 0.4 {
            pushing = true;
        }
        if pushing {
            out.pushed[k] = true;
            v = PUSH_PACE;
            t += span / PUSH_PACE;
            continue;
        }
        // The bend here, taken at the speed they arrive with.
        if out.lost.is_none() {
            let bend = path.bend[k].abs();
            let have = mu * (1. - rider.wobble) * G;
            let over = if have > 0. { v * v * bend / have } else { 0. };
            if over > 1. && v > 2.2 {
                let slip = if over < 1.12 {
                    Slip::Dab
                } else if over < 1.19 || v < 3. {
                    Slip::Slide
                } else {
                    Slip::Down
                };
                out.lost = Some(Lost {
                    sample: k,
                    metres: metres[k] as f32,
                    seconds: t as f32,
                    speed: v as f32,
                    over: over as f32,
                    side: if path.bend[k] > 0. { 1 } else { -1 },
                    grade: grade as f32,
                    slip,
                    why: Why::Bend,
                });
                t += cost(slip);
                v = if slip == Slip::Dab { v * 0.5 } else { 0.5 };
                if slip == Slip::Down && terms.walk_after {
                    walking = true;
                    out.pushed[k] = true;
                    t += span / PUSH_PACE;
                    v = PUSH_PACE;
                    continue;
                }
            }
        }
        let aim = aim_from(k, v);
        let air = 0.3 * v * v / mass;
        let next = if aim < v {
            // Braking: as hard as they need, as far as the tyres give it.
            // The hill is already pulling; what is left of the grip is all
            // there is to slow with.
            let need = (v * v - aim * aim) / (2. * span);
            let give = mu * 0.85 * G;
            // Positive when the hill, the road and the air are slowing them.
            let free = G * (slope + roll) + air;
            let brake = (need - free).clamp(0., give);
            out.braked[k] = brake > 0.3;
            // Hard on the brakes on a fall the tyres will not hold: the
            // back wheel locks and comes round.
            if out.lost.is_none() && need - free > give * 1.25 && slope < -0.05 && v > 3.5 && mu < 0.3 {
                let slip = if v > 5.5 { Slip::Down } else { Slip::Slide };
                out.lost = Some(Lost {
                    sample: k,
                    metres: metres[k] as f32,
                    seconds: t as f32,
                    speed: v as f32,
                    over: ((need - free) / give.max(0.01)) as f32,
                    side: if k % 2 == 0 { 1 } else { -1 },
                    grade: grade as f32,
                    slip,
                    why: Why::Brake,
                });
                t += cost(slip);
                walking = slip == Slip::Down && terms.walk_after;
                v = 0.5;
                0.8
            } else {
                (v * v - 2. * (brake + free) * span).max(0.36).sqrt()
            }
        } else {
            // Pedalling, or letting the hill do it.
            let push = rider.watts / (mass * v.max(1.2));
            let gain = push.min(1.6) - G * (slope + roll) - air;
            (v * v + 2. * gain * span).max(0.6 * 0.6).sqrt().min(aim.max(0.8))
        };
        t += 2. * span / (v + next).max(0.5);
        v = next;
        out.fastest = out.fastest.max(v as f32);
    }
    out.seconds[n - 1] = t as f32;
    out.speed[n - 1] = v as f32;
    out.total = t as f32;
    out
}

impl Run {
    /// Metres along the path at `seconds` into the ride, and the speed.
    pub fn at(&self, path: &Path, seconds: f32) -> (f64, f32, usize) {
        let n = self.seconds.len();
        if n < 2 {
            return (0., 0., 0);
        }
        let k = self.seconds.partition_point(|&s| s <= seconds).clamp(1, n - 1) - 1;
        let (a, b) = (self.seconds[k], self.seconds[k + 1]);
        // Time spent on the road after a slip is spent at the slip.
        let lost = self.lost.filter(|l| l.sample == k).map_or(0., |l| cost(l.slip) as f32);
        let moving = (b - a - lost).max(0.01);
        let u = ((seconds - a - lost) / moving).clamp(0., 1.);
        let from = path.metres(k);
        let span = path.metres(k + 1) - from;
        (from + span * u as f64, self.speed[k] + (self.speed[k + 1] - self.speed[k]) * u, k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steady() -> Rider {
        Rider { kg: 70., watts: 140., cruise: 4.8, nerve: 7., trust: 1., margin: 0.6, sight: 4., wobble: 0. }
    }

    /// A straight 150 m, then a right angle, then 60 m more, falling
    /// `grade` all the way to the corner.
    fn brae(grade: f64) -> Path {
        let points = [[0., 0.], [150., 0.], [150., 60.]];
        Path::new(&points, &|x, _| -grade * x.min(150.), &|_, _| false)
    }

    #[test]
    fn a_level_road_in_the_dry_is_only_a_ride() {
        let path = brae(0.);
        let ride = run(&path, steady(), Going::Dry, &Terms::default());
        assert!(ride.lost.is_none(), "{:?}", ride.lost);
        assert!(ride.pushed.iter().all(|p| !p));
        // 210 m at about 17 km/h with a corner in it.
        assert!((40. ..70.).contains(&ride.total), "{}", ride.total);
        assert!(ride.fastest <= 4.9);
    }

    #[test]
    fn the_same_corner_takes_the_one_who_thinks_ice_is_gravel() {
        let path = brae(0.06);
        let careful = run(&path, Rider { trust: 1., ..steady() }, Going::Ice, &Terms::default());
        assert!(careful.lost.is_none(), "reading the ice right gets round: {:?}", careful.lost);
        let hopeful = run(&path, Rider { trust: 4., margin: 0.8, ..steady() }, Going::Ice, &Terms::default());
        let lost = hopeful.lost.expect("believing in four times the grip does not");
        assert!(lost.metres > 60. && lost.metres < 165., "on the way down or at the corner: {}", lost.metres);
        assert!(lost.speed > 4., "and going a good deal faster than the careful one: {}", lost.speed);
    }

    #[test]
    fn a_steep_hill_is_pushed_up_and_ridden_down() {
        let up = Path::new(&[[0., 0.], [120., 0.]], &|x, _| 0.16 * x, &|_, _| false);
        let ride = run(&up, steady(), Going::Dry, &Terms::default());
        assert!(ride.pushed.iter().filter(|p| **p).count() > up.len() / 2, "16% is walked");
        assert!(ride.total > 80.);
        let gentle = Path::new(&[[0., 0.], [120., 0.]], &|x, _| 0.04 * x, &|_, _| false);
        let ride = run(&gentle, steady(), Going::Dry, &Terms::default());
        assert!(ride.pushed.iter().all(|p| !p), "4% is ridden");
        let down = Path::new(&[[0., 0.], [120., 0.]], &|x, _| -0.08 * x, &|_, _| false);
        let ride = run(&down, steady(), Going::Dry, &Terms { through: true, ..Terms::default() });
        assert!(ride.fastest > 5.5, "and a fall is let run: {}", ride.fastest);
        assert!(ride.fastest <= 7.05, "as far as their nerve: {}", ride.fastest);
    }

    #[test]
    fn a_load_on_the_bars_narrows_the_margin() {
        let path = brae(0.05);
        let free = run(&path, Rider { margin: 0.9, ..steady() }, Going::Wet, &Terms::default());
        let hung = run(&path, Rider { margin: 0.9, wobble: 0.3, ..steady() }, Going::Wet, &Terms::default());
        assert!(free.lost.is_none(), "{:?}", free.lost);
        let lost = hung.lost.expect("a bag swinging on the bars uses up what was left");
        assert_eq!(lost.slip, Slip::Dab, "a wander and a foot down, no worse: {lost:?}");
    }

    #[test]
    fn where_a_ride_is_at_any_second_runs_forward() {
        let path = brae(0.03);
        let ride = run(&path, steady(), Going::Dry, &Terms::default());
        let mut last = -1.;
        for s in 0..ride.total as u32 {
            let (m, _, _) = ride.at(&path, s as f32);
            assert!(m >= last, "{m} after {last} at {s}s");
            last = m;
        }
        assert!((last - path.length()).abs() < 12.);
    }
}
