//! Someone who has gone over is a jointed body, and nothing here is a clip.
//!
//! Thirteen weights (hips, shoulders, head, knees, ankles, elbows, hands)
//! held apart by the bones between them, falling under gravity onto the
//! ground and against walls. Knees and elbows only fold the way they do,
//! and a thigh only swings as far as a hip lets it. While they are still
//! going over the arms go out to meet the ground and the legs hold for a
//! moment before they give, so nobody lands as a plank: they crumple, catch
//! themselves, roll and lie however the fall left them.
//!
//! Getting up is worked out from how they lie. Face down, they push up onto
//! hands and knees, bring a foot through and stand; on their back, they sit
//! up, draw the feet in and rock forward over them. The same weights are
//! led through it, so the ground still holds them and a second knock
//! while they are half up drops them again from wherever they had got to.
//!
//! `posed` reads the weights back as the turns of the figure's own joints.
use bevy::prelude::*;

pub const N: usize = 13;
const HIP: [usize; 2] = [0, 1];
const SHO: [usize; 2] = [2, 3];
const HEAD: usize = 4;
const KNEE: [usize; 2] = [5, 6];
const FOOT: [usize; 2] = [7, 8];
const ELBOW: [usize; 2] = [9, 10];
const HAND: [usize; 2] = [11, 12];
const SIDE: [f32; 2] = [-1., 1.];

const G: f32 = 9.81;
/// How quickly something sliding on the ground stops, per second.
const GRIP: f32 = 9.;
/// Slower than this along the ground, a part resting on it does not slide.
const STICK: f32 = 0.3;
/// How closely a body getting up follows what it means to do, per second.
const LEAD: f32 = 16.;
/// How long the legs hold, and the arms after them, before they give.
const LEGS_HOLD: f32 = 0.5;
const ARMS_HOLD: (f32, f32) = (0.55, 1.2);

/// One over each weight's share of the body, and how far its middle is
/// kept off the ground, for a grown adult.
const LIGHT: [f32; N] = [0.09, 0.09, 0.11, 0.11, 0.2, 0.17, 0.17, 0.33, 0.33, 0.4, 0.4, 0.65, 0.65];
const ROUND: [f32; N] = [0.11, 0.11, 0.1, 0.1, 0.1, 0.065, 0.065, 0.07, 0.07, 0.05, 0.05, 0.04, 0.04];

/// The measurements of one body, in metres.
#[derive(Clone, Copy, Debug)]
pub struct Dims {
    /// Against a grown adult.
    pub scale: f32,
    /// Half the width across the hips and across the shoulders.
    pub hip: f32,
    pub shoulder: f32,
    /// Hip joint above the sole, shoulders above the hips, the middle of
    /// the head above the shoulders.
    pub leg: f32,
    pub torso: f32,
    pub neck: f32,
    pub thigh: f32,
    /// Knee to ankle, and the ankle above the sole.
    pub shin: f32,
    pub ankle: f32,
    pub upper: f32,
    pub fore: f32,
}

impl Dims {
    /// Someone `tall` metres high and built like most people.
    pub fn of(tall: f32) -> Self {
        Self::measured(tall / 1.75, 0.094, 0.914, 0.185, 1.352, 1.61, 0.57, 0.5)
    }

    /// A design's own joints at `scale`, with the knee `knee` of the way
    /// down the leg.
    pub(crate) fn design(design: &crate::cast::Design, scale: f32, knee: f32) -> Self {
        use crate::cast::Role;
        let pivot = |role| design.parts.iter().find(|p| p.role == role).map(|p| p.pivot);
        let (Some(hip), Some(neck)) = (pivot(Role::Leg(1.)), pivot(Role::Head)) else {
            return Self::of(design.top * scale);
        };
        let shoulder = design.shoulder();
        let arm = Vec3::from_array(design.hand).length();
        Self::measured(scale, hip[0].abs(), hip[1], shoulder[0].abs(), shoulder[1], neck[1] + 0.14, arm, knee)
    }

    #[allow(clippy::too_many_arguments)]
    fn measured(scale: f32, hip: f32, leg: f32, shoulder: f32, at: f32, head: f32, arm: f32, knee: f32) -> Self {
        let ankle = 0.07;
        Self {
            scale,
            hip: hip.max(0.05) * scale,
            shoulder: shoulder.max(0.08) * scale,
            leg: leg * scale,
            torso: (at - leg).max(0.2) * scale,
            neck: (head - at).max(0.1) * scale,
            thigh: leg * knee * scale,
            shin: (leg * (1. - knee) - ankle) * scale,
            ankle: ankle * scale,
            upper: arm * 0.5 * scale,
            fore: arm * 0.5 * scale,
        }
    }

    fn arm(&self) -> f32 {
        self.upper + self.fore
    }

    fn reach(&self) -> f32 {
        self.thigh + self.shin
    }
}

/// One moment of a body holding itself, in the upright plane through the
/// way it faces: metres forward of a spot on the ground and above it,
/// angles from straight down, forward positive.
#[derive(Clone, Copy, Debug)]
struct Key {
    pelvis: Vec2,
    /// The trunk from upright, forward positive (a quarter turn lies it
    /// face down), and the head from the trunk.
    pitch: f32,
    nod: f32,
    /// Each ankle, left first.
    foot: [Vec2; 2],
    /// Each upper arm, and how far its elbow folds.
    arm: [(f32, f32); 2],
}

