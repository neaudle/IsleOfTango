// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The islanders' heads. `people_view` says where a head is and which way
//! it has turned; everything on it is made and moved here: a sculpted skull
//! and muzzle with a jaw that opens, ears that turn, hair, and eyes and a
//! mouth inked onto the fur (`face.wgsl`). `sculpt` makes the shapes and
//! `mood` decides what the face is doing.
//!
//! Lengths are in skulls: 1 is half the width of the head. -z is the nose.

mod marks;
mod mood;
pub mod sculpt;


use crate::people_view::Puppet;
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use mood::{Look, Mood, blink, glance, take};
use sculpt::{LOCK, Leaf, Rgb, Skin, ball, carve, ease, fin, hex, join, leaf, lock, meet, scoop, taper};
use tango_core::people::{Build, Extra, Hair, Kind, Marking};

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("0b6b3f4e-8a52-4a57-9b0e-6d2f1c7a9e31");

/// What the shader draws a pair of eyes or a mouth from; the fields are the
/// ones named in `face.wgsl`, in the same order.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Ink {
    #[uniform(100)]
    lids: Vec4,
    #[uniform(100)]
    gaze: Vec4,
    #[uniform(100)]
    form: Vec4,
    #[uniform(100)]
    iris: Vec4,
    #[uniform(100)]
    white: Vec4,
    #[uniform(100)]
    line: Vec4,
    #[uniform(100)]
    brow: Vec4,
}

impl MaterialExtension for Ink {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub type Inked = ExtendedMaterial<StandardMaterial, Ink>;

/// The moving parts of one head. Sits on the figure it belongs to.
#[derive(Component)]
pub struct Head {
    /// The bone it is all fixed to.
    bone: Entity,
    eyes: [Handle<Inked>; 2],
    mouth: Handle<Inked>,
    jaw: Entity,
    ears: [Entity; 2],
    ear_at: Transform,
    /// What the hair swings by: over the face, on the left and on the right.
    locks: [Entity; 3],
    now: Look,
    /// What it is showing, and for how many seconds it has.
    mood: Mood,
    since: f32,
    /// Seconds more of holding it against whatever knocked them down.
    sore: f32,
    /// What was last sent to the renderer.
    sent: Option<[Vec4; 3]>,
}

pub fn plugin(app: &mut App) {
    app.add_plugins((MaterialPlugin::<Inked>::default(), marks::plugin));
    let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(SHADER.id(), Shader::from_wgsl(include_str!("face.wgsl"), "face.wgsl"));
    app.add_systems(Update, animate.after(crate::people_view::sync).in_set(crate::Stage::Show));
}

/// How far a fright or a temper has their fur on end, 0 to 1.
pub fn bristling(p: &tango_core::people::Resident) -> f32 {
    match mood::mood(p) {
        Mood::Shocked => 1.0,
        Mood::Winded => 0.8,
        Mood::Cross => 0.65,
        Mood::Dazed => 0.35,
        _ => 0.0,
    }
}

/// How long somebody who has been knocked down goes on looking like it once
/// they are up, s.
const SORE: f32 = 4.0;

/// The numbers a head is sculpted from.
struct Cast {
    /// From the brow to the end of the nose, and how thick it is each end.
    long: f32,
    base: f32,
    end: f32,
    eye: Vec3,
    /// Which way the eye looks out of the head.
    out: Vec3,
    size: f32,
    tilt: f32,
    pad: bool,
    kind: Kind,
}

impl Cast {
    fn new(b: &Build, young: bool) -> Cast {
        let (long, base, end, size, tilt) = match b.kind {
            Kind::Dragon => (1.38, 0.55, 0.27, 0.33, 0.24),
            Kind::Canine => (1.12, 0.54, 0.26, 0.33, 0.18),
            Kind::Bear => (0.78, 0.6, 0.38, 0.27, 0.02),
            Kind::Hare => (0.74, 0.55, 0.32, 0.36, 0.1),
            Kind::Fish => (1.2, 0.58, 0.3, 0.32, 0.2),
        };
        Cast {
            // A short muzzle has less to grow into.
            long: if young { f32::max(long * 0.66, 0.64) } else { long },
            base,
            end,
            eye: Vec3::new(if b.kind == Kind::Bear { 0.47 } else { 0.52 }, if young { 0.1 } else { 0.17 }, -0.7),
            out: Vec3::new(if b.kind == Kind::Hare { 0.72 } else { 0.6 }, 0.12, -0.78).normalize(),
            size: size * if young { 1.2 } else { 1.0 },
            tilt,
            pad: !matches!(b.kind, Kind::Dragon | Kind::Fish),
            kind: b.kind,
        }
    }

    fn tip(&self) -> Vec3 {
        Vec3::new(0.0, -0.3, -0.5 - self.long)
    }

    /// The back corner of the mouth.
    fn corner(&self) -> f32 {
        match self.kind {
            Kind::Hare => -0.86,
            Kind::Bear => -0.74,
            _ => -0.62,
        }
    }

    /// Height of the lips, rising a little towards the cheek.
    fn lips(&self, z: f32) -> f32 {
        let t = ((self.corner() - z) / (self.corner() - self.tip().z)).clamp(-0.5, 1.2);
        -0.37 - self.end * 0.36 * t - 0.06 * (t * 4.2).sin()
    }

