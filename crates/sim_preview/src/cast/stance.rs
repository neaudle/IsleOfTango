//! How someone stands on their own feet: where the weight is, and the steps
//! a line makes them take.
//!
//! The upper body acts a line in `acting`. This is the half below the
//! waist. A talker who is merely standing settles onto one leg and lets the
//! other knee go slack, and changes legs every so often. A line with a
//! feeling moves the feet: anger steps in, whoever is shouted at steps
//! back, a refusal retreats, warmth comes closer, weariness sinks.
//!
//! Nothing here is a clip. Each line only says where the feet and hips
//! would like to be. One foot at a time is picked up and put down there,
//! the hips travel after it, and both legs are solved every frame from
//! where the hips are to where each foot is planted, so a foot on the
//! ground stays where it was put while the body moves over it.
//!
//! Lengths are in leg lengths (hip to sole); `x` is toward the +x arm and
//! forward is the way the figure faces.
use super::acting::{Cue, Part, Tone};
use bevy::prelude::*;

/// How long one step is in the air, seconds.
const STEP: f32 = 0.34;
/// A foot is not picked up for less than this.
const WORTH: f32 = 0.025;
/// How far a slack leg's foot is drawn up onto its toe.
const TOE: f32 = 0.012;
/// How far the hips go over the standing leg.
const SWAY: f32 = 0.045;
/// How fast the hips follow, per second.
const FOLLOW: f32 = 5.5;
/// The longest frame the feet are moved by, seconds: a stall is not a stride.
pub(crate) const LONGEST: f32 = 0.05;
/// How much of a turn of the hips the tail is left behind by, the furthest
/// it trails (radians), and how fast it swings back (radians a second).
const TRAIL: f32 = 0.7;
const WHIP: f32 = 0.7;
const SWING: f32 = 6.5;
/// Half the distance between the hips, in leg lengths.
const HALF: f32 = 0.12;
/// Further from its hip than this a foot was not left there by a step.
const REACH: f32 = 0.6;
/// How far ahead of the hips the last step of a walk comes down.
const LAST: f32 = 0.02;

/// Where a line would like the feet and hips.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Target {
    /// Forward of the neutral spot, for the -x and the +x foot.
    pub feet: [f32; 2],
    /// Which foot rests on its toe, if any (0 is -x, 1 is +x).
    pub slack: Option<usize>,
    /// Hips: forward, toward +x, and down.
    pub forward: f32,
    pub sway: f32,
    pub sink: f32,
}

fn index(side: f32) -> usize {
    (side > 0.) as usize
}

/// The weight on one leg with the other knee slack; `on` is the standing side.
fn settled(on: f32) -> Target {
    let slack = index(-on);
    let mut feet = [0.; 2];
    feet[slack] = 0.05;
    Target { feet, slack: Some(slack), sway: SWAY * on, ..default() }
}

/// Standing about in talk: on one leg for a while, then the other.
fn idle(id: usize, clock: f32) -> Target {
    let period = 9. + (id % 5) as f32 * 1.7;
    let wave = (std::f32::consts::TAU * clock / period + id as f32 * 2.1).sin();
    if wave.abs() < 0.25 { Target::default() } else { settled(wave.signum()) }
}

/// One foot `step` forward (or back) with the hips going `share` of the way.
fn stepped(side: f32, step: f32, share: f32) -> Target {
    let mut feet = [0.; 2];
    feet[index(side)] = step;
    Target { feet, forward: step * share, ..default() }
}

