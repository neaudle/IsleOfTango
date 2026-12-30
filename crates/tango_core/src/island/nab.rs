// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Nab: a high headland off the end of the Bay Road, cut off by the Gut,
//! which the tide runs through. The old trestle over it has lost some of its
//! deck. Boards laid there (`works.rs`) are the very ones the wheels go over,
//! so how many are enough depends on who is driving.
//!
//! On top is a wartime lookout with a pair of floats in it, and from there the
//! Button can be seen, a rock in the bay that only a rover with floats on gets
//! to with its hat still on.

use crate::cargo::ItemKind;
use super::SEAT;
use crate::people::Put;
use crate::world::{Hillside, Look, Obstacle, Place, RoadPlan, Surface, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::FRAC_PI_2;

/// The end of the made road, where the bridge starts.
pub const GUT: &str = "The Gut";
pub const NAB: &str = "The Nab";
pub const BUTTON: &str = "The Button";
const NAB_TRACK: &str = "Nab Track";
pub(super) const BAY_ROAD_ENDS: (f32, f32) = (3102.0, 2940.0);
const FAR_END: (f32, f32) = (3110.0, 3012.0);
/// The rock, and where on it the cap is.
pub(super) const BUTTON_AT: Vec2 = Vec2::new(3000.0, 3085.0);

/// The middle of the lookout's floor, and what it was put there to watch.
const LOOKOUT: Vec2 = Vec2::new(3098.0, 3158.0);
const WATCHES: Vec2 = Vec2::new(2600.0, 2440.0);
/// Half its size: across, up and front to back, and half the thickness of its walls, m.
pub const HUT: Vec3 = Vec3::new(2.3, 1.1, 1.8);
pub const CONCRETE: f32 = 0.14;

/// From the middle of one plank of the deck to the next, and half its size, m.
const PITCH: f32 = 0.3;
const PLANK: Vec2 = Vec2::new(0.65, 0.14);
/// How thick a plank is drawn, m. What is solid goes further down, so that
/// nothing that lands on it hard comes out underneath.
pub const THICK: f32 = 0.032;
/// How many are missing, and how far over the first of those is, 0..1.
const MISSING: usize = 9;
const GAP: f32 = 0.56;
/// How far out the handrail is: far enough that a board carried across the
/// rover goes by inside it.
pub const RAIL: f32 = 1.13;
/// From one pair of legs to the next, m.
const BENT: f32 = 5.4;

/// They go over the land in turn. They say how high the ground is at each z,
/// so where two overlap they agree.
pub(super) fn hills() -> Vec<Hillside> {
    let nab = |x: f32, z: f32, reach: f32, foot: f32| Hillside {
        centre: Vec2::new(x, z),
        reach,
        foot,
        bow: 0.0,
        ragged: 24.0,
        up: vec![(3240.0, 41.0), (3172.0, 38.0), (3148.0, 36.5), (3104.0, 25.0), (3052.0, 14.0), (3010.0, 11.5), (2960.0, 11.5)],
    };
    // The Button's two broken ribs stand across the view from the lookout.
    // Leave the low saddle between them open to the water on the Nab side.
    let rib = |x, z, reach, foot, up| Hillside {
        centre: Vec2::new(x, z),
        reach,
        foot,
        bow: 0.6,
        ragged: 5.0,
        up,
    };
    vec![
        Hillside { centre: Vec2::new(3100.0, 2914.0), reach: 22.0, foot: 46.0, bow: 0.0, ragged: 0.0, up: vec![(3100.0, 11.5), (2800.0, 11.5)] },
        nab(3120.0, 3048.0, 46.0, 72.0),
        nab(3158.0, 3112.0, 50.0, 82.0),
        // A scoop in the west cliff. The beach shelves out beyond low
        // water so the floats can touch down on the way home at any tide.
        Hillside {
            centre: Vec2::new(3056.0, 3048.0),
            reach: 27.0,
            foot: 44.0,
            bow: 8.0,
            ragged: 5.0,
            up: vec![(3074.0, -8.0), (3063.0, -2.3), (3053.0, 0.0), (3042.0, 1.9), (3034.0, 5.4), (3019.0, 11.5)],
        },
        nab(3114.0, 3164.0, 36.0, 64.0),
        Hillside { centre: BUTTON_AT, reach: 9.0, foot: 60.0, bow: 0.0, ragged: 26.0, up: vec![(3300.0, 3.4), (2800.0, 3.4)] },
        // A shelf running out under the water, wide enough to come ashore
        // from either end of the Gut even when the tide is out.
        Hillside { centre: Vec2::new(3016.0, 3072.0), reach: 7.0, foot: 23.0, bow: 0.0, ragged: 2.0, up: vec![(3096.0, 1.8), (3072.0, -0.9), (3056.0, -2.5)] },
        rib(2984.0, 3072.0, 5.0, 19.0, vec![(3088.0, 4.0), (3072.0, 25.0), (3064.0, 19.0), (3056.0, 7.0)]),
        rib(2992.0, 3104.0, 4.0, 18.0, vec![(3120.0, 6.0), (3104.0, 16.0), (3096.0, 8.0)]),
    ]
}

/// Which way the lookout looks.
fn view() -> Vec2 {
    (WATCHES - LOOKOUT).normalize()
}

const SLIP: Vec2 = Vec2::new(3065.0, 3042.0);

pub(super) fn roads() -> Vec<RoadPlan> {
    let back = |by: f32| (LOOKOUT - view() * by).into();
    vec![
        RoadPlan { name: "Lookout Yard", kind: Surface::Gravel, half_width: 4.6, max_grade: 0.02, through: vec![back(0.0), back(4.0), back(8.0)] },
        RoadPlan {
            name: NAB_TRACK,
            kind: Surface::Dirt,
            half_width: 1.2,
            max_grade: 0.3,
            through: vec![FAR_END, (3113.0, 3024.0), (3125.0, 3042.0), (3144.0, 3062.0), (3154.0, 3092.0), (3144.0, 3122.0), (3126.0, 3148.0), back(8.0)],
        },
        RoadPlan {
            name: "Button Brae",
            kind: Surface::Dirt,
            half_width: 1.35,
            max_grade: 0.25,
            through: vec![(3125.0, 3042.0), (3108.0, 3039.0), (3092.0, 3032.0), (3081.0, 3033.0), (3073.0, 3037.0), SLIP.into()],
        },
    ]
}

pub(super) fn places() -> Vec<Place> {
    let place = |name, pos, radius| Place { name, pos, radius };
    vec![place(GUT, Vec2::from(BAY_ROAD_ENDS) - Vec2::Y * 4.0, 9.0), place(NAB, LOOKOUT - view() * 5.0, 9.0), place(BUTTON, BUTTON_AT, 14.0)]
}

/// The bridge from end to end, on the level of its deck.
#[derive(Clone, Copy)]
pub struct Bridge {
    from: Vec3,
    to: Vec3,
    pub yaw: f32,
    pub long: f32,
}

impl Bridge {
    /// From the end of one road as it was built to the end of the other.
    pub fn of(world: &World) -> Option<Bridge> {
        let end = |name: &str| world.roads.iter().find(|r| r.name == name).map(|r| r.pts[0]);
        let (a, b) = (end("Bay Road")?, end(NAB_TRACK)?);
        let way = (b - a).xz().normalize_or_zero();
        // It runs in over the ground a little at either end.
        let long = (b - a).xz().length();
        let on = |s: f32| a.lerp(b, s / long);
        Some(Bridge { from: on(1.6), to: on(long - 0.5), yaw: way.x.atan2(way.y), long: long - 2.1 })
    }

    /// So far along, to one side and above the deck.
    pub fn at(&self, along: f32, side: f32, up: f32) -> Vec3 {
        self.from.lerp(self.to, along / self.long) + Quat::from_rotation_y(self.yaw) * Vec3::X * side + Vec3::Y * up
    }

    fn planks(&self) -> usize {
        (self.long / PITCH) as usize
    }

    /// Which plank is the first to be missing.
    fn first(&self) -> usize {
        (self.planks() as f32 * GAP) as usize
    }

    /// How far along the hole starts and ends.
    pub fn hole(&self) -> (f32, f32) {
        (self.first() as f32 * PITCH, (self.first() + MISSING) as f32 * PITCH)
    }

    /// How many boards it is short of being whole.
    pub fn short(&self, world: &World) -> usize {
        MISSING - world.laid()
    }

    /// How far along each pair of legs is.
    pub fn legs(&self) -> impl Iterator<Item = f32> + use<> {
        let n = (self.long / BENT) as usize;
        let each = self.long / n as f32;
        (0..=n).map(move |k| k as f32 * each)
    }
}

/// All of the bridge: planks, whether or not they are there yet (`World::laid`),
/// and what holds them up.
fn trestle(world: &World) -> Vec<Obstacle> {
    let Some(bridge) = Bridge::of(world) else { return Vec::new() };
    let mut all = Vec::new();
    // Wing boards at either end, that bring in whoever comes at it crooked.
    for (end, out) in [(0.0, -1.0), (bridge.long, 1.0)] {
        for side in [-1.0, 1.0f32] {
            let (wide, long) = (0.55, 2.6f32);
            let centre = bridge.at(end + out * long * 0.5, side * (0.75 + wide * 0.5), -0.1);
            let half = Vec3::new(0.04, 0.5, wide.hypot(long) * 0.5);
            all.push(Obstacle { look: Look::Trestle, centre, half, yaw: bridge.yaw + (out * side * wide).atan2(long), tint: 3 });
        }
    }
    let mut put = |look, centre: Vec3, half: Vec3, tint| all.push(Obstacle { look, centre, half, yaw: bridge.yaw, tint });
    let first = bridge.first();
    for k in 0..bridge.planks() {
        let missing = (first..first + MISSING).contains(&k).then(|| (k - first + 1) as u8);
        put(Look::Span, bridge.at((k as f32 + 0.5) * PITCH, 0.0, -0.05), Vec3::new(PLANK.x, 0.05, PLANK.y), missing.unwrap_or(0));
    }
    // Two bearers right along, just outside where any wheel goes, so that a
    // hole is a hole. Then a handrail to each side.
    let pieces = (bridge.long / 1.5) as usize;
    let each = bridge.long / pieces as f32;
    for k in 0..pieces {
        for side in [-1.0, 1.0] {
            let mut run = |x: f32, low: f32, high: f32, thick: f32| {
                put(Look::Trestle, bridge.at((k as f32 + 0.5) * each, side * x, (low + high) * 0.5), Vec3::new(thick, (high - low) * 0.5, each * 0.5), 0);
            };
            run(0.58, -0.26, -THICK - 0.004, 0.08);
            // The rails went with the planks, which shows from either end.
            let (from, to) = bridge.hole();
            if (k as f32 + 1.0) * each < from || k as f32 * each > to {
                run(RAIL, 0.6, 0.67, 0.035);
            }
        }
    }
    // A kerb is one timber from end to end. In lengths, a wheel rubbing along
    // it would catch on the start of every one.
    for side in [-1.0, 1.0] {
        put(Look::Trestle, bridge.at(bridge.long * 0.5, side * 0.79, 0.0), Vec3::new(0.05, 0.2, bridge.long * 0.5), 0);
    }
    for along in bridge.legs() {
        for side in [-1.0, 1.0] {
            put(Look::Trestle, bridge.at(along, side * (RAIL + 0.05), 0.24), Vec3::new(0.05, 0.5, 0.05), 1);
            let top = bridge.at(along, side * 0.66, -0.26);
            let foot = world.height(top.x, top.z) - 0.8;
            if top.y - foot > 1.3 {
                put(Look::Trestle, top.with_y((top.y + foot) * 0.5), Vec3::new(0.1, (top.y - foot) * 0.5, 0.1), 2);
            }
        }
    }
    all
}

/// Where the boards go that would mend it.
pub fn gap(world: &World) -> Vec<Put> {
    let half = ItemKind::Plank.build().0.y;
    let spans = world.obstacles.iter().filter(|o| o.look == Look::Span && o.tint > 0);
    spans
        .map(|o| {
            let turn = Quat::from_rotation_y(o.yaw);
            Put { at: o.centre + Vec3::Y * (o.half.y - half), stand: o.centre.xz(), lie: turn * Quat::from_rotation_y(FRAC_PI_2), fix: 0.0 }
        })
        .collect()
}

/// The lookout: three walls and a roof, and the back of it open to the yard.
fn hut(world: &World) -> Vec<Obstacle> {
    let floor = Vec3::new(LOOKOUT.x, world.height(LOOKOUT.x, LOOKOUT.y), LOOKOUT.y);
    let yaw = (-view().x).atan2(-view().y);
    let t = CONCRETE;
    let put = |look, at: Vec3, half: Vec3| Obstacle { look, centre: floor + Quat::from_rotation_y(yaw) * at, half, yaw, tint: 1 };
    let (w, h, l) = (HUT.x, HUT.y, HUT.z);
    vec![
        put(Look::Wall, Vec3::new(-(w - t), h - 0.4, 0.0), Vec3::new(t, h + 0.4, l)),
        put(Look::Wall, Vec3::new(w - t, h - 0.4, 0.0), Vec3::new(t, h + 0.4, l)),
        put(Look::Wall, Vec3::new(0.0, h - 0.4, -(l - t)), Vec3::new(w, h + 0.4, t)),
        put(Look::Vault, Vec3::new(0.0, h * 2.0 + 0.16, 0.0), Vec3::new(w + 0.25, 0.16, l + 0.35)),
    ]
}

/// Where the lookout stands, on its floor, and how it is turned: open to +Z.
pub fn lookout(world: &World) -> Option<(Vec3, f32)> {
    let roof = world.obstacles.iter().find(|o| o.look == Look::Vault && o.tint == 1)?;
    Some((roof.centre - Vec3::Y * (HUT.y * 2.0 + 0.16), roof.yaw))
}

/// Everything built out here that is not a road.
pub(super) fn built(world: &World) -> Vec<Obstacle> {
    let mut all = trestle(world);
    all.extend(hut(world));
    all
}

/// What stands about: look, where, half its size, turn, tint.
pub(super) fn things() -> Vec<(Look, Vec2, Vec3, f32, u8)> {
    let (ahead, side) = (view(), view().perp());
    // Line up the two sides of the slip with the rock. From out on the
    // water the painted poles pick out the way back up the beach.
    let out = (BUTTON_AT - SLIP).normalize();
    let mark = |distance: f32, side: f32| SLIP + out * distance + out.perp() * side;
    let yaw = out.x.atan2(out.y);
    vec![
        (Look::Bollard, mark(0.0, 2.6), Vec3::new(0.13, 0.28, 0.13), yaw, 0),
        (Look::Bollard, mark(0.0, -2.6), Vec3::new(0.13, 0.28, 0.13), yaw, 0),
        (Look::Withy, mark(18.0, 2.6), Vec3::new(0.06, 1.35, 0.06), yaw, 0),
        (Look::Withy, mark(18.0, -2.6), Vec3::new(0.06, 1.35, 0.06), yaw, 1),
        (Look::Bench, LOOKOUT + side * 6.4 + ahead, Vec3::new(1.05, 0.5 * SEAT, 0.21), ahead.x.atan2(ahead.y), 1),
        // By the hut and off the gravel, to be seen from the road.
        (Look::Pennant, LOOKOUT - side * 6.2 + ahead * 2.0, Vec3::new(0.02, 1.7, 0.02), 0.8, 0),
    ]
}

/// On the floor of the lookout, out of the rain.
pub(super) const FLOATS_AT: Vec2 = Vec2::new(3098.3, 3158.5);
