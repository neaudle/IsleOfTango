//! A corner made over for someone, where it can be seen.
//!
//! `sim_core::nook` decides who works on a corner, when, and what came of
//! it. This file puts the corner on the ground at the edge of its place
//! and shows it as it stands: a thicket nobody looks at; the thicket cut
//! and stacked; flat stones bedded; a plank across two stones; and last
//! the one thing that says who it is for. Whoever is working there, has
//! come to look, or is sitting out is placed and posed here.
use crate::{Feed, View, bridge::Pose, infra::Soup, scene::color, terrain::surface};
use bevy::prelude::*;
use sim_core::{
    Content,
    nook::{LEFT, Nook, Part, Step, Token},
};
use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, PI, TAU},
    sync::{LazyLock, Mutex},
};

/// The top of the plank above the stones it stands on.
pub const SEAT: f32 = 0.52;
/// Half the plank's length.
const HALF: f32 = 1.05;

/// Where a corner is: the middle of its seat on the ground, and which way
/// it is turned. Locally the view is at -z and the way in at +z.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub at: Vec3,
    pub turn: f32,
}

impl Site {
    fn rot(&self) -> Quat {
        Quat::from_rotation_y(self.turn)
    }
    /// A point given across and back from the seat, on the ground.
    fn ground(&self, feed: &Feed, local: Vec2) -> Vec3 {
        let p = self.at + self.rot() * Vec3::new(local.x, 0., local.y);
        p.with_y(crate::roadbed::ground(feed, f64::from(p.x), f64::from(p.z)))
    }
    fn rise(&self, feed: &Feed, local: Vec2) -> f32 {
        let p = self.at + self.rot() * Vec3::new(local.x, 0., local.y);
        crate::roadbed::ground(feed, f64::from(p.x), f64::from(p.z)) - self.at.y
    }
}

fn height(feed: &Feed, x: f32, z: f32) -> f32 {
    surface(&feed.ground, f64::from(x), f64::from(z)) as f32
}

fn hash(a: u32, b: u32, c: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b) ^ c.wrapping_mul(0xc2b2_ae35);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x & 0xffff) as f32 / 65535.
}

static SITES: LazyLock<Mutex<HashMap<(u64, usize, u8), Site>>> = LazyLock::new(Default::default);

/// The ground a corner of a place stands on: out past the edge where people
/// gather, dry, off the road, clear of buildings, camps and the place's
/// other corners, and as level as that leaves.
pub fn site(feed: &Feed, room: usize, slot: u8) -> Site {
    // The spot is chosen once; its height is the turf as drawn now.
    let drawn = |mut site: Site| {
        site.at.y = crate::roadbed::ground(feed, f64::from(site.at.x), f64::from(site.at.z));
        site
    };
    if let Some(site) = SITES.lock().unwrap().get(&(feed.seed, room, slot)) {
        return drawn(*site);
    }
    let d = &feed.data;
    let r = &d.rooms[room];
    let anchor = Vec2::new(r.x as f32, r.y as f32);
    let shore = crate::water::LEVEL;
    let mut keep_out: Vec<(Vec2, f32)> = d
        .rooms
        .iter()
        .enumerate()
        .filter(|&(j, o)| j != room && (anchor.distance(Vec2::new(o.x as f32, o.y as f32)) < 160.))
        .map(|(_, o)| {
            let size = (o.width.max(o.depth) as f32) / 2.;
            (Vec2::new(o.x as f32, o.y as f32), if o.outdoor { size.min(10.) + 3. } else { size + 6. })
        })
        .collect();
    let camp = crate::camp::site(feed, room).fire;
    keep_out.push((camp.xz(), 9.));
    if r.key == sim_core::field_game::VENUE {
        // Nobody builds a seat in the goalmouth.
        let pitch = crate::field_game::pitch(d, room);
        keep_out.push((pitch.xz(), crate::field_game::HALF_LENGTH + crate::field_game::APRON.x + 5.));
    }
    for other in 0..slot {
        keep_out.push((site(feed, room, other).at.xz(), 9.));
    }
    let reach = (r.width.max(r.depth) as f32 / 2.).clamp(12., 24.);
    let sector = hash(room as u32, 7, 1) * TAU + f32::from(slot) * TAU / 3.;
    let mut best: Option<(f32, Vec2)> = None;
    for (ring, radius) in [reach + 2., reach + 6., reach + 11., reach + 17.].into_iter().enumerate() {
        for k in 0..24 {
            let a = k as f32 / 24. * TAU;
            let p = anchor + Vec2::from_angle(a) * radius;
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for j in 0..9 {
                let q = if j == 8 { p } else { p + Vec2::from_angle(j as f32 / 8. * TAU) * 2.6 };
                let h = height(feed, q.x, q.y);
                lo = lo.min(h);
                hi = hi.max(h);
            }
            let road = feed
                .roads
                .get()
                .is_some_and(|bed| (0..8).any(|j| {
                    let q = p + Vec2::from_angle(j as f32 / 8. * TAU) * 3.5;
                    bed.hit(f64::from(q.x), f64::from(q.y)).is_some()
                }));
            if lo < shore + 1.2 || road || keep_out.iter().any(|(at, clear)| at.distance(p) < *clear) {
                continue;
            }
            let off = (a - sector).rem_euclid(TAU);
            let off = off.min(TAU - off);
            let score = (hi - lo) * 4. + off * 1.2 + ring as f32 * 0.5;
            if best.is_none_or(|(b, _)| score < b) {
                best = Some((score, p));
            }
        }
    }
    let at = best.map_or(anchor + Vec2::from_angle(sector) * (reach + 4.), |(_, p)| p);
    let here = Vec3::new(at.x, height(feed, at.x, at.y), at.y);
    // Turned to the sea when it is near, or else to look downhill.
    let (sea, far) = crate::landmark::seaward(&feed.ground, here);
    let open = if far > 0. && far < 900. {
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
    let site = Site { at: here, turn: (-open.x).atan2(-open.y) };
    SITES.lock().unwrap().insert((feed.seed, room, slot), site);
    drawn(site)
}

fn of<'a>(feed: &'a Feed, serial: u32) -> Option<&'a Nook> {
    feed.view.nooks.iter().find(|n| n.serial == serial)
}

