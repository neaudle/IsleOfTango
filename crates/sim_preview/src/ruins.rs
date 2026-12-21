//! What stands at four named places on the wild ground, so each reads from
//! its form alone: Basalt Cut's layered quarry walls, the Old Airstrip's
//! runway and hardstand, Cape Gun Battery's empty cliff-top gun pits and the
//! South Pillbox Line's concrete boxes along the south coast.
//!
//! Positions come from `sim_core::geography::landmark_forms`, the same source
//! the relief and the outpost trails use, and every piece stands on the shared
//! ground surface. The military works are inert historical ruins: empty pits,
//! open embrasures, a weed-broken strip. Presentation only; one merged mesh
//! per place.
use crate::infra::Soup;
use crate::{Feed, scene::color, terrain::surface};
use bevy::prelude::*;
use sim_core::geography::landmark_forms::{
    self as forms, BATTERY_PITS, BATTERY_POST, BATTERY_SHELTERS, CUBES, CUT, CUT_WALL, HARDSTAND,
    PILLBOXES, PIT_RADIUS, RUNWAY_HALF, TAXIWAY,
};
use std::f32::consts::{FRAC_PI_2, TAU};

const CONCRETE: u32 = 0x9a968c;
const STAINED: u32 = 0x7d7a72;
const OPENING: u32 = 0x1e1f21;
const RUST: u32 = 0x6e4630;
const TURF: u32 = 0x5d6446;
const ASPHALT: u32 = 0x5f5d58;
const PAINT: u32 = 0xc2beb1;
const TRACK: u32 = 0x6e6151;
/// Basalt Cut's sequence from the floor up: (thickness m, colour, hard).
/// Hard flows stand proud; the scoria and ash between them weather back.
const LAYERS: [(f32, u32, bool); 7] = [
    (3.2, 0x34332f, true),
    (0.9, 0x7a4b3a, false),
    (2.6, 0x45433f, true),
    (0.6, 0x9a927f, false),
    (3.8, 0x2f2e2b, true),
    (1.1, 0x84503b, false),
    (4.0, 0x403e3a, true),
];

fn rgb(c: u32) -> [f32; 4] {
    color(c).to_linear().to_f32_array()
}

/// A small fixed scatter in [0, 1) so the same ruin is broken the same way.
fn jitter(k: u32) -> f32 {
    let x = k.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    let x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32
}

struct Place<'a> {
    feed: &'a Feed,
    soup: Soup,
}

impl Place<'_> {
    fn h(&self, x: f64, z: f64) -> f32 {
        surface(&self.feed.ground, x, z).max(0.) as f32
    }
    fn at(&self, [x, z]: [f64; 2]) -> Vec3 {
        Vec3::new(x as f32, self.h(x, z), z as f32)
    }
    /// Lowest and highest ground within `r` of a point.
    fn spread(&self, [x, z]: [f64; 2], r: f64) -> (f32, f32) {
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for k in 0..9 {
            let (dx, dz) = if k == 8 {
                (0., 0.)
            } else {
                let a = k as f64 / 8. * std::f64::consts::TAU;
                (a.cos() * r, a.sin() * r)
            };
            let y = self.h(x + dx, z + dz);
            lo = lo.min(y);
            hi = hi.max(y);
        }
        (lo, hi)
    }
    /// A ribbon draped on the ground between points, `lift` above it.
    fn ribbon(&mut self, points: &[[f64; 2]], width: f32, lift: f32, c: u32) {
        for w in points.windows(2) {
            let (a, b) = (
                Vec2::new(w[0][0] as f32, w[0][1] as f32),
                Vec2::new(w[1][0] as f32, w[1][1] as f32),
            );
            let len = a.distance(b);
            if len < 0.5 {
                continue;
            }
            let side = (b - a).perp() / len * width * 0.5;
            let n = (len / 5.).ceil() as usize;
            for k in 0..n {
                let p = a.lerp(b, k as f32 / n as f32);
                let q = a.lerp(b, (k + 1) as f32 / n as f32);
                let lifted = |v: Vec2| Vec3::new(v.x, self.h(v.x as f64, v.y as f64) + lift, v.y);
                let corners = [
                    lifted(p - side),
                    lifted(q - side),
                    lifted(q + side),
                    lifted(p + side),
                ];
                let tint = if jitter(k as u32 + (a.x as u32)) < 0.3 {
                    STAINED
                } else {
                    c
                };
                self.soup.quad(corners, rgb(tint));
            }
        }
    }
    /// A flat patch over the ground, cut into `cell`-sized tiles, each draped.
    fn slab(&mut self, centre: Vec2, half: Vec2, cell: f32, lift: f32, paint: impl Fn(u32) -> u32) {
        let (nx, nz) = (
            (half.x * 2. / cell).ceil() as usize,
            (half.y * 2. / cell).ceil() as usize,
        );
        let corner = centre - half;
        let (sx, sz) = (half.x * 2. / nx as f32, half.y * 2. / nz as f32);
        for i in 0..nx {
            for j in 0..nz {
                let p = |di: usize, dj: usize| {
                    let v = corner + Vec2::new((i + di) as f32 * sx, (j + dj) as f32 * sz);
                    Vec3::new(v.x, self.h(v.x as f64, v.y as f64) + lift, v.y)
                };
                let k = (i * 7919 + j * 104_729) as u32;
                let corners = [p(0, 0), p(1, 0), p(1, 1), p(0, 1)];
                self.soup.quad(corners, rgb(paint(k)));
            }
        }
    }
    /// A footing under a structure on a slope: from below the lowest ground
    /// to `top`, so nothing floats on the downhill side.
    fn footing(&mut self, at: [f64; 2], r: f32, n: usize, turn: f32, top: f32) {
        let (lo, _) = self.spread(at, r as f64);
        let base = Vec3::new(at[0] as f32, lo - 0.8, at[1] as f32);
        self.soup
            .prism(base, r, top - base.y, n, turn, rgb(STAINED));
    }
}

