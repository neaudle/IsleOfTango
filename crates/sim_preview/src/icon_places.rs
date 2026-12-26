//! The two places on the hill where the Reach's Icons work.
//!
//! The Lookout is an old gun ring. The gun went long ago; its pivot is a
//! round garden bed now, with more beds in ammunition crates in the lee of the
//! parapet, because the Icon who keeps watch here likes growing things. What
//! is left of the old work is the long rangefinder on its pedestal, built for
//! somebody ten feet tall, with a set of steps so anybody else can look
//! through it too. Behind the ring stand a watch hut with a tall desk and a
//! short one, a signal mast, and a bench for whoever comes up to keep the
//! watch company.
//!
//! The landing ground is where the interceptor comes down: a pad of steel
//! planking laid over the moor, a painted ring worn through in the middle, a
//! windsock, a gear locker, the readiness board and the cones.
//!
//! Each duty of the two rooms has its own spot at one of those things, so
//! what somebody is doing up here can be told by where they stand.
//! Presentation only; the rooms, duties and people are ordinary content.
use crate::infra::Soup;
use crate::mast_landing::DuskLamp;
use crate::{
    Feed,
    scene::{center, color},
    terrain::HillsideGround,
};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::Act;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;

mod homes;
pub use homes::{APRON, PERCH, seated};

pub const LOOKOUT: &str = "reach-lookout";
pub const STRIP: &str = "reach-airstrip";

const CONCRETE: u32 = 0x9a968c;
const STAINED: u32 = 0x7d7a72;
const DARK: u32 = 0x1c1d1f;
const RUST: u32 = 0x6e4630;
const RUST_PALE: u32 = 0x86583c;
const STEEL: u32 = 0x5c6266;
const DRAB: u32 = 0x56603f;
const DRAB_WORN: u32 = 0x6f7654;
const BRASS: u32 = 0xb08d4a;
const GLASS: u32 = 0x9fd6d2;
const TIMBER: u32 = 0x6b5a45;
const TIMBER_PALE: u32 = 0x8e7c61;
const SOIL: u32 = 0x3b3126;
const KALE: u32 = 0x3f6b4a;
const LEAF: u32 = 0x5c8f3e;
const HEATHER: u32 = 0x8d5f84;
const STRAW: u32 = 0xb49c5c;
const ORANGE: u32 = 0xd9662b;
const WHITE: u32 = 0xe6e2d5;
const RED: u32 = 0xa8322c;
const BOARD: u32 = 0x2c3833;
const CANVAS: u32 = 0xb3a680;
const TURF: u32 = 0x5d6446;
const TROD: u32 = 0x777259;
const LAMP: u32 = 0xffc46b;
const BEACON: u32 = 0xff4a3a;
const PILOT: u32 = 0x8dffa0;

/// Radius of the old gun ring's floor.
const RING: f32 = 7.5;
/// Where the ring's middle lies in the Lookout, room-local.
const RING_AT: Vec2 = Vec2::new(11.5, 12.5);
/// Where the crate beds stand along the wall: angles off the seaward line.
const BEDS: [f32; 4] = [-1.35, -0.95, 0.95, 1.35];
/// Half the landing pad, along and across the room.
const PAD: Vec2 = Vec2::new(17., 10.5);
/// How far above the bare ground things stand: on the laid floor.
const STAND: f32 = 0.24;
/// Size of the tiles a ground patch is laid in.
const TILE: f32 = 1.25;
/// A brisk walk on a round, metres an island minute.
const PACE: f32 = 70.;

fn rgb(c: u32) -> [f32; 4] {
    color(c).to_linear().to_f32_array()
}

fn jitter(k: u32) -> f32 {
    let x = k.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    let x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32
}

/// A room's own frame: where it is and which way it is turned.
#[derive(Clone, Copy)]
struct Frame {
    origin: Vec3,
    q: Quat,
    /// Room-local angle of the way the watch looks: toward the nearest sea.
    sea: f32,
}

impl Frame {
    fn flat(&self, p: Vec2) -> Vec3 {
        self.origin + self.q * Vec3::new(p.x, 0., p.y)
    }
    /// Room-local yaw to a world rotation, +x of the piece along `angle`.
    fn turn(&self, angle: f32) -> Quat {
        self.q * Quat::from_rotation_y(-angle)
    }
    /// World heading (as poses carry it) of a room-local direction.
    fn heading(&self, dir: Vec2) -> f64 {
        let w = self.q * Vec3::new(dir.x, 0., dir.y);
        f64::from(w.z.atan2(w.x))
    }
}

struct Plan {
    lookout: Option<Frame>,
    strip: Option<Frame>,
    perch: Option<Frame>,
    apron: Option<Frame>,
}

fn plan(feed: &Feed) -> &'static Plan {
    static PLAN: OnceLock<Plan> = OnceLock::new();
    PLAN.get_or_init(|| {
        let d = &feed.data;
        // Both are set out by the compass, not by the room: the track comes
        // in from the west and goes on south, and they keep clear of it.
        let frame = |key: &str, off: Vec3| {
            let r = d.rooms.iter().find(|r| r.key == key)?;
            let origin = center(r) + off;
            let (dir, _) = crate::landmark::seaward(&feed.ground, origin);
            Some(Frame {
                origin,
                q: Quat::IDENTITY,
                sea: dir.y.atan2(dir.x),
            })
        };
        Plan {
            lookout: frame(LOOKOUT, Vec3::ZERO),
            // The track ends at the pad's north edge.
            strip: frame(STRIP, Vec3::new(0., 0., PAD.y + 1.5)),
            perch: homes::frame(feed, PERCH),
            apron: homes::frame(feed, APRON),
        }
    })
}

fn polar(angle: f32, r: f32) -> Vec2 {
    Vec2::new(angle.cos(), angle.sin()) * r
}

// ---------------------------------------------------------------- spots ----

/// Where the rangefinder's pedestal stands, room-local.
fn rangefinder(f: &Frame) -> Vec2 {
    RING_AT + polar(f.sea, RING - 1.9)
}
/// Middle of the watch hut's floor and the way its open front looks.
fn hut(f: &Frame) -> (Vec2, f32) {
    (RING_AT + polar(f.sea + PI, RING + 6.5), f.sea)
}
fn mast(f: &Frame) -> Vec2 {
    RING_AT + polar(f.sea + 2.35, RING + 4.5)
}
fn bench(f: &Frame) -> (Vec2, f32) {
    let a = f.sea - 2.3;
    (RING_AT + polar(a, RING - 2.4), a + PI)
}
/// The charging post at the Lookout: beside the hut, on the mast's side.
fn lookout_dock(f: &Frame) -> Vec2 {
    let (mid, front) = hut(f);
    mid + polar(front, 1.).perp() * -6.2 + polar(front, 1.2)
}
/// The charging post at the landing ground, behind the board.
const STRIP_DOCK: Vec2 = Vec2::new(-PAD.x - 4.6, 9.2);
/// The gear locker on the landing ground and the way its doors open.
const LOCKER: Vec2 = Vec2::new(-PAD.x - 3.4, -6.5);
const BOARD_AT: Vec2 = Vec2::new(-PAD.x - 3.2, 4.5);
const SOCK: Vec2 = Vec2::new(PAD.x + 2.5, -PAD.y - 1.5);

/// A stop on a round: where, which way to look, and how long to stay.
struct Stop(Vec2, Vec2, f32);