/// What the line asks of the legs of resident `id`, whose leading hand is
/// on `hand`. `clock` is real seconds that stop with the island.
pub(crate) fn target(cue: Option<Cue>, id: usize, hand: f32, clock: f32) -> Target {
    let Some(cue) = cue else { return idle(id, clock) };
    match (cue.part, cue.tone) {
        (_, tone) if tone.gesture() || tone == Tone::Plain => idle(id, clock),
        // Until it has sunk in, the listener stands as they stood.
        (Part::Hearing, _) if cue.age < 0.35 => idle(id, clock),
        // Shouted at: back onto the rear foot.
        (Part::Hearing, Tone::Cross) => stepped(-hand, -0.26, 0.58),
        // Refused: the weight drops onto one leg.
        (Part::Hearing, Tone::Refuse) => Target { sink: 0.005, ..settled(-hand) },
        // Kindness, tiredness and worry draw the listener a little closer.
        (Part::Hearing, Tone::Warm | Tone::Weary | Tone::Worry) => stepped(hand, 0.11, 0.5),
        // An apology is heard from where they stand, weight held back.
        (Part::Hearing, Tone::Sorry) => Target { forward: -0.02, ..settled(-hand) },
        // News of somebody else brings the listener in to catch it.
        (Part::Hearing, Tone::Confide) => stepped(hand, 0.14, 0.5),
        (Part::Hearing, _) => idle(id, clock),
        // Telling it steps in close; not having it settles back.
        (_, Tone::Confide) => stepped(hand, 0.2, 0.55),
        (_, Tone::Doubt) => Target { forward: -0.03, ..settled(-hand) },
        // A question leans in over one foot.
        (_, Tone::Ask) => stepped(hand, 0.13, 0.5),
        (_, Tone::Warm) => Target { sway: 0.015 * hand, ..stepped(hand, 0.17, 0.55) },
        // A laugh rocks back onto the heels.
        (_, Tone::Merry) => stepped(-hand, -0.12, 0.35),
        // Everything hangs, the knees too.
        (_, Tone::Weary) => Target { sink: 0.007, ..settled(-hand) },
        // A gripe shifts from foot to foot as the hands are thrown up.
        (_, Tone::Gripe) => {
            let side = if (clock * 1.3 + id as f32).sin() > 0. { 1. } else { -1. };
            Target { forward: -0.02, ..settled(side) }
        }
        // Anger steps right in.
        (_, Tone::Cross) => stepped(hand, 0.3, 0.55),
        // An apology comes half a step closer and stoops.
        (_, Tone::Sorry) => Target { sink: 0.004, ..stepped(hand, 0.1, 0.5) },
        // A no backs away.
        (_, Tone::Refuse) => stepped(-hand, -0.24, 0.55),
        // Worry cannot stand still.
        (_, Tone::Worry) => {
            let side = if (clock * 2.6 + id as f32).sin() > 0. { 1. } else { -1. };
            Target { sway: 0.03 * side, ..default() }
        }
        _ => idle(id, clock),
    }
}

/// One foot, in leg lengths from where it hangs under its own hip: `x`
/// toward the +x arm and `y` forward.
#[derive(Clone, Copy, Debug)]
struct Foot {
    at: Vec2,
    from: Vec2,
    to: Vec2,
    /// 0 to 1 through a step; 1 on the ground.
    air: f32,
    /// Seconds this step takes, and how high it is carried.
    time: f32,
    arc: f32,
    /// How far it is drawn up onto the toe.
    toe: f32,
}

impl Default for Foot {
    fn default() -> Self {
        Foot { at: Vec2::ZERO, from: Vec2::ZERO, to: Vec2::ZERO, air: 1., time: STEP, arc: 0., toe: 0. }
    }
}

impl Foot {
    fn planted(&self) -> bool {
        self.air >= 1.
    }

    fn height(&self) -> f32 {
        if self.planted() {
            return self.toe;
        }
        self.toe + self.arc * (std::f32::consts::PI * self.air).sin()
    }

    /// Pick the foot up and carry it to `to`.
    fn lift(&mut self, to: Vec2) {
        let reach = self.at.distance(to);
        // A long way to go is a quick, high step: catching up, not strolling.
        let hurry = ((reach - 0.12) / 0.2).clamp(0., 1.);
        *self = Foot {
            from: self.at,
            to,
            air: 0.,
            time: STEP - 0.12 * hurry,
            arc: (0.012 + 0.2 * reach).min(0.06),
            ..*self
        };
    }
}

/// One leg for this frame: the hip's turn forward (negative) and to the
/// side, and the knee's fold.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Leg {
    pub thigh: f32,
    pub roll: f32,
    pub knee: f32,
}

