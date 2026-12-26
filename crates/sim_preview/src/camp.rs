//! The camp of an overnight trip, where it can be watched.
//!
//! `sim_core::trek` decides what happens at a far place and writes it in the
//! trip's journal; `Sim::camps` reads the journal back as a scene. This file
//! shows that scene on the ground: a level spot near the place, the packs
//! put down, a ring of stones, the tent going up (or blankets under the old
//! roof, or a wall of stones and turf), the fire lit, the cook at the pot,
//! everyone round the fire for the evening, then asleep in their blankets
//! with the fire down to embers, and a cold ring left behind when they go.
//!
//! People are placed and posed here for as long as they are in camp
//! (`pose`, `posture`), so the island's own state is never touched.
use crate::{Feed, View, infra::Soup, scene::color, terrain::surface};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::{
    Act,
    geography::landmark_forms as forms,
    trek::{Camp, Cover, Scene},
};
use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
    sync::{LazyLock, Mutex},
};

/// How far from the fire people sit.
const CIRCLE: f32 = 1.5;
/// The mouth of whatever they sleep under, measured back from the fire.
const MOUTH: f32 = 3.5;
/// How deep the sleeping place is.
const DEPTH: f32 = 2.6;
/// The top of a log or stone someone sits on.
pub const SEAT: f32 = 0.3;
/// A knee on the ground.
const KNEEL: f32 = 0.12;
/// A walker's metres in an island minute.
const PACE: f32 = 78.;
/// How long someone stays at one outlook while looking round the place.
const OUTLOOK: f64 = 35.;

/// Where a camp stands: the fire, and which way the camp is turned. Locally
/// the sleeping place is at +z and the open side, with the view, at -z.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub fire: Vec3,
    pub turn: f32,
}

impl Site {
    fn rot(&self) -> Quat {
        Quat::from_rotation_y(self.turn)
    }
    /// A point given across and back from the fire, on the ground.
    fn ground(&self, feed: &Feed, local: Vec2) -> Vec3 {
        let p = self.fire + self.rot() * Vec3::new(local.x, 0., local.y);
        p.with_y(height(feed, p.x, p.z))
    }
    /// How much higher the ground is there than under the fire.
    fn rise(&self, feed: &Feed, local: Vec2) -> f32 {
        self.ground(feed, local).y - self.fire.y
    }
    /// The side a lens should stand on to look into the camp.
    pub fn lens_yaw(&self) -> f32 {
        self.turn + PI
    }
}

fn height(feed: &Feed, x: f32, z: f32) -> f32 {
    surface(&feed.ground, x as f64, z as f64) as f32
}

static SITES: LazyLock<Mutex<HashMap<(u64, usize), Site>>> = LazyLock::new(Default::default);

/// The level spot a party would pick at a place: off the trail, clear of the
/// water and of whatever is built there, as flat as the ground offers.
pub fn site(feed: &Feed, place: usize) -> Site {
    if let Some(site) = SITES.lock().unwrap().get(&(feed.seed, place)) {
        return *site;
    }
    let room = &feed.data.rooms[place];
    let anchor = Vec2::new(room.x as f32, room.y as f32);
    let shore = crate::water::LEVEL;
    let mut keep_out: Vec<(Vec2, f32)> = forms::PILLBOXES
        .iter()
        .chain(&forms::BATTERY_PITS)
        .chain(&forms::BATTERY_SHELTERS)
        .chain([&forms::BATTERY_POST])
        .map(|p| (Vec2::new(p[0] as f32, p[1] as f32), 13.))
        .collect();
    if room.key == sim_core::thermal::SPRINGS_ROOM {
        keep_out.push((anchor + Vec2::X * 10., 13.));
    }
    let trail: Vec<Vec2> = room.trail.iter().map(|p| Vec2::new(p[0] as f32, p[1] as f32)).collect();
    let off_trail = |p: Vec2| {
        trail.windows(2).all(|w| {
            let (a, b) = (w[0], w[1]);
            let along = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-3)).clamp(0., 1.);
            p.distance(a + (b - a) * along) > 5.
        })
    };
    let mut best: Option<(f32, Vec2)> = None;
    for (ring, radius) in [10., 14., 18., 23., 29., 36.].into_iter().enumerate() {
        for k in 0..16 {
            let a = (k as f32 + ring as f32 * 0.5) / 16. * TAU;
            let p = anchor + Vec2::from_angle(a) * radius;
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for j in 0..9 {
                let q = if j == 8 { p } else { p + Vec2::from_angle(j as f32 / 8. * TAU) * 5. };
                let h = height(feed, q.x, q.y);
                lo = lo.min(h);
                hi = hi.max(h);
            }
            if lo < shore + 1.
                || !off_trail(p)
                || keep_out.iter().any(|(at, r)| at.distance(p) < *r)
            {
                continue;
            }
            let score = (hi - lo) * 3. + radius * 0.04;
            if best.is_none_or(|(b, _)| score < b) {
                best = Some((score, p));
            }
        }
    }
    let at = best.map_or(anchor + Vec2::new(9., 4.), |(_, p)| p);
    let fire = Vec3::new(at.x, height(feed, at.x, at.y), at.y);
    // Open to the sea when it is near, or else downhill: that is the view.
    let (sea, far) = crate::landmark::seaward(&feed.ground, fire);
    let open = if far > 0. && far < 1500. {
        sea
    } else {
        (0..16)
            .map(|k| Vec2::from_angle(k as f32 / 16. * TAU))
            .min_by(|a, b| {
                let h = |d: &Vec2| height(feed, at.x + d.x * 30., at.y + d.y * 30.);
                h(a).total_cmp(&h(b))
            })
            .unwrap()
    };
    let site = Site { fire, turn: (-open.x).atan2(-open.y) };
    SITES.lock().unwrap().insert((feed.seed, place), site);
    site
}