impl Key {
    fn stand(d: &Dims, x: f32) -> Self {
        Self {
            pelvis: Vec2::new(x, d.leg),
            pitch: 0.,
            nod: 0.,
            foot: [Vec2::new(x, d.ankle); 2],
            arm: [(0.03, 0.18); 2],
        }
    }

    fn mix(self, to: Self, t: f32) -> Self {
        let f = |a: f32, b: f32| a + (b - a) * t;
        Self {
            pelvis: self.pelvis.lerp(to.pelvis, t),
            pitch: f(self.pitch, to.pitch),
            nod: f(self.nod, to.nod),
            foot: [0, 1].map(|i| self.foot[i].lerp(to.foot[i], t)),
            arm: [0, 1].map(|i| (f(self.arm[i].0, to.arm[i].0), f(self.arm[i].1, to.arm[i].1))),
        }
    }

    /// Where every weight is, standing this way on `origin` facing `fwd`.
    fn weights(&self, d: &Dims, origin: Vec3, fwd: Vec2) -> [Vec3; N] {
        let f = Vec3::new(fwd.x, 0., fwd.y);
        let x = Vec3::Y.cross(f);
        let at = |v: Vec2| origin + f * v.x + Vec3::Y * v.y;
        let down = |angle: f32| f * angle.sin() - Vec3::Y * angle.cos();
        let up = f * self.pitch.sin() + Vec3::Y * self.pitch.cos();
        let pelvis = at(self.pelvis);
        let chest = pelvis + up * d.torso;
        let mut p = [Vec3::ZERO; N];
        let tilt = self.pitch + self.nod;
        p[HEAD] = chest + (f * tilt.sin() + Vec3::Y * tilt.cos()) * d.neck;
        for i in 0..2 {
            let side = x * SIDE[i];
            p[HIP[i]] = pelvis + side * d.hip;
            p[SHO[i]] = chest + side * d.shoulder;
            // The leg from hip to ankle, knee to the front.
            let foot = at(self.foot[i]) + side * d.hip;
            let reach = foot - p[HIP[i]];
            let far = reach.length().clamp((d.thigh - d.shin).abs() + 0.01, d.reach() * 0.9995);
            let along = reach.normalize_or(-Vec3::Y);
            let a = (d.thigh * d.thigh - d.shin * d.shin + far * far) / (2. * far);
            let out = (d.thigh * d.thigh - a * a).max(0.).sqrt();
            p[KNEE[i]] = p[HIP[i]] + along * a + along.cross(x).normalize_or(f) * out;
            p[FOOT[i]] = p[HIP[i]] + along * far;
            let (arm, fold) = self.arm[i];
            p[ELBOW[i]] = p[SHO[i]] + down(arm) * d.upper;
            p[HAND[i]] = p[ELBOW[i]] + down(arm + fold) * d.fore;
        }
        p
    }
}