impl Leg {
    pub(crate) fn rotation(&self) -> Quat {
        Quat::from_rotation_z(self.roll) * Quat::from_rotation_x(self.thigh)
    }
}

/// The bones of a leg, in leg lengths: thigh, shin, and how far the thigh
/// stands forward of the line from hip to sole at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bones {
    thigh: f32,
    shin: f32,
}

impl Bones {
    /// A straight leg with the knee halfway.
    pub(crate) const PLANTIGRADE: Bones = Bones { thigh: 0.5, shin: 0.5 };
    /// A beast's leg: the knee stands a little forward of the hip at 0.41
    /// of the way down (`skin::paw`), so the leg is not quite straight at rest.
    pub(crate) const DIGITIGRADE: Bones = Bones { thigh: 0.4122, shin: 0.5915 };

    /// The angle at the hip between the thigh and the line to the sole, and
    /// the angle inside the knee, for a hip `d` from the sole.
    fn angles(&self, d: f32) -> (f32, f32) {
        let (a, b) = (self.thigh, self.shin);
        let d = d.clamp((a - b).abs() + 1e-3, a + b - 1e-4);
        (
            ((a * a + d * d - b * b) / (2. * a * d)).clamp(-1., 1.).acos(),
            ((a * a + b * b - d * d) / (2. * a * b)).clamp(-1., 1.).acos(),
        )
    }

    /// The leg whose sole is at `foot` from its hip (x to the side, y up
    /// and so negative, z forward).
    pub(crate) fn solve(&self, foot: Vec3) -> Leg {
        let down = foot.x.hypot(foot.y);
        let reach = down.hypot(foot.z);
        let (hip, knee) = self.angles(reach);
        let (hip_rest, knee_rest) = self.angles(1.);
        Leg {
            thigh: -(foot.z.atan2(down) + hip - hip_rest),
            roll: foot.x.atan2(-foot.y),
            knee: knee_rest - knee,
        }
    }

    /// Where `leg` puts the sole from its hip: the inverse of `solve`.
    #[cfg(test)]
    fn sole(&self, leg: Leg) -> Vec3 {
        let (hip_rest, knee_rest) = self.angles(1.);
        // In the leg's own plane: angles forward of straight down.
        let thigh = -leg.thigh + hip_rest;
        let shin = thigh - (std::f32::consts::PI - (knee_rest - leg.knee));
        let at = |angle: f32, length: f32| Vec2::new(angle.sin(), -angle.cos()) * length;
        let flat = at(thigh, self.thigh) + at(shin, self.shin);
        Quat::from_rotation_z(leg.roll) * Vec3::new(0., flat.y, flat.x)
    }
}

/// One resident's legs and hips.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Body {
    feet: [Foot; 2],
    forward: f32,
    sway: f32,
    sink: f32,
    /// Standing on their own feet this frame, so that the legs are solved here.
    live: bool,
    /// Which way they faced and where they stood last frame.
    stood: Option<(f32, Vec3)>,
    /// How far the tail trails to one side of the hips after a turn,
    /// radians, and how fast it is swinging.
    whip: f32,
    whip_rate: f32,
}

impl Body {
    /// The body has turned to `yaw` and its spot is now `at` (metres, with
    /// a leg `leg` metres long): feet on the ground stay on the ground
    /// where they were, so a turn or a shove leaves them behind the hips
    /// until they are picked up and put back under them.
    pub(crate) fn carried(&mut self, yaw: f32, at: Vec3, leg: f32) {
        let Some((was, from)) = self.stood.replace((yaw, at)) else { return };
        let turn = yaw - was;
        let turn = turn.sin().atan2(turn.cos());
        if turn.abs() < 0.5 && at.distance_squared(from) < 4. {
            // The tail has weight: it stays behind when the hips turn.
            self.whip = (self.whip - TRAIL * turn).clamp(-WHIP, WHIP);
        }
        if !self.live {
            return;
        }
        let (sin, cos) = (-was).sin_cos();
        let gone = (at - from) / leg.max(0.1);
        // The move in the body's own axes as it stood.
        let moved = Vec2::new(gone.x * cos + gone.z * sin, -gone.x * sin + gone.z * cos);
        if moved.length() > REACH || (at.y - from.y).abs() > 0.5 {
            // Put there, not walked there.
            self.feet = default();
            return;
        }
        let (sin, cos) = turn.sin_cos();
        for (k, foot) in self.feet.iter_mut().enumerate() {
            let home = if k == 0 { -HALF } else { HALF };
            let keep = |p: Vec2| {
                let (x, z) = (home + p.x - moved.x, p.y - moved.y);
                Vec2::new(x * cos - z * sin - home, x * sin + z * cos)
            };
            if foot.planted() {
                foot.at = keep(foot.at);
            } else {
                foot.from = keep(foot.from);
            }
            if foot.at.length() > REACH {
                *foot = default();
            }
        }
    }