/// Where the last thing added stands, across and back from the seat.
fn token_at(token: Token) -> Vec2 {
    match token {
        Token::RodRest => Vec2::new(0.55, -0.85),
        Token::SeedTin => Vec2::new(-1.75, -0.5),
        Token::Streamer => Vec2::new(1.85, -0.6),
        Token::Tub => Vec2::new(-1.7, 0.1),
        Token::BookBox => Vec2::new(0., 0.),
        Token::BagPeg => Vec2::new(-1.55, 0.25),
        Token::Slab => Vec2::new(1.75, 0.),
        Token::SecondSeat => Vec2::new(0.2, -1.7),
        Token::Aerial => Vec2::new(-1.8, 0.5),
        Token::Board => Vec2::new(0., -0.95),
        Token::Windbreak => Vec2::new(0., 0.),
    }
}

/// A place at a corner: across and back from the seat, the way they look,
/// and whether they sit.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    at: Vec2,
    face: Vec2,
    sit: bool,
}

fn spot(n: &Nook, who: usize, part: Part, since: f64) -> Spot {
    // The one it was made for has the left end, its builder the right.
    let end = if who == n.by { 0.5 } else { -0.5 };
    let seat = Spot { at: Vec2::new(end, 0.), face: -Vec2::Y, sit: true };
    match part {
        Part::Working(Step::Cleared) => Spot { at: Vec2::new(-0.3, 1.5), face: -Vec2::Y, sit: false },
        Part::Working(Step::Levelled) => Spot { at: Vec2::new(0.5, 1.25), face: -Vec2::Y, sit: false },
        Part::Working(Step::Seated) => Spot { at: Vec2::new(0.1, 0.95), face: -Vec2::Y, sit: false },
        Part::Working(Step::Finished) => {
            // The last minutes are spent trying the seat.
            if since > sim_core::nook::TURN as f64 - 9. {
                return seat;
            }
            let at = token_at(n.token);
            let stand = if at.length() < 0.3 { Vec2::new(0.1, 0.95) } else { at + Vec2::new(0., 0.85) };
            Spot { at: stand, face: (at - stand).normalize_or(-Vec2::Y), sit: false }
        }
        Part::Looking => {
            // They stand and take it in; someone who takes to it sits.
            if n.found.is_some_and(|f| f.took) && since > 7. {
                seat
            } else {
                Spot { at: Vec2::new(-0.4, 2.3), face: -Vec2::Y, sit: false }
            }
        }
        Part::Sitting => seat,
    }
}

