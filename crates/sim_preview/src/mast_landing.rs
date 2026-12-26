//! Mast Landing, on the west shore, and the hill it is named for.
//!
//! The landing is where the radar mast for the hill was brought ashore. What
//! is left of that: a row of earth-covered magazines under the slope, one of
//! them lit violet by the grower's lamps, one shut, one bricked up; the rails
//! the loads were hauled up on; and a small guyed mast beside the relay hut,
//! doing the work the big one did. On Radar Mast Hill the old mast lies where
//! it fell beside its roofless hut, its stays coiled and hung on the wall.
//!
//! Everything stands on the shared ground surface. Presentation only: the
//! people, rooms and work of the place are ordinary content under
//! `content/*/mast-landing`.
use crate::infra::Soup;
use crate::{
    Feed,
    scene::{color, solar_elevation},
    terrain::surface,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{FRAC_PI_2, TAU};

const CONCRETE: u32 = 0x9a968c;
const STAINED: u32 = 0x7d7a72;
const OPENING: u32 = 0x17181a;
const RUST: u32 = 0x6e4630;
const TURF: u32 = 0x5d6446;
const TURF_DRY: u32 = 0x6f6c48;
const STEEL: u32 = 0x5c6266;
const RED: u32 = 0xa8322c;
const WHITE: u32 = 0xe9e5d8;
const BRICK: u32 = 0x8a5a44;
const MORTAR: u32 = 0x6d4a3a;
const CRATE: u32 = 0x9a8456;
const LEAF: u32 = 0x4f8a3a;
const TIMBER: u32 = 0x6b5a45;
const GROW: u32 = 0xd27cff;
const TRACK: u32 = 0x6e6151;
const BEACON: u32 = 0xff4a3a;
/// Nothing stands lower than the water.
const SEA: f64 = -3.2;

/// Where the relay mast stands, in metres east and south of the yard.
const MAST: [f64; 2] = [-84., -30.];
/// Where the poles of the lamp line stand between the mast and the lit bay.
const POLES: [[f64; 2]; 3] = [[-40., -50.], [10., -50.], [56., -44.]];
const MAST_HEIGHT: f32 = 32.;
/// The magazine fronts, south to north, and the way they face.
/// The old magazines are half as big again as a cottage is long.
const MAGAZINE_SCALE: f32 = 1.5;
const MAGAZINES: [[f64; 2]; 3] = [[94., -36.], [94., -12.], [94., 12.]];
/// Head of the old haul rails and their seaward end.
const RAILS: ([f64; 2], [f64; 2]) = ([-30., -72.], [-62., -205.]);

fn rgb(c: u32) -> [f32; 4] {
    color(c).to_linear().to_f32_array()
}

fn jitter(k: u32) -> f32 {
    let x = k.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    let x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32
}

struct Site<'a> {
    feed: &'a Feed,
    /// The landing yard, which everything at the landing is set out from.
    origin: [f64; 2],
    soup: Soup,
    /// Things that give light: drawn unlit so they show after dark.
    glow: Soup,
    /// Where a lamp shines from: place, colour, lumens, reach.
    lamps: Vec<(Vec3, u32, f32, f32)>,
}

impl Site<'_> {
    fn h(&self, x: f64, z: f64) -> f32 {
        surface(&self.feed.ground, x, z).max(SEA) as f32
    }
    /// A point given from the yard, on the ground.
    fn rel(&self, [dx, dz]: [f64; 2]) -> Vec3 {
        self.at([self.origin[0] + dx, self.origin[1] + dz])
    }
    fn at(&self, [x, z]: [f64; 2]) -> Vec3 {
        Vec3::new(x as f32, self.h(x, z), z as f32)
    }
    fn on(&self, v: Vec3) -> Vec3 {
        Vec3::new(v.x, self.h(v.x as f64, v.z as f64), v.z)
    }
}