/// How someone in camp holds themselves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Posture {
    Stand,
    /// Sitting, the seat this far above the ground.
    Sit(f32),
    /// On their back in their blankets.
    Lie,
}

/// A place in camp: across and back from the fire, which way they look, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    at: Vec2,
    face: Vec2,
    posture: Posture,
}

fn hash(a: u32, b: u32, c: u32) -> f32 {
    let x = a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b) ^ c.wrapping_mul(0xc2b2_ae35);
    let x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32
}

/// The bearing of seat `k` of `n`, round the back half of the fire.
fn bearing(k: usize, n: usize) -> f32 {
    if n < 2 { 0. } else { -1.2 + 2.4 * k as f32 / (n - 1) as f32 }
}

fn round_fire(k: usize, n: usize, radius: f32, posture: Posture) -> Spot {
    let a = bearing(k, n);
    let out = Vec2::new(a.sin(), a.cos());
    Spot { at: out * radius, face: -out, posture }
}

/// Where sleeper `k` of `n` has their feet; the head is towards the fire.
fn bed(k: usize, n: usize) -> Vec2 {
    Vec2::new((k as f32 - (n - 1) as f32 / 2.) * 0.78, MOUTH + 2.05)
}

/// Where the stove stands, or the pot when there is no stove.
fn hob(c: &Camp) -> Vec2 {
    if c.stove { Vec2::new(1.05, -0.3) } else { Vec2::new(0.62, -0.25) }
}

fn spot(c: &Camp, k: usize, scene: Scene, epoch: u32) -> Spot {
    let n = c.party.len();
    let who = c.party[k];
    let seat = round_fire(k, n, CIRCLE, Posture::Sit(SEAT));
    let cook = |c: &Camp| {
        let hob = hob(c);
        let at = hob + (hob - Vec2::ZERO).normalize() * 0.62;
        Spot { at, face: (hob - at).normalize(), posture: Posture::Sit(KNEEL) }
    };
    match scene {
        Scene::Arrived | Scene::Left => round_fire(k, n, 2.2, Posture::Stand),
        Scene::Exploring => {
            // Out towards the view, each their own way, sometimes down on
            // one knee over something on the ground.
            let a = (hash(c.serial, k as u32, epoch) - 0.5) * 2.6 + bearing(k, n) * 0.4;
            let out = Vec2::new(a.sin(), -a.cos());
            let posture = if hash(c.serial + 7, k as u32, epoch) < 0.3 {
                Posture::Sit(KNEEL)
            } else {
                Posture::Stand
            };
            Spot { at: out * (6. + 6. * hash(c.serial + 3, k as u32, epoch)), face: out, posture }
        }
        Scene::Pitching => match k {
            0 => Spot { at: Vec2::new(-1.5, MOUTH + 0.1), face: Vec2::X, posture: Posture::Sit(KNEEL) },
            1 => Spot { at: Vec2::new(1.5, MOUTH + 0.1), face: Vec2::NEG_X, posture: Posture::Sit(KNEEL) },
            2 => Spot { at: Vec2::new(0.25, -1.), face: Vec2::new(-0.25, 1.).normalize(), posture: Posture::Sit(KNEEL) },
            // Fetching driftwood and stones, there and back.
            _ if epoch % 2 == 1 => Spot { at: Vec2::new(-6.5, -4.5), face: Vec2::NEG_X, posture: Posture::Sit(KNEEL) },
            _ => Spot { at: Vec2::new(-0.95, -0.4), face: Vec2::X, posture: Posture::Stand },
        },
        Scene::Settled => seat,
        Scene::Supper if c.cook == Some(who) => cook(c),
        Scene::Supper => seat,
        Scene::Evening => match c.row {
            // Two who have had words: one turns their back, one goes and
            // sits by the packs.
            Some((x, _)) if x == who => Spot { face: -seat.face, ..seat },
            Some((_, y)) if y == who => Spot {
                at: Vec2::new(-2.3, MOUTH - 1.9),
                face: Vec2::new(-1., -0.4).normalize(),
                posture: Posture::Sit(SEAT),
            },
            _ => seat,
        },
        Scene::Asleep => Spot { at: bed(k, n), face: Vec2::Y, posture: Posture::Lie },
        Scene::Dawn if c.cook == Some(who) || (c.cook.is_none() && k == 0) => cook(c),
        Scene::Dawn => round_fire(k, n, 1.75, Posture::Stand),
        Scene::Held => {
            let hurt = c.hurt.and_then(|h| c.party.iter().position(|&i| i == h));
            let nurse = hurt.map(|h| usize::from(h == 0));
            if hurt == Some(k) {
                Spot { at: bed(k, n), face: Vec2::Y, posture: Posture::Lie }
            } else if nurse == Some(k) && let Some(h) = hurt {
                let at = bed(h, n) + Vec2::new(0.6, -1.4);
                Spot { at, face: Vec2::new(-0.8, 0.3).normalize(), posture: Posture::Sit(KNEEL) }
            } else {
                seat
            }
        }
    }
}

/// What came before a scene, so people are seen walking between the two.
fn before(scene: Scene) -> Option<Scene> {
    Some(match scene {
        Scene::Arrived | Scene::Left => return None,
        Scene::Exploring => Scene::Arrived,
        Scene::Pitching => Scene::Arrived,
        Scene::Settled => Scene::Pitching,
        Scene::Supper => Scene::Settled,
        Scene::Evening => Scene::Supper,
        Scene::Asleep => Scene::Evening,
        Scene::Dawn | Scene::Held => Scene::Asleep,
    })
}