fn stand(feed: &Feed, i: usize) -> Option<(Vec3, Vec2, bool, bool)> {
    let a = feed.view.poses.get(i)?;
    let (serial, part) = a.nook?;
    let n = of(feed, serial)?;
    let site = site(feed, n.room, n.slot);
    let now = feed.view.visual_time();
    let since = now - a.start as f64;
    let to = spot(n, i, part, since);
    let turned = |local: Vec2| {
        let v = site.rot() * Vec3::new(local.x, 0., local.y);
        Vec2::new(v.x, v.z)
    };
    // They come in from the way in, at a walk.
    let from = Vec2::new(0.6, 5.5);
    let far = from.distance(to.at);
    let u = since as f32 * 70. / far.max(0.01);
    if u < 1. {
        let at = from.lerp(to.at, u.max(0.));
        return Some((site.ground(feed, at), turned((to.at - from) / far), false, true));
    }
    let mut at = site.ground(feed, to.at);
    if to.sit {
        // Lowered onto a bench of the hall yard's height above its origin.
        at.y = site.at.y + site.rise(feed, to.at).max(0.) + SEAT - (crate::interior::FLOOR + crate::hall_yard::BENCH);
    }
    Some((at, turned(to.face), to.sit, false))
}

/// The place, the heading (kernel convention) and whether moving, for
/// `activity::station`.
pub fn station(feed: &Feed, i: usize) -> Option<(Vec3, f64, bool)> {
    let (at, face, _, walking) = stand(feed, i)?;
    Some((at, f64::from(FRAC_PI_2 - face.x.atan2(face.y)), walking))
}

/// Sitting on the plank.
pub fn seated(feed: &Feed, i: usize) -> bool {
    stand(feed, i).is_some_and(|(_, _, sit, walking)| sit && !walking)
}

/// The line `labour` reads for the work in hand.
pub fn script(a: &Pose) -> Option<&'static str> {
    work(a.nook?.1)
}

fn work(part: Part) -> Option<&'static str> {
    match part {
        Part::Working(Step::Cleared) => Some("raked"),
        Part::Working(Step::Levelled) => Some("hammered and raked"),
        Part::Working(Step::Seated) => Some("scraped and hammered"),
        Part::Working(Step::Finished) => Some("hammered and sorted"),
        _ => None,
    }
}

/// What they are doing, for captions: "is ...".
pub fn doing(d: &Content, frame: &crate::bridge::Frame, who: usize) -> Option<String> {
    let (serial, part) = frame.poses.get(who)?.nook?;
    let n = frame.nooks.iter().find(|n| n.serial == serial)?;
    let place = format!("{} {}", sim_core::nook::whereabouts(n.slot), d.rooms[n.room].spoken());
    let first = |i: usize| d.people[i].name.split(' ').next().unwrap_or("").to_string();
    Some(match part {
        Part::Working(Step::Cleared) => format!("is cutting back the growth at {place}, and has told nobody why"),
        Part::Working(Step::Levelled) => format!("is bedding flat stones at {place}"),
        Part::Working(Step::Seated) => format!("is setting a plank across two stones at {place}"),
        Part::Working(Step::Finished) => format!("is finishing the seat at {place}: {}", n.token.phrase()),
        Part::Looking => format!("has found the seat {} made at {place}", first(n.by)),
        Part::Sitting if who == n.by && n.found.is_some_and(|f| f.took) => {
            format!("is sitting on the seat made for {}, at {place}", first(n.whom))
        }
        Part::Sitting if who == n.by => format!("is sitting on the seat {} did not want, at {place}", first(n.whom)),
        Part::Sitting => format!("is sitting out on the seat {} made, at {place}", first(n.by)),
    })
}

// ----- what stands there ------------------------------------------------------

const STONE: u32 = 0x7b7970;
const STONE_PALE: u32 = 0x92908a;
const STONE_DARK: u32 = 0x66655f;
const EARTH: u32 = 0x5c5142;
const PLANK: u32 = 0xb48a58;
const POST: u32 = 0x6d5a41;
const BRAMBLE: [u32; 5] = [0x4a5a34, 0x5d6a3c, 0x6f6a3e, 0x3f4f30, 0x7a6f48];
const CANE: u32 = 0x8a7a5c;
const CUT: u32 = 0x6b5b3f;
const TURF: u32 = 0x596047;
const RUST: u32 = 0x7a4a33;
const TIN: u32 = 0x8c9aa0;