/// How someone gets up from the way they lie.
#[derive(Clone, Debug)]
struct Rise {
    from: [Vec3; N],
    origin: Vec3,
    fwd: Vec2,
    /// When each moment is reached, of the whole getting up.
    keys: Vec<(f32, Key)>,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// Face down: hands and knees, a foot through, half kneeling, up.
fn from_front(d: &Dims, room: f32) -> Vec<(f32, Key)> {
    let (th, sh, an) = (d.thigh, d.shin, d.ankle);
    let x = 0.9 * th * room;
    let back = Vec2::new(-sh, an);
    vec![
        (0.3, Key {
            pelvis: Vec2::new(0., th + 0.04),
            pitch: 1.4,
            nod: -0.55,
            foot: [back; 2],
            arm: [(0.05, 0.3); 2],
        }),
        (0.47, Key {
            pelvis: Vec2::new(0.02, th + 0.05),
            pitch: 1.05,
            nod: -0.5,
            foot: [back, Vec2::new(0.3 * x, an + 0.07)],
            arm: [(0.3, 0.3), (0.35, 0.3)],
        }),
        (0.62, Key {
            pelvis: Vec2::new(0.06 * room, th + 0.03),
            pitch: 0.38,
            nod: -0.15,
            foot: [back + Vec2::X * 0.04, Vec2::new(x, an)],
            arm: [(0.15, 0.25), (0.75, 0.55)],
        }),
        (0.83, Key {
            pelvis: Vec2::new(0.72 * x, 0.8 * d.leg),
            pitch: 0.5,
            nod: -0.25,
            foot: [Vec2::new(x - 0.42 * room, an + 0.03), Vec2::new(x, an)],
            arm: [(0.3, 0.35), (0.55, 0.45)],
        }),
        (1., Key::stand(d, x)),
    ]
}

/// On their back: sit up, feet drawn in, forward over them, up.
fn from_back(d: &Dims, room: f32) -> Vec<(f32, Key)> {
    let an = d.ankle;
    let x = 0.5 * d.leg * room;
    let low = 0.11 * d.scale;
    vec![
        (0.28, Key {
            pelvis: Vec2::new(0., low),
            pitch: -0.4,
            nod: 0.35,
            foot: [Vec2::new(x + 0.22, an); 2],
            arm: [(-0.75, 0.1); 2],
        }),
        (0.48, Key {
            pelvis: Vec2::new(0.04 * room, low + 0.01),
            pitch: 0.5,
            nod: -0.1,
            foot: [Vec2::new(x, an); 2],
            arm: [(0.55, 0.4), (0.4, 0.5)],
        }),
        (0.7, Key {
            pelvis: Vec2::new(x - 0.07, 0.44 * d.leg),
            pitch: 0.8,
            nod: -0.45,
            foot: [Vec2::new(x, an); 2],
            arm: [(1.0, 0.25), (0.9, 0.3)],
        }),
        (1., Key::stand(d, x)),
    ]
}

/// The turns of a figure's joints for one moment of a jointed body.
#[derive(Clone, Copy, Debug)]
pub struct Posed {
    /// The middle of the hips, and how the trunk is turned.
    pub pelvis: Vec3,
    pub trunk: Quat,
    /// The neck, in the trunk's frame.
    pub head: Quat,
    /// Each thigh and upper arm in the trunk's frame, left first, and how
    /// far the knee folds back and the elbow forward (negative).
    pub thigh: [Quat; 2],
    pub knee: [f32; 2],
    pub arm: [Quat; 2],
    pub elbow: [f32; 2],
}

#[derive(Clone, Debug)]
pub struct Rag {
    pub dims: Dims,
    /// Where they stood when they went over. Every weight is kept from
    /// here, so the sums stay fine far out across the island, where a
    /// place on the map is only good to a couple of millimetres.
    home: Vec3,
    pub p: [Vec3; N],
    v: [Vec3; N],
    /// Bones and the room joints leave: two weights, and the least and the
    /// most they can be apart.
    bones: Vec<(usize, usize, f32, f32)>,
    /// Seconds since they went over, and the way they went.
    age: f32,
    dir: Vec3,
    rise: Option<Rise>,
    /// How long they have lain still, and where they were when that began;
    /// still long enough, nothing is worked out until something moves them.
    still: f32,
    lain: [Vec3; N],
    /// The ground under each weight, as last looked up.
    floor: [f32; N],
}

impl Rag {
    /// Someone on their feet at `feet` facing `fwd`, already `angle` over
    /// towards `dir` and going at `rate` radians a second.
    pub fn toppling(dims: Dims, home: Vec3, fwd: Vec2, dir: Vec2, angle: f32, rate: f32) -> Self {
        let feet = Vec3::ZERO;
        let rest = Key::stand(&dims, 0.).weights(&dims, feet, fwd);
        // They go over with their arms already up from fighting for balance.
        let reeling = Key { arm: [(1.15, 0.35), (1.3, 0.3)], ..Key::stand(&dims, 0.) }.weights(&dims, feet, fwd);
        let dir = Vec3::new(dir.x, 0., dir.y);
        let axis = Vec3::Y.cross(dir).normalize_or(Vec3::X);
        let lean = Quat::from_axis_angle(axis, angle);
        let p = reeling.map(|r| feet + lean * (r - feet));
        let v = p.map(|p| (axis * rate).cross(p - feet));
        let apart = |a: usize, b: usize| rest[a].distance(rest[b]);
        let mut bones = Vec::new();
        let mut bone = |a: usize, b: usize, least: f32, most: f32| bones.push((a, b, least, most));
        // The trunk is one piece, and the head sits on it with a little nod.
        for (a, b) in [(0, 1), (2, 3), (0, 2), (1, 3), (0, 3), (1, 2), (HEAD, 2), (HEAD, 3)] {
            bone(a, b, apart(a, b), apart(a, b));
        }
        let s = dims.scale;
        for i in 0..2 {
            let o = 1 - i;
            bone(HEAD, HIP[i], apart(HEAD, HIP[i]) * 0.92, apart(HEAD, HIP[i]) * 1.03);
            bone(HIP[i], KNEE[i], dims.thigh, dims.thigh);
            bone(KNEE[i], FOOT[i], dims.shin, dims.shin);
            bone(SHO[i], ELBOW[i], dims.upper, dims.upper);
            bone(ELBOW[i], HAND[i], dims.fore, dims.fore);
            // A knee and an elbow fold only so far, and nothing passes
            // through the trunk or the other limb.
            bone(HIP[i], FOOT[i], 0.34 * dims.reach(), f32::MAX);
            bone(SHO[i], HAND[i], 0.3 * dims.arm(), f32::MAX);
            bone(KNEE[i], HIP[o], 1.8 * dims.hip, f32::MAX);
            bone(KNEE[i], SHO[i], 0.5 * dims.torso, f32::MAX);
            bone(KNEE[i], HEAD, 0.24 * s, f32::MAX);
            bone(FOOT[i], HIP[o], 0.2 * s, f32::MAX);
            bone(ELBOW[i], SHO[o], 1.7 * dims.shoulder, f32::MAX);
            bone(ELBOW[i], HIP[i], 0.13 * s, f32::MAX);
            bone(HAND[i], SHO[o], 0.14 * s, f32::MAX);
            bone(HAND[i], HEAD, 0.15 * s, f32::MAX);
            bone(HAND[i], HIP[i], 0.12 * s, f32::MAX);
            bone(HAND[i], HIP[o], 0.12 * s, f32::MAX);
        }
        bone(KNEE[0], KNEE[1], 0.14 * s, f32::MAX);
        bone(FOOT[0], FOOT[1], 0.13 * s, f32::MAX);
        bone(HAND[0], HAND[1], 0.08 * s, f32::MAX);
        Self { dims, home, p, v, bones, age: 0., dir, rise: None, still: 0., lain: p, floor: [0.; N] }
    }