/// Where camper `k` is now, where they came from, and when they set off.
fn turn_of(c: &Camp, k: usize, now: f64) -> (Spot, Option<Spot>, f64) {
    let since = c.since as f64;
    let every = match c.scene {
        Scene::Exploring => Some(OUTLOOK),
        Scene::Pitching if k >= 3 => Some(4.),
        _ => None,
    };
    if let Some(every) = every {
        // Each goes at their own moment, not all on the stroke.
        let lag = hash(c.serial, k as u32, 99) as f64 * every * 0.6;
        let epoch = ((now - since - lag) / every).floor();
        if epoch >= 1. {
            let e = epoch as u32;
            return (
                spot(c, k, c.scene, e),
                Some(spot(c, k, c.scene, e - 1)),
                since + lag + epoch * every,
            );
        }
        if epoch >= 0. {
            let from = before(c.scene).map(|s| spot(c, k, s, 0));
            return (spot(c, k, c.scene, 0), from, since + lag);
        }
        let from = before(c.scene).map(|s| spot(c, k, s, 0));
        return (from.unwrap_or(spot(c, k, c.scene, 0)), None, since);
    }
    (spot(c, k, c.scene, 0), before(c.scene).map(|s| spot(c, k, s, 0)), since)
}

/// The camp someone is in, and their place in its party.
fn member(feed: &Feed, i: usize) -> Option<(&Camp, usize)> {
    let a = &feed.view.poses[i];
    if a.act == Act::Travel || a.springs_soak {
        return None;
    }
    feed.view.camps.iter().find_map(|c| {
        if !c.kept() || a.room != c.place {
            return None;
        }
        c.party.iter().position(|&j| j == i).map(|k| (c, k))
    })
}

fn stand(feed: &Feed, i: usize) -> Option<(Vec3, Vec2, Posture, bool)> {
    let (c, k) = member(feed, i)?;
    let site = site(feed, c.place);
    let now = feed.view.visual_time();
    let (to, from, began) = turn_of(c, k, now);
    let turned = |local: Vec2| {
        let v = site.rot() * Vec3::new(local.x, 0., local.y);
        Vec2::new(v.x, v.z)
    };
    // Nobody stands in the sea to look at it.
    let dry = |spot: Spot| {
        let mut at = spot.at;
        for _ in 0..8 {
            let p = site.ground(feed, at);
            if p.y > crate::water::LEVEL + 0.5 {
                break;
            }
            at *= 0.8;
        }
        at
    };
    let here = dry(to);
    if let Some(from) = from {
        let there = dry(from);
        let far = here.distance(there);
        let u = ((now - began) as f32 * PACE / far.max(0.01)).max(0.);
        if far > 0.3 && u < 1. {
            let at = there.lerp(here, u);
            return Some((site.ground(feed, at), turned((here - there) / far), Posture::Stand, true));
        }
    }
    Some((site.ground(feed, here), turned(to.face), to.posture, false))
}

/// Where someone in camp is: the point, the heading and whether they walk.
pub fn pose(feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let (at, face, _, walking) = stand(feed, i)?;
    Some((at, Some(f64::from(face.y.atan2(face.x))), walking))
}

/// How someone in camp holds themselves, when they are in one.
pub fn posture(feed: &Feed, i: usize) -> Option<Posture> {
    stand(feed, i).map(|(_, _, posture, _)| posture)
}

/// How a lens should look at a trip's camp: where, from which side and how
/// wide. None once the one being followed has left it.
pub fn shot(feed: &Feed, serial: u32, actor: usize) -> Option<(Vec3, f32, f32, Scene)> {
    let (c, _) = member(feed, actor)?;
    if c.serial != serial {
        return None;
    }
    let site = site(feed, c.place);
    let (back, span) = match c.scene {
        Scene::Exploring => (-1.5, 26.),
        Scene::Asleep => (MOUTH * 0.75, 11.),
        Scene::Pitching | Scene::Held => (MOUTH * 0.5, 13.),
        _ => (0.8, 11.),
    };
    Some((site.ground(feed, Vec2::new(0., back)) + Vec3::Y * 0.8, site.lens_yaw(), span, c.scene))
}

// ----- what stands there ------------------------------------------------------

const STONE: u32 = 0x77756e;
const SOOT: u32 = 0x2b2a28;
const DRIFTWOOD: u32 = 0xa39a88;
const CANVAS: u32 = 0xc4b48a;
const CANVAS_SHADE: u32 = 0xa8986f;
const POLE: u32 = 0x6d5a41;
const RUST: u32 = 0x7a4a33;
const RUST_PALE: u32 = 0x93644a;
const BOARD: u32 = 0x6f6a5c;
const TURF: u32 = 0x596047;
const BLANKETS: [u32; 4] = [0x8c3f36, 0x3f5a73, 0x8a7a3d, 0x4f6b4a];
const PACKS: [u32; 4] = [0x5d6b4c, 0x7a5a3c, 0x4c5a6b, 0x6b4c4c];

fn rgb(c: u32) -> [f32; 4] {
    color(c).to_linear().to_f32_array()
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Ring,
    Fuel,
    Seats,
    Packs,
    Shelter,
    Roll(usize),
    Hob,
    Lamp,
    LampGlow,
    Tarp,
    Flame(usize),
    FireLight,
    Smoke(usize),
}