    /// The closed head, all of it.
    fn whole(&self, p: Vec3) -> f32 {
        let q = Vec3::new(p.x.abs(), p.y, p.z);
        let tip = self.tip();
        let mut d = ball(q, Vec3::new(0.0, 0.15, 0.14), Vec3::new(1.0, 0.92, 1.0));
        d = join(d, ball(q, Vec3::new(0.44, -0.28, -0.2), Vec3::new(0.52, 0.42, 0.58)), 0.36);
        d = join(d, taper(q, Vec3::new(0.0, -0.2, -0.45), tip, self.base, self.end, 0.84), 0.42);
        let chin = Vec3::new(0.0, -0.3 - self.end * 0.78, -0.5 - self.long * 0.86);
        d = join(d, taper(q, Vec3::new(0.0, -0.5, -0.2), chin, 0.36, self.end * 0.66, 0.8), 0.16);
        // A brow over the eye, and the hollow it stands in.
        d = join(d, ball(q, self.eye + Vec3::new(-0.04, 0.36, 0.06), Vec3::new(0.34, 0.13, 0.2)), 0.22);
        d = scoop(d, ball(q, self.eye + self.out * 0.34, Vec3::new(0.36, 0.32, 0.22)), 0.2);
        let nose = self.nose();
        d = join(d, ball(q, nose, self.nose_size()), 0.1);
        if !self.pad {
            d = scoop(d, ball(q, nose + Vec3::new(0.12, 0.05, -0.07), Vec3::new(0.035, 0.05, 0.075)), 0.03);
        }
        d
    }

    fn nose(&self) -> Vec3 {
        self.tip() + Vec3::new(0.0, self.end * 0.6, -self.end * if self.pad { 0.62 } else { 0.3 })
    }

    fn nose_size(&self) -> Vec3 {
        if self.pad { Vec3::new(0.56, 0.36, 0.4) * self.end } else { Vec3::new(0.7, 0.26, 0.6) * self.end }
    }