    /// A walk has just ended in `stride`: the feet are where it left them,
    /// one of them still in the air, and standing begins from there.
    pub(crate) fn land(&mut self, stride: crate::gait::Frame) {
        if self.live {
            return;
        }
        self.live = true;
        for (k, side) in [-1., 1.].into_iter().enumerate() {
            let (reach, swing) = stride.planted(side);
            let at = Vec2::new(0., reach);
            self.feet[k] = match swing {
                Some(u) if u < 0.92 => {
                    // Carried on down to the ground just ahead of the hips.
                    let air = u.max(0.5);
                    let t = air * air * (3. - 2. * air);
                    let to = Vec2::new(0., LAST);
                    let top = (std::f32::consts::PI * air).sin().max(0.05);
                    Foot {
                        at,
                        from: (at - to * t) / (1. - t),
                        to,
                        air,
                        time: STEP,
                        arc: stride.clearance() * (std::f32::consts::PI * u).sin() / top,
                        toe: 0.,
                    }
                }
                _ => Foot { at, ..default() },
            };
        }
    }

    /// Move toward `target` over `dt` seconds; `None` when the resident is
    /// not standing on their own feet, and the hips come back under them.
    pub(crate) fn step(&mut self, target: Option<Target>, dt: f32) {
        let dt = dt.min(LONGEST);
        // The tail swings back behind the hips, and a little past.
        for _ in 0..4 {
            let h = dt / 4.;
            self.whip_rate -= (self.whip * SWING * SWING + self.whip_rate * 2. * 0.4 * SWING) * h;
            self.whip += self.whip_rate * h;
        }
        let ease = |rate: f32| 1. - (-rate * dt).exp();
        let Some(target) = target else {
            // Walking off or sitting down: the gait owns the feet at once.
            self.live = false;
            self.feet = default();
            self.forward -= self.forward * ease(10.);
            self.sway -= self.sway * ease(10.);
            self.sink -= self.sink * ease(10.);
            return;
        };
        self.live = true;
        for foot in &mut self.feet {
            if !foot.planted() {
                foot.air = (foot.air + dt / foot.time).min(1.);
                let t = foot.air * foot.air * (3. - 2. * foot.air);
                foot.at = foot.from + (foot.to - foot.from) * t;
            }
        }
        // One foot at a time, and the one with furthest to go first.
        if self.feet.iter().all(Foot::planted) {
            let goal = |k: usize| Vec2::new(0., target.feet[k]);
            let want = |k: usize| goal(k).distance(self.feet[k].at);
            let k = if want(0) > want(1) { 0 } else { 1 };
            if want(k) > WORTH {
                self.feet[k].lift(goal(k));
            }
        }
        for (k, foot) in self.feet.iter_mut().enumerate() {
            // A foot comes up onto its toe only once the weight is off it.
            let off = target.slack == Some(k) && foot.planted() && (self.sway - target.sway).abs() < 0.02;
            let toe = if off { TOE } else { 0. };
            foot.toe += (toe - foot.toe) * ease(if off { 4. } else { 12. });
        }
        // The hips never go beyond the feet that carry them.
        let (back, front) = (
            self.feet[0].at.y.min(self.feet[1].at.y),
            self.feet[0].at.y.max(self.feet[1].at.y),
        );
        let forward = target.forward.clamp(back - 0.03, front + 0.03);
        self.forward += (forward - self.forward) * ease(FOLLOW);
        // The weight stays where it is while the foot it would move onto is in the air.
        let carried = self.feet.iter().position(|foot| !foot.planted());
        let sway = match carried {
            Some(k) => {
                let onto = if k == 0 { 1. } else { -1. };
                if target.sway * onto < 0. { 0.02 * onto } else { target.sway }
            }
            None => target.sway,
        };
        self.sway += (sway - self.sway) * ease(FOLLOW * 0.7);
        self.sink += (target.sink - self.sink) * ease(FOLLOW);
    }