/// A square lattice between two points: four legs, rungs and braces, in
/// red and white bands the way a mast is painted.
fn lattice(soup: &mut Soup, a: Vec3, b: Vec3, half: f32, bays: usize, thick: f32, first: u32) {
    let d = (b - a).normalize_or(Vec3::Y);
    let u = if d.y.abs() > 0.9 { Vec3::X } else { d.cross(Vec3::Y).normalize() };
    let v = d.cross(u).normalize();
    let corners = [u + v, u - v, -u - v, -u + v].map(|c| c * half);
    let len = a.distance(b);
    for k in 0..bays {
        let p = a + d * len * k as f32 / bays as f32;
        let q = a + d * len * (k + 1) as f32 / bays as f32;
        let band = if (k / 2 + first as usize) % 2 == 0 { RED } else { WHITE };
        let c = rgb(band);
        for i in 0..4 {
            let j = (i + 1) % 4;
            soup.beam(p + corners[i], q + corners[i], thick, c);
            soup.beam(q + corners[i], q + corners[j], thick * 0.8, c);
            let (from, to) = if k % 2 == 0 { (i, j) } else { (j, i) };
            soup.beam(p + corners[from], q + corners[to], thick * 0.7, c);
        }
    }
}

/// A ring of wire rope hung on a peg.
fn coil(soup: &mut Soup, centre: Vec3, normal: Vec3, r: f32, c: u32) {
    let u = normal.cross(Vec3::Y).normalize_or(Vec3::X);
    for k in 0..10 {
        let (a, b) = (k as f32 / 10. * TAU, (k + 1) as f32 / 10. * TAU);
        let p = |t: f32| centre + (u * t.cos() + Vec3::Y * t.sin()) * r;
        soup.beam(p(a), p(b), 0.05, rgb(c));
    }
}

fn relay_mast(s: &mut Site) {
    let base = s.rel(MAST);
    s.soup.prism(base - Vec3::Y * 0.4, 1.5, 0.9, 4, TAU / 8., rgb(CONCRETE));
    let foot = base + Vec3::Y * 0.5;
    let top = foot + Vec3::Y * MAST_HEIGHT;
    lattice(&mut s.soup, foot, top, 0.55, 14, 0.06, 0);
    // Two sets of stays to three anchors.
    for k in 0..3 {
        let a = 0.5 + k as f32 / 3. * TAU;
        let out = Vec3::new(a.cos(), 0., a.sin());
        let anchor = s.on(base + out * 17.);
        s.soup.boxed(anchor + Vec3::Y * 0.2, Vec3::new(0.5, 0.35, 0.5), Quat::from_rotation_y(-a), rgb(STAINED));
        for (frac, reach) in [(0.5, 0.55), (0.94, 1.)] {
            let hold = foot + Vec3::Y * MAST_HEIGHT * frac + out * 0.5;
            let tie = anchor + Vec3::Y * 0.5 - out * 17. * (1. - reach) * 0.2;
            s.soup.beam(hold, tie, 0.03, rgb(STEEL));
        }
    }
    // Panel aerials: one looks east to Kettle Reach, one out to sea.
    for (yaw, y) in [(0., 23.), (FRAC_PI_2 * 2., 21.), (FRAC_PI_2, 19.)] {
        let rot = Quat::from_rotation_y(yaw);
        let face = rot * Vec3::X;
        s.soup.boxed(foot + Vec3::Y * y + face * 0.85, Vec3::new(0.08, 0.75, 0.3), rot, rgb(WHITE));
        s.soup.beam(foot + Vec3::Y * y, foot + Vec3::Y * y + face * 0.8, 0.04, rgb(STEEL));
    }
    // A whip above the lamp.
    s.soup.beam(top, top + Vec3::Y * 3.2, 0.025, rgb(STEEL));
    s.glow.boxed(top + Vec3::Y * 0.25, Vec3::splat(0.22), Quat::IDENTITY, rgb(BEACON));
    s.lamps.push((top + Vec3::Y * 0.4, BEACON, 60_000., 34.));
    // The relay cells under their lean-to, and the cabinet they feed.
    let rack = s.on(base + Vec3::new(-4.2, 0., 1.5));
    for k in 0..6 {
        let x = -1.5 + k as f32 * 0.6;
        s.soup.boxed(rack + Vec3::new(x, 0.42, 0.), Vec3::new(0.24, 0.2, 0.32), Quat::IDENTITY, rgb(if k % 4 == 1 { STAINED } else { OPENING }));
    }
    s.soup.boxed(rack + Vec3::Y * 0.16, Vec3::new(1.9, 0.06, 0.45), Quat::IDENTITY, rgb(TIMBER));
    for x in [-1.8, 1.8] {
        s.soup.beam(rack + Vec3::new(x, 0., 0.45), rack + Vec3::new(x, 1.35, 0.45), 0.05, rgb(TIMBER));
        s.soup.beam(rack + Vec3::new(x, 0., -0.45), rack + Vec3::new(x, 1.05, -0.45), 0.05, rgb(TIMBER));
    }
    s.soup.boxed(rack + Vec3::Y * 1.28, Vec3::new(2.1, 0.03, 0.7), Quat::from_rotation_x(0.3), rgb(RUST));
    s.soup.boxed(base + Vec3::new(-1.6, 0.75, -1.4), Vec3::new(0.35, 0.75, 0.25), Quat::IDENTITY, rgb(STEEL));
}