    /// Below the lips and in front of the corner of the mouth: what the jaw takes.
    fn gape(&self, p: Vec3, give: f32) -> f32 {
        (p.y - self.lips(p.z)).max(p.z - self.corner() - give)
    }
}

/// Half the width of a head, m, before `people_view` draws it large.
fn skull(b: &Build) -> f32 {
    0.08 * b.height
}

fn coat(c: &Cast, b: &Build, p: Vec3, n: Vec3) -> Rgb {
    let (fur, pale, mark) = (hex(b.fur), hex(b.pale), hex(b.face.mark));
    let x = p.x.abs();
    let (tip, muzzle) = (c.tip(), ((-0.5 - p.z) / c.long).clamp(0.0, 1.0));
    // Pale from the lips down, up over the cheeks and away behind the jaw.
    let line = -0.16 - 0.1 * muzzle - 0.5 * ease(0.0, 0.7, p.z) + 0.1 * ease(0.45, 0.8, x) * (1.0 - ease(-0.2, 0.3, p.z));
    // A fish is dark right down to the lips, and pale again at the cheek.
    let line = if c.kind == Kind::Fish { line.lerp(c.lips(p.z) + 0.04, ease(-0.35, -0.75, p.z)) } else { line };
    let mut colour = pale.lerp(fur, ease(line - 0.035, line + 0.035, p.y));
    let above = ease(line, line + 0.06, p.y);
    let top = ease(0.25, 0.55, n.y);
    let amount = match b.face.marking {
        Marking::Plain => 0.0,
        Marking::Mask => {
            let eye = (Vec3::new(x, p.y, p.z) - c.eye - Vec3::new(0.06, -0.02, 0.05)).length() / (c.size * 1.45);
            let bridge = (1.0 - ease(0.2, 0.28, x)) * top * ease(0.06, 0.2, muzzle);
            (1.0 - ease(0.9, 1.08, eye)).max(bridge)
        }
        Marking::Stripes => {
            let band = (p.z * 9.5 + x * 2.4 + 0.6).cos();
            let crown = ease(0.35, 0.55, p.y) * ease(-0.75, -0.6, p.z);
            let cheek = ease(0.62, 0.74, x) * ease(-0.35, -0.2, p.z) * (1.0 - ease(0.1, 0.3, p.y));
            let nose = ease(0.12, 0.2, muzzle) * (1.0 - ease(0.7, 0.85, muzzle)) * top * (1.0 - ease(0.24, 0.32, x));
            ease(0.3, 0.55, band) * crown.max(cheek).max(nose)
        }
        Marking::Blaze => {
            let wide = 0.13 + 0.12 * ease(0.1, 0.8, p.y) + 0.12 * ease(0.55, 1.0, muzzle);
            (1.0 - ease(wide - 0.03, wide + 0.03, x)) * ease(0.0, 0.3, -p.z) * ease(-0.1, 0.15, n.y - 0.6 * n.z)
        }
        Marking::Spots => {
            let mut near = f32::MAX;
            for (sx, sm, r) in [(0.0, 0.18, 0.075), (0.2, 0.3, 0.06), (0.17, 0.02, 0.07), (0.1, 0.52, 0.055), (0.36, 0.12, 0.055), (0.3, -0.35, 0.09), (0.08, -0.5, 0.09), (0.55, -0.55, 0.08)] {
                near = near.min(Vec2::new(x - sx, (-0.5 - p.z) / c.long - sm).length() / r);
            }
            (1.0 - ease(0.8, 1.15, near)) * ease(0.0, 0.2, n.y)
        }
    };
    colour = colour.lerp(mark, amount * above);
    if c.kind == Kind::Fish {
        // Two gills behind the cheek.
        let bow = p.z - 0.18 + 0.5 * (p.y + 0.12).powi(2);
        let slit = 1.0 - ease(0.028, 0.05, bow.abs().min((bow - 0.19).abs()));
        colour = colour.lerp(mark * 0.8, slit * ease(0.55, 0.7, x) * ease(-0.55, -0.45, p.y) * (1.0 - ease(0.2, 0.3, p.y)));
    }
    // A little warmth in the cheeks.
    let cheek = (Vec3::new(x, p.y, p.z) - Vec3::new(0.78, -0.14, -0.5)).length();
    colour = colour.lerp(colour * Vec3::new(1.15, 0.72, 0.68), 0.45 * (1.0 - ease(0.05, 0.32, cheek)));
    if c.pad {
        let nose = ball(Vec3::new(x, p.y, p.z), c.nose(), c.nose_size() * 1.04);
        let leather = if c.kind == Kind::Hare { hex(0x9a5f5c) } else { hex(0x1e1917) };
        colour = leather.lerp(colour, ease(0.0, 0.03, nose));
    } else {
        let nostril = (Vec3::new(x, p.y, p.z) - c.nose() - Vec3::new(0.12, 0.05, -0.07)).length();
        colour = (fur * 0.12).lerp(colour, ease(0.05, 0.085, nostril));
        let lip = 1.0 - ease(0.0, 0.5, (p - tip).length());
        colour = colour.lerp(pale, 0.35 * lip * (1.0 - top));
    }
    colour
}

fn lift(v: Rgb, k: f32) -> Rgb {
    (v * k + Vec3::splat(0.012 * (k - 1.0).max(0.0))).min(Vec3::ONE)
}

const BOX: (Vec3, Vec3) = (Vec3::new(-1.3, -1.02, -2.45), Vec3::new(1.3, 1.24, 1.3));

/// The skull and upper jaw, with teeth; and the lower jaw, with a tongue.
fn flesh(c: &Cast, b: &Build, cell: f32) -> (Skin, Skin) {
    let whole = |p: Vec3| c.whole(p);
    let throat = hex(0x4a1822);
    let mut upper = carve(
        |p| scoop(c.whole(p), c.gape(p, 0.0), 0.03),
        |p, n| if c.whole(p) < -0.03 { throat } else { coat(c, b, p, n) },
        BOX.0,
        BOX.1,
        cell,
    );
    let gum = hex(0x7a2a34);
    let mut lower = carve(
        |p| -join(-(c.whole(p) + 0.012), -c.gape(p, 0.14), 0.03),
        |p, n| if c.whole(p) < -0.045 { gum } else { coat(c, b, p, n) },
        BOX.0,
        Vec3::new(BOX.1.x, 0.0, -0.3),
        cell,
    );
    let ivory = hex(0xf3ecd8);
    let side = |z: f32| meet(&whole, Vec3::new(0.0, c.lips(z) + 0.02, z), Vec3::NEG_X).x;
    let tooth = |z: f32, inset: f32, long: f32, wide: f32, up: f32| {
        let root = Vec3::new(side(z) - inset, c.lips(z) + 0.06 * up, z);
        lock(root, root - Vec3::new(0.0, 0.5 * long * up, 0.0), root - Vec3::new(inset * 0.4, long * up, 0.02), wide, 0.8, Vec3::X, ivory, ivory)
    };
    let front = c.tip().z;
    let run = c.corner() - front;
    for s in [false, true] {
        let turn = |skin: Skin| if s { skin.mirrored() } else { skin };
        if b.face.fang && !s {
            // Just the one, over the lip.
            upper.add(tooth(front + run * 0.3, 0.012, 0.21, 0.045, 1.0));
        }
        for k in 0..4 {
            let f = k as f32 / 4.0;
            upper.add(turn(tooth(front + run * (0.1 + 0.62 * f), 0.075, if k == 0 { 0.17 } else { 0.11 }, 0.036, 1.0)));
        }
        lower.add(turn(tooth(front + run * 0.12, 0.085, 0.14, 0.034, -1.0)));
    }
    let mid = Vec3::new(0.0, 0.0, front + run * 0.62);
    let bed = Vec3::new(0.0, c.lips(mid.z) - 0.01, mid.z);
    let r = Vec3::new(c.end * 0.62, 0.055, run * 0.55);
    lower.add(carve(|p| ball(p, bed, r), |_, _| hex(0xd8707c), bed - r * 1.3, bed + r * 1.3, 0.9 * cell));
    (upper, lower)
}

/// The middle and size of whatever is on their head, how high its edge sits
/// and how much that drops towards the back.
fn hat(b: &Build) -> Option<(Vec3, Vec3, f32, f32)> {
    match b.extra {
        Extra::Cap(_) => Some((Vec3::new(0.0, 0.42, 0.16), Vec3::new(1.16, 0.9, 1.17), 0.66, 0.12)),
        Extra::Beanie(_) => Some((Vec3::new(0.0, 0.42, 0.2), Vec3::new(1.14, 1.02, 1.14), 0.6, 0.35)),
        _ => None,
    }
}

/// Where the hair over the face, on the left and on the right swings from.
const PARTING: [Vec3; 3] = [Vec3::new(0.0, 1.0, -0.1), Vec3::new(0.0, 0.6, 0.5), Vec3::new(0.0, 0.6, 0.5)];

/// How much each point of a lock of hair goes with each of those.
fn swings(b: &Build, tip: Vec3, points: &[Vec3]) -> Vec<[f32; 3]> {
    let fore = 1.0 - ease(-0.62, -0.3, tip.z);
    // What stands up, or lies on the crown, stays there.
    // Short hair hardly stirs, and no two locks of it go quite together.
    let own = 0.86 + 0.14 * (tip.x * 23.0).sin();
    let free = own * if fore > 0.5 { 1.0 - ease(0.6, 1.0, tip.y) } else { (1.0 - ease(0.1, 0.8, tip.y)) * ((0.5 - tip.y) / 2.0).clamp(0.3, 1.0) };
    let each = points.iter().enumerate().map(|(i, p)| {
        let down = (i / LOCK.1) as f32 / LOCK.0 as f32;
        // And a hat holds what is under it.
        let out = hat(b).map_or(1.0, |(_, _, edge, fall)| 1.0 - ease(-0.55, -0.1, p.y - (edge - fall * p.z)));
        let much = free * out * ease(0.1, 1.0, down);
        let right = ease(-0.6, 0.6, p.x);
        [much * fore, much * (1.0 - fore) * (1.0 - right), much * (1.0 - fore) * right]
    });
    each.collect()
}

/// What is on top: hair, tufts, horns and hats, all fixed to the skull. The
/// hair comes first, and with it goes how much of each point of it swings.
fn crown(b: &Build, young: bool, grain: f32) -> (Skin, Vec<[f32; 3]>) {
    let hair = hex(b.hair);
    let (deep, bright) = (hair * 0.62, lift(hair, 1.45));
    let (fur, pale) = (hex(b.fur), hex(b.pale));
    let (mut skin, mut loose) = (Skin::default(), Vec::new());
    let v = Vec3::new;
    let mut strand = |root: Vec3, bend: Vec3, tip: Vec3, wide: f32| {
        // Flat to the head wherever it hangs.
        let face = v(bend.x, 0.3 * bend.y.max(0.0), bend.z).normalize_or(Vec3::NEG_Z);
        // One that stands straight up has no flat side to lie on: show it to the front.
        let upright = (tip - bend).normalize_or_zero().dot(face).max((bend - root).normalize_or_zero().dot(face)) > 0.75;
        let face = if upright { Vec3::NEG_Z } else { face };
        let one = lock(root, bend, tip, wide, 0.5, face, deep.lerp(hair, 0.5), bright);
        loose.extend(swings(b, tip, &one.points));
        skin.add(one);
    };
    match b.face.hair {
        Hair::Bare => {
            for (x, long) in [(-0.14, 0.26), (0.03, 0.36), (0.18, 0.24)] {
                strand(v(x, 1.0, -0.12), v(x * 1.4, 1.1 + long * 0.5, -0.3), v(x * 2.2, 1.02 + long, -0.42), 0.09);
            }
        }
        Hair::Sweep => {
            // Parted low on one side and thrown across the other eye.
            for (k, (tx, ty, w)) in [(0.98, -0.42, 0.2), (0.86, 0.02, 0.22), (0.62, 0.2, 0.21), (0.36, 0.38, 0.18), (0.1, 0.5, 0.14)].into_iter().enumerate() {
                let k = k as f32;
                strand(v(-0.32 + 0.03 * k, 1.03, -0.12 - 0.09 * k), v(tx * 0.72 + 0.08, 1.12 - 0.04 * k, -0.72 - 0.09 * k), v(tx, ty, -0.62 - 0.11 * k), w);
            }
            for (tx, ty, tz, w) in [(-0.8, 0.44, -0.72, 0.15), (-1.02, 0.05, -0.38, 0.18), (-1.12, -0.42, 0.0, 0.17)] {
                strand(v(-0.34, 1.03, -0.12), v(tx * 0.95, 0.98, tz * 0.8), v(tx, ty, tz), w);
            }
            for x in [-0.85, -0.5, -0.15, 0.2, 0.55, 0.88] {
                strand(v(x * 0.8, 0.5, 0.86), v(x * 1.15, -0.05, 1.42), v(x * 1.05 + 0.1, -1.15 + 0.25 * x.abs(), 1.18), 0.26);
            }
        }
        Hair::Shag => {
            for (x, tx, ty, w) in [(-0.5, -0.8, 0.34, 0.16), (-0.3, -0.46, 0.46, 0.17), (-0.08, -0.05, 0.36, 0.17), (0.16, 0.28, 0.5, 0.17), (0.36, 0.62, 0.36, 0.16), (0.52, 0.9, 0.42, 0.14)] {
                strand(v(x, 0.98 - 0.25 * x.abs(), -0.3), v(x * 1.2, 1.12 - 0.2 * x.abs(), -0.78), v(tx, ty, -0.96 + 0.3 * tx * tx), w);
            }
            for (x, y, z, dx, dy, dz) in [(-0.35, 1.0, 0.1, -0.5, 0.35, 0.1), (0.1, 1.05, 0.05, 0.12, 0.42, 0.05), (0.42, 0.95, 0.2, 0.55, 0.25, 0.25), (-0.1, 0.95, 0.5, -0.15, 0.3, 0.5), (-0.7, 0.55, 0.45, -0.6, 0.0, 0.3), (0.7, 0.55, 0.45, 0.62, 0.02, 0.25)] {
                strand(v(x, y, z), v(x + dx * 0.4, y + dy * 0.9, z + dz * 0.4), v(x + dx, y + dy, z + dz), 0.18);
            }
            for x in [-0.72, -0.38, 0.0, 0.36, 0.7] {
                strand(v(x * 0.9, 0.35, 0.95), v(x * 1.1, 0.0, 1.35), v(x * 1.25, -0.6 + 0.3 * x.abs(), 1.38), 0.22);
            }
        }
        Hair::Long => {
            for s in [-1.0, 1.0] {
                for (tx, ty, tz, w) in [(0.2, 0.42, -0.98, 0.13), (0.56, 0.5, -0.92, 0.17), (0.95, 0.12, -0.58, 0.19), (1.08, -0.72, -0.34, 0.2), (1.12, -1.1, 0.0, 0.2)] {
                    strand(v(0.04 * s, 1.06, -0.2 + 0.1 * tx), v(s * (tx * 0.9 + 0.05), 1.08 - 0.2 * tx, tz * 0.85), v(s * tx, ty, tz), w);
                }
            }
            for x in [-0.9, -0.56, -0.2, 0.18, 0.54, 0.9] {
                strand(v(x * 0.8, 0.5, 0.84), v(x * 1.2, -0.2, 1.42), v(x * 1.08, -1.75 + 0.4 * x.abs(), 1.05), 0.28);
            }
        }
        Hair::Crest if b.kind == Kind::Fish => {
            // A sail, from the brow over the crown and down the back of the head.
            let arc = |u: f32, far: f32| {
                let a = 1.2 + 2.2 * u;
                v(0.0, 0.15 + 0.92 * far * a.sin(), 0.14 - far * a.cos())
            };
            let edge = |u: f32| arc(u, 1.2 + 0.5 * (u * 2.6).sin()) + Vec3::Z * 0.3;
            skin.add(fin(|u| arc(u, 0.9), edge, Vec3::X, 0.07, 8, fur.lerp(hex(b.paws), 0.6), hex(b.face.mark)));
        }
        Hair::Crest => {
            for k in 0..8 {
                let t = k as f32 / 7.0;
                let a = 0.95 - 2.1 * t;
                let root = v(0.0, 0.15 + 0.86 * a.sin().max(-0.4), 0.14 - 0.95 * (a).cos() * (1.0 - 2.0 * ease(0.2, 0.7, t)));
                let out = v(0.0, root.y - 0.1, root.z - 0.1).normalize_or(Vec3::Y);
                let back = v(0.0, -0.1, 1.0);
                for x in [-0.13, 0.13] {
                    let long = 0.6 + 0.25 * (t * 3.0).sin();
                    strand(root + v(x, -0.03, 0.0), root + out * long * 0.7 + v(x * 1.6, 0.0, 0.0), root + out * long * 0.7 + back * long * 0.75 + v(x * 2.4, 0.0, 0.0), 0.2);
                }
            }
            for (tx, ty) in [(0.34, 0.5), (0.62, 0.3)] {
                strand(v(0.1, 1.0, -0.3), v(tx * 0.9, 1.1, -0.8), v(tx, ty, -0.94), 0.14);
            }
        }
    }
    if b.face.hair != Hair::Bare && b.face.hair != Hair::Crest {
        let edge = v(0.0, -0.75, -0.66);
        let cap = |p: Vec3| -join(-ball(p, v(0.0, 0.2, 0.17), v(1.07, 0.95, 1.06)), -edge.dot(p - v(0.0, 0.64, -0.6)), 0.06);
        skin.add(carve(cap, |p, _| deep.lerp(hair, ease(-0.4, 0.9, p.y)), v(-1.3, -0.8, -1.0), v(1.3, 1.3, 1.4), 0.08 * grain));
    }
    // A hat holds down whatever is under it.
    if let Some((dome, r, edge, fall)) = hat(b) {
        for p in &mut skin.points {
            let from = *p - dome;
            let out = (from / r).length();
            // A little below the edge as well, so nothing springs out of it.
            let under = ease(-0.16, 0.02, p.y - (edge - fall * p.z));
            if out > 0.92 {
                *p = dome + from * (1.0 + (0.92 / out - 1.0) * under);
            }
        }
    }
    // Tufts at the cheek, by kind.
    let mut both = |root: Vec3, bend: Vec3, tip: Vec3, wide: f32, from: Rgb, to: Rgb| {
        let tuft = |s: f32| {
            let m = v(s, 1.0, 1.0);
            lock(root * m, bend * m, tip * m, wide, 0.45, v(s, 0.0, -0.6).normalize(), from, to)
        };
        skin.add(tuft(1.0));
        skin.add(tuft(-1.0));
    };
    let small = if young { 0.75 } else { 1.0 };
    match b.kind {
        Kind::Canine => {
            for (y, z, long) in [(0.02, 0.1, 0.42), (-0.22, 0.0, 0.52), (-0.46, -0.06, 0.4)] {
                both(v(0.74, y, z), v(0.98, y - 0.05, z + 0.1), v(0.86 + long * 0.8, y - 0.3, z + 0.34), 0.21, pale, pale);
            }
        }
        Kind::Dragon => {
            both(v(0.8, -0.05, 0.15), v(1.05, -0.05, 0.4), v(1.32, 0.02, 0.85) * small, 0.17, fur, pale);
            both(v(0.74, -0.3, 0.05), v(0.98, -0.42, 0.3), v(1.12, -0.5, 0.66) * small, 0.15, pale, pale);
            // Horns, swept back over the ears.
            if !young {
                let horn = pale * v(0.78, 0.7, 0.58);
                both(v(0.34, 0.92, 0.0), v(0.5, 1.5, 0.25), v(0.62, 1.62, 1.05), 0.13, horn * 0.5, horn);
            } else {
                both(v(0.3, 0.92, -0.05), v(0.36, 1.2, -0.02), v(0.4, 1.34, 0.12), 0.1, pale * 0.6, pale);
            }
        }
        Kind::Bear => {
            for (x, y, z, d) in [(0.72, -0.2, 0.05, 0.36), (0.62, -0.46, -0.05, 0.36), (0.4, -0.62, -0.2, 0.3)] {
                both(v(x, y, z), v(x + 0.18, y - 0.12, z), v(x + 0.24, y - d, z + 0.05), 0.2, fur, pale);
            }
        }
        Kind::Fish => {
            // Short spines along the back of the jaw.
            for (y, long) in [(0.0, 0.34), (-0.24, 0.42), (-0.46, 0.32)] {
                both(v(0.72, y, 0.42), v(0.95, y - 0.03, 0.62), v(0.92 + 0.3 * long, y - 0.12, 0.62 + long), 0.15, fur, fur * 0.6);
            }
        }
        Kind::Hare => {
            for (y, long) in [(-0.1, 0.3), (-0.34, 0.36)] {
                both(v(0.76, y, 0.0), v(0.98, y - 0.05, 0.08), v(0.86 + long, y - 0.24, 0.22), 0.18, pale, pale);
            }
        }
    }
    let Some((mid, r, edge, fall)) = hat(b) else { return (skin, loose) };
    match b.extra {
        Extra::Cap(c) => {
            let cloth = hex(c);
            let shell = |p: Vec3| {
                let dome = ball(p, mid, r);
                let bill = ball(p, v(0.0, 0.74, -1.0), v(0.72, 0.06, 0.62)).max(-1.6 - p.z);
                join(-join(-dome, -(edge - fall * p.z - p.y), 0.14), bill, 0.08)
            };
            skin.add(carve(shell, |p, _| cloth.lerp(cloth * 0.7, ease(-0.95, -1.03, p.z)), v(-1.3, 0.3, -1.8), v(1.3, 1.45, 1.5), 0.05 * grain));
        }
        Extra::Beanie(c) => {
            let cloth = hex(c);
            let shell = |p: Vec3| {
                let dome = ball(p, mid, r);
                let cut = edge - fall * p.z - p.y;
                // Turned up round the edge.
                let roll = Vec2::new(dome - 0.01, (cut + 0.12) * 0.62).length() - 0.1;
                join(-join(-dome, -cut, 0.1), roll, 0.05)
            };
            let rib = |p: Vec3| 0.86 + 0.14 * ease(-0.3, 0.3, (p.x.atan2(p.z - 0.2) * 26.0).sin());
            skin.add(carve(shell, |p, _| cloth * rib(p), v(-1.4, 0.0, -1.25), v(1.4, 1.65, 1.6), 0.05 * grain));
            let bob = v(0.0, 1.52, 0.24);
            skin.add(carve(|p| ball(p, bob, Vec3::splat(0.22)), |_, _| pale, bob - 0.3, bob + 0.3, 0.06 * grain));
        }
        _ => {}
    }
    (skin, loose)
}

/// An ear and where it is set, on the +x side.
fn ear(b: &Build, young: bool) -> (Skin, Transform) {
    let hat = matches!(b.extra, Extra::Cap(_) | Extra::Beanie(_));
    let (fur, pale) = (hex(b.fur), hex(b.pale));
    let pink = pale.lerp(hex(0xd88f86), 0.45);
    let big = if young { 0.85 } else { 1.0 };
    let (shape, at, out, tip) = match b.kind {
        Kind::Canine => (Leaf { long: 1.35, wide: 0.42, cup: 0.7, round: false, back: 0.18 }, Vec3::new(0.62, 0.72, 0.1), 0.38, fur * 0.35),
        Kind::Dragon => (Leaf { long: 1.5, wide: 0.4, cup: 0.6, round: false, back: 0.4 }, Vec3::new(0.86, 0.4, 0.22), 1.05, hex(b.hair).lerp(fur, 0.3)),
        Kind::Bear => (Leaf { long: 0.6, wide: 0.36, cup: 0.5, round: true, back: 0.02 }, Vec3::new(0.72, 0.66, 0.1), 0.6, fur),
        Kind::Hare => (Leaf { long: 2.7, wide: 0.36, cup: 0.75, round: false, back: 0.7 }, Vec3::new(0.46, 0.82, 0.16), 0.2, fur * 0.4),
        Kind::Fish => {
            // A fin, swept back from low on the side of the head.
            let edge = |u: f32| {
                let s = 2.0 * u - 1.0;
                Vec3::new(0.78 * s, 1.5 - 0.3 * s - 0.55 * s * s, 0.0)
            };
            let web = fin(|u| Vec3::X * 0.2 * (2.0 * u - 1.0), edge, Vec3::Z, 0.05, 6, fur.lerp(hex(b.paws), 0.5), hex(b.face.mark));
            let turn = Quat::from_rotation_y(-0.65) * Quat::from_rotation_z(-1.2) * Quat::from_rotation_y(-0.3);
            return (web, Transform::from_xyz(0.84, 0.18, 0.3).with_rotation(turn).with_scale(Vec3::splat(big)));
        }
    };
    let at = if hat && b.kind != Kind::Dragon { at + Vec3::new(0.06, 0.1, 0.06) } else { at };
    let turn = Quat::from_rotation_z(-out) * Quat::from_rotation_y(-0.35);
    (leaf(&shape, fur, pink, tip), Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(big)))
}