/// The path from where the regional road stops to the first authored point
/// of a form: the first leg of that landmark's outpost trail.
fn trail_in(feed: &Feed, name: &str) -> Vec<[f64; 2]> {
    let d = &feed.data;
    let key = sim_core::Content::outpost_key(name);
    let Some(room) = d.rooms.iter().find(|r| r.key == key) else {
        return vec![];
    };
    let pts: Vec<[f64; 2]> = room.trail.iter().map(|p| [p[0], p[1]]).collect();
    let near = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]) < 1.;
    let Some(i) = (1..pts.len()).find(|&i| {
        forms::approach(name, pts[i - 1])
            .first()
            .is_some_and(|&a| near(a, pts[i]))
    }) else {
        return vec![];
    };
    vec![pts[i - 1], pts[i]]
}

fn basalt_cut(p: &mut Place) {
    let floor = p.h(CUT.at[0], CUT.at[1]);
    let wall = |u: f64, v: f64| CUT.world(u, v);
    // Walls: the two sides from mouth to face, then the back face.
    let side = |s: f64| (CUT.mouth, CUT.face, s * CUT.half, s);
    let step = 1.8;
    let mut k = 0u32;
    let mut faces: Vec<(f64, f64, f64, f64, Vec2)> = vec![];
    for (u0, u1, v, s) in [side(1.), side(-1.)] {
        let mut u = u0;
        while u < u1 {
            faces.push((u, v, (u + step).min(u1), v, Vec2::new(0., s as f32)));
            u += step;
        }
    }
    let mut v = -CUT.half;
    while v < CUT.half {
        faces.push((
            CUT.face,
            v,
            CUT.face,
            (v + step).min(CUT.half),
            Vec2::new(1., 0.),
        ));
        v += step;
    }
    let [ax, ay] = CUT.axis;
    let axis = Vec2::new(ax as f32, ay as f32);
    let across = axis.perp();
    for (u0, v0, u1, v1, out) in faces {
        k += 1;
        let outward = (axis * out.x + across * out.y).normalize();
        let (um, vm) = ((u0 + u1) / 2., (v0 + v1) / 2.);
        let [mx, mz] = wall(um, vm);
        // The natural ground just behind the wall top.
        let behind = Vec2::new(mx as f32, mz as f32) + outward * 8.;
        let top = p.h(behind.x as f64, behind.y as f64).min(floor + 30.);
        if top - floor < 0.8 {
            continue;
        }
        let a = wall(u0, v0);
        let b = wall(u1, v1);
        let (a, b) = (
            Vec2::new(a[0] as f32, a[1] as f32),
            Vec2::new(b[0] as f32, b[1] as f32),
        );
        let len = a.distance(b).max(0.1);
        let yaw = Quat::from_rotation_y(-(b - a).to_angle());
        // Layers dip gently toward the mouth, so they read as beds, not paint.
        let dip = (um as f32) * 0.035;
        let mut base = floor - 0.4 + dip;
        let mut band = 0;
        while base < top {
            let (thick, c, hard) = LAYERS[band % LAYERS.len()];
            let lo = base.max(floor - 0.3);
            let hi = (base + thick).min(top + 0.2);
            if hi > lo {
                let inset = if hard { -0.35 } else { 0.45 };
                let depth = 1.2 + (hi - floor) / CUT_WALL as f32;
                let centre2 = (a + b) / 2. + outward * (inset + depth / 2.);
                // Columns in the hard flows: alternate tone step to step.
                let mut tone = rgb(c);
                if hard && k % 2 == 0 {
                    for v in &mut tone[..3] {
                        *v *= 1.25;
                    }
                }
                p.soup.boxed(
                    Vec3::new(centre2.x, (lo + hi) / 2., centre2.y),
                    Vec3::new(len / 2. + 0.02, (hi - lo) / 2., depth / 2.),
                    yaw,
                    tone,
                );
            }
            base += thick;
            band += 1;
        }
    }
    // Scree along the wall feet and a stack of squared blocks near the mouth.
    for n in 0..60u32 {
        let u = forms::CUT_ENTRY + 8. + jitter(n) as f64 * (CUT.face - forms::CUT_ENTRY - 10.);
        let s = if n % 2 == 0 { 1. } else { -1. };
        let v = s * (CUT.half - 1.2 - 2.5 * jitter(n + 99) as f64);
        let [x, z] = wall(u, v);
        let r = 0.3 + 0.6 * jitter(n + 7);
        let y = p.h(x, z);
        p.soup.boxed(
            Vec3::new(x as f32, y + r * 0.4, z as f32),
            Vec3::new(r, r * 0.6, r * 0.8),
            Quat::from_rotation_y(jitter(n + 3) * TAU),
            rgb(0x3a3936),
        );
    }
    let yaw = Quat::from_rotation_y(-axis.to_angle());
    for row in 0..2 {
        for i in 0..4 {
            let [x, z] = wall(-18. + i as f64 * 1.5, -9.);
            let y = p.h(x, z) + 0.32 + row as f32 * 0.62;
            p.soup.boxed(
                Vec3::new(x as f32, y, z as f32) + yaw * Vec3::Z * (row as f32 * 0.2),
                Vec3::new(0.65, 0.3, 0.3),
                yaw,
                rgb(if (row + i) % 2 == 0 {
                    0x3c3b37
                } else {
                    0x46443f
                }),
            );
        }
    }
}