/// Somebody walking a closed round of stops, `t` island minutes into it.
/// Returns the room-local place, the way they face and whether they walk.
fn round(stops: &[Stop], t: f32) -> (Vec2, Vec2, bool) {
    let n = stops.len();
    let leg = |k: usize| stops[k].0.distance(stops[(k + 1) % n].0) / PACE;
    let cycle: f32 = (0..n).map(|k| stops[k].2 + leg(k)).sum();
    let mut t = t.rem_euclid(cycle.max(0.01));
    for k in 0..n {
        if t < stops[k].2 {
            return (stops[k].0, stops[k].1, false);
        }
        t -= stops[k].2;
        let walk = leg(k);
        if t < walk {
            let (a, b) = (stops[k].0, stops[(k + 1) % n].0);
            return (a.lerp(b, t / walk.max(1e-4)), (b - a).normalize_or(Vec2::X), true);
        }
        t -= walk;
    }
    (stops[0].0, stops[0].1, false)
}

/// Where a duty of the Lookout or the landing ground puts whoever is doing
/// it. `None` leaves them to the room's ordinary standing places.
pub fn pose(feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let d = &feed.data;
    let a = feed.view.poses.get(i)?;
    if a.activity_spot.is_some() || a.seat.is_some() {
        return None;
    }
    if let Some(home) = homes::pose(feed, i) {
        return Some(home);
    }
    if a.act == Act::Service && d.people[i].machine.is_some() {
        return docked(feed, i);
    }
    if !matches!(a.act, Act::Work | Act::Assist) {
        return visitor(feed, i);
    }
    if a.order.is_some() || a.hand_object.is_some() {
        return None;
    }
    let room = d.rooms[a.room].key.as_str();
    let plan = plan(feed);
    let Some(duty) = a.duty.map(|k| d.duties[k].key.as_str()) else {
        return None;
    };
    let icon = d.people[i].machine.is_some();
    // People sharing a duty stand side by side, not inside one another.
    let rank = feed
        .view
        .poses
        .iter()
        .take(i)
        .filter(|p| p.room == a.room && p.duty == a.duty && matches!(p.act, Act::Work | Act::Assist))
        .count() as f32;
    let t = (feed.view.visual_time() - a.start as f64) as f32;
    let (f, (at, look, walking)) = match (room, duty) {
        (LOOKOUT, "reach-lookout-watch") => {
            let f = plan.lookout.as_ref()?;
            let out = polar(f.sea, 1.);
            let side = out.perp();
            // An Icon has the eyepiece; anybody else the steps beside it.
            let at = if icon && rank == 0. {
                rangefinder(f) - out * 1.5
            } else {
                rangefinder(f) - out * 0.4 - side * (3.4 + 1.2 * rank)
            };
            (f, (at, out, false))
        }
        (LOOKOUT, "reach-lookout-optics") => {
            let f = plan.lookout.as_ref()?;
            let out = polar(f.sea, 1.);
            let side = out.perp();
            // One end of the tube, cloth in hand, then the other.
            let stops = [
                Stop(rangefinder(f) - side * 2.5 - out * 1.2, out, 6.),
                Stop(rangefinder(f) - out * 1.5, out, 3.),
                Stop(rangefinder(f) + side * 2.5 - out * 1.2, out, 6.),
            ];
            (f, round(&stops, t + rank * 5.))
        }
        (LOOKOUT, "reach-lookout-report") => {
            let f = plan.lookout.as_ref()?;
            let (mid, front) = hut(f);
            let out = polar(front, 1.);
            let side = out.perp();
            // The tall desk is the Icon's, the short one beside it everyone else's.
            let at = if icon {
                mid - side * 1.1 - out * 0.3
            } else {
                mid + side * (1.3 + 0.9 * rank) - out * 0.5
            };
            (f, (at, -out, false))
        }
        (LOOKOUT, "reach-lookout-perimeter") => {
            let f = plan.lookout.as_ref()?;
            let stops: Vec<Stop> = (0..8)
                .map(|k| {
                    let a = f.sea + k as f32 / 8. * TAU;
                    Stop(RING_AT + polar(a, RING + 2.6), polar(a, 1.), if k % 2 == 0 { 2.5 } else { 0.4 })
                })
                .collect();
            (f, round(&stops, t + rank * 4.))
        }
        (LOOKOUT, "reach-lookout-garden") => {
            let f = plan.lookout.as_ref()?;
            // From the can to each bed in turn, and a while at the round one.
            let can = RING_AT + polar(f.sea + 2.2, 3.1);
            let mut stops = vec![Stop(can + polar(f.sea + 2.2, -1.2), polar(f.sea + 2.2, 1.), 0.7)];
            for (k, off) in BEDS.into_iter().enumerate() {
                let a = f.sea + off;
                stops.push(Stop(RING_AT + polar(a, RING - 2.6), polar(a, 1.), 2.2));
                if k == 1 {
                    let near = f.sea + PI * 0.75;
                    stops.push(Stop(RING_AT + polar(near, 3.4), -polar(near, 1.), 3.5));
                }
            }
            (f, round(&stops, t + rank * 4.))
        }
        (STRIP, "reach-airstrip-sweep") => {
            let f = plan.strip.as_ref()?;
            // Up one lane and down the next, stopping to pick something up.
            let mut stops = vec![];
            for (k, z) in [-7.5f32, -2.5, 2.5, 7.5].into_iter().enumerate() {
                let (from, to) = if k % 2 == 0 { (-1., 1.) } else { (1., -1.) };
                stops.push(Stop(Vec2::new(from * (PAD.x - 2.), z), Vec2::new(to, 0.), 0.3));
                stops.push(Stop(Vec2::new(to * 4. * jitter(k as u32 + 3), z), Vec2::new(0., 1.), 1.2));
                stops.push(Stop(Vec2::new(to * (PAD.x - 2.), z), Vec2::new(to, 0.), 0.3));
            }
            (f, round(&stops, t + rank * 3.))
        }
        (STRIP, "reach-airstrip-gear") => {
            let f = plan.strip.as_ref()?;
            (f, (LOCKER + Vec2::new(2.7, -0.6 + 1.2 * rank), Vec2::NEG_X, false))
        }
        (STRIP, "reach-airstrip-ready") => {
            let f = plan.strip.as_ref()?;
            (f, (BOARD_AT + Vec2::new(1.5, -0.4 + 1.1 * rank), Vec2::NEG_X, false))
        }
        (STRIP, "reach-airstrip-cones") => {
            let f = plan.strip.as_ref()?;
            // From the stack by the locker out along the edge and back.
            let stack = LOCKER + Vec2::new(2.2, 2.4);
            let mut stops = vec![Stop(stack, Vec2::NEG_X, 0.8)];
            for k in 0..4 {
                let x = -PAD.x + 4. + 9. * k as f32;
                stops.push(Stop(Vec2::new(x, PAD.y + 0.9), Vec2::new(0., 1.), 0.9));
            }
            (f, round(&stops, t + rank * 2.))
        }
        _ => return None,
    };
    let w = f.flat(at);
    let y = feed.ground.reach_walk_height(w.x.into(), w.z.into(), w.y);
    Some((w.with_y(y), Some(f.heading(look)), walking))
}

/// An Icon plugged in at the post where it works: its back to the post,
/// still looking the way the work lies.
fn docked(feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let d = &feed.data;
    let a = &feed.view.poses[i];
    let plan = plan(feed);
    let (f, at, look) = match d.rooms[a.room].key.as_str() {
        LOOKOUT => {
            let f = plan.lookout.as_ref()?;
            let out = polar(f.sea, 1.);
            (f, lookout_dock(f) + out * 1.8, out)
        }
        STRIP => (plan.strip.as_ref()?, STRIP_DOCK + Vec2::new(1.8, 0.), Vec2::X),
        _ => return None,
    };
    let w = f.flat(at);
    let y = feed.ground.reach_walk_height(w.x.into(), w.z.into(), w.y);
    Some((w.with_y(y), Some(f.heading(look)), false))
}