    /// Both feet are where something else has put them, forward of the
    /// spot in leg lengths: one on a pier and one on a boat that is
    /// leaving it (`gangway`). The hips hang between them.
    pub(crate) fn astride(&mut self, feet: [f32; 2], dt: f32) {
        self.live = true;
        let ease = 1. - (-10. * dt.min(LONGEST)).exp();
        for (k, foot) in self.feet.iter_mut().enumerate() {
            *foot = Foot { at: Vec2::new(0., feet[k].clamp(-0.58, 0.58)), ..default() };
        }
        self.forward -= self.forward * ease;
        self.sway -= self.sway * ease;
        self.sink -= self.sink * ease;
    }

    /// How far the hips have dropped: what the line asked, or what the
    /// further foot needs so that its leg is no longer than a leg.
    fn drop(&self) -> f32 {
        if !self.live {
            return self.sink;
        }
        self.feet.iter().fold(self.sink, |drop, foot| {
            let out = (foot.at.y - self.forward).hypot(foot.at.x - self.sway);
            drop.max(1. - (1. - out * out).max(0.).sqrt() - foot.height())
        })
    }

    /// Where the figure's root goes from its spot: toward +x, down
    /// (negative) and forward.
    pub(crate) fn root(&self) -> Vec3 {
        Vec3::new(self.sway, -self.drop(), self.forward)
    }

    /// How far the tail trails round behind the hips, radians about the spine.
    pub(crate) fn whip(&self) -> f32 {
        self.whip
    }

    /// How far the chest tips back the other way to stay over the feet.
    pub(crate) fn counter(&self) -> f32 {
        1.3 * self.sway
    }

    /// The leg on `side`, while the legs are solved here.
    pub(crate) fn leg(&self, side: f32, bones: Bones) -> Option<Leg> {
        let foot = self.live.then(|| self.feet[index(side)])?;
        let hip = self.root();
        Some(bones.solve(Vec3::new(foot.at.x - hip.x, foot.height() - (1. + hip.y), foot.at.y - hip.z)))
    }

    #[cfg(test)]
    fn stepping(&self) -> bool {
        self.feet.iter().any(|foot| !foot.planted())
    }
}

/// Everyone's stance, and where each leg hangs at rest.
#[derive(Resource, Default)]
pub(crate) struct Stances {
    bodies: Vec<Body>,
    /// Real seconds that stop while the island is paused.
    pub clock: f32,
}

impl Stances {
    pub(crate) fn body(&mut self, id: usize) -> &mut Body {
        if self.bodies.len() <= id {
            self.bodies.resize(id + 1, Body::default());
        }
        &mut self.bodies[id]
    }

    pub(crate) fn get(&self, id: usize) -> Option<&Body> {
        self.bodies.get(id)
    }