#[derive(Clone, Copy, PartialEq)]
enum Bay {
    Lit,
    Shut,
    Bricked,
}

/// One earth-covered magazine: a concrete front with its number in paint
/// strokes over the door, and a turfed vault running back into the slope.
fn magazine(s: &mut Site, at: [f64; 2], number: usize, bay: Bay) {
    let base = s.at(at);
    // Local +z looks out of the door, west toward the yard.
    let rot = Quat::from_rotation_y(-FRAC_PI_2);
    let mut m = Soup::default();
    m.boxed(Vec3::new(0., 2.0, 0.), Vec3::new(4.7, 2.4, 0.28), Quat::IDENTITY, rgb(CONCRETE));
    m.boxed(Vec3::new(0., 4.45, 0.05), Vec3::new(4.95, 0.13, 0.4), Quat::IDENTITY, rgb(STAINED));
    for side in [-1., 1.] {
        m.boxed(
            Vec3::new(side * 5.5, 1.1, 1.0),
            Vec3::new(0.25, 1.5, 1.4),
            Quat::from_rotation_y(side * 0.55),
            rgb(STAINED),
        );
    }
    // Rain streaks down the face.
    for k in 0..5 {
        let x = -3.9 + k as f32 * 1.9 + jitter(number as u32 * 31 + k) * 0.6;
        m.boxed(Vec3::new(x, 3.3, 0.285), Vec3::new(0.07, 1.0 + jitter(k + 9) * 0.5, 0.01), Quat::IDENTITY, rgb(STAINED));
    }
    for k in 0..number {
        let x = -0.2 * (number as f32 - 1.) + k as f32 * 0.4;
        m.boxed(Vec3::new(x, 3.55, 0.29), Vec3::new(0.07, 0.24, 0.012), Quat::IDENTITY, rgb(WHITE));
    }
    let door = Vec3::new(0., 1.5, 0.29);
    match bay {
        Bay::Lit => {
            m.boxed(door, Vec3::new(1.55, 1.5, 0.02), Quat::IDENTITY, rgb(OPENING));
            // Three tiers of trays under lamp bars, seen through the door.
            for (k, y) in [0.75, 1.55, 2.35].into_iter().enumerate() {
                m.boxed(Vec3::new(0., y, 0.32), Vec3::new(1.3, 0.09, 0.02), Quat::IDENTITY, rgb(LEAF));
                m.boxed(Vec3::new(0., y - 0.14, 0.32), Vec3::new(1.36, 0.04, 0.02), Quat::IDENTITY, rgb(STEEL));
                let mut bar = Soup::default();
                bar.boxed(Vec3::new(0., y + 0.36, 0.33), Vec3::new(1.2, 0.035, 0.015), Quat::IDENTITY, rgb(GROW));
                s.glow.append(bar.scaled(MAGAZINE_SCALE), base, rot);
                let _ = k;
            }
            // The leaves stand open.
            for side in [-1., 1.] {
                m.boxed(
                    Vec3::new(side * 2.2, 1.5, 0.95),
                    Vec3::new(0.78, 1.5, 0.05),
                    Quat::from_rotation_y(side * 1.25),
                    rgb(RUST),
                );
            }
            s.lamps.push((base + rot * Vec3::new(0., 3.0, 4.0), GROW, 260_000., 34.));
        }
        Bay::Shut => {
            m.boxed(door, Vec3::new(1.55, 1.5, 0.05), Quat::IDENTITY, rgb(RUST));
            m.boxed(door + Vec3::Z * 0.06, Vec3::new(0.03, 1.5, 0.02), Quat::IDENTITY, rgb(OPENING));
            m.boxed(door + Vec3::new(0., 0., 0.07), Vec3::new(1.2, 0.06, 0.03), Quat::IDENTITY, rgb(STEEL));
        }
        Bay::Bricked => {
            m.boxed(door, Vec3::new(1.55, 1.5, 0.07), Quat::IDENTITY, rgb(BRICK));
            for k in 0..9 {
                m.boxed(
                    Vec3::new(0., 0.3 + k as f32 * 0.33, 0.365),
                    Vec3::new(1.55, 0.02, 0.005),
                    Quat::IDENTITY,
                    rgb(MORTAR),
                );
            }
        }
    }
    // The vault under its earth, tapering into the slope behind.
    let profile = [
        (-7.4, -0.5),
        (-5.3, 1.7),
        (-3.2, 3.5),
        (0., 4.35),
        (3.2, 3.5),
        (5.3, 1.7),
        (7.4, -0.5),
    ];
    let rings = [(-0.25, 1., 0.), (-13., 1., 0.), (-19., 0.45, -0.6)];
    for w in rings.windows(2) {
        let ((z0, k0, d0), (z1, k1, d1)) = (w[0], w[1]);
        for (i, pair) in profile.windows(2).enumerate() {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            let corner = |x: f32, y: f32, z: f32, k: f32, drop: f32| {
                Vec3::new(x * (0.6 + 0.4 * k), y * k + drop, z)
            };
            let tint = if jitter(number as u32 * 97 + i as u32 + (z0 as i32).unsigned_abs() * 7) < 0.35 {
                TURF_DRY
            } else {
                TURF
            };
            m.quad(
                [
                    corner(x0, y0, z0, k0, d0),
                    corner(x1, y1, z0, k0, d0),
                    corner(x1, y1, z1, k1, d1),
                    corner(x0, y0, z1, k1, d1),
                ],
                rgb(tint),
            );
        }
    }
    // A ventilator through the earth.
    m.drum(Vec3::new(0.6, 4.2, -6.5), 0.28, 1.0, rgb(STEEL));
    m.prism(Vec3::new(0.6, 5.2, -6.5), 0.5, 0.12, 8, 0., rgb(RUST));
    s.soup.append(m.scaled(MAGAZINE_SCALE), base, rot);
}