/// Somebody who has come up to the Lookout and is not working: the first
/// few lean at the wall either side of the rangefinder and look out, the
/// next stand by the bench looking at the garden. Past that the room's
/// ordinary places take over.
fn visitor(feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let d = &feed.data;
    let a = &feed.view.poses[i];
    if d.rooms[a.room].key != LOOKOUT || matches!(a.act, Act::Travel | Act::Sleep | Act::Wake) {
        return None;
    }
    let f = plan(feed).lookout.as_ref()?;
    let rank = feed
        .view
        .poses
        .iter()
        .take(i)
        .filter(|p| {
            p.room == a.room
                && !matches!(p.act, Act::Travel | Act::Sleep | Act::Wake | Act::Work | Act::Assist)
                && p.activity_spot.is_none()
                && p.seat.is_none()
        })
        .count();
    let (at, look) = match rank {
        0..4 => {
            let angle = f.sea + [0.66, 0.8, -0.66, -0.8][rank];
            (RING_AT + polar(angle, RING - 0.75), polar(angle, 1.))
        }
        4..7 => {
            let (seat, look) = bench(f);
            let along = polar(look, 1.).perp();
            let at = seat + polar(look, 0.75) + along * (rank as f32 - 5.) * 1.1;
            (at, polar(look, 1.))
        }
        _ => return None,
    };
    let w = f.flat(at);
    let y = feed.ground.reach_walk_height(w.x.into(), w.z.into(), w.y);
    Some((w.with_y(y), Some(f.heading(look)), false))
}

// ---------------------------------------------------------------- build ----

struct Site<'a> {
    feed: &'a Feed,
    drawn: &'a HillsideGround,
    f: Frame,
    soup: Soup,
    glow: Soup,
    lamps: Vec<(Vec3, u32, f32, f32)>,
}

impl Site<'_> {
    /// The ground as it is drawn under a world point.
    fn h(&self, x: f32, z: f32) -> f32 {
        crate::terrain::drawn_surface(&self.feed.ground, self.drawn, x as f64, z as f64) as f32
    }
    /// A room-local point, on the ground.
    fn at(&self, p: Vec2) -> Vec3 {
        let w = self.f.flat(p);
        w.with_y(self.h(w.x, w.z))
    }
    /// A convex patch laid on the ground in metre tiles, so that it follows
    /// the slope and the fine relief under it.
    fn pave(&mut self, corners: &[Vec2], lift: f32, c: u32) {
        // Corners counter-clockwise, whichever way round they were given.
        let area: f32 = (0..corners.len())
            .map(|k| corners[k].perp_dot(corners[(k + 1) % corners.len()]))
            .sum();
        let poly: Vec<Vec2> = if area < 0. {
            corners.iter().rev().copied().collect()
        } else {
            corners.to_vec()
        };
        let lo = poly.iter().copied().reduce(Vec2::min).unwrap();
        let hi = poly.iter().copied().reduce(Vec2::max).unwrap();
        let (nx, nz) = (
            ((hi.x - lo.x) / TILE).ceil().max(1.) as usize,
            ((hi.y - lo.y) / TILE).ceil().max(1.) as usize,
        );
        let mut tris = vec![];
        for j in 0..nz {
            for i in 0..nx {
                let a = lo + Vec2::new(i as f32, j as f32) * TILE;
                let mut cell = vec![a, a + Vec2::X * TILE, a + Vec2::ONE * TILE, a + Vec2::Y * TILE];
                for k in 0..poly.len() {
                    let (from, edge) = (poly[k], poly[(k + 1) % poly.len()] - poly[k]);
                    let side = |p: Vec2| edge.perp_dot(p - from);
                    let mut next = vec![];
                    for n in 0..cell.len() {
                        let (p, q) = (cell[n], cell[(n + 1) % cell.len()]);
                        let (dp, dq) = (side(p), side(q));
                        if dp >= 0. {
                            next.push(p);
                        }
                        if (dp < 0. && dq > 0.) || (dp > 0. && dq < 0.) {
                            next.push(p.lerp(q, dp / (dp - dq)));
                        }
                    }
                    cell = next;
                    if cell.len() < 3 {
                        break;
                    }
                }
                for k in 1..cell.len().saturating_sub(1) {
                    // Local x, z is right-handed seen from below: turn it over.
                    for p in [cell[0], cell[k + 1], cell[k]] {
                        tris.push((self.at(p) + Vec3::Y * lift).to_array());
                    }
                }
            }
        }
        self.soup.tris(&tris, rgb(c));
    }
    /// Worn ground with a ragged edge: wedges of uneven reach about `mid`.
    fn worn(&mut self, mid: Vec2, r: f32, seed: u32, lift: f32, c: u32) {
        let n = 26;
        let reach = |k: usize| r * (0.82 + 0.3 * jitter(seed + (k % n) as u32));
        for k in 0..n {
            let (a0, a1) = (k as f32 / n as f32 * TAU, (k + 1) as f32 / n as f32 * TAU);
            self.pave(&[mid, mid + polar(a0, reach(k)), mid + polar(a1, reach(k + 1))], lift, c);
        }
    }
    /// A box standing on the ground at a room-local point: half extents,
    /// its +x turned to room-local `angle`, raised `up` off the ground.
    fn block(&mut self, p: Vec2, up: f32, half: Vec3, angle: f32, c: u32) {
        let base = self.at(p) + Vec3::Y * STAND;
        self.soup
            .boxed(base + Vec3::Y * (up + half.y), half, self.f.turn(angle), rgb(c));
    }
    /// A built piece, made about its own origin, set on the ground.
    fn set(&mut self, piece: Soup, p: Vec2, angle: f32) {
        let base = self.at(p) + Vec3::Y * STAND;
        self.soup.append(piece, base, self.f.turn(angle));
    }
    fn lamp(&mut self, at: Vec3, c: u32, lumens: f32, range: f32) {
        self.glow.boxed(at, Vec3::splat(0.11), Quat::IDENTITY, rgb(c));
        self.lamps.push((at, c, lumens, range));
    }
}

/// Leaves standing in a bed: `n` tufts scattered over a half-extent.
fn plants(soup: &mut Soup, half: Vec2, top: f32, n: u32, seed: u32, kinds: &[u32]) {
    for k in 0..n {
        let (u, v) = (jitter(seed + k * 3) * 2. - 1., jitter(seed + k * 3 + 1) * 2. - 1.);
        let size = 0.16 + 0.14 * jitter(seed + k * 3 + 2);
        let c = kinds[(k as usize + seed as usize) % kinds.len()];
        let at = Vec3::new(u * (half.x - 0.2), top, v * (half.y - 0.2));
        soup.prism(at, size, size * 1.6, 5, jitter(seed + k) * TAU, rgb(c));
        soup.prism(
            at + Vec3::Y * size * 1.2,
            size * 0.62,
            size * 0.9,
            5,
            jitter(seed + k + 9) * TAU,
            rgb(c),
        );
    }
}