    pub(crate) fn leg(&self, id: usize, side: f32, bones: Bones) -> Option<Leg> {
        self.get(id)?.leg(side, bones)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(part: Part, tone: Tone, age: f32) -> Option<Cue> {
        Some(Cue { part, tone, age, with: None })
    }

    fn run(body: &mut Body, target: Target, seconds: f32) {
        for _ in 0..(seconds / 0.01) as usize {
            body.step(Some(target), 0.01);
        }
    }

    #[test]
    fn a_solved_leg_puts_its_sole_where_it_was_asked() {
        for bones in [Bones::PLANTIGRADE, Bones::DIGITIGRADE] {
            // At rest the leg hangs straight down, unfolded.
            let rest = bones.solve(Vec3::NEG_Y);
            assert!(rest.thigh.abs() < 1e-3 && rest.knee.abs() < 2e-2 && rest.roll == 0., "{rest:?}");
            for foot in [
                Vec3::new(0., -0.99, 0.15),
                Vec3::new(0.04, -0.985, -0.12),
                Vec3::new(-0.045, -0.97, 0.05),
                Vec3::new(0., -0.9, 0.),
            ] {
                let leg = bones.solve(foot);
                assert!(bones.sole(leg).distance(foot) < 2e-3, "{bones:?} {foot} {}", bones.sole(leg));
                // A knee only ever folds the way a knee folds. (A leg that
                // stands nearly straight opens two degrees to reach a
                // millimetre past its length.)
                assert!(leg.knee > -0.05 && leg.knee < 1.2, "{leg:?}");
            }
            // A foot ahead takes the thigh forward; a foot drawn up folds the knee.
            assert!(bones.solve(Vec3::new(0., -0.98, 0.15)).thigh < -0.1);
            assert!(bones.solve(Vec3::new(0., -0.95, 0.)).knee > 0.3);
            // Hips over the +x foot: both legs lean toward -x from the hip.
            assert!(bones.solve(Vec3::new(-0.045, -1., 0.)).roll < -0.03);
        }
    }

    #[test]
    fn planted_feet_stay_put_while_the_body_moves_over_them() {
        let mut body = Body::default();
        body.step(Some(Target::default()), 0.01);
        let angry = target(cue(Part::Speaking, Tone::Cross, 1.), 1, 1., 0.);
        let mut ground = [None::<f32>; 2];
        let mut steps = 0;
        let mut was_stepping = false;
        for frame in 0..300 {
            body.step(Some(angry), 0.01);
            steps += usize::from(body.stepping() && !was_stepping);
            was_stepping = body.stepping();
            let root = body.root();
            for (k, side) in [-1f32, 1.].into_iter().enumerate() {
                let leg = body.leg(side, Bones::PLANTIGRADE).unwrap();
                // The sole in the ground's frame: root, then hip to sole.
                let sole = Vec3::new(root.x, 1. + root.y, root.z) + Bones::PLANTIGRADE.sole(leg);
                assert!(sole.y > -3e-3 && sole.y < 0.07, "frame {frame}: {sole}");
                if body.feet[k].planted() {
                    // On the ground, and not sliding since the last frame.
                    assert!(sole.y < TOE + 3e-3, "{sole}");
                    assert!(sole.x.abs() < 3e-3, "{sole}");
                    if let Some(before) = ground[k] {
                        assert!((sole.z - before).abs() < 3e-3, "frame {frame} foot {k} slid");
                    }
                    ground[k] = Some(sole.z);
                } else {
                    ground[k] = None;
                }
            }
        }
        // One step did it: the leading foot is out in front and the hips
        // have come most of the way after it, lower than they stood.
        assert_eq!(steps, 1);
        assert!((body.feet[1].at.y - 0.3).abs() < 1e-3 && body.feet[0].at == Vec2::ZERO);
        assert!(body.root().z > 0.14 && body.root().y < -0.005);
        // Leaving the talk hands the feet back at once and the hips soon after.
        body.step(None, 0.01);
        assert!(body.leg(1., Bones::PLANTIGRADE).is_none());
        for _ in 0..100 {
            body.step(None, 0.01);
        }
        assert!(body.root().length() < 1e-3);
    }

    #[test]
    fn standing_about_settles_onto_one_leg_and_changes_legs() {
        let mut sides = [false; 2];
        let mut body = Body::default();
        for tick in 0..6000 {
            let clock = tick as f32 * 0.01;
            let want = target(None, 3, -1., clock);
            body.step(Some(want), 0.01);
            if let Some(slack) = want.slack {
                // The hips go over the other leg.
                assert!(want.sway * if slack == 0 { 1. } else { -1. } > 0.);
            }
            let (left, right) = (
                body.leg(-1., Bones::PLANTIGRADE).unwrap(),
                body.leg(1., Bones::PLANTIGRADE).unwrap(),
            );
            if body.sway > 0.04 && body.feet[0].toe > 0.01 {
                // Weight on +x: that leg is straight, the other knee slack.
                assert!(right.knee < 0.12 && left.knee > 0.2, "{left:?} {right:?}");
                sides[1] = true;
            }
            if body.sway < -0.04 && body.feet[1].toe > 0.01 {
                assert!(left.knee < 0.12 && right.knee > 0.2, "{left:?} {right:?}");
                sides[0] = true;
            }
            // Nobody's hips wander: a few centimetres at most.
            assert!(body.root().length() < 0.08);
        }
        assert_eq!(sides, [true; 2]);
    }

    #[test]
    fn each_feeling_moves_the_feet_its_own_way() {
        let settle = |part, tone, hand: f32| {
            let mut body = Body::default();
            run(&mut body, target(cue(part, tone, 2.), 1, hand, 0.), 3.);
            body
        };
        // Anger and warmth come in, anger further; a question leans in.
        let cross = settle(Part::Speaking, Tone::Cross, 1.);
        let warm = settle(Part::Speaking, Tone::Warm, 1.);
        assert!(cross.root().z > warm.root().z && warm.root().z > 0.05);
        assert!(settle(Part::Speaking, Tone::Ask, 1.).root().z > 0.04);
        // A no, a laugh and being shouted at all go back.
        for (part, tone) in [
            (Part::Speaking, Tone::Refuse),
            (Part::Speaking, Tone::Merry),
            (Part::Hearing, Tone::Cross),
        ] {
            let body = settle(part, tone, 1.);
            assert!(body.root().z < -0.03, "{tone:?}");
            // The foot that went back is the one away from the leading hand.
            assert!(body.feet[0].at.y < -0.1 && body.feet[1].at == Vec2::ZERO, "{tone:?}");
        }
        // The other hand leads with the other foot.
        assert!(settle(Part::Speaking, Tone::Cross, -1.).feet[0].at.y > 0.25);
        // Weariness sinks onto one leg with both knees soft.
        let weary = settle(Part::Speaking, Tone::Weary, 1.);
        assert!(weary.root().y < -0.006 && weary.sway.abs() > 0.03);
        assert!(weary.leg(1., Bones::PLANTIGRADE).unwrap().knee > 0.15);
        // A listener has not moved before the words sink in.
        let early = target(cue(Part::Hearing, Tone::Cross, 0.1), 1, 1., 0.);
        assert_eq!(early.feet, target(None, 1, 1., 0.).feet);
        // The feet stay where the line left them once it has been said.
        assert_eq!(
            target(cue(Part::Spoke, Tone::Cross, 5.), 1, 1., 0.),
            target(cue(Part::Speaking, Tone::Cross, 1.), 1, 1., 0.),
        );
        nothing_overreaches();
    }

    /// The soles on the ground, in leg lengths, for a body that stands at
    /// `at` facing `yaw`.
    fn soles(body: &Body, yaw: f32, at: Vec2) -> [Vec2; 2] {
        [0, 1].map(|k| {
            let home = if k == 0 { -HALF } else { HALF };
            let local = Vec2::new(home + body.feet[k].at.x, body.feet[k].at.y);
            let (sin, cos) = yaw.sin_cos();
            at + Vec2::new(local.x * cos + local.y * sin, -local.x * sin + local.y * cos)
        })
    }

    #[test]
    fn a_walk_ends_in_a_last_step_and_a_turn_is_stepped_round() {
        // Mid-stride: one foot ahead on the ground, the other in the air.
        let stride = crate::gait::Frame { phase: 0.1, hip: 0.9, running: false, lean: 0., gain: 1., deep: 0. };
        let mut body = Body::default();
        body.carried(0., Vec3::ZERO, 0.9);
        body.land(stride);
        assert!(body.feet[1].planted() && body.feet[1].at.y > 0.08, "{:?}", body.feet[1]);
        assert!(!body.feet[0].planted() && body.feet[0].height() > 0.03);
        let was = body.feet[0].at;
        body.step(Some(Target::default()), 0.001);
        assert!(body.feet[0].at.distance(was) < 0.01);
        let mut ground = soles(&body, 0., Vec2::ZERO);
        let (mut steps, mut lifted) = (0, Some(0));
        let mut count = |body: &Body| {
            let now = body.feet.iter().position(|f| !f.planted());
            let begun = now.is_some() && now != lifted;
            lifted = now;
            usize::from(begun)
        };
        for _ in 0..200 {
            body.carried(0., Vec3::ZERO, 0.9);
            body.step(Some(Target::default()), 0.01);
            steps += count(&body);
            let now = soles(&body, 0., Vec2::ZERO);
            for k in 0..2 {
                // A foot on the ground does not slide, and no leg is overstretched.
                assert!(!body.feet[k].planted() || now[k].distance(ground[k]) < 0.035);
                assert!(body.leg([-1., 1.][k], Bones::DIGITIGRADE).unwrap().knee > -0.02);
            }
            ground = now;
        }
        // The swinging foot came down, then the other was brought up beside it.
        assert_eq!(steps, 1);
        assert!(body.feet.iter().all(|f| f.planted() && f.at.length() < 0.04), "{:?}", body.feet);

        // Turning a quarter round on the spot: the feet are left where they
        // stood and then picked up, one at a time, and put back under the hips.
        let mut yaw = 0.;
        let (mut steps, mut furthest) = (0, 0_f32);
        for tick in 0..250 {
            let old = yaw;
            yaw = (yaw + 0.04_f32).min(std::f32::consts::FRAC_PI_2);
            let before = soles(&body, old, Vec2::ZERO);
            let planted = [body.feet[0].planted(), body.feet[1].planted()];
            body.carried(yaw, Vec3::ZERO, 0.9);
            let after = soles(&body, yaw, Vec2::ZERO);
            for k in 0..2 {
                assert!(!planted[k] || before[k].distance(after[k]) < 1e-3, "tick {tick} foot {k} slid");
            }
            body.step(Some(Target::default()), 0.01);
            steps += count(&body);
            furthest = furthest.max(body.feet[0].at.length()).max(body.feet[1].at.length());
        }
        assert!((2..=6).contains(&steps), "{steps}");
        assert!(furthest > 0.05 && furthest < 0.3, "{furthest}");
        assert!(body.feet.iter().all(|f| f.planted() && f.at.length() < 0.04), "{:?}", body.feet);

        // Shoved a short pace sideways, they catch themselves with a step
        // and are standing on both feet again a moment later.
        body.carried(yaw, Vec3::X * 0.25, 0.9);
        assert!(body.feet.iter().all(|f| f.at.length() > 0.2));
        for _ in 0..150 {
            body.carried(yaw, Vec3::X * 0.25, 0.9);
            body.step(Some(Target::default()), 0.01);
        }
        assert!(body.feet.iter().all(|f| f.planted() && f.at.length() < 0.04));
        // The quarter turn left the tail behind; it has swung back by now,
        // and never trailed further than it can bend.
        let mut turner = Body::default();
        let (mut most, mut yaw) = (0_f32, 0_f32);
        for tick in 0..300 {
            yaw = (yaw + 0.03).min(std::f32::consts::FRAC_PI_2);
            turner.carried(yaw, Vec3::ZERO, 0.9);
            turner.step(None, 0.01);
            most = most.max(-turner.whip());
            assert!(turner.whip().abs() <= WHIP + 0.05, "tick {tick}");
        }
        assert!(most > 0.25 && turner.whip().abs() < 0.02, "{most} {}", turner.whip());
        // Picked up and put down somewhere else, they simply stand there.
        body.carried(yaw, Vec3::X * 30., 0.9);
        assert!(body.feet.iter().all(|f| f.at == Vec2::ZERO));
    }

    fn nothing_overreaches() {
        // Nothing asks for a stride longer than a walking step or hips beyond the feet.
        for tone in Tone::ALL {
            for part in [Part::Speaking, Part::Spoke, Part::Hearing] {
                for tick in 0..200 {
                    let want = target(cue(part, tone, 2.), 2, 1., tick as f32 * 0.1);
                    assert!(want.feet.iter().all(|f| f.abs() <= 0.32), "{tone:?}");
                    assert!(want.sway.abs() <= 0.05 && want.sink <= 0.01, "{tone:?}");
                }
            }
        }
    }
}