#[derive(Component)]
pub struct Piece {
    serial: u32,
    part: Part,
    /// Where it rests in the camp's own frame.
    home: Vec3,
}

#[derive(Component)]
pub struct CampRoot(u32);

/// What a camp is built from; a change means building it again.
#[derive(Clone, PartialEq)]
struct Kit {
    place: usize,
    cover: Cover,
    people: usize,
    stove: bool,
    lamp: bool,
    tarp: bool,
    kept: bool,
}

#[derive(Default)]
pub struct Built {
    camps: HashMap<u32, (Entity, Kit)>,
    paints: Option<Paints>,
}

struct Paints {
    matte: Handle<StandardMaterial>,
    flame: Handle<StandardMaterial>,
    ember: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    smoke: Handle<StandardMaterial>,
    cone: Handle<Mesh>,
    puff: Handle<Mesh>,
    unit: Handle<Mesh>,
}

fn ring(site: &Site, feed: &Feed, cold: bool) -> Soup {
    let mut s = Soup::default();
    s.prism(Vec3::Y * 0.005, 0.5, 0.03, 9, 0.3, rgb(SOOT));
    for k in 0..9 {
        let a = k as f32 / 9. * TAU + 0.2;
        let at = Vec2::from_angle(a) * (0.56 + 0.06 * hash(k, 1, 2));
        let r = 0.13 + 0.07 * hash(k, 3, 4);
        let tint = if k % 3 == 0 { 0x8a877f } else { STONE };
        s.prism(
            Vec3::new(at.x, site.rise(feed, at) - 0.04, at.y),
            r,
            0.14 + 0.1 * hash(k, 5, 6),
            5 + (k % 2) as usize,
            a * 2.,
            rgb(tint),
        );
    }
    if cold {
        // Charred ends left in the ash.
        for k in 0..3 {
            let a = k as f32 * 2.1 + 0.4;
            s.boxed(
                Vec3::new(a.cos() * 0.16, 0.06, a.sin() * 0.16),
                Vec3::new(0.2, 0.035, 0.035),
                Quat::from_rotation_y(a),
                rgb(0x1c1b1a),
            );
        }
    }
    s
}

fn fuel() -> Soup {
    let mut s = Soup::default();
    for k in 0..5 {
        let a = k as f32 / 5. * TAU;
        s.boxed(
            Vec3::new(a.cos() * 0.17, 0.17, a.sin() * 0.17),
            Vec3::new(0.3, 0.04, 0.04),
            Quat::from_rotation_y(-a) * Quat::from_rotation_z(0.55),
            rgb(if k % 2 == 0 { 0x4a3a2c } else { 0x5c4a38 }),
        );
    }
    s
}

fn seats(site: &Site, feed: &Feed, n: usize) -> Soup {
    let mut s = Soup::default();
    for k in 0..n {
        let seat = round_fire(k, n, CIRCLE, Posture::Sit(SEAT));
        let y = site.rise(feed, seat.at);
        let a = bearing(k, n);
        if k % 3 == 2 {
            // A flat stone rolled over.
            s.prism(Vec3::new(seat.at.x, y - 0.05, seat.at.y), 0.3, SEAT + 0.02, 6, a, rgb(STONE));
        } else {
            s.boxed(
                Vec3::new(seat.at.x, y + SEAT / 2. - 0.02, seat.at.y),
                Vec3::new(0.46, SEAT / 2., 0.14),
                Quat::from_rotation_y(a),
                rgb(DRIFTWOOD),
            );
        }
    }
    s
}

fn packs(site: &Site, feed: &Feed, n: usize) -> Soup {
    let mut s = Soup::default();
    for k in 0..n {
        let at = Vec2::new(-2.2 - 0.47 * k as f32, MOUTH - 1.2 + 0.18 * (k % 2) as f32);
        let y = site.rise(feed, at);
        let lean = Quat::from_rotation_y(0.3 * (k as f32 - 1.)) * Quat::from_rotation_x(-0.22);
        s.boxed(Vec3::new(at.x, y + 0.27, at.y), Vec3::new(0.18, 0.27, 0.12), lean, rgb(PACKS[k % 4]));
        s.boxed(
            Vec3::new(at.x, y + 0.2, at.y - 0.14),
            Vec3::new(0.12, 0.1, 0.05),
            lean,
            rgb(0x3b3f36),
        );
        // The rolled blanket strapped on top.
        s.boxed(
            Vec3::new(at.x, y + 0.6, at.y + 0.06),
            Vec3::new(0.22, 0.075, 0.075),
            lean,
            rgb(BLANKETS[k % 4]),
        );
    }
    s
}