/// A sheet lying on the head, `uv` as the shader wants it.
fn sheet(columns: usize, rows: usize, scale: f32, at: impl Fn(f32, f32) -> (Vec3, Vec3, Vec2)) -> Mesh {
    let (mut points, mut normals, mut uvs, mut faces) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for j in 0..=rows {
        for i in 0..=columns {
            let (p, n, uv) = at(i as f32 / columns as f32, j as f32 / rows as f32);
            points.push((p * scale).to_array());
            normals.push(n.to_array());
            uvs.push(uv.to_array());
            if i < columns && j < rows {
                let w = columns as u32 + 1;
                let a = j as u32 * w + i as u32;
                faces.extend([a, a + 1, a + w + 1, a, a + w + 1, a + w]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(faces))
}

fn eye_sheet(c: &Cast, s: f32, scale: f32) -> Mesh {
    let shape = |p: Vec3| c.whole(p);
    let across = Vec3::new(-c.out.z, 0.0, c.out.x).normalize();
    let up = across.cross(-c.out).normalize();
    let up = if up.y < 0.0 { -up } else { up };
    sheet(22, 26, scale, |i, j| {
        let e = Vec2::new(-1.2 + 2.55 * i, -1.05 + 3.1 * j);
        let from = c.eye + (across * e.x + up * e.y) * c.size + c.out * 0.7;
        let p = meet(&shape, from, -c.out);
        let n = sculpt::slope(&shape, p);
        let m = Vec3::new(s, 1.0, 1.0);
        // Lit more as one flat thing than the brow and socket under it.
        ((p + c.out * 0.016 + n * 0.006) * m, n.lerp(c.out, 0.6).normalize() * m, e)
    })
}

fn mouth_sheet(c: &Cast, scale: f32) -> Mesh {
    let shape = |p: Vec3| c.whole(p);
    let front = c.tip().z;
    sheet(72, 8, scale, |i, j| {
        let (s, t) = ((i * 2.0 - 1.0).abs(), j * 2.0 - 1.0);
        let side = if i < 0.5 { -1.0 } else { 1.0 };
        let turn = (s / 0.24).min(1.0) * std::f32::consts::FRAC_PI_2;
        let z = front + ((s - 0.24) / 0.76).max(0.0) * (c.corner() + 0.3 - front);
        let from = Vec3::new(0.0, c.lips(z.min(c.corner())) + t * 0.26, z);
        let out = Vec3::new(turn.sin(), 0.0, -turn.cos());
        let p = meet(&shape, from, -out);
        let n = sculpt::slope(&shape, p);
        let m = Vec3::new(side, 1.0, 1.0);
        ((p + n * 0.014) * m, n * m, Vec2::new(s * side, t * 0.26 / 0.3))
    })
}

fn rgba(v: Rgb) -> Vec4 {
    v.extend(1.0)
}

/// What the jaw turns about: the corner of the mouth.
fn hinge(c: &Cast) -> Vec3 {
    Vec3::new(0.0, c.lips(c.corner()), c.corner() + 0.1)
}

/// The skull with everything fixed to it, and the jaw, in strokes `grain`
/// times bigger than the finest.
pub fn sculpt_head(b: &Build, young: bool, grain: f32) -> [Mesh; 2] {
    let (c, k) = (Cast::new(b, young), skull(b));
    let (mut upper, mut lower) = flesh(&c, b, 0.05 * grain);
    let flesh = upper.points.len();
    let (top, loose) = crown(b, young, grain);
    upper.add(top);
    // The skull is the first bone, and what the hair swings by the others.
    let mut weight = vec![[1.0, 0.0, 0.0, 0.0]; upper.points.len()];
    for (w, [a, b, c]) in weight[flesh..].iter_mut().zip(loose) {
        *w = [1.0 - a - b - c, a, b, c];
    }
    let index = VertexAttributeValues::Uint16x4(vec![[0, 1, 2, 3]; weight.len()]);
    let hinge = hinge(&c);
    for p in &mut lower.points {
        *p -= hinge;
    }
    let upper = upper.mesh(k).with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, index).with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weight);
    [upper, lower.mesh(k)]
}

/// What the eyes and the mouth are drawn on. They lie on the true head,
/// however roughly the skull under them is carved.
pub fn sheets(b: &Build, young: bool) -> [Mesh; 3] {
    let (c, k) = (Cast::new(b, young), skull(b));
    [eye_sheet(&c, -1.0, k), eye_sheet(&c, 1.0, k), mouth_sheet(&c, k)]
}

/// Puts a face on the bare head bone `head` of the figure `root`. Returns
/// what the skull and the jaw are drawn by.
#[allow(clippy::too_many_arguments)]
pub fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, plain: &Handle<StandardMaterial>, inks: &mut Assets<Inked>, binds: &mut Assets<SkinnedMeshInverseBindposes>, root: Entity, head: Entity, b: &Build, young: bool, [upper, lower]: [Handle<Mesh>; 2], [left, right, lips]: [Mesh; 3]) -> [Entity; 2] {
    let c = Cast::new(b, young);
    let k = skull(b);
    let line = hex(b.fur).lerp(hex(0x120d14), 0.9) * 0.6;
    let brow = if b.face.hair == Hair::Bare { hex(b.fur) * 0.3 } else { hex(b.hair) * 0.55 };
    // A dark coat wants a brow that shows on it.
    let fur = hex(b.fur);
    let brow = if (brow - fur).length() < 0.06 { lift(hex(b.pale), 0.8) } else { brow };
    let mut ink = |mouth: bool, s: f32| {
        inks.add(Inked {
            base: StandardMaterial { alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.55, reflectance: 0.2, cull_mode: None, ..default() },
            extension: Ink {
                lids: Vec4::new(1.0, if mouth { 0.075 } else { 0.0 }, 0.0, 0.0),
                gaze: Vec4::new(0.0, 0.0, 1.0, 0.0),
                form: Vec4::new(c.tilt, if young { 0.15 } else { 0.18 }, 1.0, mouth as u8 as f32),
                iris: rgba(hex(b.face.iris)),
                white: hex(0xf6f3ea).extend(s),
                line: rgba(line),
                brow: rgba(brow),
            },
        })
    };
    let eyes = [ink(false, -1.0), ink(false, 1.0)];
    let mouth = ink(true, 1.0);
    let mut put = |mesh: Handle<Mesh>, at: Transform| {
        let id = commands.spawn((Mesh3d(mesh), MeshMaterial3d(plain.clone()), at)).id();
        commands.entity(head).add_child(id);
        id
    };
    let top = put(upper, Transform::IDENTITY);
    let jaw = put(lower, Transform::from_translation(hinge(&c) * k));
    let (leaf, set) = ear(b, young);
    let ear_at = Transform { translation: set.translation * k, ..set };
    let mut flap = |s: f32| {
        let skin = leaf.copy();
        put(meshes.add(if s < 0.0 { skin.mirrored() } else { skin }.mesh(k)), Transform::IDENTITY)
    };
    let ears = [flap(-1.0), flap(1.0)];
    let locks = PARTING.map(|at| commands.spawn((Transform::from_translation(at * k), Visibility::Inherited, ChildOf(head))).id());
    let binding: Vec<Mat4> = [Vec3::ZERO].into_iter().chain(PARTING).map(|at| Mat4::from_translation(-at * k)).collect();
    commands.entity(top).insert(SkinnedMesh { inverse_bindposes: binds.add(SkinnedMeshInverseBindposes::from(binding)), joints: [head].into_iter().chain(locks).collect() });
    for (sheet, ink) in [(left, &eyes[0]), (right, &eyes[1]), (lips, &mouth)] {
        let id = commands.spawn((Mesh3d(meshes.add(sheet)), MeshMaterial3d(ink.clone()), Transform::IDENTITY, NotShadowCaster)).id();
        commands.entity(head).add_child(id);
    }
    commands.entity(root).insert(Head { bone: head, eyes, mouth, jaw, ears, ear_at, locks, now: Look::own(b), mood: Mood::Rest, since: 1.0, sore: 0.0, sent: None });
    [top, jaw]
}