    /// Something knocks into them where they lie.
    pub fn kick(&mut self, dv: Vec3) {
        for v in &mut self.v {
            *v += dv;
        }
        self.still = 0.;
    }

    /// Seconds since they went over.
    pub fn age(&self) -> f32 {
        self.age
    }

    pub fn asleep(&self) -> bool {
        self.still > 0.5 && self.rise.is_none()
    }

    fn mid(&self, pair: [usize; 2]) -> Vec3 {
        (self.p[pair[0]] + self.p[pair[1]]) * 0.5
    }

    /// The trunk's own right, up and front.
    fn frame(&self) -> (Vec3, Vec3, Vec3) {
        let up = (self.mid(SHO) - self.mid(HIP)).normalize_or(Vec3::Y);
        let across = self.p[HIP[1]] - self.p[HIP[0]] + self.p[SHO[1]] - self.p[SHO[0]];
        let right = (across - up * across.dot(up)).normalize_or(Vec3::X);
        (right, up, right.cross(up))
    }

    /// Whether they lie more on their front than their back, and which way
    /// they will face once up: where the head lies from the front, where
    /// the feet lie from the back.
    fn lie(&self) -> (bool, Vec2) {
        let (_, up, front) = self.frame();
        let flat = |v: Vec3| Vec2::new(v.x, v.z).normalize_or_zero();
        if up.y > 0.75 {
            // Slumped sitting, against a wall say: up the way they face.
            return (false, flat(front));
        }
        let prone = front.y < 0.;
        let along = flat(up);
        (prone, if prone { along } else { -along })
    }

    /// Which way the figure faces, as a turn about upright.
    pub fn heading(&self) -> f32 {
        let fwd = self.rise.as_ref().map_or_else(|| self.lie().1, |r| r.fwd);
        fwd.x.atan2(fwd.y)
    }

    /// Where the feet will be once they are up.
    pub fn stand(&self) -> Vec3 {
        match &self.rise {
            Some(r) => {
                let x = r.keys.last().map_or(0., |k| k.1.pelvis.x);
                self.home + r.origin + Vec3::new(r.fwd.x, 0., r.fwd.y) * x
            }
            None => self.at(),
        }
    }

    /// Where they are, for whoever wants to find them: under the hips.
    pub fn at(&self) -> Vec3 {
        self.home + self.under()
    }

    /// The same, from where they stood.
    fn under(&self) -> Vec3 {
        self.mid(HIP).with_y(self.floor[HIP[0]].min(self.floor[HIP[1]]))
    }

    /// Feet, middle and head along the ground, for whatever drives over.
    pub fn lying(&self) -> [Vec3; 3] {
        let y = self.floor[HIP[0]];
        [self.mid(FOOT), self.mid(HIP), self.p[HEAD]].map(|p| self.home + p.with_y(y))
    }

    fn plan(&mut self, clear: &dyn Fn(Vec2) -> bool) {
        let (prone, fwd) = self.lie();
        let fwd = if fwd == Vec2::ZERO { Vec2::Y } else { fwd };
        let origin = self.under();
        let keys = |room: f32| if prone { from_front(&self.dims, room) } else { from_back(&self.dims, room) };
        // Up where there is room to stand; against a wall, where they are.
        let mut chosen = keys(1.);
        let spot = (self.home + origin).xz() + fwd * chosen.last().unwrap().1.pelvis.x;
        if !clear(spot) {
            chosen = keys(0.15);
        }
        self.rise = Some(Rise { from: self.p, origin, fwd, keys: chosen });
    }

    /// Where every weight means to be, `t` of the way through getting up.
    fn meant(&self, rise: &Rise, t: f32) -> [Vec3; N] {
        let d = &self.dims;
        let ground = |key: Key| key.weights(d, rise.origin, rise.fwd);
        let (first, start) = (rise.keys[0].0, ground(rise.keys[0].1));
        if t <= first {
            // From however they lie to the first thing they do about it.
            let u = smooth(t / first);
            return std::array::from_fn(|i| rise.from[i].lerp(start[i], u));
        }
        let next = rise.keys.iter().position(|k| k.0 >= t).unwrap_or(rise.keys.len() - 1).max(1);
        let (a, b) = (rise.keys[next - 1], rise.keys[next]);
        let u = ((t - a.0) / (b.0 - a.0)).clamp(0., 1.);
        // Each move starts and settles, without stopping dead between.
        ground(a.1.mix(b.1, u * 0.45 + smooth(u) * 0.55))
    }