fn airstrip(p: &mut Place) {
    let [a, b] = forms::AIRSTRIP;
    let (x0, x1, y) = (a[0] * 1000., b[0] * 1000., a[1] * 1000.);
    let half = RUNWAY_HALF as f32;
    let open = p.feed.view.air_service.is_some();
    // Earlier layouts retain the worn surface they shipped with.
    let n = ((x1 - x0) / 30.) as usize;
    for i in 0..n {
        let cx = x0 + (i as f64 + 0.5) * 30.;
        let t = i as f32 / n as f32;
        let ends = (t.min(1. - t) < 0.08) as u32;
        p.slab(
            Vec2::new(cx as f32, y as f32),
            Vec2::new(15., half),
            15.,
            0.25,
            |k| {
                if open {
                    return ASPHALT;
                }
                match (jitter(k + i as u32 * 31) * 10.) as u32 + ends * 4 {
                    0..=5 => ASPHALT,
                    6..=8 => 0x67645d,
                    _ => 0x6b6f4f,
                }
            },
        );
        // The reopened runway has a continuous sequence of centreline marks.
        if i % 2 == 0 && (open || jitter(i as u32 + 500) > 0.25) {
            p.slab(
                Vec2::new(cx as f32, y as f32),
                Vec2::new(12., 0.5),
                12.,
                0.32,
                |_| PAINT,
            );
        }
    }
    // Threshold bars at both ends.
    for (end, inward) in [(x0, 1.), (x1, -1.)] {
        for k in 0..8 {
            let z = y as f32 - half + 3.5 + k as f32 * (2. * half - 7.) / 7.;
            p.slab(
                Vec2::new((end + inward * 30.) as f32, z),
                Vec2::new(18., 0.9),
                18.,
                0.32,
                |_| PAINT,
            );
        }
    }
    // Whitewashed edge stones.
    let mut x = x0;
    while x <= x1 {
        for s in [-1., 1.] {
            let z = y + s * (RUNWAY_HALF + 2.5);
            let at = Vec3::new(x as f32, p.h(x, z), z as f32);
            p.soup.boxed(
                at + Vec3::Y * 0.2,
                Vec3::new(0.35, 0.25, 0.25),
                Quat::IDENTITY,
                rgb(0xd8d4c8),
            );
        }
        x += 60.;
    }
    // Hardstand of cracked slabs and the taxi link up to the runway.
    let ([hx, hy], [hw, hd]) = HARDSTAND;
    p.slab(
        Vec2::new(hx as f32, hy as f32),
        Vec2::new(hw as f32, hd as f32),
        10.,
        0.25,
        |k| match (jitter(k) * 12.) as u32 {
            0..=6 => 0x8e8a80,
            7..=9 => 0x85817a,
            10 => 0x6b6f4f,
            _ => 0x6f6b63,
        },
    );
    let (tx, tw) = TAXIWAY;
    let north = hy - hd;
    let runway_edge = y + RUNWAY_HALF;
    p.slab(
        Vec2::new(tx as f32, ((north + runway_edge) / 2.) as f32),
        Vec2::new(tw as f32, ((north - runway_edge) / 2.) as f32),
        10.,
        0.24,
        |k| {
            if jitter(k + 3) < 0.8 {
                0x85817a
            } else {
                0x6b6f4f
            }
        },
    );
    // The base of a long-gone hut by the gate: slab and broken wall stubs,
    // with a few rusted arch ribs lying where they fell.
    let hut = [hx + 60., hy + hd + 22.];
    let (hut_w, hut_d) = (15., 6.);
    let centre = p.at(hut);
    p.slab(
        Vec2::new(hut[0] as f32, hut[1] as f32),
        Vec2::new(hut_w, hut_d),
        5.,
        0.3,
        |_| STAINED,
    );
    for k in 0..14u32 {
        if jitter(k + 40) < 0.3 {
            continue;
        }
        let along = k < 10;
        let (dx, dz, w, d) = if along {
            let s = if k < 5 { -1. } else { 1. };
            (-hut_w + 3. + (k % 5) as f32 * 6., s * hut_d, 3., 0.15)
        } else {
            let s = if k < 12 { -1. } else { 1. };
            (s * hut_w, -3. + (k % 2) as f32 * 6., 0.15, 3.)
        };
        p.soup.boxed(
            centre + Vec3::new(dx, 0.3 + 0.35, dz),
            Vec3::new(w, 0.35 + jitter(k) * 0.3, d),
            Quat::IDENTITY,
            rgb(CONCRETE),
        );
    }
    for k in 0..4 {
        let dx = -9. + k as f32 * 5.5;
        let foot = centre + Vec3::new(dx, 0.4, hut_d + 1.5);
        p.soup.beam(
            foot,
            foot + Vec3::new(1.5, 0.3 + jitter(k + 60), 6.5),
            0.08,
            rgb(RUST),
        );
    }
}

