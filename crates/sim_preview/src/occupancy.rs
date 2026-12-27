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
    Act, COUNTER_QUEUE_PLACES, Content, HALL_YARD, HALL_YARD_OFFSETS, HALL_YARD_PLACES, Id,
    hall_yard_downtime,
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
/// rather than by a seat, a walk or a boat.
pub fn stands(a: &Pose) -> bool {
    a.act != Act::Travel
        && a.seat.is_none()
        && a.counter_joined.is_none()
        && a.voyage.is_none()
        && !a.roped
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ActivityKind {
    Stool,
    Tub,
    Shore,
    LegacyShore,
    Circle,
    /// Sat at a spare table in a dining room with something to make.
    Craft,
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
        } else if h.indoor
            && h.venue != "gather"
            && !crate::furniture::spare_seats(d, a.room).is_empty()
        {
            Craft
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

/// Whether this resident has sat down at a spare table to make something.
pub fn crafting(a: &Pose) -> bool {
    a.activity_spot
        .is_some_and(|spot| spot.kind == ActivityKind::Craft)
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
        ActivityKind::Craft => crate::furniture::spare_seats(d, room).to_vec(),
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
        if delta.x < 2.7 && delta.y < 2.4 {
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
                // An Icon is twice the width of a bench place: it stands in
                // the yard among the tables instead of sitting at one.
                let downtime = yard
                    && hall_yard_downtime(poses[i].act)
                    && d.people[i].machine.is_none();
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
            let venue = d.rooms[a.room].key.as_str();
            if !matches!(venue, HALL_YARD | sim_core::table_game::VENUE) || a.act != Act::Talk {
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
            if venue == HALL_YARD && (d.people[i].machine.is_some() || d.people[j].machine.is_some()) {
                continue;
            }
            // In the café the two original spots can be across the whole
            // dining room. Prefer to move just one person into earshot.
            let pair = if venue == sim_core::table_game::VENUE {
                let spots = self
                    .spots
                    .entry(a.room)
                    .or_insert_with(|| clear_spots(d, a.room, SEARCH));
                let taken = &self.taken[&a.room];
                if spots
                    .get(left)
                    .zip(spots.get(right))
                    .is_some_and(|(a, b)| a.distance(*b) <= 2.)
                {
                    continue;
                }
                let open = |k: usize| k == left || k == right || !taken.contains(&k);
                let free: Vec<_> = (0..spots.len()).filter(|&k| open(k)).collect();
                free.iter()
                    .flat_map(|&x| free.iter().map(move |&y| (x, y)))
                    .filter(|&(x, y)| (1.0..=2.).contains(&spots[x].distance(spots[y])))
                    .min_by_key(|&(x, y)| (usize::from(x != left) + usize::from(y != right), x, y))
            } else {
                let width = HALL_YARD_OFFSETS.len();
                if left < HALL_YARD_PLACES && left / width == right / width {
                    continue;
                }
                let open = |k| k == left || k == right || !self.taken[&a.room].contains(&k);
                // Two free seats facing each other across a table.
                (0..HALL_YARD_PLACES)
                    .step_by(2)
                    .find_map(|k| (open(k) && open(k + 1)).then_some((k, k + 1)))
            };
            if let Some((first, second)) = pair {
                let set = self.taken.get_mut(&a.room).unwrap();
                set.remove(&left);
                set.remove(&right);
                set.insert(first);
                set.insert(second);
                self.held.insert(i, (a.room, first, venue == HALL_YARD));
                self.held.insert(j, (a.room, second, venue == HALL_YARD));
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
            if let Some(([x, y], [dx, dy])) = crate::hall_yard::place(k) {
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
        // Keep the approach, the tables and the posts clear of overflow.
        return x.abs() > 5.5 && !crate::hall_yard::blocked(x, y);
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
    // Nor does anyone stand in a dining room's tables and chairs, least of
    // all in the lap of someone sat at one making something.
    if r.key == sim_core::table_game::VENUE
        || store
        || r.key == crate::furniture::WEATHER_HUT
        || !crate::furniture::spare_seats(d, room).is_empty()
    {
        for piece in crate::furniture::layout(crate::furniture::kind(d, room), size) {
            piece.blocks(|_, at, size| {
                furniture.push((Vec2::new(at.x, at.z), Vec2::new(size.x, size.z) / 2.));
            });
        }
    }
    // Nobody stands in a repair shop's machines.
    if crate::workshop_floor::is_workshop(&r.key) {
        furniture.extend(
            crate::workshop_floor::props(size, r.door_x as f32, crate::workshop_floor::is_forge(&r.key))
                .iter()
                .map(|p| (p.footprint().center(), p.footprint().half_size())),
        );
    }
    // A home's bedroom partition and fridge are not places to stand.
    furniture.extend(crate::furniture::home_obstacles(d, room));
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