fn tent(n: usize) -> Soup {
    let mut s = Soup::default();
    let w = (0.78 * n as f32 + 0.5).max(1.9) / 2.;
    let (h, d) = (1.5, DEPTH);
    let canvas = rgb(CANVAS);
    let shade = rgb(CANVAS_SHADE);
    s.quad([Vec3::new(-w, 0.02, -0.25), Vec3::new(w, 0.02, -0.25), Vec3::new(w, 0.02, d), Vec3::new(-w, 0.02, d)], rgb(0x4a4e45));
    for side in [-1., 1.] {
        s.quad(
            [Vec3::new(side * w, 0., 0.), Vec3::new(side * w, 0., d), Vec3::new(0., h, d), Vec3::new(0., h, 0.)],
            if side < 0. { canvas } else { shade },
        );
        // The door flaps, tied back.
        s.quad(
            [Vec3::new(side * w, 0., 0.), Vec3::new(side * w * 0.52, 0., -0.02), Vec3::new(0., h, 0.), Vec3::new(0., h, 0.)],
            shade,
        );
        s.boxed(Vec3::new(side * (w + 0.35), 0.05, -0.2), Vec3::new(0.02, 0.07, 0.02), Quat::IDENTITY, rgb(POLE));
        s.boxed(Vec3::new(side * (w + 0.35), 0.05, d + 0.2), Vec3::new(0.02, 0.07, 0.02), Quat::IDENTITY, rgb(POLE));
    }
    s.quad([Vec3::new(-w, 0., d), Vec3::new(w, 0., d), Vec3::new(0., h, d), Vec3::new(0., h, d)], shade);
    for z in [0., d] {
        s.boxed(Vec3::new(0., h / 2. + 0.04, z), Vec3::new(0.025, h / 2. + 0.06, 0.025), Quat::IDENTITY, rgb(POLE));
    }
    s.boxed(Vec3::new(0., h + 0.02, d / 2.), Vec3::new(0.022, 0.022, d / 2. + 0.12), Quat::IDENTITY, rgb(POLE));
    s
}

/// The end of an old hut: a back wall, two sides and a rusted roof on posts.
fn old_roof(n: usize) -> Soup {
    let mut s = Soup::default();
    let w = (0.78 * n as f32 + 0.9).max(2.6) / 2.;
    let d = DEPTH;
    s.quad([Vec3::new(-w, 0.04, -0.2), Vec3::new(w, 0.04, -0.2), Vec3::new(w, 0.04, d), Vec3::new(-w, 0.04, d)], rgb(0x5b5347));
    s.boxed(Vec3::new(0., 0.85, d), Vec3::new(w, 0.85, 0.07), Quat::IDENTITY, rgb(BOARD));
    for side in [-1., 1.] {
        s.boxed(Vec3::new(side * w, 0.8, d * 0.62), Vec3::new(0.06, 0.8, d * 0.38), Quat::IDENTITY, rgb(0x625d51));
        s.boxed(Vec3::new(side * (w - 0.05), 1.0, -0.15), Vec3::new(0.05, 1.0, 0.05), Quat::IDENTITY, rgb(POLE));
    }
    // Sheets of different ages, the front edge higher than the back.
    let sheets = 5;
    for k in 0..sheets {
        let (x0, x1) = (
            -w - 0.2 + (2. * w + 0.4) * k as f32 / sheets as f32,
            -w - 0.2 + (2. * w + 0.4) * (k + 1) as f32 / sheets as f32,
        );
        let sag = 0.03 * hash(k as u32, 8, 1);
        s.quad(
            [
                Vec3::new(x0, 2.05 - sag, -0.45),
                Vec3::new(x1, 2.05 - sag, -0.45),
                Vec3::new(x1, 1.72 - sag, d + 0.25),
                Vec3::new(x0, 1.72 - sag, d + 0.25),
            ],
            rgb(if k % 2 == 0 { RUST } else { RUST_PALE }),
        );
    }
    s
}

/// A wall of stones and turf round the back of where they lie.
fn windbreak(n: usize) -> Soup {
    let mut s = Soup::default();
    let w = (0.78 * n as f32 + 0.8).max(2.4) / 2.;
    let stones = 11;
    for k in 0..stones {
        let a = -1.35 + 2.7 * k as f32 / (stones - 1) as f32;
        let at = Vec3::new(a.sin() * (w + 0.25), -0.05, DEPTH * 0.45 + a.cos() * DEPTH * 0.62);
        let h = 0.45 + 0.25 * hash(k as u32, 2, 9);
        s.prism(at, 0.36, h, 5 + k % 2, a, rgb(if k % 3 == 0 { 0x8a877f } else { STONE }));
        s.prism(at + Vec3::Y * h, 0.33, 0.12, 6, a + 0.4, rgb(TURF));
    }
    s
}

fn hob_mesh(stove: bool) -> Soup {
    let mut s = Soup::default();
    if stove {
        s.boxed(Vec3::Y * 0.09, Vec3::new(0.17, 0.09, 0.13), Quat::IDENTITY, rgb(0x2f4a3f));
        s.prism(Vec3::Y * 0.18, 0.09, 0.03, 8, 0., rgb(0x1f1f1f));
        s.prism(Vec3::Y * 0.21, 0.13, 0.15, 10, 0., rgb(0xb8b8b0));
    } else {
        s.prism(Vec3::Y * -0.02, 0.2, 0.08, 6, 0.3, rgb(STONE));
        s.prism(Vec3::Y * 0.06, 0.13, 0.15, 10, 0., rgb(0x34332f));
    }
    s
}

fn lamp_mesh() -> Soup {
    let mut s = Soup::default();
    s.boxed(Vec3::Y * 0.8, Vec3::new(0.022, 0.8, 0.022), Quat::from_rotation_z(0.05), rgb(POLE));
    s.boxed(Vec3::new(0.12, 1.58, 0.), Vec3::new(0.14, 0.018, 0.018), Quat::IDENTITY, rgb(POLE));
    s.boxed(Vec3::new(0.24, 1.5, 0.), Vec3::new(0.05, 0.02, 0.05), Quat::IDENTITY, rgb(0x33342f));
    s.boxed(Vec3::new(0.24, 1.32, 0.), Vec3::new(0.05, 0.02, 0.05), Quat::IDENTITY, rgb(0x33342f));
    s
}

