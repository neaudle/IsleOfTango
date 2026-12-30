// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bridges, as ground. A span is a straight floor of boards from one bank to
//! the other, and only as much of it is there as has been laid: past the last
//! board there is a drop to whatever was there before. Who lays it, and what
//! from, is `works`. Like the ferry's deck it lies over the land, which goes
//! on being what it was underneath.

use crate::noise::smoothstep;
use crate::world::{Look, Obstacle};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::sync::atomic::{AtomicU32, Ordering};

/// A bridge before there is any of it. Each of its ends is the end of a road.
pub struct SpanPlan {
    pub name: &'static str,
    /// The end it is built from, and the end it is built to.
    pub from: Vec2,
    pub to: Vec2,
}

#[derive(Debug)]
pub struct Span {
    pub name: &'static str,
    /// The top of the floor in the middle of each end.
    pub from: Vec3,
    pub to: Vec3,
    /// How high the ground is `RUN_ON` out from each end, by the left edge
    /// and the right of the way it is built.
    feet: [[f32; 2]; 2],
    /// Boards down so far.
    laid: AtomicU32,
    /// What holds it up, a stretch at a time, for whatever comes at it from
    /// the side: nothing on wheels goes between the timbers.
    under: Vec<Obstacle>,
}

/// How far one board takes the floor, m.
pub const BOARD: f32 = 0.32;
/// Half how wide the floor is, and the timber along each edge of it that
/// keeps wheels on: how high and how wide, m.
pub const HALF: f32 = 1.35;
pub const KERB: f32 = 0.16;
pub const KERB_WIDE: f32 = 0.2;
/// How far in from either end it takes to come up to that, m. A square end
/// to it turns over whoever comes on a little wide.
pub const LEAD: f32 = 1.2;
/// How far out from either end boards lead up to it, m. The road tilts and
/// the floor does not, so one corner of it would stand proud of the gravel.
pub const RUN_ON: f32 = 1.6;
/// How far the middle of it stands above a line from end to end, m.
const RISE: f32 = 0.5;
/// How much of it is felt from underneath at a time, how far that is below
/// the top of the floor and how far down it goes, m.
const STRETCH: f32 = 1.6;
const THICK: f32 = 0.16;
const DEEP: f32 = 4.0;
/// More than people will step up or down on the way somewhere, m.
const STEP: f32 = 0.3;
/// The `tint` of what is under a bridge. The boards beside them count up.
pub const UNDER: u8 = 255;