fn rgb(c: u32) -> [f32; 4] {
    color(c).to_linear().to_f32_array()
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Piece {
    /// What grew there before anyone looked at it.
    Thicket,
    /// The same, cut and stacked to one side.
    Stack,
    Floor,
    Bench,
    Token,
    Cloth,
    Left,
}

#[derive(Component)]
pub struct NookPiece {
    serial: u32,
    piece: Piece,
    home: Vec3,
}

#[derive(Component)]
pub struct NookRoot(u32);

/// A ragged mound of growth: a leaning pyramid on an uneven foot.
#[allow(clippy::too_many_arguments)]
fn tuft(s: &mut Soup, base: Vec3, r: f32, h: f32, n: usize, turn: f32, lean: Vec2, tint: [f32; 4]) {
    let apex = base + Vec3::new(lean.x, h, lean.y);
    let rim = |k: usize| {
        let a = turn + k as f32 / n as f32 * TAU;
        let wobble = 0.75 + 0.5 * hash(k as u32, (r * 977.) as u32, (h * 613.) as u32);
        base + Vec3::new(a.cos() * r * wobble, 0., a.sin() * r * wobble)
    };
    let mut tris = Vec::with_capacity(n * 3);
    for k in 0..n {
        // Wound to face outward and up.
        tris.extend([rim(k).to_array(), apex.to_array(), rim((k + 1) % n).to_array()]);
    }
    s.tris(&tris, tint);
}

fn thicket(site: &Site, feed: &Feed, seed: u32) -> Soup {
    let mut s = Soup::default();
    for k in 0..34 {
        let at = Vec2::new((hash(seed, k, 1) - 0.5) * 4.4, (hash(seed, k, 2) - 0.5) * 3.3);
        // Thickest in the middle, ragged at the edge.
        let middle = 1. - (at.length() / 2.8).min(1.);
        let r = 0.38 + 0.4 * hash(seed, k, 3);
        let h = 0.35 + (0.5 + 0.9 * middle) * hash(seed, k, 4);
        let y = site.rise(feed, at) - 0.06;
        let lean = Vec2::new(hash(seed, k, 9) - 0.5, hash(seed, k, 10) - 0.5) * 0.5;
        let tint = rgb(BRAMBLE[k as usize % BRAMBLE.len()]);
        tuft(&mut s, Vec3::new(at.x, y, at.y), r, h, 5 + (k % 3) as usize, hash(seed, k, 5) * TAU, lean, tint);
        // Dead canes arching out of it.
        if k % 2 == 0 {
            let out = Vec3::new(hash(seed, k, 7) - 0.5, 0., hash(seed, k, 8) - 0.5).normalize_or(Vec3::X);
            let foot = Vec3::new(at.x, y + h * 0.3, at.y);
            let knee = foot + Vec3::Y * (0.5 + 0.5 * hash(seed, k, 12)) + out * 0.25;
            s.beam(foot, knee, 0.018, rgb(CANE));
            s.beam(knee, knee + out * 0.55 - Vec3::Y * 0.12, 0.014, rgb(CANE));
        }
    }
    s
}

fn stack(site: &Site, feed: &Feed, seed: u32) -> Soup {
    let mut s = Soup::default();
    let at = Vec2::new(-2.9, 1.1);
    let y = site.rise(feed, at);
    for k in 0..9 {
        let layer = (k / 3) as f32;
        let across = (k % 3) as f32 - 1.;
        let turn = Quat::from_rotation_y(0.5 + (hash(seed, k, 11) - 0.5) * 0.5);
        s.boxed(
            Vec3::new(at.x + across * 0.16, y + 0.09 + layer * 0.15, at.y + across * 0.1),
            Vec3::new(0.85 - layer * 0.12, 0.07, 0.09),
            turn,
            rgb(if k % 2 == 0 { CUT } else { CANE }),
        );
    }
    s
}

fn floor(site: &Site, feed: &Feed, seed: u32) -> Soup {
    let mut s = Soup::default();
    // Trodden earth under and between the stones.
    s.prism(Vec3::new(0., site.rise(feed, Vec2::new(0., 0.25)) - 0.05, 0.25), 2.25, 0.09, 11, 0.4, rgb(EARTH));
    for ix in -3i32..=3 {
        for iz in -2i32..=2 {
            let k = ((ix + 3) * 5 + iz + 2) as u32;
            // Whatever flat stones the place gave up: no two alike, and
            // the corners of the patch left ragged.
            if (ix.abs() == 3 && iz.abs() == 2) || hash(seed, k, 26) < 0.08 {
                continue;
            }
            let at = Vec2::new(
                ix as f32 * 0.56 + (hash(seed, k, 21) - 0.5) * 0.3,
                iz as f32 * 0.52 + 0.25 + (hash(seed, k, 22) - 0.5) * 0.26,
            );
            let r = 0.2 + 0.17 * hash(seed, k, 23);
            let y = site.rise(feed, at);
            let tint = [STONE, STONE_PALE, STONE_DARK, STONE][(hash(seed, k, 27) * 4.) as usize % 4];
            s.prism(
                Vec3::new(at.x, y - 0.03, at.y),
                r,
                0.1 + 0.05 * hash(seed, k, 24),
                4 + (hash(seed, k, 28) * 4.) as usize,
                hash(seed, k, 25) * TAU,
                rgb(tint),
            );
        }
    }
    s
}

fn bench() -> Soup {
    let mut s = Soup::default();
    for end in [-0.72, 0.72] {
        s.prism(Vec3::new(end, 0., 0.), 0.3, SEAT - 0.07, 6, end, rgb(STONE));
    }
    s.boxed(Vec3::new(0., SEAT - 0.035, 0.), Vec3::new(HALF, 0.035, 0.24), Quat::IDENTITY, rgb(PLANK));
    // The plank is an old one: a paler patch where something was bolted,
    // and a stripe of the blue it was once painted along one edge.
    s.boxed(Vec3::new(0.62, SEAT + 0.001, 0.05), Vec3::new(0.1, 0.002, 0.08), Quat::IDENTITY, rgb(0xcdb48c));
    s.boxed(Vec3::new(-0.2, SEAT - 0.035, 0.242), Vec3::new(0.7, 0.03, 0.003), Quat::IDENTITY, rgb(0x54708a));
    s
}

fn token(token: Token) -> Soup {
    let mut s = Soup::default();
    let post = |s: &mut Soup, h: f32| s.boxed(Vec3::new(0., h / 2., 0.), Vec3::new(0.045, h / 2., 0.045), Quat::IDENTITY, rgb(POST));
    match token {
        Token::RodRest => {
            post(&mut s, 0.95);
            for side in [-1., 1.] {
                s.boxed(
                    Vec3::new(side * 0.09, 1.04, 0.),
                    Vec3::new(0.03, 0.14, 0.03),
                    Quat::from_rotation_z(-side * 0.6),
                    rgb(POST),
                );
            }
        }
        Token::SeedTin => {
            post(&mut s, 1.45);
            s.prism(Vec3::new(0.11, 1.2, 0.), 0.1, 0.16, 8, 0., rgb(TIN));
            s.boxed(Vec3::new(0.11, 1.19, 0.), Vec3::new(0.16, 0.012, 0.16), Quat::IDENTITY, rgb(POST));
        }
        Token::Streamer => post(&mut s, 2.5),
        Token::Tub => {
            s.prism(Vec3::ZERO, 0.42, 0.44, 10, 0., rgb(RUST));
            s.prism(Vec3::Y * 0.4, 0.37, 0.05, 10, 0., rgb(0x3a2f26));
        }
        Token::BookBox => {
            s.boxed(Vec3::new(-0.2, 0.17, 0.02), Vec3::new(0.26, 0.13, 0.17), Quat::IDENTITY, rgb(0x54708a));
            s.boxed(Vec3::new(-0.2, 0.31, 0.02), Vec3::new(0.29, 0.02, 0.2), Quat::IDENTITY, rgb(0x3f566b));
        }
        Token::BagPeg => {
            post(&mut s, 1.35);
            s.boxed(Vec3::new(0.12, 1.2, 0.), Vec3::new(0.12, 0.025, 0.025), Quat::from_rotation_z(0.25), rgb(POST));
        }
        Token::Slab => {
            for end in [-0.28, 0.28] {
                s.prism(Vec3::new(0., 0., end), 0.2, 0.8, 5, end, rgb(STONE));
            }
            s.boxed(Vec3::new(0., 0.84, 0.), Vec3::new(0.34, 0.04, 0.52), Quat::IDENTITY, rgb(STONE_PALE));
        }
        Token::SecondSeat => {
            for end in [-0.4, 0.4] {
                s.prism(Vec3::new(end, 0., 0.), 0.24, 0.3, 6, end, rgb(STONE));
            }
            s.boxed(Vec3::new(0., 0.33, 0.), Vec3::new(0.62, 0.03, 0.2), Quat::IDENTITY, rgb(PLANK));
        }
        Token::Aerial => {
            post(&mut s, 3.2);
            s.beam(Vec3::new(0., 3.15, 0.), Vec3::new(1.5, 0.2, -0.4), 0.012, rgb(0x2b2a28));
            s.boxed(Vec3::new(1.5, 0.12, -0.4), Vec3::new(0.03, 0.12, 0.03), Quat::IDENTITY, rgb(POST));
        }
        Token::Board => {
            s.prism(Vec3::ZERO, 0.33, 0.62, 12, 0., rgb(0x4d6b74));
            s.prism(Vec3::Y * 0.62, 0.345, 0.025, 12, 0., rgb(RUST));
        }
        Token::Windbreak => {
            // An arc on the weather side, behind and to the left.
            for k in 0..9 {
                let a = PI * 0.62 + k as f32 * 0.19;
                let at = Vec2::from_angle(a) * 2.0;
                let turf = k % 2 == 0;
                s.boxed(
                    Vec3::new(at.x, 0.22, -at.y + 0.3),
                    Vec3::new(0.26, if turf { 0.24 } else { 0.3 }, 0.2),
                    Quat::from_rotation_y(a + FRAC_PI_2),
                    rgb(if turf { TURF } else { STONE }),
                );
                s.boxed(
                    Vec3::new(at.x, 0.56, -at.y + 0.3),
                    Vec3::new(0.22, 0.1, 0.17),
                    Quat::from_rotation_y(a + FRAC_PI_2 + 0.2),
                    rgb(if turf { STONE } else { TURF }),
                );
            }
        }
    }
    s
}

fn left(what: u8) -> Soup {
    let mut s = Soup::default();
    match LEFT.get(what as usize).copied().unwrap_or("") {
        w if w.contains("shell") => {
            s.prism(Vec3::ZERO, 0.075, 0.03, 7, 0.3, rgb(0xf2efe6));
            s.prism(Vec3::new(0.01, 0.03, 0.), 0.045, 0.02, 7, 0.3, rgb(0xe6e0d2));
        }
        w if w.contains("stone") => s.prism(Vec3::ZERO, 0.07, 0.035, 8, 0., rgb(0x8d8f92)),
        w if w.contains("feather") => s.boxed(Vec3::new(0., 0.12, 0.), Vec3::new(0.012, 0.13, 0.035), Quat::from_rotation_z(0.35), rgb(0xe9e9e4)),
        w if w.contains("cord") => {
            s.prism(Vec3::ZERO, 0.06, 0.035, 6, 0., rgb(0x2f5f9a));
            s.boxed(Vec3::new(0.08, 0.012, 0.03), Vec3::new(0.07, 0.01, 0.012), Quat::from_rotation_y(0.5), rgb(0x2f5f9a));
        }
        _ => s.prism(Vec3::ZERO, 0.055, 0.1, 8, 0., rgb(0x3f8f6a)),
    }
    s
}

#[derive(Default)]
pub struct Built {
    nooks: HashMap<u32, (Entity, (usize, u8, Token, Option<u8>, i32))>,
    matte: Option<Handle<StandardMaterial>>,
    cloth: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
}

/// Builds each corner once and shows as much of it as has been made.
pub fn show(
    mut commands: Commands,
    feed: Res<Feed>,
    v: Res<View>,
    time: Res<Time>,
    mut built: Local<Built>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut roots: Query<(&NookRoot, &mut Transform), Without<NookPiece>>,
    mut pieces: Query<(&NookPiece, &mut Transform, &mut Visibility)>,
) {
    let nooks = &feed.view.nooks;
    if nooks.is_empty() && built.nooks.is_empty() {
        return;
    }
    let matte = built
        .matte
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.95,
                double_sided: true,
                cull_mode: None,
                ..default()
            })
        })
        .clone();
    let cloth = built
        .cloth
        .get_or_insert_with(|| {
            (
                meshes.add(Cuboid::new(1., 1., 1.)),
                materials.add(StandardMaterial {
                    base_color: color(0xb5382c),
                    perceptual_roughness: 1.,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                }),
            )
        })
        .clone();
    built.nooks.retain(|serial, (root, _)| {
        let here = nooks.iter().any(|n| n.serial == *serial);
        if !here {
            commands.entity(*root).despawn();
        }
        here
    });
    for n in nooks {
        let site = site(&feed, n.room, n.slot);
        // Built again if the ground under it is drawn at another height.
        let kit = (n.room, n.slot, n.token, n.left.map(|l| l.what), (site.at.y * 50.) as i32);
        if built.nooks.get(&n.serial).is_some_and(|(_, old)| *old == kit) {
            continue;
        }
        if let Some((old, _)) = built.nooks.remove(&n.serial) {
            commands.entity(old).despawn();
        }
        let serial = n.serial;
        let seed = serial.wrapping_mul(131).wrapping_add(n.room as u32);
        let root = commands
            .spawn((
                NookRoot(serial),
                Name::new(format!("corner {serial}")),
                Transform::from_translation(site.at).with_rotation(site.rot()),
                Visibility::Inherited,
            ))
            .id();
        let mut solid = |commands: &mut Commands, piece: Piece, soup: Soup, home: Vec3| {
            commands.spawn((
                NookPiece { serial, piece, home },
                Mesh3d(meshes.add(soup.mesh())),
                MeshMaterial3d(matte.clone()),
                Transform::from_translation(home),
                Visibility::Hidden,
                ChildOf(root),
            ));
        };
        solid(&mut commands, Piece::Thicket, thicket(&site, &feed, seed), Vec3::ZERO);
        solid(&mut commands, Piece::Stack, stack(&site, &feed, seed), Vec3::ZERO);
        solid(&mut commands, Piece::Floor, floor(&site, &feed, seed), Vec3::ZERO);
        let lift = site.rise(&feed, Vec2::ZERO).max(0.);
        solid(&mut commands, Piece::Bench, bench(), Vec3::Y * lift);
        let at = token_at(n.token);
        let home = Vec3::new(at.x, site.rise(&feed, at).max(-0.05), at.y);
        solid(&mut commands, Piece::Token, token(n.token), home);
        if n.token == Token::Streamer {
            commands.spawn((
                NookPiece { serial, piece: Piece::Cloth, home: home + Vec3::Y * 2.35 },
                Mesh3d(cloth.0.clone()),
                MeshMaterial3d(cloth.1.clone()),
                Transform::from_translation(home + Vec3::Y * 2.35),
                Visibility::Hidden,
                ChildOf(root),
            ));
        }
        if let Some(l) = n.left {
            solid(&mut commands, Piece::Left, left(l.what), Vec3::new(0.62, lift + SEAT, 0.02));
        }
        built.nooks.insert(serial, (root, kit));
    }
    // Seen from far off the residents are drawn larger; their seat keeps pace.
    let size = crate::cast::ground_scale(1., v.span, false, v.follow);
    for (root, mut tr) in &mut roots {
        if nooks.iter().any(|n| n.serial == root.0) {
            tr.scale = Vec3::splat(size);
        }
    }
    let now = feed.view.visual_time();
    let secs = time.elapsed_secs();
    let wind = crate::smoke::drift(&feed);
    let blow = (crate::water::wind_kmh(&feed) / 30.).clamp(0.15, 1.5);
    for (p, mut tr, mut vis) in &mut pieces {
        let Some(n) = nooks.iter().find(|n| n.serial == p.serial) else {
            continue;
        };
        let made = n.built(now);
        let shown = match p.piece {
            Piece::Thicket => {
                // Cut from the top down over the first turn.
                tr.scale = Vec3::new(1., (1. - made).clamp(0.02, 1.), 1.);
                made < 0.98
            }
            Piece::Stack => {
                tr.scale = Vec3::new(1., made.clamp(0.05, 1.), 1.);
                // The cuttings go on someone's fire in the end.
                made > 0.08 && made < 3.6
            }
            Piece::Floor => {
                // Laid from the back toward the way in.
                let u = (made - 1.).clamp(0., 1.);
                tr.scale = Vec3::new(1., 1., u.max(0.05));
                tr.translation = p.home + Vec3::new(0., 0., -1.2 * (1. - u));
                made > 1.04
            }
            Piece::Bench => made > 2.45,
            Piece::Token => {
                let u = (made - 3.).clamp(0., 1.);
                tr.scale = Vec3::new(1., ((u - 0.3) / 0.5).clamp(0.05, 1.), 1.);
                u > 0.3
            }
            Piece::Cloth => {
                // A strip of cloth streaming downwind from the pole top.
                let dir = site(&feed, n.room, n.slot).rot().inverse() * Vec3::new(wind.x, 0., wind.y).normalize_or(Vec3::X);
                let flap = 0.25 * (secs * 7. + p.serial as f32).sin() * blow;
                let droop = (1.1 - blow).clamp(0.1, 0.9);
                let along = (dir * (1. - droop * 0.6) - Vec3::Y * droop).normalize();
                let len = 0.7;
                tr.translation = p.home + along * len / 2.;
                tr.rotation = Quat::from_rotation_arc(Vec3::X, along) * Quat::from_rotation_x(flap);
                tr.scale = Vec3::new(len, 0.16, 0.012);
                made > 3.85
            }
            Piece::Left => true,
        };
        vis.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_turn_of_work_is_bodily_work() {
        for step in Step::ALL {
            let line = work(Part::Working(step)).unwrap();
            assert!(crate::labour::read(line)[0].is_some(), "{step:?}: {line}");
        }
        assert!(work(Part::Sitting).is_none());
    }

    /// The first afternoon on the island: whoever is out cutting a corner
    /// back is at the corner, on dry ground clear of the pitch.
    #[test]
    fn the_one_at_work_is_at_the_corner() {
        // The first turn of work on the roster the game opens on. When it
        // comes shifts with everything else the island does, so find it.
        let mut scout = sim_core::Sim::new(42, sim_core::EVERYONE);
        let first_turn = (1..=5 * 1440u64)
            .find(|&minute| {
                scout.advance(minute);
                let by: Vec<_> = scout.nooks().iter().map(|n| n.by).collect();
                by.into_iter().any(|i| matches!(scout.nook_part(i), Some((_, Part::Working(_)))))
            })
            .expect("no corner worked on in five days")
            + 1;
        let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), first_turn);
        assert!(!feed.view.nooks.is_empty(), "no corner begun on the first day");
        let mut at_work = 0;
        for n in &feed.view.nooks {
            let site = site(&feed, n.room, n.slot);
            assert!(site.at.y > crate::water::LEVEL + 1., "{site:?}");
            if feed.data.rooms[n.room].key == sim_core::field_game::VENUE {
                let pitch = crate::field_game::pitch(&feed.data, n.room);
                assert!(pitch.xz().distance(site.at.xz()) > crate::field_game::HALF_LENGTH + 4., "{site:?} on the pitch");
            }
            let Some((_, part)) = feed.view.poses[n.by].nook else { continue };
            at_work += 1;
            assert!(matches!(part, Part::Working(Step::Cleared)));
            let (at, _, _) = station(&feed, n.by).unwrap();
            assert!(at.distance(site.at) < 7., "{at} {site:?}");
            // And that is where they are drawn.
            let drawn = crate::sample_pose(&feed, n.by).0;
            let name = &feed.data.people[n.by].name;
            assert!(drawn.distance(site.at) < 7., "{name} drawn at {drawn}, corner {site:?}");
            assert_eq!(crate::labour::read(script(&feed.view.poses[n.by]).unwrap())[0], Some(crate::labour::Motion::Rake));
            assert!(doing(&feed.data, &feed.view, n.by).unwrap().starts_with("is cutting back the growth"));
        }
        assert!(at_work > 0, "nobody was at work at minute {first_turn}");
    }

    #[test]
    fn every_token_has_something_to_show() {
        for t in [
            Token::RodRest,
            Token::SeedTin,
            Token::Streamer,
            Token::Tub,
            Token::BookBox,
            Token::BagPeg,
            Token::Slab,
            Token::SecondSeat,
            Token::Aerial,
            Token::Board,
            Token::Windbreak,
        ] {
            let at = token_at(t);
            // Nothing stands where a sitter's legs go.
            assert!(at.length() < 0.3 || at.y < -0.7 || at.x.abs() > 1.4, "{t:?} at {at:?}");
            let _ = token(t).mesh();
        }
        for k in 0..LEFT.len() as u8 {
            let _ = left(k).mesh();
        }
    }
}