fn tarp_mesh() -> Soup {
    let mut s = Soup::default();
    s.quad(
        [Vec3::new(0., 1.55, 0.), Vec3::new(0., 1.55, 2.6), Vec3::new(1.7, 0.12, 2.6), Vec3::new(1.7, 0.12, 0.)],
        rgb(0x7d8a6a),
    );
    for z in [0., 2.6] {
        s.boxed(Vec3::new(0., 0.78, z), Vec3::new(0.022, 0.8, 0.022), Quat::IDENTITY, rgb(POLE));
    }
    s
}

fn paints(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Paints {
    let lit = |c: LinearRgba, materials: &mut Assets<StandardMaterial>| {
        materials.add(StandardMaterial {
            base_color: Color::BLACK,
            emissive: c,
            unlit: false,
            ..default()
        })
    };
    Paints {
        matte: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.95,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        flame: lit(LinearRgba::rgb(3.4, 1.05, 0.12), materials),
        ember: lit(LinearRgba::rgb(1.5, 0.22, 0.03), materials),
        glow: lit(LinearRgba::rgb(3.2, 2.2, 0.9), materials),
        smoke: materials.add(StandardMaterial {
            base_color: Color::srgba(0.72, 0.72, 0.7, 0.07),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        cone: meshes.add(Cone { radius: 0.5, height: 1. }),
        puff: meshes.add(Sphere::new(0.5).mesh().ico(1).unwrap()),
        unit: meshes.add(Cuboid::new(1., 1., 1.)),
    }
}

fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    paints: &Paints,
    feed: &Feed,
    c: &Camp,
) -> Entity {
    let site = site(feed, c.place);
    let n = c.party.len().max(1);
    let serial = c.serial;
    let root = commands
        .spawn((
            CampRoot(serial),
            Name::new(format!("camp {serial}")),
            Transform::from_translation(site.fire).with_rotation(site.rot()),
            Visibility::Inherited,
        ))
        .id();
    let rise = |x: f32, z: f32| site.rise(feed, Vec2::new(x, z));
    let mut solid = |commands: &mut Commands, part: Part, soup: Soup, home: Vec3| {
        commands.spawn((
            Piece { serial, part, home },
            Mesh3d(meshes.add(soup.mesh())),
            MeshMaterial3d(paints.matte.clone()),
            Transform::from_translation(home),
            Visibility::Hidden,
            ChildOf(root),
        ));
    };
    solid(commands, Part::Ring, ring(&site, feed, !c.kept()), Vec3::ZERO);
    let shelter_at = Vec3::new(0., rise(0., MOUTH + DEPTH / 2.) .min(rise(0., MOUTH)), MOUTH);
    if c.cover == Cover::Roof {
        solid(commands, Part::Shelter, old_roof(n), shelter_at);
    }
    if !c.kept() {
        return root;
    }
    match c.cover {
        Cover::Tent => solid(commands, Part::Shelter, tent(n), shelter_at),
        Cover::Windbreak => solid(commands, Part::Shelter, windbreak(n), shelter_at),
        Cover::Roof => {}
    }
    solid(commands, Part::Fuel, fuel(), Vec3::ZERO);
    solid(commands, Part::Seats, seats(&site, feed, n), Vec3::ZERO);
    solid(commands, Part::Packs, packs(&site, feed, n), Vec3::ZERO);
    let hob = hob(c);
    solid(commands, Part::Hob, hob_mesh(c.stove), Vec3::new(hob.x, rise(hob.x, hob.y), hob.y));
    if c.lamp {
        let at = Vec3::new(-1.75, rise(-1.75, MOUTH - 0.5), MOUTH - 0.5);
        solid(commands, Part::Lamp, lamp_mesh(), at);
        commands.spawn((
            Piece { serial, part: Part::LampGlow, home: at + Vec3::new(0.24, 1.41, 0.) },
            Mesh3d(paints.unit.clone()),
            MeshMaterial3d(paints.glow.clone()),
            Transform::from_translation(at + Vec3::new(0.24, 1.41, 0.)).with_scale(Vec3::new(0.08, 0.15, 0.08)),
            PointLight {
                color: Color::srgb(1., 0.84, 0.6),
                intensity: 0.,
                range: 9.,
                radius: 0.05,
                shadows_enabled: false,
                ..default()
            },
            NotShadowCaster,
            Visibility::Hidden,
            ChildOf(root),
        ));
    }
    if c.tarp {
        solid(commands, Part::Tarp, tarp_mesh(), Vec3::new(2.5, rise(3.3, 1.), -0.3));
    }
    for k in 0..n {
        let feet = bed(k, n);
        let home = Vec3::new(feet.x, rise(feet.x, feet.y - 0.9), feet.y);
        commands.spawn((
            Piece { serial, part: Part::Roll(k), home },
            Mesh3d(paints.unit.clone()),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: color(BLANKETS[k % 4]),
                perceptual_roughness: 1.,
                ..default()
            })),
            Transform::from_translation(home),
            Visibility::Hidden,
            ChildOf(root),
        ));
    }
    for k in 0..3 {
        commands.spawn((
            Piece { serial, part: Part::Flame(k), home: Vec3::ZERO },
            Mesh3d(paints.cone.clone()),
            MeshMaterial3d(paints.flame.clone()),
            Transform::default(),
            NotShadowCaster,
            Visibility::Hidden,
            ChildOf(root),
        ));
    }
    commands.spawn((
        Piece { serial, part: Part::FireLight, home: Vec3::Y * 0.55 },
        PointLight {
            color: Color::srgb(1., 0.6, 0.28),
            intensity: 0.,
            range: 18.,
            radius: 0.15,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_translation(Vec3::Y * 0.55),
        Visibility::Hidden,
        ChildOf(root),
    ));
    for k in 0..5 {
        commands.spawn((
            Piece { serial, part: Part::Smoke(k), home: Vec3::ZERO },
            Mesh3d(paints.puff.clone()),
            MeshMaterial3d(paints.smoke.clone()),
            Transform::default(),
            NotShadowCaster,
            Visibility::Hidden,
            ChildOf(root),
        ));
    }
    root
}