fn magazines(s: &mut Site) {
    let bays = [Bay::Lit, Bay::Shut, Bay::Bricked];
    for (k, at) in MAGAZINES.into_iter().enumerate() {
        let at = [s.origin[0] + at[0], s.origin[1] + at[1]];
        magazine(s, at, k + 1, bays[k]);
    }
    // Outside the lit bay: crates for the walk over the hill, and trays
    // put out to harden.
    let front = s.rel(MAGAZINES[0]);
    for (k, (dx, dz, up)) in [
        (-5.2, 4.4, 0),
        (-5.25, 5.1, 0),
        (-5.2, 4.7, 1),
        (-6.0, 4.2, 0),
        (-4.6, -4.6, 0),
        (-4.6, -5.3, 0),
    ]
    .into_iter()
    .enumerate()
    {
        let p = s.on(front + Vec3::new(dx, 0., dz));
        s.soup.boxed(
            p + Vec3::Y * (0.27 + up as f32 * 0.54),
            Vec3::new(0.38, 0.27, 0.3),
            Quat::from_rotation_y(jitter(k as u32 + 3) * 0.5),
            rgb(CRATE),
        );
    }
    for k in 0..3 {
        let p = s.on(front + Vec3::new(-8.5 - k as f32 * 1.5, 0., -1.2));
        s.soup.boxed(p + Vec3::Y * 0.7, Vec3::new(0.55, 0.03, 1.1), Quat::IDENTITY, rgb(TIMBER));
        s.soup.boxed(p + Vec3::Y * 0.78, Vec3::new(0.5, 0.06, 1.0), Quat::IDENTITY, rgb(LEAF));
        for (x, z) in [(-0.5, -1.), (0.5, -1.), (-0.5, 1.), (0.5, 1.)] {
            s.soup.beam(p + Vec3::new(x, 0., z), p + Vec3::new(x, 0.7, z), 0.035, rgb(TIMBER));
        }
    }
    // The line the lamps run on, from the relay cells to the lit bay.
    let from = s.rel(MAST) + Vec3::Y * 1.2;
    let to = front + Vec3::new(0.5, 6.9, 0.);
    let mut last = from;
    for at in POLES {
        let foot = s.rel(at);
        let head = foot + Vec3::Y * 4.4;
        s.soup.beam(foot - Vec3::Y * 0.3, head, 0.07, rgb(TIMBER));
        s.soup.beam(head + Vec3::new(0., -0.25, -0.5), head + Vec3::new(0., -0.25, 0.5), 0.04, rgb(TIMBER));
        s.soup.beam(last, head - Vec3::Y * 0.2, 0.02, rgb(OPENING));
        last = head - Vec3::Y * 0.2;
    }
    s.soup.beam(last, to, 0.02, rgb(OPENING));
}