    /// Bones, joints and the ground, once over.
    fn hold(&mut self, struts: [f32; 2]) -> [bool; N] {
        let d = self.dims;
        for &(a, b, least, most) in &self.bones {
            pull(&mut self.p, a, b, least, most);
        }
        for i in 0..2 {
            pull(&mut self.p, HIP[i], FOOT[i], struts[0], f32::MAX);
            pull(&mut self.p, SHO[i], HAND[i], struts[1], f32::MAX);
        }
        let (right, up, front) = self.frame();
        for i in 0..2 {
            // A thigh swings forward freely, back and out only a little.
            let thigh = (self.p[KNEE[i]] - self.p[HIP[i]]).normalize_or(-up);
            let mut fix = Vec3::ZERO;
            fix += front * (-0.4 - thigh.dot(front)).max(0.);
            fix -= up * (thigh.dot(up) - 0.55).max(0.);
            let out = thigh.dot(right) * SIDE[i];
            fix -= right * SIDE[i] * ((out - 0.65).max(0.) + (out + 0.2).min(0.));
            bend(&mut self.p, SHO[i], HIP[i], KNEE[i], fix * d.thigh);
            // The knee folds the shin back, never forward.
            let ahead = thigh.cross(right).normalize_or_zero();
            let shin = (self.p[FOOT[i]] - self.p[KNEE[i]]).normalize_or(thigh);
            bend(&mut self.p, HIP[i], KNEE[i], FOOT[i], -ahead * shin.dot(ahead).max(0.) * d.shin);
            // The elbow folds the forearm forward, never back.
            let upper = (self.p[ELBOW[i]] - self.p[SHO[i]]).normalize_or(-up);
            let ahead = upper.cross(right);
            if ahead.length() > 0.35 {
                let ahead = ahead.normalize();
                let fore = (self.p[HAND[i]] - self.p[ELBOW[i]]).normalize_or(upper);
                bend(&mut self.p, SHO[i], ELBOW[i], HAND[i], ahead * (-fore.dot(ahead)).max(0.) * d.fore);
            }
        }
        let mut touching = [false; N];
        for i in 0..N {
            let least = self.floor[i] + ROUND[i] * d.scale;
            if self.p[i].y < least {
                self.p[i].y = least;
                touching[i] = true;
            }
        }
        touching
    }

    /// How much go there is in the body's movement.
    fn moving(&self) -> f32 {
        (0..N).map(|i| 0.5 * self.v[i].length_squared() / LIGHT[i]).sum()
    }

    /// The arms go out to where the ground is coming from.
    fn reach(&mut self, h: f32) {
        let fade = 1. - smooth((self.age - 0.6) / 0.6);
        if fade <= 0. {
            return;
        }
        let chest = (self.v[SHO[0]] + self.v[SHO[1]]) * 0.5;
        let going = chest.with_y(0.).normalize_or(self.dir);
        let (right, ..) = self.frame();
        for i in 0..2 {
            let want = (going * 0.75 - Vec3::Y * 0.7 + right * SIDE[i] * 0.2).normalize();
            let target = self.p[SHO[i]] + want * self.dims.arm() * 0.93;
            let pull = (target - self.p[HAND[i]]) * 260. - (self.v[HAND[i]] - chest) * 24.;
            self.v[HAND[i]] += pull * fade * h;
            self.v[ELBOW[i]] += pull * fade * h * 0.4;
        }
        // Going over backwards they sit into it: the knees come up in
        // front and the hips go down first, rather than the back of the head.
        let (_, _, front) = self.frame();
        let back = (-going.dot(front.with_y(0.).normalize_or_zero())).max(0.);
        for i in 0..2 {
            self.v[KNEE[i]] += (front * 9. + Vec3::Y * 2.) * back * fade * h;
            self.v[HIP[i]] -= front * 5. * back * fade * h;
        }
        self.v[HEAD] += front * 9. * back * fade * h;
    }

