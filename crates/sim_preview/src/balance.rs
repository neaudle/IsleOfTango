//! Balance: how a resident's body answers what is really happening to it.
//!
//! Nothing here is a clip. Each body is an inverted pendulum over its feet
//! that keeps its weight where the forces on it ask: into the wind that the
//! grass, smoke and sea already show, up a slope, into a start or a turn and
//! back against a stop. A damped spring carries the body to that lean, so a
//! gust rocks someone standing on the quay and a walker who pulls up short
//! leans back against the stop before settling.
//!
//! A standing worker bends at the waist with the hips set back over the
//! feet (`Hinge`) rather than tipping forward whole from the ankles.

use bevy::math::Vec3Swizzles;
use bevy::prelude::{Resource, Vec2, Vec3};

/// Lean per (m/s)² of air moving past the body, radians: drag of a clothed
/// adult (½ ρ Cd A with ρ 1.25 kg/m³ and Cd A 0.7 m²) over a 70 kg weight.
/// 36 km/h leans a body 3.5°, 54 km/h 8°, a 72 km/h gale 14°.
const DRAG: f32 = 0.5 * 1.25 * 0.7 / (70. * 9.81);
/// The furthest a body leans into wind before it would rather crouch.
const WIND_LIMIT: f32 = 0.26;
/// How far a gust lifts or drops the wind about its mean.
const GUST: f32 = 0.3;
/// Lean per m/s of speed gained or lost: a walker takes most of a second
/// to get under way, so 1.4 m/s asks for nearly 2 m/s² over g.
const SURGE: f32 = 0.13;
const SURGE_LIMIT: f32 = 0.16;
/// Real seconds over which measured speed is smoothed and over which a
/// change of speed counts as acceleration.
const SENSE: f32 = 0.08;
const MEMORY: f32 = 0.3;
/// Share of a slope's angle the trunk takes going up or down it.
const CLIMB: f32 = 0.6;
const CLIMB_LIMIT: f32 = 0.17;
/// The spring that carries the body to its lean: natural frequency in
/// radians a second and damping ratio. Under-damped, so it overshoots once.
const SPRING: f32 = 8.5;
const DAMPING: f32 = 0.38;
/// No lean passes this however the causes add up.
const LIMIT: f32 = 0.3;
/// Faster than anyone moves on foot, metres a second: a cut, not a step.
const JUMP: f32 = 9.;

/// Share of a waist bend the legs take the other way, hips going back, so
/// the weight of the trunk stays over the feet: trunk 60% of the mass with
/// its centre 0.3 m above the hip, legs 0.9 m long.
pub(crate) const COUNTER: f32 = 0.25;

/// What acts on one body this frame.
#[derive(Clone, Copy, Default)]
pub(crate) struct Push {
    pub at: Vec3,
    /// Unit direction of travel in the ground plane while walking.
    pub heading: Option<Vec2>,
    /// Rise over run of the ground along `heading`.
    pub grade: f32,
    /// Where the air is going at this spot, metres a second.
    pub wind: Vec2,
    /// This moment's gust, -1 to 1.
    pub gust: f32,
    /// Real seconds since the last frame, and island seconds per real one.
    pub dt: f32,
    pub rate: f32,
}

/// One resident's balance. The lean is a small-angle vector in the ground
/// plane (x east, y south), pointing the way the head goes.
#[derive(Clone, Copy, Default)]
pub(crate) struct Body {
    last: Option<Vec3>,
    fresh: bool,
    vel: Vec2,
    slow: Vec2,
    lean: Vec2,
    rate: Vec2,
    /// Where shelter was last worked out, and how much wind gets through.
    lee: Option<(Vec2, usize, f32)>,
}

fn into_wind(air: Vec2) -> Vec2 {
    (-air * air.length() * DRAG).clamp_length_max(WIND_LIMIT)
}

fn ease(dt: f32, over: f32) -> f32 {
    1. - (-dt / over).exp()
}

impl Body {
    /// The lean the forces ask for once things are steady.
    fn wanted(&self, p: &Push) -> Vec2 {
        let wind = p.wind * (1. + GUST * p.gust);
        let surge = ((self.vel - self.slow) * SURGE).clamp_length_max(SURGE_LIMIT);
        let climb = p.heading.map_or(Vec2::ZERO, |ahead| {
            ahead * (p.grade.atan() * CLIMB).clamp(-CLIMB_LIMIT, CLIMB_LIMIT)
        });
        (into_wind(wind - self.vel) + surge + climb).clamp_length_max(LIMIT)
    }