/// The cart track down from where the road stops to the yard: two worn
/// ruts with grass between, draped on the ground.
fn track(s: &mut Site, from: [f64; 2], to: [f64; 2]) {
    let (a, b) = (
        Vec2::new(from[0] as f32, from[1] as f32),
        Vec2::new(to[0] as f32, to[1] as f32),
    );
    let len = a.distance(b);
    if len < 20. {
        return;
    }
    let side = (b - a).perp() / len;
    // Stop short of the yard's own paths.
    let n = ((len - 24.) / 4.).ceil().max(1.) as usize;
    let end = a.lerp(b, (len - 24.) / len);
    for k in 0..n {
        let (p, q) = (a.lerp(end, k as f32 / n as f32), a.lerp(end, (k + 1) as f32 / n as f32));
        // The line wanders a little, as a track worn by feet and wheels does.
        let sway = |t: f32| side * ((t * 0.045).sin() * 3.2 + (t * 0.11).sin() * 1.1);
        let (p, q) = (p + sway(k as f32 * 4.), q + sway((k + 1) as f32 * 4.));
        for (off, half, c) in [(-0.8, 0.42, TRACK), (0.8, 0.42, TRACK), (0., 0.38, TURF_DRY)] {
            let corner = |v: Vec2, sgn: f32| {
                let w = v + side * (off + half * sgn);
                Vec3::new(w.x, s.h(w.x as f64, w.y as f64) + 0.09, w.y)
            };
            s.soup.quad([corner(p, -1.), corner(q, -1.), corner(q, 1.), corner(p, 1.)], rgb(c));
        }
    }
}

