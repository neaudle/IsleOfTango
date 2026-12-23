//! Give each standing resident their own spot in the drawing.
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

#[derive(Default)]
pub struct Claims {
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
        // Release first, so a spot freed this frame can be reused at once.
        let stale: Vec<Id> = self
            .held
            .iter()
            .filter(|&(&i, &(room, _, downtime))| {
                d.people.get(i).is_none_or(|p| !p.is_active())
                    || poses.get(i).is_none_or(|a| {
                        !stands(a)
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
    (0..SEARCH * 4)
        .map(|n| spiral(d, room, n))
        .filter(|&(x, y)| {
            clear(d, room, x, y)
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