/// A raised bed in an old ammunition crate, about its own middle.
fn crate_bed(seed: u32, kinds: &[u32]) -> Soup {
    let mut s = Soup::default();
    let half = Vec3::new(1.15, 0.3, 0.5);
    s.boxed(Vec3::Y * half.y, half, Quat::IDENTITY, rgb(DRAB));
    // Rope handles, a stencilled band and the soil.
    for side in [-1., 1.] {
        s.boxed(
            Vec3::new(side * (half.x + 0.03), 0.38, 0.),
            Vec3::new(0.03, 0.05, 0.22),
            Quat::IDENTITY,
            rgb(CANVAS),
        );
    }
    s.boxed(
        Vec3::new(0., 0.36, half.z + 0.005),
        Vec3::new(0.5, 0.07, 0.01),
        Quat::IDENTITY,
        rgb(STRAW),
    );
    s.boxed(
        Vec3::Y * 0.6,
        Vec3::new(half.x - 0.07, 0.02, half.z - 0.07),
        Quat::IDENTITY,
        rgb(SOIL),
    );
    plants(&mut s, Vec2::new(half.x, half.z), 0.6, 9, seed, kinds);
    s
}

/// A watering can for hands a metre across.
fn watering_can() -> Soup {
    let mut s = Soup::default();
    s.prism(Vec3::ZERO, 0.42, 0.85, 10, 0., rgb(STEEL));
    s.prism(Vec3::Y * 0.85, 0.44, 0.05, 10, 0., rgb(RUST));
    s.beam(Vec3::new(0.36, 0.25, 0.), Vec3::new(1.05, 0.95, 0.), 0.06, rgb(STEEL));
    s.prism(Vec3::new(1.05, 0.9, 0.), 0.14, 0.1, 8, 0., rgb(BRASS));
    // The handle over the top.
    s.beam(Vec3::new(-0.4, 0.5, 0.), Vec3::new(-0.62, 0.9, 0.), 0.035, rgb(STEEL));
    s.beam(Vec3::new(-0.62, 0.9, 0.), Vec3::new(-0.2, 1.25, 0.), 0.035, rgb(STEEL));
    s.beam(Vec3::new(-0.2, 1.25, 0.), Vec3::new(0.25, 0.92, 0.), 0.035, rgb(STEEL));
    s
}

/// The long rangefinder: a pedestal and a tube five and a half metres
/// across, eyepieces at an Icon's eye height. +x is the way it looks.
fn rangefinder_piece() -> Soup {
    let mut s = Soup::default();
    let eye = 2.75;
    s.prism(Vec3::ZERO, 0.75, 0.22, 10, 0., rgb(STAINED));
    s.prism(Vec3::Y * 0.22, 0.34, eye - 0.75, 10, 0., rgb(DRAB));
    s.prism(Vec3::Y * (eye - 0.53), 0.46, 0.16, 10, 0., rgb(BRASS));
    // The cradle and the tube across it.
    s.boxed(
        Vec3::Y * (eye - 0.22),
        Vec3::new(0.3, 0.16, 0.55),
        Quat::IDENTITY,
        rgb(DRAB),
    );
    let half = 2.75;
    s.boxed(Vec3::Y * eye, Vec3::new(0.2, 0.2, half), Quat::IDENTITY, rgb(DRAB_WORN));
    for side in [-1., 1.] {
        // The lens housings at the ends, turned to look forward.
        s.boxed(
            Vec3::new(0.12, eye, side * half),
            Vec3::new(0.36, 0.28, 0.28),
            Quat::IDENTITY,
            rgb(DRAB),
        );
        s.boxed(
            Vec3::new(0.49, eye, side * half),
            Vec3::new(0.012, 0.19, 0.19),
            Quat::IDENTITY,
            rgb(GLASS),
        );
        s.boxed(
            Vec3::new(0.5, eye + 0.3, side * half),
            Vec3::new(0.22, 0.02, 0.3),
            Quat::IDENTITY,
            rgb(DARK),
        );
        // Worn brass bands.
        s.boxed(
            Vec3::new(0., eye, side * 1.3),
            Vec3::new(0.215, 0.215, 0.05),
            Quat::IDENTITY,
            rgb(BRASS),
        );
        // The eyepieces, a pair, either side of the middle.
        s.beam(
            Vec3::new(-0.15, eye, side * 0.17),
            Vec3::new(-0.52, eye - 0.06, side * 0.17),
            0.055,
            rgb(DARK),
        );
    }
    // A training wheel on the pedestal.
    s.prism(Vec3::new(-0.42, 1.55, 0.), 0.05, 0.05, 6, 0., rgb(BRASS));
    s.boxed(
        Vec3::new(-0.48, 1.58, 0.),
        Vec3::new(0.02, 0.2, 0.2),
        Quat::from_rotation_x(0.6),
        rgb(BRASS),
    );
    s
}

/// Steps and a small deck beside the rangefinder, so that somebody of
/// ordinary height can reach a second, lower pair of glasses.
fn viewing_steps() -> Soup {
    let mut s = Soup::default();
    for k in 0..3 {
        let y = 0.24 * (k + 1) as f32;
        s.boxed(
            Vec3::new(-1.3 + 0.36 * k as f32, y - 0.04, 0.),
            Vec3::new(0.2, 0.04, 0.55),
            Quat::IDENTITY,
            rgb(TIMBER_PALE),
        );
    }
    s.boxed(Vec3::new(0., 0.72, 0.), Vec3::new(0.62, 0.05, 0.62), Quat::IDENTITY, rgb(TIMBER_PALE));
    for (x, z) in [(-0.55, -0.55), (0.55, -0.55), (-0.55, 0.55), (0.55, 0.55)] {
        s.boxed(Vec3::new(x, 0.36, z), Vec3::new(0.05, 0.36, 0.05), Quat::IDENTITY, rgb(TIMBER));
    }
    // A rail and the small glasses on their own post.
    for z in [-0.58, 0.58] {
        s.boxed(Vec3::new(0.58, 1.25, z), Vec3::new(0.035, 0.5, 0.035), Quat::IDENTITY, rgb(TIMBER));
    }
    s.boxed(Vec3::new(0.58, 1.72, 0.), Vec3::new(0.04, 0.035, 0.62), Quat::IDENTITY, rgb(TIMBER));
    s.boxed(Vec3::new(0.45, 1.95, 0.), Vec3::new(0.16, 0.07, 0.13), Quat::IDENTITY, rgb(DRAB));
    s.boxed(Vec3::new(0.45, 1.8, 0.), Vec3::new(0.03, 0.1, 0.03), Quat::IDENTITY, rgb(STEEL));
    s
}