/// An empty, broken gun pit: no gun, only its concrete.
fn gun_pit(p: &mut Place, at: [f64; 2], seaward: Vec2, which: u32) {
    let r = PIT_RADIUS as f32;
    let (_, hi) = p.spread(at, PIT_RADIUS + 2.5);
    let top = hi + 0.25;
    p.footing(at, r + 2.5, 16, 0., top);
    let c = Vec3::new(at[0] as f32, top, at[1] as f32);
    let rear = (-seaward).to_angle();
    for k in 0..16u32 {
        let a = k as f32 / 16. * TAU;
        // The rear opening for the crew, and two lost sections.
        let off = (a - rear).rem_euclid(TAU);
        if off.min(TAU - off) < 0.45 || jitter(k + which * 17) < 0.12 {
            continue;
        }
        let dir = Vec2::from_angle(a);
        let mid = c + Vec3::new(dir.x, 0., dir.y) * r;
        let yaw = Quat::from_rotation_y(-a + FRAC_PI_2);
        p.soup.boxed(
            mid + Vec3::Y * 0.65,
            Vec3::new(1.5, 0.65, 0.45),
            yaw,
            rgb(CONCRETE),
        );
        // Ammunition recesses on the landward half, empty.
        if off.min(TAU - off) < 1.6 && k % 2 == 0 {
            p.soup.boxed(
                mid + Vec3::Y * 0.6 - Vec3::new(dir.x, 0., dir.y) * 0.46,
                Vec3::new(0.5, 0.35, 0.03),
                yaw,
                rgb(OPENING),
            );
        }
    }
    // The bare holdfast ring where a mounting once stood, its bolts rusted off.
    p.soup.drum(c, 2.1, 0.35, rgb(STAINED));
    for k in 0..10 {
        let a = k as f32 / 10. * TAU;
        p.soup.boxed(
            c + Vec3::new(a.cos() * 1.75, 0.42, a.sin() * 1.75),
            Vec3::splat(0.06),
            Quat::IDENTITY,
            rgb(RUST),
        );
    }
    // A fallen parapet block on the pit floor.
    p.soup.boxed(
        c + Vec3::new(r * 0.45, 0.35, -r * 0.3),
        Vec3::new(1.2, 0.35, 0.4),
        Quat::from_rotation_y(0.7 + which as f32) * Quat::from_rotation_z(0.25),
        rgb(CONCRETE),
    );
}