/// What is left of the haul-up: two rails in the sand and the winch that
/// drew the mast sections up them.
fn rails(s: &mut Site) {
    let (head, sea) = RAILS;
    let o = s.origin;
    let (head, sea) = ([o[0] + head[0], o[1] + head[1]], [o[0] + sea[0], o[1] + sea[1]]);
    let (a, b) = (
        Vec2::new(head[0] as f32, head[1] as f32),
        Vec2::new(sea[0] as f32, sea[1] as f32),
    );
    let along = (b - a).normalize();
    let side = along.perp() * 0.72;
    let n = 30;
    for k in 0..n {
        // The sand has taken some lengths.
        if jitter(k as u32 + 400) < 0.22 {
            continue;
        }
        let (p, q) = (a.lerp(b, k as f32 / n as f32), a.lerp(b, (k + 1) as f32 / n as f32));
        let feed = s.feed;
        let up = |v: Vec2| {
            let y = surface(&feed.ground, v.x as f64, v.y as f64).max(SEA) as f32;
            Vec3::new(v.x, y + 0.07, v.y)
        };
        for sgn in [-1., 1.] {
            s.soup.beam(up(p + side * sgn), up(q + side * sgn), 0.045, rgb(RUST));
        }
        if k % 2 == 0 {
            s.soup.beam(up(p - side * 1.35) - Vec3::Y * 0.04, up(p + side * 1.35) - Vec3::Y * 0.04, 0.09, rgb(TIMBER));
        }
    }
    let w = s.at(head) + Vec3::new(3., 0., 0.4);
    s.soup.boxed(w + Vec3::Y * 0.2, Vec3::new(1.3, 0.2, 1.0), Quat::IDENTITY, rgb(CONCRETE));
    let mut drum = Soup::default();
    drum.drum(Vec3::new(0., -0.7, 0.), 0.55, 1.4, rgb(RUST));
    drum.drum(Vec3::new(0., -0.8, 0.), 0.8, 0.1, rgb(RUST));
    drum.drum(Vec3::new(0., 0.7, 0.), 0.8, 0.1, rgb(RUST));
    s.soup.append(drum, w + Vec3::Y * 1.2, Quat::from_rotation_x(FRAC_PI_2));
    for z in [-0.85, 0.85] {
        s.soup.boxed(w + Vec3::new(0., 0.85, z), Vec3::new(0.3, 0.5, 0.06), Quat::IDENTITY, rgb(STEEL));
    }
}

/// Radar Mast Hill: the stub on its footing, the mast lying downhill in
/// lengths, the roofless hut and the coiled stays.
fn hill(s: &mut Site, at: [f64; 2]) {
    let base = s.at([at[0] - 9., at[1] - 7.]);
    s.soup.prism(base - Vec3::Y * 0.8, 3.2, 1.6, 4, TAU / 8., rgb(CONCRETE));
    let stub = base + Vec3::Y * 0.7;
    lattice(&mut s.soup, stub, stub + Vec3::new(1.4, 5.2, 0.5), 1.25, 3, 0.09, 0);
    // The fall line: the way the ground drops fastest from the footing.
    let mut best = (Vec2::X, f32::MAX);
    for k in 0..16 {
        let dir = Vec2::from_angle(k as f32 / 16. * TAU);
        let y = s.h(at[0] - 9. + (dir.x * 30.) as f64, at[1] - 7. + (dir.y * 30.) as f64);
        if y < best.1 {
            best = (dir, y);
        }
    }
    let mut dir = best.0;
    let mut from = Vec2::new(base.x, base.z) + dir * 6.;
    for k in 0..8 {
        // It broke where it struck: each length lies a little off the last.
        if k == 3 || k == 6 {
            dir = Vec2::from_angle(dir.to_angle() + if k == 3 { 0.16 } else { -0.24 });
            from += dir * 2.4;
        }
        let to = from + dir * 8.5;
        let feed = s.feed;
        let lift = |v: Vec2| {
            let y = surface(&feed.ground, v.x as f64, v.y as f64).max(0.) as f32;
            Vec3::new(v.x, y + 1.15, v.y)
        };
        lattice(&mut s.soup, lift(from), lift(to), 1.2, 3, 0.09, (k % 2) as u32);
        from = to;
    }
    // The hut: four walls, no roof, the rack bolts still in rows.
    let hut = s.at([at[0] + 12., at[1] + 6.]);
    let (hx, hz, wall) = (5.0, 3.6, 2.7);
    s.soup.boxed(hut + Vec3::Y * 0.02, Vec3::new(hx, 0.14, hz), Quat::IDENTITY, rgb(CONCRETE));
    for (c, half) in [
        (Vec3::new(0., wall / 2., -hz), Vec3::new(hx, wall / 2., 0.14)),
        (Vec3::new(-hx, wall / 2., 0.), Vec3::new(0.14, wall / 2., hz)),
        (Vec3::new(hx, wall * 0.36, 0.), Vec3::new(0.14, wall * 0.36, hz)),
        (Vec3::new(-3.1, wall / 2., hz), Vec3::new(1.9, wall / 2., 0.14)),
        (Vec3::new(3.1, wall * 0.42, hz), Vec3::new(1.9, wall * 0.42, 0.14)),
    ] {
        s.soup.boxed(hut + c, half, Quat::IDENTITY, rgb(STAINED));
    }
    for row in 0..3 {
        for k in 0..6 {
            let p = hut + Vec3::new(-3.75 + k as f32 * 1.5, 0.17, -2.2 + row as f32 * 1.8);
            s.soup.boxed(p, Vec3::new(0.1, 0.04, 0.1), Quat::IDENTITY, rgb(RUST));
        }
    }
    // The stays, coiled and hung on the lee wall by whoever keeps the place.
    for k in 0..4 {
        let c = hut + Vec3::new(-3.3 + k as f32 * 2.2, 1.5, -hz - 0.2);
        s.soup.beam(c + Vec3::new(0., 0.65, 0.2), c + Vec3::new(0., 0.65, -0.12), 0.03, rgb(RUST));
        coil(&mut s.soup, c, Vec3::Z, 0.62 + jitter(k) * 0.15, STEEL);
        coil(&mut s.soup, c + Vec3::Z * -0.05, Vec3::Z, 0.5 + jitter(k + 8) * 0.1, OPENING);
    }
    // A bench out of the wind, looking west for the freighter.
    let seat = hut + Vec3::new(0., 0.45, -hz - 1.4);
    s.soup.boxed(seat, Vec3::new(1.2, 0.04, 0.22), Quat::IDENTITY, rgb(TIMBER));
    for x in [-1., 1.] {
        s.soup.boxed(seat + Vec3::new(x, -0.22, 0.), Vec3::new(0.06, 0.22, 0.2), Quat::IDENTITY, rgb(TIMBER));
    }
}