/// The watch hut: three walls and a turfed roof high enough for an Icon to
/// stand under. +x is the open front.
fn hut_piece(glow: &mut Vec<Vec3>) -> Soup {
    let mut s = Soup::default();
    let (hw, hd, front, back) = (3.4, 2.3, 4.7, 3.9);
    // The back wall and the two ends, boarded.
    for k in 0..9 {
        let z = -hw + (k as f32 + 0.5) * (2. * hw / 9.);
        s.boxed(
            Vec3::new(-hd, back / 2., z),
            Vec3::new(0.07, back / 2., hw / 9. - 0.015),
            Quat::IDENTITY,
            rgb(if k % 3 == 1 { TIMBER_PALE } else { TIMBER }),
        );
    }
    for side in [-1., 1.] {
        for k in 0..6 {
            let x = -hd + (k as f32 + 0.5) * (2. * hd / 6.);
            let h = back + (front - back) * (k as f32 + 0.5) / 6.;
            s.boxed(
                Vec3::new(x, h / 2., side * hw),
                Vec3::new(hd / 6. - 0.015, h / 2., 0.07),
                Quat::IDENTITY,
                rgb(if k % 2 == 0 { TIMBER } else { TIMBER_PALE }),
            );
        }
        // The front posts, old rail.
        s.boxed(
            Vec3::new(hd, front / 2., side * hw),
            Vec3::new(0.11, front / 2., 0.11),
            Quat::IDENTITY,
            rgb(RUST),
        );
    }
    // The roof, pitched to the back, turfed.
    let pitch = ((front - back) / (2. * hd)).atan();
    let roof = Quat::from_rotation_z(pitch);
    let mid = Vec3::new(0., (front + back) / 2. + 0.1, 0.);
    s.boxed(mid, Vec3::new(hd + 0.6, 0.07, hw + 0.45), roof, rgb(RUST_PALE));
    s.boxed(
        mid + Vec3::Y * 0.14,
        Vec3::new(hd + 0.45, 0.08, hw + 0.3),
        roof,
        rgb(TURF),
    );
    // A boarded floor.
    s.boxed(Vec3::Y * 0.05, Vec3::new(hd, 0.05, hw), Quat::IDENTITY, rgb(TIMBER_PALE));
    // The tall desk against the back wall, with the log open on it.
    s.boxed(Vec3::new(-hd + 0.55, 1.86, -1.1), Vec3::new(0.45, 0.06, 1.0), Quat::IDENTITY, rgb(TIMBER_PALE));
    for z in [-1.95, -0.25] {
        s.boxed(Vec3::new(-hd + 0.55, 0.9, z), Vec3::new(0.4, 0.9, 0.06), Quat::IDENTITY, rgb(TIMBER));
    }
    s.boxed(
        Vec3::new(-hd + 0.6, 1.95, -1.1),
        Vec3::new(0.28, 0.03, 0.42),
        Quat::from_rotation_z(-0.12),
        rgb(WHITE),
    );
    s.boxed(Vec3::new(-hd + 0.6, 1.985, -1.1), Vec3::new(0.28, 0.012, 0.012), Quat::from_rotation_z(-0.12), rgb(RED));
    // The short desk and a stool, for everyone else.
    s.boxed(Vec3::new(-hd + 0.45, 0.78, 1.5), Vec3::new(0.36, 0.04, 0.8), Quat::IDENTITY, rgb(TIMBER_PALE));
    for z in [0.8, 2.2] {
        s.boxed(Vec3::new(-hd + 0.45, 0.37, z), Vec3::new(0.3, 0.37, 0.04), Quat::IDENTITY, rgb(TIMBER));
    }
    s.boxed(Vec3::new(-hd + 0.5, 0.86, 1.5), Vec3::new(0.2, 0.025, 0.3), Quat::IDENTITY, rgb(WHITE));
    s.prism(Vec3::new(-hd + 1.35, 0., 1.5), 0.2, 0.46, 8, 0., rgb(TIMBER));
    // A kettle on a small stove, its pipe out through the roof.
    s.prism(Vec3::new(-hd + 0.5, 0.1, 2.85), 0.3, 0.62, 8, 0., rgb(DARK));
    s.prism(Vec3::new(-hd + 0.5, 0.72, 2.85), 0.15, 0.2, 8, 0., rgb(STEEL));
    s.prism(Vec3::new(-hd + 0.28, 0.72, 3.02), 0.06, back - 0.3, 6, 0., rgb(DARK));
    // A chart of the coast pinned to the back wall, and a lamp under the eave.
    s.boxed(Vec3::new(-hd + 0.09, 2.9, 0.4), Vec3::new(0.01, 0.55, 0.9), Quat::IDENTITY, rgb(CANVAS));
    s.boxed(Vec3::new(-hd + 0.1, 2.95, 0.3), Vec3::new(0.01, 0.3, 0.5), Quat::IDENTITY, rgb(GLASS));
    glow.push(Vec3::new(hd - 0.5, front - 0.55, 0.));
    s.boxed(Vec3::new(hd - 0.5, front - 0.3, 0.), Vec3::new(0.015, 0.2, 0.015), Quat::IDENTITY, rgb(DARK));
    s
}

/// The signal mast: a spar with a yard, stays and streamers flown from it.
fn mast_piece(top_lamp: &mut Vec3) -> Soup {
    let mut s = Soup::default();
    let h = 11.5;
    s.prism(Vec3::ZERO, 0.5, 0.35, 8, 0., rgb(STAINED));
    s.prism(Vec3::ZERO, 0.16, h, 8, 0., rgb(TIMBER_PALE));
    s.prism(Vec3::Y * 2.2, 0.17, 0.9, 8, 0., rgb(WHITE));
    s.beam(Vec3::new(0., h - 2.6, -2.4), Vec3::new(0., h - 2.6, 2.4), 0.07, rgb(TIMBER));
    for side in [-1., 1.] {
        s.beam(Vec3::new(0., h - 0.8, 0.), Vec3::new(0., h - 2.6, side * 2.3), 0.015, rgb(DARK));
        // Stays to the ground.
        s.beam(Vec3::new(0., h - 3., 0.), Vec3::new(side * 3.6, 0.05, side * 1.2), 0.018, rgb(DARK));
        s.beam(Vec3::new(0., h - 3., 0.), Vec3::new(side * -1.4, 0.05, side * 3.6), 0.018, rgb(DARK));
    }
    // Streamers standing out in the wind, each a run of short lengths.
    for (k, (z, c, len)) in [(-2.1, ORANGE, 9), (-1.2, WHITE, 6), (1.4, RED, 8), (2.2, STRAW, 5)]
        .into_iter()
        .enumerate()
    {
        let mut at = Vec3::new(0., h - 2.75, z);
        for n in 0..len {
            let wave = (n as f32 * 1.1 + k as f32 * 1.7).sin();
            let next = at + Vec3::new(0.5, -0.07 - 0.03 * n as f32 + 0.05 * wave, 0.09 * wave);
            let mid = (at + next) / 2.;
            let dir = (next - at).normalize();
            s.boxed(
                mid,
                Vec3::new(0.26, 0.11 - 0.008 * n as f32, 0.012),
                Quat::from_rotation_arc(Vec3::X, dir),
                rgb(c),
            );
            at = next;
        }
    }
    // Cups for the wind, and the lamp.
    for k in 0..3 {
        let a = k as f32 / 3. * TAU;
        let arm = Vec3::new(a.cos(), 0., a.sin()) * 0.45;
        s.beam(Vec3::Y * (h + 0.25), Vec3::Y * (h + 0.25) + arm, 0.015, rgb(STEEL));
        s.prism(Vec3::Y * (h + 0.19) + arm, 0.08, 0.12, 6, 0., rgb(STEEL));
    }
    *top_lamp = Vec3::Y * (h + 0.55);
    s.prism(Vec3::Y * h, 0.05, 0.5, 6, 0., rgb(STEEL));
    s
}