    fn tick(&mut self, h: f32, rising: Option<f32>) {
        self.age += h;
        let before = self.p;
        let mut struts = [0.; 2];
        if let Some(rise) = rising.and(self.rise.as_ref()) {
            let t = rising.unwrap();
            let meant = self.meant(rise, t);
            // Closer and closer as they come upright, to end on their feet.
            let lead = LEAD * (1. + 3. * smooth((t - 0.8) / 0.2));
            for i in 0..N {
                self.v[i] = ((meant[i] - self.p[i]) * lead).clamp_length_max(4.);
            }
        } else {
            // Once they are down, what is left in them runs out quickly.
            let drag = 0.4 + 3. * smooth((self.age - 1.2) / 1.5);
            for v in &mut self.v {
                v.y -= G * h;
                *v *= 1. - drag * h;
            }
            self.reach(h);
            // Legs and arms hold what lands on them, then give.
            let legs = 1. - smooth(self.age / LEGS_HOLD);
            let arms = 1. - smooth((self.age - ARMS_HOLD.0) / (ARMS_HOLD.1 - ARMS_HOLD.0));
            struts = [
                self.dims.reach() * (0.34 + 0.63 * legs),
                self.dims.arm() * (0.3 + 0.5 * arms),
            ];
        }
        let had = self.moving();
        for i in 0..N {
            self.p[i] += self.v[i] * h;
        }
        let mut touching = [false; N];
        for _ in 0..5 {
            let now = self.hold(struts);
            for i in 0..N {
                touching[i] |= now[i];
            }
        }
        let grip = (-GRIP * h).exp();
        for i in 0..N {
            self.v[i] = (self.p[i] - before[i]) / h;
            if touching[i] && rising.is_none() {
                self.v[i].y = self.v[i].y.max(0.);
                if self.v[i].xz().length() < STICK {
                    // Barely moving on the ground, it stays where it is:
                    // nobody creeps along on the fidgeting of their joints.
                    self.p[i] = before[i].with_y(self.p[i].y);
                    self.v[i] = Vec3::Y * self.v[i].y;
                } else {
                    self.v[i].x *= grip;
                    self.v[i].z *= grip;
                }
            }
        }
        if rising.is_none() {
            // Bones, joints and the ground only ever take speed away. Where
            // the sums above would add some, the body keeps what it had.
            let (moving, most) = (self.moving(), had);
            if moving > most {
                let slow = (most / moving).sqrt();
                for v in &mut self.v {
                    *v *= slow;
                }
            }
        }
    }

    /// One frame. `rising` is how far through getting up they are, if they
    /// are; `floor` is the ground under a point and `clear` whether a body
    /// can be there at all.
    pub fn step(&mut self, dt: f32, rising: Option<f32>, floor: &dyn Fn(Vec3) -> f32, clear: &dyn Fn(Vec2) -> bool) {
        match rising {
            Some(_) if self.rise.is_none() => self.plan(clear),
            None => self.rise = None,
            _ => {}
        }
        // No time passing (a held frame) moves nothing, and has no speed to
        // work out.
        if self.asleep() || dt <= 0. {
            return;
        }
        let start = self.p;
        let home = self.home;
        self.floor = self.p.map(|p| floor(home + p) - home.y);
        let n = (dt * 240.).ceil().max(1.) as usize;
        for _ in 0..n {
            self.tick(dt / n as f32, rising);
        }
        // A wall stops whatever part of them meets it.
        for i in 0..N {
            if !clear((home + self.p[i]).xz()) && clear((home + start[i]).xz()) {
                self.p[i] = start[i].with_y(self.p[i].y);
                self.v[i] = Vec3::Y * self.v[i].y;
            }
        }
        // Still means not having got anywhere, however the joints fidget.
        let moved = (0..N).map(|i| self.p[i].distance(self.lain[i])).fold(0., f32::max);
        if moved > 0.025 || self.age < 0.4 {
            self.lain = self.p;
            self.still = 0.;
        } else {
            self.still += dt;
        }
        if self.asleep() {
            self.v = [Vec3::ZERO; N];
        }
    }