    pub fn step(&mut self, p: Push) -> Vec2 {
        let Some(last) = self.last.replace(p.at) else {
            // First sight: already standing the way the wind and hill ask.
            self.fresh = true;
            self.lean = self.wanted(&p);
            return self.lean;
        };
        if p.dt <= 0. || p.rate <= 0. {
            return self.lean;
        }
        let seen = (p.at - last).xz() / (p.dt * p.rate);
        if seen.length() > JUMP || p.rate > 64. {
            // A cut or a skip through time: no force threw them there.
            self.vel = Vec2::ZERO;
            self.slow = Vec2::ZERO;
            self.rate = Vec2::ZERO;
            self.fresh = true;
            self.lean = self.wanted(&p);
            return self.lean;
        }
        if self.fresh {
            // Already under way when first seen.
            self.fresh = false;
            self.vel = seen;
            self.slow = seen;
        }
        self.vel += (seen - self.vel) * ease(p.dt, SENSE);
        self.slow += (self.vel - self.slow) * ease(p.dt, MEMORY);
        let wanted = self.wanted(&p);
        let steps = (p.dt * 120.).ceil().clamp(1., 24.);
        let h = p.dt.min(0.2) / steps;
        for _ in 0..steps as usize {
            let pull = (wanted - self.lean) * SPRING * SPRING - self.rate * 2. * DAMPING * SPRING;
            self.rate += pull * h;
            self.lean += self.rate * h;
        }
        self.lean = self.lean.clamp_length_max(LIMIT);
        self.lean
    }

    /// How much of the wind reaches `at` (0 indoors to 1 in the open),
    /// worked out again only after a few steps or a change of wind.
    pub fn exposure(&mut self, at: Vec2, sector: usize, measure: impl FnOnce() -> f32) -> f32 {
        match self.lee {
            Some((from, k, share)) if k == sector && from.distance_squared(at) < 2.25 => share,
            _ => {
                let share = measure();
                self.lee = Some((at, sector, share));
                share
            }
        }
    }
}

/// A gust curve for one resident: slow swells with quicker flurries on
/// top, different for each body and never quite repeating. -1 to 1.
pub(crate) fn gust(seconds: f32, id: usize) -> f32 {
    let k = id as f32 * 1.91;
    (0.55 * (seconds * 0.47 + k).sin() + 0.3 * (seconds * 1.31 + k * 0.6).sin()
        + 0.15 * (seconds * 3.3 + k * 1.7).sin())
    .clamp(-1., 1.)
}

/// Forward lean (pitch) and lean toward the right hand (roll) of a body
/// facing `yaw`, from a lean in the ground plane.
pub(crate) fn split(lean: Vec2, yaw: f32) -> (f32, f32) {
    let (sin, cos) = yaw.sin_cos();
    // Facing is +Z turned by yaw; the right hand is -X turned by yaw.
    (lean.x * sin + lean.y * cos, -lean.x * cos + lean.y * sin)
}

/// Which way a figure is drawn facing. Bodies come round to a new heading
/// on their feet instead of snapping to it, so two people who start to talk
/// are seen turning to each other.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Facing {
    yaw: f32,
    at: Vec3,
    seen: bool,
}

impl Facing {
    /// Fastest turn on the spot and in stride, radians a second.
    const STANDING: f32 = 3.0;
    const WALKING: f32 = 10.;

    /// Turn towards `want` for `dt` seconds and say where to face now.
    /// `cut` places the body outright: lying down, out of sight, or moved
    /// by the camera's story rather than by its own feet.
    pub(crate) fn turn(&mut self, want: f32, at: Vec3, walking: bool, cut: bool, dt: f32) -> f32 {
        let moved = at.distance(self.at) > 1.5 + dt * 30.;
        if cut || !self.seen || moved || !(0. ..0.5).contains(&dt) {
            self.yaw = want;
        } else {
            let (pull, limit) = if walking { (16., Self::WALKING) } else { (6., Self::STANDING) };
            let turn = want - self.yaw;
            let turn = turn.sin().atan2(turn.cos());
            let step = (turn * (1. - (-dt * pull).exp())).clamp(-limit * dt, limit * dt);
            self.yaw = (self.yaw + step).rem_euclid(std::f32::consts::TAU);
        }
        self.at = at;
        self.seen = !cut;
        self.yaw
    }
}