fn battery(p: &mut Place) {
    let mid = p.at(BATTERY_PITS[1]);
    let (sea, _) = crate::landmark::seaward(&p.feed.ground, mid);
    // Concrete walk joining the pits and shelters, then the track inland.
    let walk = [
        BATTERY_PITS[0],
        BATTERY_SHELTERS[0],
        BATTERY_PITS[1],
        BATTERY_SHELTERS[1],
        BATTERY_PITS[2],
    ];
    p.ribbon(&walk, 2.4, 0.2, STAINED);
    p.ribbon(&[BATTERY_PITS[1], forms::BATTERY_REAR], 3., 0.18, TRACK);
    for (i, at) in BATTERY_PITS.into_iter().enumerate() {
        gun_pit(p, at, sea, i as u32);
    }
    // Earth-covered shelters with their doorways open to the landward side.
    for (i, at) in BATTERY_SHELTERS.into_iter().enumerate() {
        let (_, hi) = p.spread(at, 7.);
        let yaw = Quat::from_rotation_y(-sea.to_angle() + FRAC_PI_2);
        let c = Vec3::new(at[0] as f32, hi, at[1] as f32);
        p.footing(at, 6.5, 8, 0.4, hi);
        p.soup.boxed(
            c + Vec3::Y * 1.3,
            Vec3::new(5., 1.3, 3.),
            yaw,
            rgb(CONCRETE),
        );
        p.soup.boxed(
            c + Vec3::Y * 2.9,
            Vec3::new(5.6, 0.45, 3.6),
            yaw * Quat::from_rotation_x(0.04 * i as f32),
            rgb(TURF),
        );
        let door = c + Vec3::new(-sea.x, 0., -sea.y) * 3.02 + Vec3::Y * 1.0;
        p.soup
            .boxed(door, Vec3::new(0.8, 1.0, 0.05), yaw, rgb(OPENING));
    }
    // The observation post at the cliff edge, its long slit facing the sea.
    let post = p.at(BATTERY_POST);
    let (_, hi) = p.spread(BATTERY_POST, 3.);
    p.footing(BATTERY_POST, 3., 4, 0.785, hi);
    let yaw = Quat::from_rotation_y(-sea.to_angle() + FRAC_PI_2);
    let base = post.with_y(hi);
    p.soup.boxed(
        base + Vec3::Y * 1.1,
        Vec3::new(2., 1.1, 2.),
        yaw,
        rgb(CONCRETE),
    );
    p.soup.boxed(
        base + Vec3::Y * 2.35,
        Vec3::new(2.5, 0.15, 2.5),
        yaw,
        rgb(STAINED),
    );
    p.soup.boxed(
        base + Vec3::new(sea.x, 0., sea.y) * 2.02 + Vec3::Y * 1.55,
        Vec3::new(1.5, 0.12, 0.03),
        yaw,
        rgb(OPENING),
    );
}