/// How much of the camp is up: nothing before it is made, all of it once
/// the pitching is done.
fn raised(c: &Camp, now: f64) -> f32 {
    c.pitched.map_or(0., |at| {
        ((now - at as f64) / sim_core::trek::PITCHING as f64).clamp(0., 1.) as f32
    })
}

/// How high the fire burns: 0 unlit, 1 at supper, a glow through the night.
pub fn blaze(c: &Camp, now: f64) -> f32 {
    let Some(lit) = c.lit.filter(|_| c.kept()) else {
        return 0.;
    };
    let catching = ((now - lit as f64) / 6.).clamp(0., 1.) as f32;
    match c.scene {
        Scene::Asleep => {
            let down = ((now - c.since as f64) / 45.).clamp(0., 1.) as f32;
            1. - 0.82 * down
        }
        Scene::Dawn => 0.6,
        Scene::Held => 0.8,
        _ => catching,
    }
}

/// Whether the lamp is wanted: from dusk until it is light.
fn dusk(minute: u64) -> bool {
    !(8 * 60 + 20..16 * 60 + 10).contains(&(minute % 1440))
}

pub fn show(
    mut commands: Commands,
    feed: Res<Feed>,
    v: Res<View>,
    time: Res<Time>,
    mut built: Local<Built>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut roots: Query<(&CampRoot, &mut Transform), Without<Piece>>,
    mut pieces: Query<(
        &Piece,
        &mut Transform,
        &mut Visibility,
        Option<&mut PointLight>,
        Option<&mut MeshMaterial3d<StandardMaterial>>,
    )>,
) {
    let camps = &feed.view.camps;
    if camps.is_empty() && built.camps.is_empty() {
        return;
    }
    if built.paints.is_none() {
        built.paints = Some(paints(&mut meshes, &mut materials));
    }
    let Built { camps: standing, paints } = &mut *built;
    let paints = paints.as_ref().unwrap();
    standing.retain(|serial, (root, _)| {
        let here = camps.iter().any(|c| c.serial == *serial);
        if !here {
            commands.entity(*root).despawn();
        }
        here
    });
    for c in camps {
        let kit = Kit {
            place: c.place,
            cover: c.cover,
            people: c.party.len(),
            stove: c.stove,
            lamp: c.lamp,
            tarp: c.tarp,
            kept: c.kept(),
        };
        if standing.get(&c.serial).is_some_and(|(_, old)| *old == kit) {
            continue;
        }
        if let Some((old, _)) = standing.remove(&c.serial) {
            commands.entity(old).despawn();
        }
        let root = spawn(&mut commands, &mut meshes, &mut materials, paints, &feed, c);
        standing.insert(c.serial, (root, kit));
    }
    // Seen from far off the residents are drawn larger; their camp keeps pace.
    let size = crate::cast::ground_scale(1., v.span, false, v.follow);
    for (root, mut tr) in &mut roots {
        if camps.iter().any(|c| c.serial == root.0) {
            tr.scale = Vec3::splat(size);
        }
    }
    let now = feed.view.visual_time();
    let secs = time.elapsed_secs();
    let wind = crate::smoke::drift(&feed) * (crate::water::wind_kmh(&feed) / 40.).clamp(0.15, 1.6);
    for (piece, mut tr, mut vis, light, paint) in &mut pieces {
        let Some(c) = camps.iter().find(|c| c.serial == piece.serial) else {
            continue;
        };
        let up = raised(c, now);
        let fire = blaze(c, now);
        let flicker = 0.82
            + 0.12 * (secs * 9.1 + piece.serial as f32).sin()
            + 0.08 * (secs * 14.7).sin() * (secs * 3.3).cos();
        let made = c.pitched.is_some();
        let mut shown = match piece.part {
            Part::Ring => !c.kept() || up > 0.25,
            Part::Fuel => c.lit.is_some_and(|at| now >= at as f64 - 8.),
            Part::Seats => up > 0.6,
            Part::Packs => true,
            Part::Shelter => c.cover == Cover::Roof || up > 0.02,
            Part::Roll(_) => up > 0.5,
            Part::Hob => matches!(c.scene, Scene::Supper | Scene::Evening | Scene::Dawn | Scene::Held),
            Part::Lamp | Part::LampGlow => made,
            Part::Tarp => up > 0.7,
            Part::Flame(_) | Part::FireLight | Part::Smoke(_) => fire > 0.01,
        };
        match piece.part {
            Part::Shelter if c.cover != Cover::Roof => {
                let flat = c.blown && matches!(c.scene, Scene::Asleep | Scene::Dawn | Scene::Held);
                tr.scale = Vec3::new(1., if flat { 0.1 } else { up.max(0.05) }, 1.);
            }
            Part::Roll(k) => {
                let n = c.party.len();
                let abed = k < n
                    && posture(&feed, c.party[k]) == Some(Posture::Lie);
                if abed {
                    // Pulled up to the chin.
                    tr.translation = piece.home + Vec3::new(0., 0.3, -0.72);
                    tr.scale = Vec3::new(0.66, 0.26, 1.42);
                } else {
                    tr.translation = piece.home + Vec3::new(0., 0.07, -0.9);
                    tr.scale = Vec3::new(0.6, 0.07, 1.75);
                }
                shown &= k < n;
            }
            Part::LampGlow => {
                let on = dusk(feed.view.minute) && c.scene != Scene::Asleep
                    || c.scene == Scene::Asleep && now < c.since as f64 + 30.;
                if let Some(mut light) = light {
                    light.intensity = if on { 26_000. } else { 0. };
                }
                if let Some(mut paint) = paint {
                    let want = if on { &paints.glow } else { &paints.matte };
                    if paint.0 != *want {
                        paint.0 = want.clone();
                    }
                }
            }
            Part::Flame(k) => {
                let lean = Vec3::new(wind.x, 0., wind.y) * 0.12;
                let (r, h, at) = [
                    (0.3, 0.7, Vec3::ZERO),
                    (0.22, 0.5, Vec3::new(0.13, 0., 0.06)),
                    (0.19, 0.4, Vec3::new(-0.11, 0., -0.1)),
                ][k];
                let beat = 0.8 + 0.25 * (secs * (7.3 + 2.1 * k as f32) + k as f32 * 1.7).sin();
                let h = h * fire.max(0.12) * beat;
                let local = site(&feed, c.place).rot().inverse() * lean;
                tr.translation = at + Vec3::Y * (0.14 + h / 2.) + local * h;
                tr.scale = Vec3::new(r * (0.5 + 0.5 * fire), h, r * (0.5 + 0.5 * fire));
                if let Some(mut paint) = paint {
                    let want = if fire < 0.3 { &paints.ember } else { &paints.flame };
                    if paint.0 != *want {
                        paint.0 = want.clone();
                    }
                }
            }
            Part::FireLight => {
                if let Some(mut light) = light {
                    light.intensity = 110_000. * fire * flicker;
                }
            }
            Part::Smoke(k) => {
                let u = (secs * 0.22 + k as f32 / 5.).fract();
                let local = site(&feed, c.place).rot().inverse() * Vec3::new(wind.x, 0., wind.y);
                tr.translation = Vec3::Y * (0.7 + 3.2 * u) + local * (2.4 * u * u + 0.3 * u);
                tr.scale = Vec3::splat((0.18 + 0.62 * u) * (0.6 + 0.4 * fire));
                shown &= u > 0.04 && u < 0.96;
            }
            _ => {}
        }
        let want = if shown { Visibility::Inherited } else { Visibility::Hidden };
        vis.set_if_neq(want);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::trek::Scene;

    /// One night of a real trip, seen: everyone in camp has a place of their
    /// own on dry ground near the fire, sits for supper and the evening,
    /// lies down for the night with the fire burnt low, and the lens is
    /// told where to look.
    #[test]
    #[ignore = "runs the full island to its first weekend away"]
    fn a_night_in_camp_is_acted_out() {
        let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 17_700);
        let mut seen = vec![];
        let mut minute = 17_700;
        while minute < 19_300 {
            minute += 20;
            feed.input.send(crate::bridge::Cmd::RunUntil(minute)).unwrap();
            let start = std::time::Instant::now();
            while feed.view.minute < minute {
                assert!(start.elapsed().as_secs() < 120, "stuck at {}", feed.view.minute);
                std::thread::sleep(std::time::Duration::from_millis(5));
                feed.refresh();
            }
            let minute = feed.view.minute;
            for c in feed.view.camps.iter().filter(|c| c.kept()) {
                let site = site(&feed, c.place);
                assert!(site.fire.y > crate::water::LEVEL + 0.8, "{site:?}");
                let mut places = vec![];
                for &i in &c.party {
                    let Some((at, _, walking)) = pose(&feed, i) else {
                        continue;
                    };
                    let posture = posture(&feed, i).unwrap();
                    assert!(at.distance(site.fire) < 16., "{:?} {at} {site:?}", c.scene);
                    assert!((at.y - height(&feed, at.x, at.z)).abs() < 0.01);
                    assert!(at.y > crate::water::LEVEL, "{:?} in the sea", c.scene);
                    for other in &places {
                        assert!(at.distance(*other) > 0.5, "{:?}: two in one place", c.scene);
                    }
                    places.push(at);
                    match c.scene {
                        Scene::Supper | Scene::Evening | Scene::Settled if !walking => {
                            assert!(matches!(posture, Posture::Sit(_)), "{:?} {posture:?}", c.scene)
                        }
                        Scene::Asleep if !walking => assert_eq!(posture, Posture::Lie),
                        _ => {}
                    }
                    if !seen.contains(&(c.serial, c.scene)) {
                        assert!(shot(&feed, c.serial, i).is_some());
                    }
                }
                if !places.is_empty() && !seen.contains(&(c.serial, c.scene)) {
                    println!(
                        "{minute} #{} {:?} {:?} at {:.0} {:.0} {:.0} lens {:.2} fire {:.2}: {}",
                        c.serial,
                        c.scene,
                        c.cover,
                        site.fire.x,
                        site.fire.y,
                        site.fire.z,
                        site.lens_yaw(),
                        blaze(c, minute as f64),
                        c.line
                    );
                    seen.push((c.serial, c.scene));
                }
                match c.scene {
                    Scene::Supper | Scene::Evening => assert!(blaze(c, minute as f64 + 10.) > 0.9),
                    Scene::Arrived | Scene::Exploring => assert_eq!(blaze(c, minute as f64), 0.),
                    _ => {}
                }
            }
        }
        for wanted in [Scene::Exploring, Scene::Supper, Scene::Evening, Scene::Asleep] {
            assert!(seen.iter().any(|(_, scene)| *scene == wanted), "{wanted:?} never seen");
        }
    }
}