impl Span {
    pub fn new(name: &'static str, from: Vec3, to: Vec3, land: impl Fn(Vec2) -> f32) -> Span {
        let mut span = Span { name, from, to, feet: [[0.0; 2]; 2], laid: AtomicU32::new(0), under: Vec::new() };
        let (long, way) = (span.long(), span.way());
        span.feet = [-RUN_ON, long + RUN_ON].map(|along| [-HALF, HALF].map(|across| land(span.at(across, along))));
        let stretches = (long / STRETCH) as usize;
        for k in 0..stretches {
            let (a, b) = (k as f32 * STRETCH, if k + 1 == stretches { long } else { (k + 1) as f32 * STRETCH });
            // Under the lower end of it, so it never shows through.
            let top = span.level(a).min(span.level(b)) - THICK;
            let at = span.at(0.0, (a + b) * 0.5);
            span.under.push(Obstacle { look: Look::Works, centre: Vec3::new(at.x, top - DEEP * 0.5, at.y), half: Vec3::new(HALF + 0.1, DEEP * 0.5, (b - a) * 0.5), yaw: way.x.atan2(way.y), tint: UNDER });
        }
        span
    }
    /// The same bridge on an island apart, with none of it built.
    pub fn apart(&self) -> Span {
        Span { name: self.name, from: self.from, to: self.to, feet: self.feet, laid: AtomicU32::new(0), under: self.under.clone() }
    }
    pub fn long(&self) -> f32 {
        self.from.xz().distance(self.to.xz())
    }
    /// How many boards the whole of it takes.
    pub fn boards(&self) -> u32 {
        (self.long() / BOARD).ceil() as u32
    }
    pub fn laid(&self) -> u32 {
        self.laid.load(Ordering::Relaxed)
    }
    /// Whoever builds it says how far they have got.
    pub fn set_laid(&self, boards: u32) {
        self.laid.store(boards.min(self.boards()), Ordering::Relaxed);
    }
    /// There is a way over.
    pub fn open(&self) -> bool {
        self.laid() >= self.boards()
    }
    /// How far the floor reaches from the end it is built from, m.
    pub fn reach(&self) -> f32 {
        (self.laid() as f32 * BOARD).min(self.long())
    }
    /// Unit vector the way it is built.
    pub fn way(&self) -> Vec2 {
        (self.to - self.from).xz().normalize()
    }
    /// A point in the bridge's own frame: x to the right of the way it is
    /// built, y along it.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let (way, d) = (self.way(), p - self.from.xz());
        Vec2::new(d.dot(way.perp()), d.dot(way))
    }
    pub fn at(&self, across: f32, along: f32) -> Vec2 {
        let way = self.way();
        self.from.xz() + way * along + way.perp() * across
    }
    /// How high the floor is, or will be, this far along. It rises a little
    /// in the middle, clear of the banks and of the water.
    pub fn level(&self, along: f32) -> f32 {
        let t = (along / self.long()).clamp(0.0, 1.0);
        self.from.y + (self.to.y - self.from.y) * t + RISE * 4.0 * t * (1.0 - t)
    }
    /// The top of the boards or the kerb under a point, if they are there.
    pub fn floor(&self, p: Vec2) -> Option<f32> {
        // Most of the world is nowhere near one.
        if (p.x - self.from.x).abs() > 60.0 || (p.y - self.from.z).abs() > 60.0 || self.laid() == 0 {
            return None;
        }
        let q = self.local(p);
        if q.x.abs() > HALF || !(0.0..=self.reach()).contains(&q.y) {
            return None;
        }
        let kerb = KERB * (q.y.min(self.long() - q.y) / LEAD).clamp(0.0, 1.0);
        Some(self.level(q.y) + kerb * smoothstep(HALF - KERB_WIDE - 0.06, HALF - KERB_WIDE, q.x.abs()))
    }
    /// The height of the boards that lead up to it, `out` from the end it is
    /// built from or the far one: level where they meet the floor, and lying
    /// on the ground at their foot.
    pub fn ramp(&self, far: bool, across: f32, out: f32) -> f32 {
        let [left, right] = self.feet[far as usize];
        let foot = left + (right - left) * (across / HALF * 0.5 + 0.5);
        let top = if far { self.to.y } else { self.from.y };
        top + (foot - top) * out / RUN_ON
    }
    /// The same under a point, if they are down. The ground may be higher.
    pub fn run_on(&self, p: Vec2) -> Option<f32> {
        if (p.x - self.from.x).abs() > 60.0 || (p.y - self.from.z).abs() > 60.0 || self.laid() == 0 {
            return None;
        }
        let q = self.local(p);
        let far = q.y > 0.0;
        let out = if far { q.y - self.long() } else { -q.y };
        (q.x.abs() <= HALF && (0.0..=RUN_ON).contains(&out) && (!far || self.open())).then(|| self.ramp(far, q.x, out))
    }
    /// Too near the side of it for somebody this far round.
    pub fn edge(&self, p: Vec2, room: f32) -> bool {
        self.floor(p).is_some() && self.local(p).x.abs() > HALF - KERB_WIDE - room * 0.5
    }
    /// One stride from here to there goes on or off it other than where the
    /// floor meets the ground.
    pub fn drops_between(&self, a: Vec2, b: Vec2, land: impl Fn(Vec2) -> f32) -> bool {
        let (on, off) = match (self.floor(a).is_some(), self.floor(b).is_some()) {
            (true, false) => (a, b),
            (false, true) => (b, a),
            _ => return false,
        };
        (self.level(self.local(on).y) - land(off)).abs() > STEP
    }
    /// What there is to run into near a point, coming at it from below.
    pub fn solids(&self, x: f32, z: f32) -> &[Obstacle] {
        let far = (x - self.from.x).abs() > 60.0 || (z - self.from.z).abs() > 60.0;
        let up = if far { 0 } else if self.open() { self.under.len() } else { (self.reach() / STRETCH) as usize };
        &self.under[..up.min(self.under.len())]
    }
    /// Is this over the ground a bridge goes across, built or not?
    pub fn crosses(&self, p: Vec2, room: f32) -> bool {
        let q = self.local(p);
        q.x.abs() < HALF + room && q.y > -room && q.y < self.long() + room
    }
}

/// The board by a bridge that says what it is waiting for (`Look::Works`).
pub fn notice(world: &super::World, ob: &Obstacle) -> Option<usize> {
    (ob.look == Look::Works).then_some(ob.tint as usize).filter(|&k| k < world.spans.len())
}
