//! Give residents distinct places in the drawing.
//!
//! The simulation already assigns dining seats and limits room capacity.
//! Preview gives spots only to people without their own place to stand or
//! sit. Keeping the same spot between frames stops nearby people jumping
//! around when someone enters or leaves.
//!
//! Clear spots avoid walls, doors, and some furniture. A crowded room has
//! a tighter fallback. These spots don't decide where residents can go.
use crate::bridge::Pose;
use bevy::prelude::{Vec2, Vec3};
use sim_core::{
    Act, COUNTER_QUEUE_PLACES, Content, HALL_YARD, HALL_YARD_OFFSETS, HALL_YARD_PLACES,
    HALL_YARD_TABLES, Id, hall_yard_downtime,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Golden angle in radians: consecutive spiral points never line up.
const GOLDEN: f64 = 2.399_963_229_728_653;
/// Spiral scale indoors: neighbouring spots are about 1.75 × this apart.
const INDOOR: f64 = 0.8;
/// Streets and yards leave more room between people.
const OUTDOOR: f64 = 1.8;
/// Clear spiral points looked for in one room before giving up on the filter.
const SEARCH: usize = 600;

/// Whether a resident in this pose is placed by the room's standing spots,
/// rather than by a seat, a walk, a boat or the cookout circle.
pub fn stands(a: &Pose) -> bool {
    a.act != Act::Travel
        && a.seat.is_none()
        && a.counter_joined.is_none()
        && a.potluck_place.is_none()
        && a.voyage.is_none()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ActivityKind {
    Stool,
    Tub,
    Shore,
    LegacyShore,
    Circle,
    Waiting,
}

#[derive(Clone, Copy, Debug)]
pub struct ActivitySpot {
    pub kind: ActivityKind,
    pub slot: usize,
    pub at: Vec3,
    pub heading: f64,
}

type ActivityGroup = (Id, ActivityKind);

fn activity_group(d: &Content, a: &Pose) -> Option<ActivityGroup> {
    use ActivityKind::*;
    if !stands(a) || a.hall_chair.is_some() || a.stove_rest {
        return None;
    }
    let room = &d.rooms[a.room];
    let kind = if crate::activity::seated_pastime(d, a) {
        Stool
    } else if room.key == "kitt-wash-house" && matches!(a.act, Act::Rest | Act::Wait) {
        Tub
    } else if a.act == Act::Personal && a.hobby.is_some() {
        if a.swim.is_some() {
            return None;
        }
        let h = d.hobby(a.hobby?);
        if h.domain == "sea" && !h.indoor {
            if let Some(town) = d.settlements.iter().find(|t| t.key == room.town) {
                if town.shore.as_ref() == Some(&room.key) {
                    return Some((a.room, Shore));
                }
                if let Some(center) = d.rooms.iter().position(|r| r.key == town.center) {
                    return Some((center, LegacyShore));
                }
            }
            LegacyShore
        } else if room.key != HALL_YARD {
            Circle
        } else {
            return None;
        }
    } else {
        return None;
    };
    Some((a.room, kind))
}

pub fn waiting_for_activity(d: &Content, a: &Pose) -> bool {
    a.activity_spot
        .is_some_and(|spot| spot.kind == ActivityKind::Waiting)
        || (a.activity_spot.is_none()
            && activity_group(d, a)
                .is_some_and(|(_, kind)| matches!(kind, ActivityKind::Stool | ActivityKind::Tub)))
}

/// How high above the interior floor a wash-house bather or waiter sits:
/// low in the soaking tub, or on the settle by the door. Each claimed place
/// is a seat in the authored model, so the figure sits rather than stands.
pub fn wash_house_seat(d: &Content, a: &Pose) -> Option<f32> {
    let spot = a.activity_spot?;
    if d.rooms[a.room].key != "kitt-wash-house" {
        return None;
    }
    match spot.kind {
        ActivityKind::Tub => Some(crate::furniture::TUB_SEAT),
        // Overflow places along the wall are stood in.
        ActivityKind::Waiting => waiting_points(d, a.room)
            .get(spot.slot)
            .is_some_and(|p| settle_places(d, a.room).contains(p))
            .then_some(crate::furniture::SETTLE_SEAT),
        _ => None,
    }
}

/// Fixed local positions and the direction each person faces.
fn fixture_points(d: &Content, room: Id, kind: ActivityKind) -> Vec<(Vec2, Vec2)> {
    let r = &d.rooms[room];
    let size = Vec2::new(r.width as f32, r.depth as f32);
    match kind {
        ActivityKind::Stool => {
            let table = crate::furniture::home_table(size);
            crate::activity::STOOLS
                .into_iter()
                .map(|(x, z)| {
                    let offset = Vec2::new(x, z);
                    (table + offset, -offset)
                })
                .collect()
        }
        ActivityKind::Tub => crate::furniture::wash_tubs(size)
            .into_iter()
            .map(|at| (at, Vec2::Y))
            .collect(),
        ActivityKind::Circle => {
            let (x, z) = anchor_local(d, room);
            let center = Vec2::new(x as f32, z as f32);
            let radius = if r.outdoor || r.building == "outside" {
                4.
            } else {
                2.8
            };
            (0..12)
                .map(|k| {
                    let angle = k as f32 * std::f32::consts::TAU / 12.;
                    let offset = Vec2::from_angle(angle) * radius;
                    (center + offset, -offset)
                })
                .filter(|(p, _)| {
                    clear(d, room, p.x.into(), p.y.into())
                        && clear_fixtures(d, room, *p)
                        && (!(d.is_home(room) || r.key == "kitt-wash-house")
                            || waiting_points(d, room)
                                .iter()
                                .all(|at| p.distance(*at) >= 0.8))
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

fn clear_fixtures(d: &Content, room: Id, p: Vec2) -> bool {
    let r = &d.rooms[room];
    if d.is_home(room) {
        let table = crate::furniture::home_table(Vec2::new(r.width as f32, r.depth as f32));
        let delta = (p - table).abs();
        if delta.x < 3. && delta.y < 2.4 {
            return false;
        }
    }
    r.key != "kitt-wash-house"
        || fixture_points(d, room, ActivityKind::Tub)
            .iter()
            .all(|(at, _)| p.distance(*at) >= 1.5)
}

/// The two rubbed places on the wash-house settle, in the room's frame.
/// Whoever waits there sits facing the room, away from the settle's back.
fn settle_places(d: &Content, room: Id) -> Vec<Vec2> {
    let r = &d.rooms[room];
    if r.key != "kitt-wash-house" {
        return Vec::new();
    }
    let bench = crate::furniture::wash_bench(Vec2::new(r.width as f32, r.depth as f32));
    [-0.55, 0.55]
        .into_iter()
        .map(|offset| bench + Vec2::new(offset, -0.2))
        .collect()
}

fn waiting_points(d: &Content, room: Id) -> Vec<Vec2> {
    let r = &d.rooms[room];
    let x = -r.width / 2. + 1.1;
    settle_places(d, room)
        .into_iter()
        .chain(
            (0..6).map(|k| Vec2::new(x as f32, (r.depth / 2. - 1.7 - f64::from(k) * 1.15) as f32)),
        )
        .filter(|&p| clear(d, room, p.x.into(), p.y.into()) && clear_fixtures(d, room, p))
        .collect()
}

#[derive(Default)]
struct ActivityClaims {
    /// Arrival order is kept even while someone waits for a fixture.
    people: Vec<(Id, Option<usize>)>,
    waiting: HashMap<Id, usize>,
}

#[derive(Default)]
pub struct Claims {
    activities: HashMap<ActivityGroup, ActivityClaims>,
    /// Resident → (room, spot index, yard downtime).
    held: HashMap<Id, (Id, usize, bool)>,
    /// Room → spot indices in use.
    taken: HashMap<Id, BTreeSet<usize>>,
    /// Room → clear spot positions found so far, in spiral order.
    spots: HashMap<Id, Vec<Vec3>>,
}

impl Claims {
    /// Update who stands where. Keep existing spots, free the spots of
    /// people who left, then give arrivals the first free spots in ID order.
    pub fn assign(&mut self, d: &Content, poses: &mut [Pose]) {
        self.assign_activities(d, poses);
        // Release first, so a spot freed this frame can be reused at once.
        let stale: Vec<Id> = self
            .held
            .iter()
            .filter(|&(&i, &(room, _, downtime))| {
                d.people.get(i).is_none_or(|p| !p.is_active())
                    || poses.get(i).is_none_or(|a| {
                        !stands(a)
                            || a.activity_spot.is_some()
                            || a.room != room
                            || (d.rooms[room].key == HALL_YARD
                                && downtime != hall_yard_downtime(a.act))
                            || (d.people[i].born_at.is_some() && a.act == Act::Sleep)
                    })
            })
            .map(|(&i, _)| i)
            .collect();
        for i in stale {
            if let Some((room, k, _)) = self.held.remove(&i)
                && let Some(set) = self.taken.get_mut(&room)
            {
                set.remove(&k);
            }
        }
        // Newcomers, grouped per room so each room is scanned once.
        let mut arrivals: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
        for (i, a) in poses.iter().enumerate() {
            if d.people[i].is_active()
                && (d.people[i].born_at.is_none() || a.act != Act::Sleep)
                && stands(a)
                && a.activity_spot.is_none()
                && !self.held.contains_key(&i)
            {
                arrivals.entry(a.room).or_default().push(i);
            }
        }
        for (room, people) in arrivals {
            let set = self.taken.entry(room).or_default();
            let yard = d.rooms[room].key == HALL_YARD;
            let mut first = 0;
            let mut overflow = HALL_YARD_PLACES;
            for i in people {
                let downtime = yard && hall_yard_downtime(poses[i].act);
                let cursor = if yard && !downtime {
                    &mut overflow
                } else {
                    &mut first
                };
                while set.contains(cursor) {
                    *cursor += 1;
                }
                let k = *cursor;
                set.insert(k);
                self.held.insert(i, (room, k, downtime));
            }
        }
        // A reciprocal conversation can share a table if it has room for
        // both people. Never move a bystander to make room for a pair.
        for (i, a) in poses.iter().enumerate() {
            if d.rooms[a.room].key != HALL_YARD || a.act != Act::Talk {
                continue;
            }
            let Some(j) = a.partner.filter(|&j| j > i) else {
                continue;
            };
            if !poses
                .get(j)
                .is_some_and(|b| b.room == a.room && b.act == Act::Talk && b.partner == Some(i))
            {
                continue;
            }
            let (Some(&(_, left, _)), Some(&(_, right, _))) =
                (self.held.get(&i), self.held.get(&j))
            else {
                continue;
            };
            let width = HALL_YARD_OFFSETS.len();
            if left < HALL_YARD_PLACES && left / width == right / width {
                continue;
            }
            let set = self.taken.entry(a.room).or_default();
            let open = |k| k == left || k == right || !set.contains(&k);
            let pair = (0..HALL_YARD_PLACES).find_map(|k| {
                let next = k / width * width + (k + 1) % width;
                (open(k) && open(next)).then_some((k, next))
            });
            if let Some((first, second)) = pair {
                set.remove(&left);
                set.remove(&right);
                set.insert(first);
                set.insert(second);
                self.held.insert(i, (a.room, first, true));
                self.held.insert(j, (a.room, second, true));
            }
        }
        for (i, a) in poses.iter_mut().enumerate() {
            let held = self.held.get(&i).copied();
            a.spot = held.map(|(room, k, _)| (k, self.place(d, room, k)));
        }
        let mut queue: Vec<_> = poses
            .iter()
            .enumerate()
            .filter_map(|(i, a)| a.counter_joined.map(|joined| (a.room, joined, i)))
            .collect();
        queue.sort_unstable();
        for line in queue.chunk_by(|a, b| a.0 == b.0) {
            for (rank, &(room, _, i)) in line.iter().enumerate() {
                let (x, y) = counter_spot(d, room, rank);
                poses[i].spot = Some((rank, to_world(d, room, x, y)));
            }
        }
    }

    fn assign_activities(&mut self, d: &Content, poses: &mut [Pose]) {
        let groups: Vec<_> = poses
            .iter_mut()
            .enumerate()
            .map(|(i, a)| {
                a.activity_spot = None;
                d.people[i]
                    .is_active()
                    .then(|| activity_group(d, a))
                    .flatten()
            })
            .collect();
        self.activities.retain(|group, claims| {
            claims
                .people
                .retain(|&(i, _)| groups.get(i) == Some(&Some(*group)));
            claims
                .waiting
                .retain(|&i, _| groups.get(i) == Some(&Some(*group)));
            !claims.people.is_empty()
        });
        for (i, group) in groups.into_iter().enumerate() {
            if let Some(group) = group {
                let claims = self.activities.entry(group).or_default();
                if !claims.people.iter().any(|&(owner, _)| owner == i) {
                    claims.people.push((i, None));
                }
            }
        }
        for (&(room, kind), claims) in &mut self.activities {
            let points = fixture_points(d, room, kind);
            let capacity = match kind {
                ActivityKind::Shore | ActivityKind::LegacyShore => {
                    claims.people.len()
                        + claims
                            .people
                            .iter()
                            .filter_map(|&(_, slot)| slot)
                            .max()
                            .unwrap_or(0)
                }
                _ => points.len(),
            };
            if kind == ActivityKind::Tub {
                for (i, slot) in &mut claims.people {
                    if poses[*i].act == Act::Wait {
                        *slot = None;
                    }
                }
            }
            let used: BTreeSet<_> = claims.people.iter().filter_map(|&(_, slot)| slot).collect();
            let mut free = (0..capacity).filter(|k| !used.contains(k));
            for (i, slot) in &mut claims.people {
                if kind == ActivityKind::Tub && poses[*i].act == Act::Wait {
                    continue;
                }
                let Some(k) = slot.or_else(|| free.next()) else {
                    continue;
                };
                *slot = Some(k);
                let (at, heading) =
                    if matches!(kind, ActivityKind::Shore | ActivityKind::LegacyShore) {
                        let [x, y, z] = d.anchor(room);
                        let step = k.div_ceil(2) as f32 * if k % 2 == 0 { -3.4 } else { 3.4 };
                        (
                            Vec3::new(x as f32, z as f32, y as f32 + step),
                            std::f64::consts::PI,
                        )
                    } else {
                        let (p, facing) = points[k];
                        (
                            to_world(d, room, p.x.into(), p.y.into()),
                            std::f64::consts::FRAC_PI_2
                                - d.yaw(room)
                                - f64::from(facing.x.atan2(facing.y)),
                        )
                    };
                poses[*i].activity_spot = Some(ActivitySpot {
                    kind,
                    slot: k,
                    at,
                    heading,
                });
            }
            if matches!(kind, ActivityKind::Stool | ActivityKind::Tub) {
                let line = waiting_points(d, room);
                let settle = settle_places(d, room);
                claims
                    .waiting
                    .retain(|&i, _| poses[i].activity_spot.is_none());
                let mut used: BTreeSet<_> = claims.waiting.values().copied().collect();
                for &(i, slot) in &claims.people {
                    if slot.is_some() {
                        continue;
                    }
                    let k = claims
                        .waiting
                        .get(&i)
                        .copied()
                        .or_else(|| (0..line.len()).find(|k| !used.contains(k)));
                    if let Some(k) = k {
                        used.insert(k);
                        claims.waiting.insert(i, k);
                        let p = line[k];
                        // On the settle, face out over the seat front.
                        let heading = if settle.contains(&p) {
                            -std::f64::consts::FRAC_PI_2 - d.yaw(room)
                        } else {
                            -d.yaw(room)
                        };
                        poses[i].activity_spot = Some(ActivitySpot {
                            kind: ActivityKind::Waiting,
                            slot: k,
                            at: to_world(d, room, p.x.into(), p.y.into()),
                            heading,
                        });
                    }
                }
            }
        }
    }

    /// World position of spot `k` in `room`.
    fn place(&mut self, d: &Content, room: Id, k: usize) -> Vec3 {
        let k = if d.rooms[room].key == HALL_YARD {
            if let Some(([x, y], [dx, dy])) = yard_place(k) {
                return to_world(d, room, x + dx, y + dy);
            }
            k - HALL_YARD_PLACES
        } else {
            k
        };
        let list = self
            .spots
            .entry(room)
            .or_insert_with(|| clear_spots(d, room, SEARCH));
        if let Some(&at) = list.get(k) {
            return at;
        }
        // In a crowded room, keep the remaining spots inside the walls
        // even if that means ignoring furniture. This is only a drawing aid.
        let n = k - list.len();
        let (ax, ay) = anchor_local(d, room);
        let (x, y) = spiral(d, room, n);
        let (mut x, mut y) = (ax + (x - ax) * 0.7, ay + (y - ay) * 0.7);
        let r = &d.rooms[room];
        if !(r.building == "outside" || r.outdoor) {
            let (hx, hy) = ((r.width / 2. - 0.5).max(0.), (r.depth / 2. - 0.5).max(0.));
            x = x.clamp(-hx, hx);
            y = y.clamp(-hy, hy);
        }
        to_world(d, room, x, y)
    }
}

/// The customer side is opposite the staff, with the line clear of the tables.
fn counter_spot(d: &Content, room: Id, rank: usize) -> (f64, f64) {
    let r = &d.rooms[room];
    let size = Vec2::new(r.width as f32, r.depth as f32);
    let counter = crate::furniture::counter_at(size);
    (
        f64::from(crate::furniture::counter_queue_x(size)),
        f64::from(counter.y) - 2.3 - 1.6 * rank as f64,
    )
}

/// Room-local spiral point `n`, centred on the room's anchor.
fn spiral(d: &Content, room: Id, n: usize) -> (f64, f64) {
    let r = &d.rooms[room];
    let c = if r.building == "outside" || r.outdoor {
        OUTDOOR
    } else {
        INDOOR
    };
    let (ax, ay) = anchor_local(d, room);
    let radius = c * (n as f64 + 0.5).sqrt();
    let t = n as f64 * GOLDEN;
    (ax + radius * t.cos(), ay + radius * t.sin())
}

fn anchor_local(d: &Content, room: Id) -> (f64, f64) {
    let r = &d.rooms[room];
    let [x, y, _] = d.anchor(room);
    let (s, c) = d.yaw(room).sin_cos();
    let (dx, dy) = (x - r.x, y - r.y);
    // Inverse of `x' = x c + y s, y' = -x s + y c` (see `Room::local`).
    (dx * c - dy * s, dx * s + dy * c)
}

fn to_world(d: &Content, room: Id, x: f64, y: f64) -> Vec3 {
    let r = &d.rooms[room];
    let (s, c) = d.yaw(room).sin_cos();
    Vec3::new(
        (r.x + x * c + y * s) as f32,
        r.z as f32,
        (r.y - x * s + y * c) as f32,
    )
}

/// Whether a room-local point is a sensible place to stand: inside the walls,
/// off the café tables and their chairs, behind nobody's counter and out of
/// the doorway. Open ground has no walls to keep to.
fn yard_place(slot: usize) -> Option<([f64; 2], [f64; 2])> {
    let table = *HALL_YARD_TABLES.get(slot / HALL_YARD_OFFSETS.len())?;
    Some((table, HALL_YARD_OFFSETS[slot % HALL_YARD_OFFSETS.len()]))
}

pub fn yard_heading(d: &Content, a: &Pose) -> Option<f64> {
    let ([x, _], [dx, dy]) = yard_place(a.spot?.0)?;
    let yaw = d.yaw(a.room)
        + if a.act == Act::Personal && a.hobby.is_none() {
            -x.signum() * std::f64::consts::FRAC_PI_2
        } else {
            (-dx).atan2(-dy)
        };
    Some(std::f64::consts::FRAC_PI_2 - yaw)
}

pub fn build_yard_tables(
    mut commands: bevy::prelude::Commands,
    feed: bevy::prelude::Res<crate::bridge::Feed>,
    server: bevy::prelude::Res<bevy::prelude::AssetServer>,
) {
    use bevy::prelude::{Quat, SceneRoot, Transform};

    let d = &feed.data;
    let Some(room) = d.rooms.iter().position(|r| r.key == HALL_YARD) else {
        return;
    };
    let model = server.load("models/tango/table.glb#Scene0");
    for [x, y] in HALL_YARD_TABLES {
        let at = crate::ground_walker(&feed, to_world(d, room, x, y));
        commands.spawn((
            SceneRoot(model.clone()),
            Transform::from_translation(at)
                .with_rotation(Quat::from_rotation_y(d.yaw(room) as f32)),
        ));
    }
}

fn clear(d: &Content, room: Id, x: f64, y: f64) -> bool {
    let r = &d.rooms[room];
    if d.settlements
        .iter()
        .any(|town| town.shore.as_ref() == Some(&r.key))
    {
        let at = to_world(d, room, x, y);
        if (f64::from(at.x) - d.anchor(room)[0]).abs() < 0.8 {
            return false;
        }
    }
    if r.key == HALL_YARD {
        // Keep the approach and the furnished bays clear of overflow.
        return x.abs() > 5.5
            && HALL_YARD_TABLES
                .iter()
                .all(|&[tx, ty]| (x - tx).hypot(y - ty) > 6.2);
    }
    if r.building == "outside" || r.outdoor {
        return true;
    }
    let margin = 0.8;
    if x.abs() > r.width / 2. - margin || y.abs() > r.depth / 2. - margin {
        return false;
    }
    // The doorway stays open for people coming and going.
    if (x - r.door_x).abs() < 1.8 && y > r.depth / 2. - 3. {
        return false;
    }
    let counter = crate::furniture::counter_at(Vec2::new(r.width as f32, r.depth as f32));
    for o in d.objects.iter().filter(|o| o.room == room) {
        // Keep the approach clear so a line can form without moving the room's
        // other standing residents.
        if o.slots > 0
            && (0..COUNTER_QUEUE_PLACES).any(|rank| {
                let (qx, qy) = counter_spot(d, room, rank);
                (x - qx).hypot(y - qy) < 1.4
            })
        {
            return false;
        }
        if o.tables
            .iter()
            .any(|&[tx, ty]| (x - tx).abs() < 3.4 && (y - ty).abs() < 2.4)
        {
            return false;
        }
        // The counter and the staff's place in front of it.
        let (cx, cy) = (f64::from(counter.x), f64::from(counter.y));
        if (x - cx).abs() < 4.5 && y > cy - 2. && y < cy + 5.5 {
            return false;
        }
    }
    true
}

/// The first `want` clear spiral points of a room, as world positions.
fn clear_spots(d: &Content, room: Id, want: usize) -> Vec<Vec3> {
    let r = &d.rooms[room];
    let mut furniture = Vec::new();
    let size = Vec2::new(r.width as f32, r.depth as f32);
    // A store's shelving fills its floor, and its stockroom is staff-only.
    let store = crate::furniture::is_retail_store(&r.key);
    let stockroom = if store {
        f64::from(crate::furniture::store_plan(size).partition_z) + 0.6
    } else {
        f64::NEG_INFINITY
    };
    // The weather hut's partition and console would otherwise stand in the
    // spots of anyone calling there.
    if r.key == sim_core::table_game::VENUE || store || r.key == crate::furniture::WEATHER_HUT {
        for piece in crate::furniture::layout(crate::furniture::kind(d, room), size) {
            piece.blocks(|_, at, size| {
                furniture.push((Vec2::new(at.x, at.z), Vec2::new(size.x, size.z) / 2.));
            });
        }
    }
    let circle = if r.key == HALL_YARD {
        Vec::new()
    } else {
        fixture_points(d, room, ActivityKind::Circle)
    };
    let line = if d.is_home(room) || r.key == "kitt-wash-house" {
        waiting_points(d, room)
    } else {
        Vec::new()
    };
    (0..SEARCH * 4)
        .map(|n| spiral(d, room, n))
        .filter(|&(x, y)| {
            clear(d, room, x, y)
                && clear_fixtures(d, room, Vec2::new(x as f32, y as f32))
                && circle
                    .iter()
                    .all(|(at, _)| at.distance(Vec2::new(x as f32, y as f32)) >= 0.8)
                && line
                    .iter()
                    .all(|at| at.distance(Vec2::new(x as f32, y as f32)) >= 0.8)
                && y > stockroom
                && !furniture.iter().any(|&(at, half)| {
                    let delta = (at - Vec2::new(x as f32, y as f32)).abs();
                    (delta - half).max(Vec2::ZERO).length_squared() < 0.55_f32.powi(2)
                })
        })
        .take(want)
        .map(|(x, y)| to_world(d, room, x, y))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{Sim, VILLAGE};

    #[test]
    fn activity_claims_keep_neighbours_still_and_serve_the_existing_line_first() {
        let sim = Sim::new(42, sim_core::ISLAND);
        let d = &sim.state().data;
        let mut frame = crate::bridge::Frame::read(&sim, 0);
        let people: Vec<_> = (0..d.people.len())
            .filter(|&i| d.people[i].is_active())
            .take(6)
            .collect();
        let home = d.people[people[0]].home;
        let wash = d
            .rooms
            .iter()
            .position(|r| r.key == "kitt-wash-house")
            .unwrap();
        for (room, act, capacity) in [(home, Act::Eat, 4), (wash, Act::Rest, 2)] {
            let mut claims = Claims::default();
            for a in &mut frame.poses {
                a.act = Act::Travel;
            }
            for &i in &people[1..] {
                let a = &mut frame.poses[i];
                a.room = room;
                a.act = act;
                a.seat = None;
                a.hall_chair = None;
                a.stove_rest = false;
                a.counter_joined = None;
                a.potluck_place = None;
                a.voyage = None;
            }
            claims.assign(d, &mut frame.poses);
            let position = |a: &Pose| {
                a.activity_spot
                    .map(|s| s.at)
                    .or_else(|| a.spot.map(|(_, p)| p))
                    .unwrap()
            };
            let before: Vec<_> = people[1..]
                .iter()
                .map(|&i| position(&frame.poses[i]))
                .collect();
            for (k, point) in before.iter().enumerate() {
                assert!(
                    before[..k]
                        .iter()
                        .all(|other| point.distance(*other) >= 0.6)
                );
            }
            let new = people[0];
            let a = &mut frame.poses[new];
            a.room = room;
            a.act = act;
            a.seat = None;
            a.hall_chair = None;
            a.stove_rest = false;
            a.counter_joined = None;
            a.potluck_place = None;
            a.voyage = None;
            frame.poses[people[1]].act = Act::Travel;
            claims.assign(d, &mut frame.poses);
            assert_eq!(position(&frame.poses[people[capacity + 1]]), before[0]);
            assert!(waiting_for_activity(d, &frame.poses[new]));
            for (k, &i) in people[1..].iter().enumerate().skip(1) {
                if k != capacity {
                    assert_eq!(position(&frame.poses[i]), before[k]);
                }
            }
        }
    }

    #[test]
    fn hall_yard_tables_fill_in_order_and_overflow_keeps_unique_spots() {
        let sim = Sim::new(42, VILLAGE);
        let d = &sim.state().data;
        let yard = d.rooms.iter().position(|r| r.key == HALL_YARD).unwrap();
        let mut frame = crate::bridge::Frame::read(&sim, 0);
        let n = HALL_YARD_PLACES + 2;
        for a in &mut frame.poses[..n] {
            a.room = yard;
            a.act = Act::Personal;
            a.seat = None;
            a.counter_joined = None;
            a.potluck_place = None;
            a.voyage = None;
        }
        let spots = |poses: &[Pose]| {
            poses[..n]
                .iter()
                .map(|a| a.spot.unwrap())
                .collect::<Vec<_>>()
        };
        let mut claims = Claims::default();
        claims.assign(d, &mut frame.poses);
        let first = spots(&frame.poses);
        assert_eq!(
            first.iter().map(|&(k, _)| k).collect::<Vec<_>>(),
            (0..n).collect::<Vec<_>>()
        );
        for (i, &(_, at)) in first.iter().enumerate() {
            for &(_, other) in &first[..i] {
                assert!(at.distance(other) > 2.5);
            }
        }
        Claims::default().assign(d, &mut frame.poses);
        assert_eq!(spots(&frame.poses), first);
        frame.poses[0].act = Act::Travel;
        claims.assign(d, &mut frame.poses);
        assert!(frame.poses[0].spot.is_none());
        assert!(
            frame.poses[1..n]
                .iter()
                .zip(&first[1..])
                .all(|(a, &old)| a.spot == Some(old))
        );
    }

    /// A full queue shares the café with a standing crowd. Clear someone's
    /// spot for an arrival without moving either the crowd or the queue.
    #[test]
    fn a_crowded_cafe_gives_everyone_their_own_spot_and_frees_it_on_leaving() {
        let sim = Sim::new(42, VILLAGE);
        let d = sim.state().data.clone();
        let cafe = d.rooms.iter().position(|r| r.key == "reach-cafe").unwrap();
        let mut frame = crate::bridge::Frame::read(&sim, 0);
        assert!(
            frame
                .service_availability
                .contains(&(cafe, sim.meal_counter_availability(cafe)))
        );
        let n = (frame.poses.len() - 1).min(40);
        for a in frame.poses.iter_mut().take(n) {
            a.room = cafe;
            a.act = Act::Talk;
            a.seat = None;
            a.potluck_place = None;
            a.voyage = None;
        }
        for rank in 0..COUNTER_QUEUE_PLACES {
            let a = &mut frame.poses[n - COUNTER_QUEUE_PLACES + rank];
            a.counter_joined = Some((COUNTER_QUEUE_PLACES - rank) as u64);
            a.act = Act::Wait;
        }
        let mut claims = Claims::default();
        claims.assign(&d, &mut frame.poses);
        for rank in 0..COUNTER_QUEUE_PLACES {
            let i = n - 1 - rank;
            let (x, y) = counter_spot(&d, cafe, rank);
            assert_eq!(frame.poses[i].spot, Some((rank, to_world(&d, cafe, x, y))));
        }
        let spots: Vec<(usize, Vec3)> = frame.poses[..n].iter().map(|a| a.spot.unwrap()).collect();
        let r = &d.rooms[cafe];
        for (x, &(k, at)) in spots.iter().enumerate() {
            let half = (r.width.max(r.depth) / 2.) as f32;
            assert!(
                at.distance(crate::scene::center(r)) < half,
                "spot {k} outside"
            );
            for &(j, other) in &spots[..x] {
                assert!(at.distance(other) > 1.0, "spots {k} and {j} overlap");
            }
        }
        // One leaves; their spot goes to the next arrival, nobody else moves.
        let before: Vec<_> = frame.poses[..n].iter().map(|a| a.spot).collect();
        let leaver = 3;
        frame.poses[leaver].act = Act::Travel;
        claims.assign(&d, &mut frame.poses);
        assert!(frame.poses[leaver].spot.is_none());
        for i in (0..n).filter(|&i| i != leaver) {
            assert_eq!(frame.poses[i].spot.map(|s| s.0), before[i].map(|s| s.0));
        }
        let newcomer = n;
        frame.poses[newcomer].room = cafe;
        frame.poses[newcomer].act = Act::Wait;
        frame.poses[newcomer].seat = None;
        frame.poses[newcomer].potluck_place = None;
        frame.poses[newcomer].voyage = None;
        claims.assign(&d, &mut frame.poses);
        assert_eq!(
            frame.poses[newcomer].spot.map(|s| s.0),
            before[leaver].map(|s| s.0)
        );
    }
}