fn animate(play: Res<crate::Play>, time: Res<Time>, mut heads: Query<(&Puppet, &mut Head)>, mut parts: Query<&mut Transform>, mut inks: ResMut<Assets<Inked>>) {
    use crate::rest::Settle;
    let frozen = play.paused || play.waiting;
    let dt = play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1);
    for (puppet, mut head) in &mut heads {
        let Some(p) = play.game.people.get(puppet.who).filter(|p| p.outdoors() && puppet.near) else {
            continue;
        };
        let b = &p.build;
        let mut mood = mood::mood(p);
        if mood == Mood::Cross {
            head.sore = SORE;
        } else if !frozen {
            head.sore = (head.sore - dt).max(0.0);
        }
        // Up and about again, but not over it.
        if head.sore > 0.0 && matches!(mood, Mood::Rest | Mood::Curious) {
            mood = Mood::Cross;
        }
        if mood != head.mood {
            (head.mood, head.since) = (mood, 0.0);
        } else if !frozen {
            head.since += dt;
        }
        let mut want = Look::wearing(b, mood);
        if matches!(mood, Mood::Telling | Mood::Warm | Mood::Curious | Mood::Doubtful)
            && let Some(talk) = p.talk.filter(|t| !t.passing())
        {
            want = want.talking(talk);
        }
        if let Some(yawn) = crate::people_view::yawn(p) {
            want = want.gaping(yawn.gape, yawn.smack);
        }
        if mood == Mood::Delighted && let Some(laugh) = crate::people_view::laugh(p) {
            want.jaw = laugh.jaw;
        }
        let now = if frozen && head.sent.is_none() { want } else { head.now.towards(want, if frozen { 0.0 } else { dt }) };
        let (t, who) = (puppet.clock, puppet.who);
        // By where the head is being taken.
        let blown = puppet.momentum.ears;
        let shut = blink(t, who).max(crate::people_view::nod(p).shut);
        let eyes = glance(p, t, who, puppet.want - puppet.head);
        // A still picture opens on the look and not on the flinch before it.
        let start = if head.sent.is_some() { take(mood, head.since) } else { 1.0 };
        let open = now.open * (1.0 - shut) * start;
        let sent = [Vec4::new(open, now.squint, now.slant, now.joy), Vec4::new(eyes.x, eyes.y, now.pupil, now.brow), Vec4::new(now.curl, now.wry, 0.0, 0.0)];
        // Only a face that has moved is sent to the renderer again.
        if head.sent.is_none_or(|was| was.iter().zip(&sent).any(|(a, b)| (*a - *b).abs().max_element() > 1e-3)) {
            for (n, s) in [-1.0f32, 1.0].into_iter().enumerate() {
                if let Some(ink) = inks.get_mut(&head.eyes[n]) {
                    ink.extension.lids = Vec4::new(open * (1.0 + 0.1 * s * now.wry), now.squint, now.slant - 0.1 * s * now.wry, now.joy);
                    ink.extension.gaze = Vec4::new(eyes.x * s, eyes.y, now.pupil, now.brow + 0.45 * s * now.wry);
                }
            }
            if let Some(ink) = inks.get_mut(&head.mouth) {
                // Up on the side of the higher brow: half a smile, or half a doubt.
                ink.extension.lids.x = now.curl;
                ink.extension.lids.z = (0.75 * now.wry).min(0.7);
            }
            head.sent = Some(sent);
        }
        if let Ok(mut jaw) = parts.get_mut(head.jaw) {
            let to = jaw.with_rotation(Quat::from_rotation_x(-now.jaw));
            jaw.settle(to);
        }
        for (n, (lock, swung)) in head.locks.into_iter().zip(puppet.momentum.loose.hair).enumerate() {
            if let Ok(mut lock) = parts.get_mut(lock) {
                // Hair over the face lifts away forwards, and the rest behind.
                let away = if n == 0 { swung.x } else { -swung.x };
                let to = lock.with_rotation(Quat::from_rotation_z(swung.y) * Quat::from_rotation_x(away));
                lock.settle(to);
            }
        }
        for (n, s) in [-1.0f32, 1.0].into_iter().enumerate() {
            if let Ok(mut ear) = parts.get_mut(head.ears[n]) {
                // Now and then one of them flicks at nothing.
                let beat = (t * 0.23 + who as f32 * 0.31 + n as f32 * 0.43).rem_euclid(1.0);
                let flick = if beat < 0.045 { (beat / 0.045 * std::f32::consts::PI).sin() * 0.3 } else { 0.0 };
                let easy = 0.03 * (t * 0.8 + n as f32).sin();
                let back = 0.2 - 0.3 * now.ears.max(0.0) - 0.95 * now.ears.min(0.0) + easy + flick + blown.x;
                let out = 0.1 - 0.2 * now.ears.max(0.0) - 0.5 * now.ears.min(0.0) + s * blown.y;
                let base = head.ear_at;
                let turn = Quat::from_rotation_x(back) * Quat::from_rotation_z(-out) * base.rotation;
                let (turn, at) = if s < 0.0 { (Quat::from_xyzw(turn.x, -turn.y, -turn.z, turn.w), base.translation * Vec3::new(-1.0, 1.0, 1.0)) } else { (turn, base.translation) };
                ear.settle(Transform { translation: at, rotation: turn, scale: base.scale });
            }
        }
        head.now = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_a_muzzle_with_room_for_a_mouth_and_eyes_that_lie_on_it() {
        let game = tango_core::game::Game::new(42);
        for p in &game.people {
            let c = Cast::new(&p.build, p.young);
            let whole = |q: Vec3| c.whole(q);
            // Out in front of the eyes by a good part of a head: no button noses.
            assert!(c.eye.z - c.nose().z > if p.young { 0.6 } else { 0.7 }, "{}", p.name);
            let eye = meet(&whole, c.eye + c.out * 0.7, -c.out);
            assert!(eye.distance(c.eye) < 0.3 && c.whole(eye).abs() < 0.01, "{}: eye at {eye}", p.name);
            // The lips run along the muzzle, with flesh above and below them.
            for k in 0..5 {
                let z = c.tip().z + k as f32 / 5.0 * (c.corner() - c.tip().z);
                let y = c.lips(z);
                assert!(c.whole(Vec3::new(0.0, y + 0.06, z)) < 0.0 && c.whole(Vec3::new(0.0, y - 0.06, z)) < 0.0, "{}: lips at {z}", p.name);
            }
        }
    }
}