#[test]
fn bodies_come_round_instead_of_snapping() {
    use std::f32::consts::PI;
    let mut facing = Facing::default();
    // First seen, they simply stand as they are.
    assert_eq!(facing.turn(0.3, Vec3::ZERO, false, false, 0.016), 0.3);
    // Asked to face the other way, the first frame barely moves them...
    let first = facing.turn(0.3 + PI * 0.9, Vec3::ZERO, false, false, 0.016);
    assert!((first - 0.3).abs() < 0.1, "{first}");
    // ...and about a second later they are round, the short way: time
    // enough for the feet to be picked up and put down under them.
    let mut last = first;
    let mut most = 0_f32;
    for _ in 0..75 {
        let now = facing.turn(0.3 + PI * 0.9, Vec3::ZERO, false, false, 0.016);
        most = most.max((now - last).abs());
        last = now;
    }
    assert!((last - (0.3 + PI * 0.9)).abs() < 0.08, "{last}");
    assert!(most < 0.08);
    // Across the wrap they take the short way round.
    let mut facing = Facing::default();
    facing.turn(0.1, Vec3::ZERO, false, false, 0.016);
    let next = facing.turn(std::f32::consts::TAU - 0.1, Vec3::ZERO, false, false, 0.016);
    assert!(!(0.1..6.).contains(&next), "{next}");
    // A cut to somewhere else, or lying down, places them outright.
    assert_eq!(facing.turn(2., Vec3::X * 40., false, false, 0.016), 2.);
    assert_eq!(facing.turn(1., Vec3::X * 40., false, true, 0.016), 1.);
}

/// A standing bend at the waist with the feet under the body's weight.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) struct Hinge {
    /// The chest's forward bend about the waist, radians.
    pub stoop: f32,
    /// How far back the legs tilt from the feet up, radians.
    pub legs: f32,
    /// The feet's step toward the work, and the hips' drop, in units of the
    /// figure's own model.
    pub step: f32,
    pub drop: f32,
}

impl Hinge {
    /// The hinge that holds chest and shoulders exactly where tipping the
    /// whole body `stoop` radians from the feet used to put them, for a
    /// figure with its hip joint `hip` and waist `waist` above the sole.
    pub fn new(stoop: f32, hip: f32, waist: f32) -> Self {
        let legs = COUNTER * stoop;
        Hinge {
            stoop,
            legs,
            step: waist * stoop.sin() + hip * legs.sin(),
            drop: hip * (1. - legs.cos()),
        }
    }
}

/// Each resident's waist bend this frame, for the spine to take.
#[derive(Resource, Default)]
pub(crate) struct Stoop(pub Vec<f32>);

#[cfg(test)]
mod tests {
    use super::*;

    fn run(body: &mut Body, seconds: f32, mut push: impl FnMut(f32) -> Push) -> Vec<Vec2> {
        let dt = 1. / 60.;
        (0..(seconds / dt) as usize)
            .map(|i| body.step(Push { dt, rate: 1., ..push(i as f32 * dt) }))
            .collect()
    }

    #[test]
    fn a_body_leans_into_the_wind_by_its_strength() {
        let lean = |kmh: f32| {
            let mut body = Body::default();
            let wind = Vec2::X * kmh / 3.6;
            *run(&mut body, 4., |_| Push { wind, ..Default::default() }).last().unwrap()
        };
        // Wind going east: the head goes west, and only upwind.
        assert!(lean(15.).length() < 0.02);
        let fresh = lean(40.);
        let gale = lean(70.);
        assert!(fresh.x < -0.05 && fresh.x > -0.1 && fresh.y.abs() < 1e-4, "{fresh}");
        assert!(gale.x < -0.2 && gale.x >= -WIND_LIMIT, "{gale}");
        // Seen from the body: a headwind pitches it forward, a wind from
        // the right rolls it to the right.
        let facing_west = -std::f32::consts::FRAC_PI_2;
        let (pitch, roll) = split(gale, facing_west);
        assert!(pitch > 0.2 && roll.abs() < 1e-3);
        let (pitch, roll) = split(gale, 0.);
        assert!(pitch.abs() < 1e-3 && roll > 0.2);
    }

    #[test]
    fn a_gust_rocks_someone_standing_in_a_gale_but_not_in_a_breeze() {
        let sway = |kmh: f32| {
            let mut body = Body::default();
            let wind = Vec2::X * kmh / 3.6;
            let path = run(&mut body, 20., |t| Push { wind, gust: gust(t, 3), ..Default::default() });
            let (low, high) = path.iter().fold((0f32, -1f32), |(a, b), l| (a.min(l.x), b.max(l.x)));
            high - low
        };
        assert!(sway(60.) > 0.08);
        assert!(sway(12.) < 0.01);
    }