/// A charging post for an Icon: a plinth, a pillar taller than a person, a
/// hooded socket at an Icon's hip and the cable it hands itself. +x is the
/// side the Icon stands on. Returns where its pilot lamp is.
fn dock_piece(lamp: &mut Vec3) -> Soup {
    let mut s = Soup::default();
    s.boxed(Vec3::Y * 0.12, Vec3::new(0.7, 0.12, 0.7), Quat::IDENTITY, rgb(STAINED));
    s.boxed(Vec3::Y * 1.5, Vec3::new(0.16, 1.3, 0.22), Quat::IDENTITY, rgb(DRAB));
    // The socket box under its hood.
    s.boxed(Vec3::new(0.14, 2.1, 0.), Vec3::new(0.2, 0.3, 0.3), Quat::IDENTITY, rgb(STEEL));
    s.boxed(
        Vec3::new(0.25, 2.5, 0.),
        Vec3::new(0.36, 0.03, 0.4),
        Quat::from_rotation_z(-0.3),
        rgb(RUST_PALE),
    );
    s.boxed(Vec3::new(0.35, 2.1, 0.), Vec3::new(0.012, 0.16, 0.16), Quat::IDENTITY, rgb(DARK));
    // The cable, hung in a loop on its hook.
    let hang = [
        Vec3::new(0.3, 1.95, 0.2),
        Vec3::new(0.42, 1.3, 0.34),
        Vec3::new(0.38, 0.9, 0.42),
        Vec3::new(0.2, 1.25, 0.46),
        Vec3::new(0.12, 1.75, 0.36),
    ];
    for w in hang.windows(2) {
        s.beam(w[0], w[1], 0.035, rgb(DARK));
    }
    s.boxed(Vec3::new(0.12, 1.8, 0.36), Vec3::new(0.05, 0.09, 0.05), Quat::IDENTITY, rgb(ORANGE));
    // The feed, down from the line.
    s.beam(Vec3::new(-0.1, 2.8, 0.), Vec3::new(-0.1, 4.3, 0.), 0.03, rgb(DARK));
    s.boxed(Vec3::new(-0.1, 4.35, 0.), Vec3::new(0.3, 0.03, 0.03), Quat::IDENTITY, rgb(TIMBER));
    // Yellow chevrons low on the pillar, mostly worn off.
    for k in 0..3 {
        s.boxed(
            Vec3::new(0.165, 0.5 + 0.22 * k as f32, 0.),
            Vec3::new(0.004, 0.05, 0.2),
            Quat::from_rotation_x(0.5),
            rgb(STRAW),
        );
    }
    *lamp = Vec3::new(0.18, 2.62, 0.);
    s
}

/// A driftwood bench, +x the way the sitter looks.
fn bench_piece(len: f32) -> Soup {
    let mut s = Soup::default();
    s.boxed(Vec3::new(0., 0.45, 0.), Vec3::new(0.24, 0.045, len / 2.), Quat::IDENTITY, rgb(TIMBER_PALE));
    for side in [-1., 1.] {
        s.boxed(
            Vec3::new(0., 0.2, side * (len / 2. - 0.3)),
            Vec3::new(0.2, 0.2, 0.09),
            Quat::IDENTITY,
            rgb(STAINED),
        );
    }
    s
}

/// Stand a charging post, its pilot lamp lit green, on worn ground.
fn dock(p: &mut Site, at: Vec2, angle: f32) {
    p.worn(at + polar(angle, 1.2), 2.4, 400 + at.x as u32, 0.2, TROD);
    let mut lamp = Vec3::ZERO;
    let piece = dock_piece(&mut lamp);
    let base = p.at(at) + Vec3::Y * STAND;
    let turn = p.f.turn(angle);
    p.glow
        .boxed(base + turn * lamp, Vec3::splat(0.045), Quat::IDENTITY, rgb(PILOT));
    p.set(piece, at, angle);
}

fn lookout(p: &mut Site) {
    let sea = p.f.sea;
    // The trodden way in from the track, and the worn ground round the ring.
    p.worn(RING_AT, RING + 2.6, 5, 0.2, TROD);
    let (mid, _) = hut(&p.f);
    p.worn(mid, 5.2, 50, 0.2, TROD);
    // The ring's floor: old concrete in stained wedges.
    let wedges = 12;
    for k in 0..wedges {
        let (a0, a1) = (k as f32 / wedges as f32 * TAU, (k + 1) as f32 / wedges as f32 * TAU);
        let tone = if jitter(k as u32 + 40) < 0.4 { STAINED } else { CONCRETE };
        p.pave(&[RING_AT, RING_AT + polar(a0, RING), RING_AT + polar(a1, RING)], 0.27, tone);
    }
    // The parapet: a low wall round the seaward side, broken at one end.
    let n = 18;
    for k in 0..n {
        let a = sea - 1.9 + 3.8 * (k as f32 + 0.5) / n as f32;
        let height = if k == 0 { 0.45 } else if k == 1 { 0.75 } else { 1.05 };
        let tone = if jitter(k as u32 + 7) < 0.35 { STAINED } else { CONCRETE };
        p.block(
            RING_AT + polar(a, RING + 0.35),
            -0.25,
            Vec3::new(0.42, (height + 0.25) / 2., (RING + 0.35) * 3.8 / n as f32 / 2. + 0.04),
            a,
            tone,
        );
        // A coping worn pale, where arms have rested.
        if k > 1 {
            p.block(
                RING_AT + polar(a, RING + 0.35),
                height,
                Vec3::new(0.48, 0.04, (RING + 0.35) * 3.8 / n as f32 / 2. + 0.04),
                a,
                WHITE,
            );
        }
    }
    // The gun's pivot, a ring of rusted steel, now a round bed.
    let mut bed = Soup::default();
    bed.prism(Vec3::ZERO, 2.1, 0.42, 16, 0., rgb(RUST));
    bed.prism(Vec3::Y * 0.42, 1.92, 0.05, 16, 0., rgb(SOIL));
    for k in 0..16 {
        let a = k as f32 / 16. * TAU;
        bed.prism(Vec3::new(a.cos() * 2.3, 0., a.sin() * 2.3), 0.09, 0.2, 6, 0., rgb(RUST_PALE));
    }
    // Kale in rings, heather in the middle, a stake with a tag.
    for ring in 0..3 {
        let (r, count) = ([1.6, 1.05, 0.45][ring], [14, 9, 4][ring]);
        for k in 0..count {
            let a = k as f32 / count as f32 * TAU + ring as f32 * 0.4;
            let c = [KALE, LEAF, HEATHER][ring];
            let size = 0.2 + 0.08 * jitter(k as u32 + ring as u32 * 31);
            let at = Vec3::new(a.cos() * r, 0.47, a.sin() * r);
            bed.prism(at, size, size * 1.5, 5, a, rgb(c));
            bed.prism(at + Vec3::Y * size * 1.2, size * 0.6, size * 0.8, 5, a + 0.6, rgb(c));
        }
    }
    bed.boxed(Vec3::new(1.2, 0.8, 1.2), Vec3::new(0.02, 0.36, 0.02), Quat::IDENTITY, rgb(TIMBER_PALE));
    bed.boxed(Vec3::new(1.2, 1.1, 1.2), Vec3::new(0.12, 0.08, 0.012), Quat::IDENTITY, rgb(WHITE));
    p.set(bed, RING_AT, 0.);
    p.set(watering_can(), RING_AT + polar(sea + 2.2, 3.1), sea + 0.9);
    // More beds in ammunition crates in the lee of the wall.
    for (k, off) in BEDS.into_iter().enumerate() {
        let a = sea + off;
        let kinds: &[u32] = if k % 2 == 0 { &[KALE, LEAF] } else { &[LEAF, HEATHER, STRAW] };
        p.set(crate_bed(k as u32 * 17 + 5, kinds), RING_AT + polar(a, RING - 0.85), a + FRAC_PI_2);
    }
    // The rangefinder at the wall, and the steps beside it.
    let out = polar(sea, 1.);
    p.set(rangefinder_piece(), rangefinder(&p.f), sea);
    p.set(viewing_steps(), rangefinder(&p.f) - out * 0.5 + out.perp() * 4.1, sea);
    // The hut behind, open to the ring.
    let (mid, front) = hut(&p.f);
    let mut lights = vec![];
    let piece = hut_piece(&mut lights);
    let base = p.at(mid);
    let turn = p.f.turn(front);
    for l in lights {
        p.lamp(base + turn * l, LAMP, 220_000., 13.);
    }
    p.set(piece, mid, front);
    dock(p, lookout_dock(&p.f), sea);
    // The mast.
    let mut top = Vec3::ZERO;
    let piece = mast_piece(&mut top);
    let foot = p.at(mast(&p.f));
    p.lamp(foot + top, BEACON, 120_000., 16.);
    p.set(piece, mast(&p.f), sea + 0.5);
    // The bench for company, a cairn of offerings beside it.
    let (at, look) = bench(&p.f);
    p.set(bench_piece(3.2), at, look);
    let cairn = at + polar(look + FRAC_PI_2, 2.3);
    for (k, (r, h)) in [(0.42, 0.26), (0.33, 0.22), (0.24, 0.2), (0.15, 0.16)].into_iter().enumerate() {
        let lift: f32 = [0., 0.26, 0.48, 0.68][k];
        let mut stone = Soup::default();
        stone.prism(Vec3::Y * lift, r, h, 6, k as f32 * 0.7, rgb(if k % 2 == 0 { STAINED } else { CONCRETE }));
        p.set(stone, cairn, 0.);
    }
    let mut mug = Soup::default();
    mug.prism(Vec3::Y * 0.84, 0.06, 0.1, 6, 0., rgb(WHITE));
    p.set(mug, cairn, 0.);
}