/// A lamp that burns from dusk, in fog, and not by day.
#[derive(Component)]
pub struct DuskLamp(pub f32);

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let d = &feed.data;
    let mut site = Site {
        feed: &feed,
        origin: [0.; 2],
        soup: Soup::default(),
        glow: Soup::default(),
        lamps: vec![],
    };
    if let Some(yard) = d.rooms.iter().find(|r| r.key == "mast-yard") {
        site.origin = [yard.x, yard.y];
        if let [.., from, to] = yard.trail.as_slice() {
            track(&mut site, [from[0], from[1]], [to[0], to[1]]);
        }
        relay_mast(&mut site);
        magazines(&mut site);
        rails(&mut site);
    }
    if let Some(r) = d.rooms.iter().find(|r| r.key == "outpost-radar-mast-hill") {
        hill(&mut site, [r.x, r.y]);
    }
    let Site { soup, glow, lamps, .. } = site;
    commands.spawn((
        Name::new("Mast Landing forms"),
        Mesh3d(meshes.add(soup.mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.95,
            ..default()
        })),
    ));
    commands.spawn((
        Name::new("Mast Landing lamps"),
        Mesh3d(meshes.add(glow.mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            ..default()
        })),
        NotShadowCaster,
    ));
    for (at, c, lumens, range) in lamps {
        commands.spawn((
            Name::new("Mast Landing lamp"),
            PointLight {
                color: color(c),
                intensity: 0.,
                range,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_translation(at),
            DuskLamp(lumens),
        ));
    }
}

pub fn shine(feed: Res<Feed>, view: Res<crate::View>, mut lamps: Query<(&DuskLamp, &mut PointLight)>) {
    let f = &feed.view;
    let dark = view.atmosphere && (solar_elevation(f.minute) < 0.14 || f.weather.fog);
    for (lamp, mut light) in &mut lamps {
        let want = if dark { lamp.0 } else { 0. };
        if light.intensity != want {
            light.intensity = want;
        }
    }
}