    #[test]
    fn a_walker_leans_into_the_start_and_back_against_the_stop() {
        let mut body = Body::default();
        let speed = 1.4;
        let at = |t: f32| Vec3::Z * speed * (t.clamp(1., 5.) - 1.);
        let path = run(&mut body, 9., |t| Push {
            at: at(t),
            heading: (1. ..5.).contains(&t).then_some(Vec2::Y),
            ..Default::default()
        });
        let frame = |t: f32| (t * 60.) as usize;
        let peak = |from: f32, to: f32| {
            path[frame(from)..frame(to)].iter().map(|l| l.y).fold((0f32, 0f32), |(lo, hi), y| (lo.min(y), hi.max(y)))
        };
        // Standing: still. Setting off: forward, by a few degrees.
        assert!(peak(0., 0.98).1.abs() < 1e-4);
        let start = peak(1., 2.2);
        assert!(start.1 > 0.05 && start.1 < SURGE_LIMIT + 0.05, "{start:?}");
        // Under way at a steady pace the body is upright again.
        assert!(path[frame(4.9)].length() < 0.01);
        // Pulling up: back against the stop, then still.
        let stop = peak(5., 6.5);
        assert!(stop.0 < -0.05 && stop.1 < 0.02, "{stop:?}");
        assert!(path[frame(8.9)].length() < 0.003);
        assert!(path.iter().all(|l| l.x.abs() < 1e-4 && l.length() <= LIMIT));
    }

    #[test]
    fn a_walker_leans_into_a_corner_and_up_a_hill() {
        let mut body = Body::default();
        // North for three seconds, then east.
        let at = |t: f32| {
            if t < 3. { Vec3::NEG_Z * 1.4 * t } else { Vec3::NEG_Z * 4.2 + Vec3::X * 1.4 * (t - 3.) }
        };
        let path = run(&mut body, 6., |t| Push {
            at: at(t),
            heading: Some(if t < 3. { Vec2::NEG_Y } else { Vec2::X }),
            ..Default::default()
        });
        // Heading east after the corner, the body leans east (into the new
        // line) and south (still shedding its northward speed).
        let turn = path[(3.3 * 60.) as usize];
        assert!(turn.x > 0.04 && turn.y > 0.04, "{turn}");
        assert!(path.last().unwrap().length() < 0.01);

        let climb = |grade: f32| {
            let mut body = Body::default();
            *run(&mut body, 3., |t| Push {
                at: Vec3::Z * 1.2 * t,
                heading: Some(Vec2::Y),
                grade,
                ..Default::default()
            })
            .last()
            .unwrap()
        };
        assert!(climb(0.2).y > 0.08 && climb(-0.2).y < -0.08);
        assert!(climb(2.).y <= CLIMB_LIMIT + 0.01);
    }

    #[test]
    fn cuts_pauses_and_first_sight_throw_no_one() {
        let mut body = Body::default();
        let wind = Vec2::X * 15.;
        // First seen in a wind: already leaning, not falling into it.
        let first = body.step(Push { wind, dt: 0.016, rate: 1., ..Default::default() });
        assert!(first.x < -0.1);
        // Paused: held.
        let held = body.step(Push { wind, dt: 0.016, rate: 0., ..Default::default() });
        assert_eq!(held, first);
        // Moved across the island between frames: no lurch.
        let cut = body.step(Push { at: Vec3::X * 800., wind, dt: 0.016, rate: 1., ..Default::default() });
        assert!((cut - first).length() < 1e-4);
        // Shelter is measured once per place.
        let mut calls = 0;
        for step in [0., 0.5, 1., 4.] {
            body.exposure(Vec2::X * step, 2, || {
                calls += 1;
                0.4
            });
        }
        assert_eq!(calls, 2);
    }

    #[test]
    fn a_bend_at_the_waist_keeps_the_shoulders_and_plants_the_feet_under_the_weight() {
        let (hip, waist, shoulder) = (0.9, 1.02, 1.42);
        for stoop in [0.16f32, 0.3, 0.4] {
            let h = Hinge::new(stoop, hip, waist);
            // Shoulder ahead of the old feet when the whole body tipped.
            let tipped = shoulder * stoop.sin();
            // Now: feet stepped in, hips back up the tilted legs, chest bent
            // forward about the waist, which rides on the pelvis.
            let pelvis = h.step - hip * h.legs.sin();
            let bent = pelvis + (shoulder - waist) * stoop.sin();
            assert!((tipped - bent).abs() < 1e-5);
            // The hips are behind the feet and the trunk's weight ahead of
            // them, so the whole balances within a foot's length.
            assert!(pelvis < h.step);
            let trunk = pelvis + 0.3 * stoop.sin();
            let legs = h.step - 0.5 * hip * h.legs.sin();
            let weight = 0.6 * trunk + 0.4 * legs - h.step;
            assert!(weight.abs() < 0.06, "{weight}");
            // Tipped whole, the same weight hung far out past the toes.
            assert!(0.6 * (hip + 0.3) * stoop.sin() + 0.4 * 0.45 * stoop.sin() > 0.14);
        }
        assert_eq!(Hinge::new(0., hip, waist), Hinge::default());
    }
}