fn pillbox(p: &mut Place, at: [f64; 2], i: usize) {
    let centre = p.at(at);
    let (sea, _) = crate::landmark::seaward(&p.feed.ground, centre);
    let (lo, hi) = p.spread(at, 4.);
    // The westernmost is half silted up; the easternmost has slumped toward the sea.
    let sunk = if i == 0 { 0.9 } else { 0. };
    let floor = hi + 0.2 - sunk;
    // A face looks straight out to sea and one straight back.
    let turn = sea.to_angle() - std::f32::consts::FRAC_PI_6;
    p.footing(at, 3.9, 6, turn, floor.max(lo + 0.1));
    let lean = if i == PILLBOXES.len() - 1 {
        Quat::from_axis_angle(Vec3::new(-sea.y, 0., sea.x), 0.14)
    } else {
        Quat::IDENTITY
    };
    let base = Vec3::new(at[0] as f32, floor, at[1] as f32);
    let mut body = Soup::default();
    body.prism(Vec3::ZERO, 3.4, 2.1, 6, turn, rgb(CONCRETE));
    body.prism(Vec3::Y * 2.1, 3.75, 0.35, 6, turn, rgb(STAINED));
    // Open embrasures on the five seaward faces, a doorway on the landward one.
    for f in 0..6 {
        let a = turn + (f as f32 + 0.5) / 6. * TAU;
        let dir = Vec2::from_angle(a);
        let landward = dir.dot(sea) < -0.95;
        let yaw = Quat::from_rotation_y(-a + FRAC_PI_2);
        let (y, half) = if landward {
            (0.85, Vec3::new(0.45, 0.85, 0.03))
        } else {
            (1.35, Vec3::new(0.55, 0.13, 0.03))
        };
        body.boxed(
            Vec3::new(dir.x, 0., dir.y) * 2.96 + Vec3::Y * y,
            half,
            yaw,
            rgb(OPENING),
        );
    }
    p.soup.append(body, base, lean);
}

fn pillbox_line(p: &mut Place) {
    p.ribbon(&PILLBOXES, 1.8, 0.15, TRACK);
    for (i, at) in PILLBOXES.into_iter().enumerate() {
        pillbox(p, at, i);
    }
    // Anti-tank cubes along the shore shelf below the pin, some tipped.
    let (a, b) = CUBES;
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    let n = (len / 3.4) as usize;
    for k in 0..=n {
        let t = k as f64 / n as f64;
        let (x, z) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
        let y = surface(&p.feed.ground, x, z) as f32;
        if y < 0.3 || jitter(k as u32 + 900) < 0.1 {
            continue;
        }
        let tip = if jitter(k as u32 + 77) < 0.25 {
            Quat::from_rotation_z(0.5) * Quat::from_rotation_x(0.2)
        } else {
            Quat::from_rotation_y(jitter(k as u32) * 0.3)
        };
        p.soup.boxed(
            Vec3::new(x as f32, y + 0.45, z as f32),
            Vec3::splat(0.75),
            tip,
            rgb(if k % 3 == 0 { STAINED } else { CONCRETE }),
        );
    }
}

/// Builds the four places once the ground exists.
pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.95,
        ..default()
    });
    let places: [(&str, fn(&mut Place)); 4] = [
        (forms::BASALT_CUT, basalt_cut),
        (forms::OLD_AIRSTRIP, airstrip),
        (forms::CAPE_GUN_BATTERY, battery),
        (forms::SOUTH_PILLBOX_LINE, pillbox_line),
    ];
    for (name, draw) in places {
        if !feed.data.landmarks.iter().any(|m| m.name == name) {
            continue;
        }
        let mut place = Place {
            feed: &feed,
            soup: Soup::default(),
        };
        let path = trail_in(&feed, name);
        place.ribbon(&path, 2.2, 0.15, TRACK);
        draw(&mut place);
        commands.spawn((
            Name::new(format!("{name} form")),
            Mesh3d(meshes.add(place.soup.mesh())),
            MeshMaterial3d(material.clone()),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forms_stand_where_the_landmarks_are_pinned() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        for m in &sim.state().data.landmarks {
            if let Some([x, y]) = forms::pin(&m.name) {
                assert_eq!((x, y), (m.x, m.y), "{}", m.name);
            }
        }
        // The battery and the pillboxes look out over real water.
        let ground = crate::terrain::Surface::new(42, &sim.state().data, sim.drainage());
        for at in BATTERY_PITS.iter().chain(&PILLBOXES) {
            let p = Vec3::new(at[0] as f32, 0., at[1] as f32);
            let (_, far) = crate::landmark::seaward(&ground, p);
            assert!(far > 0. && far < 800., "{at:?} is {far} m from the sea");
        }
    }
}