/// A traffic cone about its foot.
fn cone() -> Soup {
    let mut s = Soup::default();
    s.boxed(Vec3::Y * 0.02, Vec3::new(0.19, 0.02, 0.19), Quat::IDENTITY, rgb(ORANGE));
    for (k, r) in [0.14, 0.11, 0.08, 0.05].into_iter().enumerate() {
        let c = if k == 2 { WHITE } else { ORANGE };
        s.prism(Vec3::Y * (0.04 + 0.14 * k as f32), r, 0.14, 8, 0., rgb(c));
    }
    s
}

/// The gear locker: a steel box with its doors standing open. +x is the front.
fn locker_piece() -> Soup {
    let mut s = Soup::default();
    let (hd, hh, hw) = (0.9, 1.25, 1.7);
    s.boxed(Vec3::new(-hd, hh, 0.), Vec3::new(0.04, hh, hw), Quat::IDENTITY, rgb(DRAB));
    for side in [-1., 1.] {
        s.boxed(Vec3::new(0., hh, side * hw), Vec3::new(hd, hh, 0.04), Quat::IDENTITY, rgb(DRAB));
        // The doors, swung wide.
        s.boxed(
            Vec3::new(hd + 0.55, hh, side * (hw + 0.55)),
            Vec3::new(0.78, hh, 0.035),
            Quat::from_rotation_y(side * -0.78),
            rgb(DRAB_WORN),
        );
    }
    s.boxed(Vec3::new(0., 2. * hh + 0.04, 0.), Vec3::new(hd + 0.08, 0.05, hw + 0.08), Quat::IDENTITY, rgb(RUST_PALE));
    s.boxed(Vec3::new(0., 0.05, 0.), Vec3::new(hd, 0.05, hw), Quat::IDENTITY, rgb(STEEL));
    // Shelves of red response packs, coiled line and a white helmet or two.
    for (k, y) in [0.75f32, 1.45].into_iter().enumerate() {
        s.boxed(Vec3::new(-0.1, y, 0.), Vec3::new(hd - 0.15, 0.03, hw - 0.05), Quat::IDENTITY, rgb(STEEL));
        for n in 0..4 {
            let z = -1.2 + 0.8 * n as f32;
            let c = if (n + k) % 3 == 0 { CANVAS } else { RED };
            s.boxed(Vec3::new(0.1, y + 0.22, z), Vec3::new(0.3, 0.19, 0.28), Quat::IDENTITY, rgb(c));
        }
    }
    s.prism(Vec3::new(0.2, 0.1, -0.9), 0.36, 0.24, 10, 0., rgb(STRAW));
    s.prism(Vec3::new(0.2, 0.1, 0.5), 0.2, 0.26, 8, 0., rgb(WHITE));
    s.prism(Vec3::new(0.2, 0.1, 1.05), 0.2, 0.26, 8, 0., rgb(WHITE));
    // A white cross stencilled on the end.
    s.boxed(Vec3::new(0., 1.5, hw + 0.045), Vec3::new(0.3, 0.09, 0.006), Quat::IDENTITY, rgb(WHITE));
    s.boxed(Vec3::new(0., 1.5, hw + 0.045), Vec3::new(0.09, 0.3, 0.006), Quat::IDENTITY, rgb(WHITE));
    s
}

/// The readiness board under its own little roof. +x is its face.
fn board_piece() -> Soup {
    let mut s = Soup::default();
    for side in [-1., 1.] {
        s.boxed(Vec3::new(0., 1.3, side * 1.35), Vec3::new(0.06, 1.3, 0.06), Quat::IDENTITY, rgb(TIMBER));
    }
    s.boxed(Vec3::new(0., 1.55, 0.), Vec3::new(0.03, 0.62, 1.3), Quat::IDENTITY, rgb(BOARD));
    s.boxed(Vec3::new(0.02, 2.66, 0.), Vec3::new(0.34, 0.035, 1.6), Quat::from_rotation_z(-0.25), rgb(RUST_PALE));
    // Chalked rows: a name, and a tick or a gap against it.
    for row in 0..5 {
        let y = 2.02 - 0.2 * row as f32;
        let len = 0.3 + 0.25 * jitter(row + 60);
        s.boxed(Vec3::new(0.035, y, -0.95 + len / 2.), Vec3::new(0.004, 0.03, len / 2.), Quat::IDENTITY, rgb(WHITE));
        for col in 0..4 {
            if jitter(row * 7 + col + 80) < 0.7 {
                let c = if jitter(row * 5 + col) < 0.2 { ORANGE } else { WHITE };
                s.boxed(
                    Vec3::new(0.035, y, 0.05 + 0.3 * col as f32),
                    Vec3::new(0.004, 0.035, 0.05),
                    Quat::IDENTITY,
                    rgb(c),
                );
            }
        }
    }
    s.boxed(Vec3::new(0.1, 0.9, 0.), Vec3::new(0.06, 0.015, 1.3), Quat::IDENTITY, rgb(TIMBER_PALE));
    s
}

/// The windsock on its pole, flying toward +x.
fn windsock() -> Soup {
    let mut s = Soup::default();
    let h = 6.2;
    s.prism(Vec3::ZERO, 0.07, h, 6, 0., rgb(WHITE));
    s.prism(Vec3::ZERO, 0.3, 0.2, 8, 0., rgb(STAINED));
    let mut at = Vec3::Y * (h - 0.3);
    for k in 0..6 {
        let next = at + Vec3::new(0.48, -0.05 - 0.035 * k as f32, 0.);
        let r = 0.3 - 0.035 * k as f32;
        s.boxed(
            (at + next) / 2.,
            Vec3::new(0.25, r, r),
            Quat::from_rotation_arc(Vec3::X, (next - at).normalize()),
            rgb(if k % 2 == 0 { ORANGE } else { WHITE }),
        );
        at = next;
    }
    s
}