    /// The figure's joints for where the weights are.
    pub fn posed(&self) -> Posed {
        let (right, up, front) = self.frame();
        let trunk = Quat::from_mat3(&Mat3::from_cols(right, up, front));
        let local = trunk.inverse();
        let dir = |from: usize, to: usize| (local * (self.p[to] - self.p[from])).normalize_or(-Vec3::Y);
        // A joint that folds about its own side-to-side axis: the bone
        // above it, the bone below, and which way it folds.
        let hinge = |upper: Vec3, lower: Vec3, back: f32| {
            let fold = upper.cross(lower) * back;
            let rest = (Vec3::X - upper * upper.x).normalize_or(Vec3::Z);
            let axis = (rest * 0.06 + fold).normalize_or(rest);
            let axis = (axis - upper * axis.dot(upper)).normalize_or(rest);
            let turn = Quat::from_mat3(&Mat3::from_cols(axis, -upper, axis.cross(-upper)));
            (turn, fold.dot(axis).atan2(upper.dot(lower)) * back)
        };
        let leg = [0, 1].map(|i| hinge(dir(HIP[i], KNEE[i]), dir(KNEE[i], FOOT[i]), 1.));
        let arm = [0, 1].map(|i| hinge(dir(SHO[i], ELBOW[i]), dir(ELBOW[i], HAND[i]), -1.));
        let neck = (local * (self.p[HEAD] - self.mid(SHO))).normalize_or(Vec3::Y);
        Posed {
            pelvis: self.home + self.mid(HIP),
            trunk,
            head: Quat::from_rotation_arc(Vec3::Y, neck),
            thigh: leg.map(|l| l.0),
            knee: leg.map(|l| l.1),
            arm: arm.map(|a| a.0),
            elbow: arm.map(|a| a.1),
        }
    }
}

/// Turns the far bone of a joint by moving its end `by`, the joint the
/// other way and the near end with the far one, so that the three together
/// are not pushed anywhere.
fn bend(p: &mut [Vec3; N], near: usize, joint: usize, far: usize, by: Vec3) {
    if by == Vec3::ZERO {
        return;
    }
    let (wa, wb, wc) = (LIGHT[near], LIGHT[joint], LIGHT[far]);
    let x = by * (0.5 / (wc + 2. * wb));
    p[near] += x * wa;
    p[far] += x * wc;
    p[joint] -= x * (2. * wb);
}

/// Keeps two weights between `least` and `most` apart, the lighter one
/// giving more.
fn pull(p: &mut [Vec3; N], a: usize, b: usize, least: f32, most: f32) {
    let gap = p[b] - p[a];
    let far = gap.length();
    if far < 1e-6 || (least..=most).contains(&far) {
        return;
    }
    let fix = gap * ((far - far.clamp(least, most)) / far);
    let (wa, wb) = (LIGHT[a], LIGHT[b]);
    p[a] += fix * (wa / (wa + wb));
    p[b] -= fix * (wb / (wa + wb));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(_: Vec3) -> f32 {
        0.
    }

    fn open(_: Vec2) -> bool {
        true
    }

    fn fallen(dir: Vec2) -> Rag {
        let mut rag = Rag::toppling(Dims::of(1.75), Vec3::ZERO, Vec2::Y, dir, 0.55, 1.6);
        for _ in 0..(4. * 60.) as usize {
            rag.step(1. / 60., None, &flat, &open);
        }
        rag
    }

    fn bones_hold(rag: &Rag, slack: f32) {
        for &(a, b, least, most) in &rag.bones {
            let far = rag.p[a].distance(rag.p[b]);
            assert!(far > least * (1. - slack) - 0.01 && far < most * (1. + slack) + 0.01, "{a} {b} {far} {least} {most}");
        }
    }

    #[test]
    fn someone_pushed_over_crumples_and_lies_on_the_ground() {
        for (dir, face_down) in [(Vec2::Y, true), (Vec2::NEG_Y, false), (Vec2::X, false)] {
            let mut rag = Rag::toppling(Dims::of(1.75), Vec3::ZERO, Vec2::Y, dir, 0.55, 1.6);
            let mut caught = false;
            let mut knees = f32::MAX;
            let mut rest = None;
            for frame in 0..600 {
                if rag.asleep() && rest.is_none() {
                    rest = Some(frame as f32 / 60.);

                }
                rag.step(1. / 60., None, &flat, &open);
                bones_hold(&rag, 0.06);
                assert!(rag.p.iter().all(|p| p.y > 0.02), "nothing goes through the ground");
                // Going over forwards, a hand is down before the head is.
                if frame < 90 && rag.p[HAND[0]].y.min(rag.p[HAND[1]].y) < 0.08 && rag.p[HEAD].y > 0.3 {
                    caught = true;
                }
                if frame < 60 {
                    knees = knees.min((rag.p[HIP[0]] - rag.p[FOOT[0]]).length() / rag.dims.reach());
                }
            }
            assert!(rest.is_some_and(|after| after < 4.5), "{dir}: they come to rest: {rest:?}");
            // Flat out, or with a knee up and that foot across the other leg.
            assert!(rag.p.iter().all(|p| p.y < 0.55) && rag.p[HEAD].y < 0.2, "{dir}: all of them is down: {:?}", rag.p);
            // They went the way they were pushed, and not as a plank.
            assert!(rag.at().xz().dot(dir) > 0.25, "{dir}: {:?}", rag.at());
            assert!(knees < 0.93, "{dir}: the legs gave: {knees}");
            if face_down {
                assert!(caught, "the hands met the ground first");
                assert!(rag.lie().0);
            }
        }
    }

    #[test]
    fn they_get_up_from_their_front_and_from_their_back() {
        for dir in [Vec2::Y, Vec2::NEG_Y, Vec2::X, Vec2::new(-0.7, 0.7)] {
            let mut rag = fallen(dir);
            let lay = rag.at();
            let mut head = 0_f32;
            for frame in 0..=240 {
                let t = frame as f32 / 240.;
                rag.step(1. / 60., Some(t), &flat, &open);
                bones_hold(&rag, 0.1);
                assert!(rag.p.iter().all(|p| p.y > 0.02));
                // The head only ever comes up, give or take a nod.
                assert!(rag.p[HEAD].y > head - 0.2, "{dir} {t}: {} after {head}", rag.p[HEAD].y);
                head = head.max(rag.p[HEAD].y);
            }
            let d = rag.dims;
            let spot = rag.stand();
            assert!(spot.distance(lay) < 0.7, "{dir}: up near where they lay");
            let stood = Key::stand(&d, 0.).weights(&d, spot, rag.rise.as_ref().unwrap().fwd);
            for i in 0..N {
                assert!(rag.p[i].distance(stood[i]) < 0.04, "{dir} {i}: {} {}", rag.p[i], stood[i]);
            }
            // And the figure that stands there is simply upright.
            let posed = rag.posed();
            assert!(posed.trunk.angle_between(Quat::from_rotation_y(rag.heading())) < 0.05);
            assert!(posed.knee.iter().all(|k| k.abs() < 0.2), "{:?}", posed.knee);
        }
    }

    #[test]
    fn a_knock_while_getting_up_drops_them_again() {
        let mut rag = fallen(Vec2::Y);
        for frame in 0..130 {
            rag.step(1. / 60., Some(frame as f32 / 240.), &flat, &open);
        }
        let half_up = rag.p[HEAD].y;
        assert!(half_up > 0.6, "{half_up}");
        rag.kick(Vec3::X * 2.);
        for _ in 0..180 {
            rag.step(1. / 60., None, &flat, &open);
        }
        assert!(rag.p[HEAD].y < 0.4 && rag.asleep());
    }

    #[test]
    fn a_wall_stops_a_falling_body() {
        let wall = |p: Vec2| p.y < 1.2;
        let mut rag = Rag::toppling(Dims::of(1.75), Vec3::ZERO, Vec2::Y, Vec2::Y, 0.55, 1.6);
        for _ in 0..240 {
            rag.step(1. / 60., None, &flat, &wall);
            assert!(rag.p.iter().all(|p| p.z < 1.2 + 1e-3));
        }
    }

    /// The joints `posed` gives put the figure's knees, feet, elbows and
    /// hands back where the weights are.
    #[test]
    fn the_figure_is_posed_where_the_weights_are() {
        for dir in [Vec2::Y, Vec2::NEG_Y, Vec2::X] {
            let mut rag = Rag::toppling(Dims::of(1.75), Vec3::ZERO, Vec2::Y, dir, 0.55, 1.6);
            for frame in 0..200 {
                rag.step(1. / 60., None, &flat, &open);
                if frame % 20 != 0 {
                    continue;
                }
                let d = rag.dims;
                let posed = rag.posed();
                for i in 0..2 {
                    let side = Vec3::X * SIDE[i];
                    let hip = posed.pelvis + posed.trunk * (side * d.hip);
                    let thigh = posed.trunk * posed.thigh[i];
                    let knee = hip + thigh * (Vec3::NEG_Y * d.thigh);
                    let foot = knee + thigh * Quat::from_rotation_x(posed.knee[i]) * (Vec3::NEG_Y * d.shin);
                    assert!(knee.distance(rag.p[KNEE[i]]) < 0.03, "{dir} knee {i} at {frame}");
                    assert!(foot.distance(rag.p[FOOT[i]]) < 0.06, "{dir} foot {i} at {frame}");
                    let shoulder = posed.pelvis + posed.trunk * (Vec3::Y * d.torso + side * d.shoulder);
                    let upper = posed.trunk * posed.arm[i];
                    let elbow = shoulder + upper * (Vec3::NEG_Y * d.upper);
                    let hand = elbow + upper * Quat::from_rotation_x(posed.elbow[i]) * (Vec3::NEG_Y * d.fore);
                    assert!(elbow.distance(rag.p[ELBOW[i]]) < 0.03, "{dir} elbow {i} at {frame}");
                    assert!(hand.distance(rag.p[HAND[i]]) < 0.06, "{dir} hand {i} at {frame}");
                }
            }
        }
    }

    /// A place far out on the island is only known to a couple of
    /// millimetres; the fall there is the fall anywhere.
    #[test]
    fn a_fall_is_the_same_far_across_the_island() {
        let far = Vec3::new(21_300., 42., 19_750.);
        let mut near = Rag::toppling(Dims::of(1.75), Vec3::ZERO, Vec2::Y, Vec2::X, 0.55, 1.6);
        let mut away = Rag::toppling(Dims::of(1.75), far, Vec2::Y, Vec2::X, 0.55, 1.6);
        for frame in 0..420 {
            let rising = (frame > 240).then(|| (frame - 240) as f32 / 180.);
            near.step(1. / 60., rising, &flat, &open);
            away.step(1. / 60., rising, &|_| 42., &open);
        }
        for i in 0..N {
            assert!(near.p[i].distance(away.p[i]) < 1e-3, "{i}");
        }
        assert!(away.at().distance(far + near.at()) < 0.01);
        assert!(away.posed().pelvis.distance(far + near.posed().pelvis) < 0.01);
    }

    /// Prints a fall and a getting up for `tools/rag_film.py` to draw.
    #[test]
    #[ignore]
    fn film() {
        for (name, dir) in [("front", Vec2::Y), ("back", Vec2::NEG_Y), ("side", Vec2::X)] {
            let mut rag = Rag::toppling(Dims::of(1.75), Vec3::ZERO, Vec2::Y, dir, 0.55, 1.6);
            let show = |rag: &Rag, label: String| {
                let row: Vec<String> = rag.p.iter().map(|p| format!("{:.3} {:.3} {:.3}", p.x, p.y, p.z)).collect();
                println!("FILM {name} {label} {}", row.join(" "));
            };
            for frame in 0..210 {
                rag.step(1. / 60., None, &flat, &open);
                if frame % 6 == 0 && frame < 96 || frame == 209 {
                    show(&rag, format!("fall{:.1}", frame as f32 / 60.));
                }
            }
            for frame in 0..=204 {
                rag.step(1. / 60., Some(frame as f32 / 204.), &flat, &open);
                if frame % 12 == 0 {
                    show(&rag, format!("rise{:.2}", frame as f32 / 204.));
                }
            }
        }
    }
}