/// A blast fence: leaning panels of ribbed sheet. +x is the side blown on.
fn blast_fence(len: f32) -> Soup {
    let mut s = Soup::default();
    let n = (len / 1.1) as usize;
    let lean = Quat::from_rotation_z(0.5);
    for k in 0..n {
        let z = -len / 2. + (k as f32 + 0.5) * len / n as f32;
        let c = if k % 2 == 0 { STEEL } else { RUST_PALE };
        s.boxed(Vec3::new(-0.45, 0.85, z), Vec3::new(0.03, 1.0, len / n as f32 / 2. - 0.02), lean, rgb(c));
        if k % 2 == 0 {
            s.beam(Vec3::new(-0.9, 1.6, z), Vec3::new(-1.5, 0., z), 0.04, rgb(RUST));
        }
    }
    s
}

fn strip(p: &mut Site) {
    // The ground round the pad, trodden.
    p.worn(Vec2::new(-PAD.x - 1.5, 0.), 9.5, 90, 0.2, TROD);
    for k in 0..6 {
        let x = -PAD.x + 3. + 6. * k as f32;
        p.worn(Vec2::new(x, PAD.y), 3.6, 100 + k * 7, 0.2, TROD);
        p.worn(Vec2::new(x, -PAD.y), 3.2, 160 + k * 7, 0.2, TROD);
    }
    p.worn(Vec2::new(PAD.x, 0.), 5., 230, 0.2, TROD);
    // The pad: steel planks laid across, each its own shade of rust.
    let planks = 30;
    let width = 2. * PAD.x / planks as f32;
    for k in 0..planks {
        let x = -PAD.x + k as f32 * width;
        let tone = match (jitter(k as u32 + 11) * 4.) as u32 {
            0 => RUST,
            1 => RUST_PALE,
            2 => 0x64493a,
            _ => 0x75523d,
        };
        p.pave(
            &[
                Vec2::new(x + 0.03, -PAD.y),
                Vec2::new(x + width - 0.03, -PAD.y),
                Vec2::new(x + width - 0.03, PAD.y),
                Vec2::new(x + 0.03, PAD.y),
            ],
            0.27,
            tone,
        );
    }
    // The painted ring, worn away where the feet come down, and the bar
    // that points the way in.
    let segments = 28;
    for k in 0..segments {
        if jitter(k as u32 + 200) < 0.22 {
            continue;
        }
        let (a0, a1) = (
            k as f32 / segments as f32 * TAU,
            (k as f32 + 0.86) / segments as f32 * TAU,
        );
        p.pave(
            &[polar(a0, 6.6), polar(a1, 6.6), polar(a1, 5.9), polar(a0, 5.9)],
            0.31,
            WHITE,
        );
    }
    for (k, x) in [-14.5f32, -12.5, -10.5].into_iter().enumerate() {
        let w = 3.2 - 0.9 * k as f32;
        p.pave(
            &[
                Vec2::new(x, -w),
                Vec2::new(x + 0.55, -w),
                Vec2::new(x + 0.55, w),
                Vec2::new(x, w),
            ],
            0.31,
            WHITE,
        );
    }
    // Scorched where the interceptor sets down.
    for (k, (x, z)) in [(-1.6f32, -1.1f32), (1.7, 1.0), (-1.2, 1.5), (1.4, -1.6)].into_iter().enumerate() {
        p.worn(Vec2::new(x, z), 1.5, 300 + k as u32 * 13, 0.29, 0x4d3c33);
        p.worn(Vec2::new(x, z), 0.75, 340 + k as u32 * 13, 0.3, 0x38302c);
    }
    // Lamps at the corners.
    for (sx, sz) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
        let at = Vec2::new(sx * (PAD.x + 0.5), sz * (PAD.y + 0.5));
        p.block(at, 0., Vec3::new(0.09, 0.35, 0.09), 0., STEEL);
        let top = p.at(at) + Vec3::Y * 0.8;
        p.lamp(top, LAMP, 60_000., 9.);
    }
    dock(p, STRIP_DOCK, 0.);
    p.set(windsock(), SOCK, 0.6);
    p.set(locker_piece(), LOCKER, 0.);
    p.set(board_piece(), BOARD_AT, 0.);
    p.set(bench_piece(2.6), BOARD_AT + Vec2::new(3.4, 0.), PI);
    p.set(blast_fence(13.), Vec2::new(PAD.x + 3.2, 1.5), PI);
    // Cones: a stack by the locker, a line set out along one edge.
    let stack = LOCKER + Vec2::new(2.2, 3.4);
    for k in 0..5 {
        let mut c = cone();
        if k > 0 {
            c = {
                let mut lifted = Soup::default();
                lifted.append(c, Vec3::Y * 0.09 * k as f32, Quat::IDENTITY);
                lifted
            };
        }
        p.set(c, stack, 0.);
    }
    for k in 0..7 {
        p.set(cone(), Vec2::new(-PAD.x + 2. + 5. * k as f32, PAD.y + 1.6), 0.);
    }
    // Drums of fuel on a rack behind the locker.
    for k in 0..3 {
        let at = LOCKER + Vec2::new(-1.9, -1.2 + 1.1 * k as f32);
        let mut drum = Soup::default();
        drum.prism(Vec3::ZERO, 0.42, 1.15, 10, 0., rgb(if k == 1 { RED } else { STEEL }));
        drum.prism(Vec3::Y * 0.36, 0.44, 0.05, 10, 0., rgb(RUST));
        drum.prism(Vec3::Y * 0.78, 0.44, 0.05, 10, 0., rgb(RUST));
        p.set(drum, at, 0.);
    }
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    drawn: Res<HillsideGround>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let plan = plan(&feed);
    let hill: [(&str, Option<Frame>, fn(&mut Site)); 2] = [
        ("Lookout", plan.lookout, lookout),
        ("Landing ground", plan.strip, strip),
    ];
    let places = hill.into_iter().chain(homes::places(plan));
    let solid = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.92,
        ..default()
    });
    let lit = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        ..default()
    });
    for (name, frame, draw) in places {
        let Some(f) = frame else { continue };
        let mut site = Site {
            feed: &feed,
            drawn: &drawn,
            f,
            soup: Soup::default(),
            glow: Soup::default(),
            lamps: vec![],
        };
        draw(&mut site);
        let Site { soup, glow, lamps, .. } = site;
        commands.spawn((
            Name::new(format!("{name} forms")),
            Mesh3d(meshes.add(soup.mesh())),
            MeshMaterial3d(solid.clone()),
        ));
        commands.spawn((
            Name::new(format!("{name} lamps")),
            Mesh3d(meshes.add(glow.mesh())),
            MeshMaterial3d(lit.clone()),
            NotShadowCaster,
        ));
        for (at, c, lumens, range) in lamps {
            commands.spawn((
                Name::new(format!("{name} lamp")),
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_walks_between_its_stops_and_waits_at_each() {
        let stops = [
            Stop(Vec2::ZERO, Vec2::X, 1.),
            Stop(Vec2::new(PACE, 0.), Vec2::Y, 2.),
        ];
        // One minute waiting, one walking out, two waiting, one walking back.
        assert_eq!(round(&stops, 0.5), (Vec2::ZERO, Vec2::X, false));
        let (at, dir, walking) = round(&stops, 1.5);
        assert!(walking && dir == Vec2::X && (at.x - PACE / 2.).abs() < 0.01);
        assert_eq!(round(&stops, 3.), (Vec2::new(PACE, 0.), Vec2::Y, false));
        let (at, dir, walking) = round(&stops, 4.25);
        assert!(walking && dir == Vec2::NEG_X && (at.x - PACE * 0.75).abs() < 0.01);
        // And round again.
        assert_eq!(round(&stops, 5.5), (Vec2::ZERO, Vec2::X, false));
    }
}
