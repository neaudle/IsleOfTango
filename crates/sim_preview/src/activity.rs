//! What a resident's hands are doing, and where they stand to do it.
//!
//! Everything here is read from the kernel's published poses: the act, the
//! room, the room's trade and the resident's pastime. Preview keeps furniture claims in occupancy.
//! Workers stand at the room's bench or counter, facing it, in a stable
//! order by resident ID, instead of drifting around the room's anchor.
use crate::{bridge::*, scene::center};
use bevy::prelude::*;
use sim_core::{Act, Content};

#[derive(Component)]
pub struct Arm(pub usize, pub f32);
#[derive(Component)]
pub struct RelayArm;
#[derive(Component)]
pub struct Pack(pub usize, pub u8);
#[derive(Component)]
pub struct Tool(pub usize, pub Kind);

/// A socket at the centre of the right hand, shared by registry objects.
#[derive(Component)]
pub struct Grip(pub usize);

#[derive(Clone, Copy)]
pub enum GripPose {
    Carry,
    Bench,
}

impl GripPose {
    pub fn shoulder(self, now: f32) -> f32 {
        match self {
            Self::Carry => -0.53 + 0.08 * (now * 11.).sin(),
            Self::Bench => -0.94 + 0.13 * (now * 5.).sin(),
        }
    }

    pub fn pitch(self, now: f32) -> f32 {
        // Counter the shoulder so the grip stays upright. At the bench the
        // resident tips the barrel down and draws it back to look at the bit.
        -self.shoulder(now)
            + match self {
                Self::Carry => 0.13,
                Self::Bench => 0.23 + 0.14 * (now * 5.).sin(),
            }
    }
}

pub fn grip_pose(d: &Content, a: &Pose, walking: bool) -> Option<GripPose> {
    a.hand_object?;
    if a.chisel_lesson.is_some() || a.order.is_some_and(|trip| trip.lifted != u64::MAX) {
        return None;
    }
    Some(
        if !walking && a.act == Act::Work && matches!(stance(d, a), None | Some("bench")) {
            GripPose::Bench
        } else {
            GripPose::Carry
        },
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Hammer,
    Rod,
    Book,
    OpenComic,
    Cup,
    ServingTray,
}

/// Benches along a workroom's back wall, and the width each gives a worker.
pub const BENCHES: usize = 6;
pub fn bench_x(k: usize) -> f32 {
    (k as f32 - (BENCHES as f32 - 1.) / 2.) * 3.1
}

type Part = (u32, Vec3, Vec3);
/// The meshes of each hand-held implement, in the hand's local frame.
pub fn implements() -> [(Kind, Vec<Part>); 5] {
    [
        (
            Kind::Hammer,
            vec![
                (
                    0x775342,
                    Vec3::new(0., 0.05, 0.),
                    Vec3::new(0.06, 0.42, 0.06),
                ),
                (
                    0x7d8a92,
                    Vec3::new(0., 0.27, 0.),
                    Vec3::new(0.22, 0.12, 0.12),
                ),
            ],
        ),
        (
            Kind::Rod,
            vec![
                (0x8a6a44, Vec3::new(0., 0., 0.8), Vec3::new(0.04, 0.04, 1.8)),
                (
                    0xe6e6dc,
                    Vec3::new(0., -0.55, 1.7),
                    Vec3::new(0.012, 1.1, 0.012),
                ),
            ],
        ),
        (
            Kind::Book,
            vec![
                (
                    0xf2dec0,
                    Vec3::new(0., 0.02, 0.05),
                    Vec3::new(0.3, 0.06, 0.22),
                ),
                (
                    0x923f32,
                    Vec3::new(0., -0.02, 0.05),
                    Vec3::new(0.32, 0.03, 0.24),
                ),
            ],
        ),
        (Kind::Cup, vec![]), // Rounded parts are built by cups on first use.
        (
            Kind::ServingTray,
            vec![
                (
                    0x204e50,
                    Vec3::new(-0.33, 0.09, 0.13),
                    Vec3::new(0.96, 0.09, 0.64),
                ),
                (
                    0xf2dec0,
                    Vec3::new(-0.52, 0.19, 0.13),
                    Vec3::new(0.25, 0.14, 0.25),
                ),
                (
                    0xf2dec0,
                    Vec3::new(-0.15, 0.19, 0.13),
                    Vec3::new(0.25, 0.14, 0.25),
                ),
            ],
        ),
    ]
}

pub(crate) fn pastime<'a>(d: &'a Content, a: &Pose) -> Option<&'a sim_core::Hobby> {
    a.hobby
        .filter(|_| a.act == Act::Personal)
        .map(|id| d.hobby(id))
}

fn hobby_domain<'a>(d: &'a Content, a: &Pose) -> Option<&'a str> {
    Some(d.hobby(a.hobby?).domain.as_str())
}

/// How the shift's duty places the body, if the resident is at a duty.
pub fn stance<'a>(d: &'a Content, a: &Pose) -> Option<&'a str> {
    Some(d.duties[a.duty?].stance.as_str())
}

pub fn cafe_server(d: &Content, a: &Pose) -> bool {
    a.act == Act::Work
        && a.duty.is_some_and(|duty| {
            matches!(
                d.duties[duty].key.as_str(),
                "reach-cafe-counter" | "reach-beer-hall-counter"
            )
        })
}

/// A shop counter has one till. Whoever else is on it for the hour has the
/// rest of what a counter is: the top to wipe down, the shelf behind it to
/// keep, and the pot the meals are served from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterJob {
    Till,
    Wipe,
    Shelf,
    Pot,
    /// The far shelf by the door, where what came in is put away.
    Stock,
}

impl CounterJob {
    /// What the hands are doing, as a duty's line would say it.
    pub fn line(self) -> Option<&'static str> {
        match self {
            Self::Till => None,
            Self::Wipe => Some("wiped"),
            Self::Shelf | Self::Stock => Some("sorted"),
            Self::Pot => Some("kept the pot"),
        }
    }

    /// Where it is done and which way it faces, in the room's frame.
    fn place(self, size: Vec2, door_x: f32) -> (Vec2, Vec2) {
        let counter = crate::furniture::counter_at(size);
        match self {
            Self::Till => (
                Vec2::new(crate::furniture::counter_queue_x(size), counter.y + 1.5),
                Vec2::NEG_Y,
            ),
            Self::Wipe => (Vec2::new(counter.x - 2.9, counter.y + 1.2), Vec2::NEG_Y),
            Self::Shelf => (Vec2::new(counter.x + 4.65, size.y / 2. - 2.15), Vec2::Y),
            Self::Stock => (Vec2::new(-size.x * 0.275, size.y / 2. - 2.15), Vec2::Y),
            Self::Pot => (
                crate::furniture::range_at(size, door_x) - Vec2::Y * 1.3,
                Vec2::Y,
            ),
        }
    }
}

/// Whether the room is a shop with a meal counter laid out as a dining
/// room: not the café or the beer hall, whose servers carry trays, and not
/// a store with aisles and a stockroom of its own.
fn shop_counter(d: &Content, room: usize) -> bool {
    let r = &d.rooms[room];
    r.key != sim_core::table_game::VENUE
        && r.key != sim_core::BEER_HALL
        && !crate::furniture::is_retail_store(&r.key)
        && d.objects.iter().any(|o| o.room == room)
}

/// Which part of the counter's work this resident has, if they are on a
/// shop's counter duty: the first of them keeps the till, and the next
/// three have a job each. A fifth stands by.
pub fn counter_job(d: &Content, poses: &[Pose], i: usize) -> Option<CounterJob> {
    let on_counter = |a: &Pose| {
        a.act == Act::Work
            && stance(d, a) == Some("counter")
            && !cafe_server(d, a)
            && a.work_tool.is_none()
            && a.bench.is_none()
    };
    let a = poses.get(i)?;
    if !on_counter(a) || !shop_counter(d, a.room) {
        return None;
    }
    let rank = poses[..i]
        .iter()
        .filter(|b| b.room == a.room && on_counter(b))
        .count();
    use CounterJob::*;
    [Till, Wipe, Shelf, Pot, Stock].get(rank).copied()
}

const TRAY_ARM_PITCH: f32 = -1.38;

/// The implement a resident holds right now, if any.
pub fn held(d: &Content, a: &Pose) -> Option<Kind> {
    if a.road_patch.is_some_and(|patch| patch.working()) {
        return Some(Kind::Hammer);
    }
    if let Some(lesson) = a.chisel_lesson {
        return lesson.working().then_some(Kind::Hammer);
    }
    // A modelled workplace tool in the hands (`work_tools::hold`) takes the
    // place of the generic implement.
    // At a work station, or with material in both arms, the hands are on the
    // net, the cable or the load (`workbenches`), not a generic implement.
    if a.hand_object.is_some() || a.work_tool.is_some() || a.bench.is_some() || a.load.is_some() {
        return None;
    }
    // What is made at a spare table is on the table (`labour`).
    if crate::occupancy::crafting(a) {
        return None;
    }
    if matches!(a.act, Act::Work | Act::Assist)
        && a.duty
            .is_some_and(|i| d.duties[i].key == "reach-lookout-watch")
    {
        return None;
    }
    match a.act {
        Act::Eat if at_table(d, a) => Some(Kind::Cup),
        Act::Work if cafe_server(d, a) && !a.umbrella_open => Some(Kind::ServingTray),
        // A duty names how the hands are placed before the room's trade does.
        Act::Work if matches!(stance(d, a), Some("desk")) => Some(Kind::Book),
        Act::Work if matches!(stance(d, a), Some("counter" | "rounds" | "carry")) => None,
        // Stacking freight beside the store hand: both arms on the bags.
        Act::Assist if stance(d, a) == Some("carry") => None,
        Act::Work | Act::Assist => match d.rooms[a.room].domain.as_deref() {
            Some("sea") => Some(Kind::Rod),
            Some("mind") | Some("social") => Some(Kind::Book),
            Some("craft") if d.rooms[a.room].key == "reach-workshop" => None,
            Some("craft") | Some("land") => Some(Kind::Hammer),
            // The kernel names no tool for this work, so none is drawn.
            _ => None,
        },
        Act::Personal if reading(d, a) => Some(Kind::OpenComic),
        Act::Personal => match pastime(d, a)? {
            h if matches!(h.key.as_str(), "painting" | "sketching") => Some(Kind::Book),
            // Only fishing is done with a rod: a birder, a swimmer or a
            // rower at the shore does not stand there holding one.
            h if h.key == "fishing" => Some(Kind::Rod),
            h if h.domain == "sea" => None,
            h if h.domain == "mind" => Some(Kind::Book),
            h if h.domain == "craft" => Some(Kind::Hammer),
            _ => None,
        },
        _ => None,
    }
}

/// Whether the act is done standing at a fixed place in an indoor room.
fn at_station(d: &Content, a: &Pose) -> bool {
    let r = &d.rooms[a.room];
    if r.outdoor || r.building == "outside" || d.is_home(a.room) {
        return false;
    }
    match a.act {
        Act::Work | Act::Assist => true,
        Act::Personal => a.hobby.is_some_and(|h| d.hobby(h).indoor),
        _ => false,
    }
}

/// A walk along `points` (room-local x, z) that pauses at each one; `loops`
/// is how far round the whole circuit the walker is. Returns the place, the
/// local direction faced and whether the body is moving.
fn route(points: &[(f32, f32)], loops: f32) -> ((f32, f32), (f32, f32), bool) {
    let n = points.len();
    let u = loops.rem_euclid(1.) * n as f32;
    let leg = (u as usize).min(n - 1);
    let f = u - leg as f32;
    let (a, b) = (points[leg], points[(leg + 1) % n]);
    let dir = (b.0 - a.0, b.1 - a.1);
    // Seven tenths of each leg is spent walking, the rest standing at its end.
    let k = (f / 0.7).min(1.);
    ((a.0 + dir.0 * k, a.1 + dir.1 * k), dir, f < 0.7)
}

/// Island minutes a home cook stands at the open fridge before cooking.
const FRIDGE_VISIT: f32 = 0.3;
/// Metres per island minute carrying food from the fridge to the stove: a
/// careful indoor walk of about one metre a second.
const FRIDGE_WALK_PACE: f32 = 60.;

/// The place and heading (kernel convention) of a resident working, and
/// whether they are on their feet moving. A duty decides which: the bench on
/// the back wall, a desk on the side wall, the front of the room for the
/// public, or a route about the room that pauses at each stop.
pub fn station(feed: &Feed, i: usize) -> Option<(Vec3, f64, bool)> {
    let (d, poses) = (&feed.data, &feed.view.poses);
    let a = &poses[i];
    // Snow work is done outside the door, not in the room behind it.
    if let Some(at) = crate::snow::stand(feed, i) {
        return Some(at);
    }
    // A hand lent with nothing else to put it to is a stack to shift.
    if let Some(at) = crate::haul::stand(feed, i) {
        return Some(at);
    }
    // Or, where there is no room for that, a basket of blankets to fold.
    if let Some(at) = crate::fold::stand(feed, i) {
        return Some(at);
    }
    // Or, where the floor is open enough, a stack of boards to turn.
    if let Some(at) = crate::plank::stand(feed, i) {
        return Some(at);
    }
    // So is an hour at the yard bench, and a hand on the breaker box.
    if let Some(at) = crate::cords::stand(feed, i) {
        return Some(at);
    }
    // And whatever else a dry day takes out to the step and the yard.
    if let Some(at) = crate::yard::stand(feed, i) {
        return Some(at);
    }
    // Or out to a corner somebody is making over, or has.
    if let Some(at) = crate::nook::station(feed, i) {
        return Some(at);
    }
    let recipe_at_stove = |pose: &Pose| {
        pose.chore
            .is_some_and(|k| d.chores[k].key == sim_core::plate::BERRY_RYE_RECIPE)
    };
    let helping_at_stove = a.act == Act::Assist
        && a.partner
            .and_then(|j| poses.get(j))
            .is_some_and(|cook| cook.room == a.room && recipe_at_stove(cook));
    if (recipe_at_stove(a) || helping_at_stove) && crate::interior::home_door(d, a.room) {
        let room = &d.rooms[a.room];
        let [x, z] = sim_core::Room::stove_anchor(room.width, room.depth);
        let q = crate::scene::facing(d, a.room);
        let offset = if helping_at_stove {
            Vec3::new(0.85, 0., 0.85)
        } else {
            Vec3::Z * 0.95
        };
        // The cook begins at the fridge, taking out what the dish needs,
        // and carries it across to the stove.
        let elapsed = (feed.view.visual_time() - a.start as f64) as f32;
        if !helping_at_stove
            && let Some((front, way)) = crate::furniture::fridge_trip(d, a.room)
        {
            let local = |p: Vec2| center(room) + q * Vec3::new(p.x, 0., p.y);
            let heading = |toward: Vec2| {
                let toward = q * Vec3::new(toward.x, 0., toward.y);
                f64::from(std::f32::consts::FRAC_PI_2 - toward.x.atan2(toward.z))
            };
            if elapsed < FRIDGE_VISIT {
                return Some((local(way[0]), heading(-front), false));
            }
            let mut walked = (elapsed - FRIDGE_VISIT) * FRIDGE_WALK_PACE;
            for leg in way.windows(2) {
                let length = leg[0].distance(leg[1]);
                if walked < length {
                    let at = leg[0].lerp(leg[1], walked / length);
                    return Some((local(at), heading(leg[1] - leg[0]), true));
                }
                walked -= length;
            }
        }
        let toward = q * -offset;
        let heading = f64::from(std::f32::consts::FRAC_PI_2 - toward.x.atan2(toward.z));
        return Some((
            center(room) + q * (Vec3::new(x as f32, 0., z as f32) + offset),
            heading,
            false,
        ));
    }
    // The one resident working a trade station stands at it, facing it.
    if let Some(trade) = a.bench {
        let (at, heading) = crate::workbenches::stand(d, a.room, trade);
        return Some((at, heading, false));
    }
    if let Some(chore) = a.chore
        && crate::interior::home_door(d, a.room)
    {
        let room = &d.rooms[a.room];
        let size = Vec2::new(room.width as f32, room.depth as f32);
        let key = d.chores[chore].key.as_str();
        if key == "sweep-floors" {
            let q = crate::scene::facing(d, a.room);
            let at = center(room) + q * Vec3::new(room.door_x as f32, 0., size.y / 2. - 2.);
            let toward = q * Vec3::Z;
            let heading = f64::from(std::f32::consts::FRAC_PI_2 - toward.x.atan2(toward.z));
            return Some((at, heading, false));
        }
        if let Some(fixture) = crate::furniture::home_fixtures(size, room.door_x as f32)
            .into_iter()
            .find(|fixture| fixture.chore == Some(key))
        {
            let q = crate::scene::facing(d, a.room);
            let inward = q * fixture.pose.rotation * Vec3::Z;
            let at = center(room) + q * fixture.pose.translation + inward * 0.95;
            let toward_fixture = -inward;
            let heading =
                f64::from(std::f32::consts::FRAC_PI_2 - toward_fixture.x.atan2(toward_fixture.z));
            return Some((at, heading, false));
        }
    }
    if let Some(chore) = a.chore
        && d.chores[chore].kind == "straighten"
        && crate::interior::home_door(d, a.room)
    {
        // Straightening the cupboard is done standing at its open shelves.
        let room = &d.rooms[a.room];
        let size = Vec2::new(room.width as f32, room.depth as f32);
        let (shelf, front) = crate::furniture::home_shelf(size);
        let q = crate::scene::facing(d, a.room);
        let at = center(room) + q * Vec3::new(shelf.x + front.x, 0., shelf.y + front.y);
        let toward = q * Vec3::new(-front.x, 0., -front.y);
        let heading = f64::from(std::f32::consts::FRAC_PI_2 - toward.x.atan2(toward.z));
        return Some((at, heading, false));
    }
    if let Some((point, toward)) = match a.clinic {
        Some(sim_core::ClinicRole::Desk) => {
            Some((crate::furniture::CLINIC_DESK - Vec2::Y * 2.5, Vec2::Y))
        }
        Some(sim_core::ClinicRole::Seen) => {
            Some((crate::furniture::CLINIC_DESK + Vec2::Y * 2.5, Vec2::NEG_Y))
        }
        Some(sim_core::ClinicRole::Waiting(slot)) => Some((
            crate::furniture::clinic_chair(slot) + Vec2::X * 1.3,
            Vec2::X,
        )),
        _ => None,
    } {
        let q = crate::scene::facing(d, a.room);
        let at = center(&d.rooms[a.room]) + q * Vec3::new(point.x, 0., point.y);
        let heading = q * Vec3::new(toward.x, 0., toward.y);
        return Some((
            at,
            f64::from(std::f32::consts::FRAC_PI_2 - heading.x.atan2(heading.z)),
            false,
        ));
    }
    if !at_station(d, a) || crate::occupancy::crafting(a) {
        return None;
    }
    if let Some(at) = smokehouse_station(d, a) {
        return Some(at);
    }
    if let Some(at) = weather_station(feed, a) {
        return Some(at);
    }
    let kind_of = |b: &Pose| {
        // An Assist pose has a duty only while it shares a real job.
        if b.act == Act::Work || (b.act == Act::Assist && b.duty.is_some()) {
            if b.duty
                .is_some_and(|j| d.duties[j].key == "reach-cafe-range")
            {
                return Some("range");
            }
            stance(d, b)
        } else {
            None
        }
    };
    let kind = kind_of(a);
    // A shop's counter has places for the people on its duties. Someone
    // lending a hand, or making something with no table left to sit at,
    // is on the shop floor like any caller, not ranked up behind the till.
    if kind.is_none() && a.chisel_lesson.is_none() && shop_counter(d, a.room) {
        return None;
    }
    // Residents standing the same way in the same room take the next place.
    let rank = poses[..i]
        .iter()
        .filter(|b| {
            b.room == a.room
                && b.chisel_lesson.is_none()
                && at_station(d, b)
                && !crate::occupancy::crafting(b)
                && kind_of(b) == kind
        })
        .count();
    let r = &d.rooms[a.room];
    let (w, l) = (r.width as f32, r.depth as f32);
    let counter = d.objects.iter().any(|o| o.room == a.room);
    let cafe = r.key == sim_core::table_game::VENUE;
    let row = (rank / BENCHES) as f32;
    let phase =
        (feed.view.visual_time() as f32 / 14. + rank as f32 * 0.31 + i as f32 * 0.07).fract();
    // Local place, local direction faced, and whether walking.
    let ((x, z), dir, moving) = if let Some(lesson) = a.chisel_lesson {
        let side = if lesson.working() { -0.55 } else { 0.8 };
        (
            (bench_x(BENCHES - 1) + side, -l * 0.38 + 1.5),
            (-side, -1.),
            false,
        )
    } else {
        let store = crate::furniture::is_retail_store(&r.key);
        let plan = crate::furniture::store_plan(Vec2::new(w, l));
        match kind {
            // The store keeps its ledger at the stockroom desk, walks the
            // shop's aisles on its rounds, and stacks freight from the
            // stockroom pallet onto the salt bay through the partition door.
            Some("desk") if store => (
                (plan.desk.x + rank as f32 * 1.3, plan.desk.y - 1.),
                (0., 1.),
                false,
            ),
            Some("rounds") if store => {
                let back = plan.partition_z + 1.;
                route(&[(1.1, 1.4), (1.1, back), (12.6, back), (12.6, 1.4)], phase)
            }
            Some("carry") if store => {
                let (salt, front) = plan.bays[crate::storage_scenes::STORE_SALT_BAY];
                let at_bay = salt + front + Vec2::Y * (rank as f32 * 0.9 - 0.45);
                route(
                    &[(plan.pallet.x, plan.pallet.y + 1.1), (at_bay.x, at_bay.y)],
                    phase,
                )
            }
            // A pupil has a place on a form; the teacher walks the board.
            Some("desk") if r.key == sim_core::school::SCHOOLHOUSE => {
                let (at, dir) = crate::school::desk(rank);
                (at, dir, false)
            }
            Some("rounds") if r.key == sim_core::school::SCHOOLHOUSE => {
                route(&crate::school::front(l), phase)
            }
            // Each place below has its own column and row, so a seventh desk
            // worker or a fifth at the counter takes a new place instead of
            // standing inside the first.
            Some("desk") => (
                (
                    -w * 0.5 + 2.2 + (rank / 6) as f32 * 1.6,
                    -l * 0.3 + (rank % 6) as f32 * 1.7,
                ),
                (-1., 0.),
                false,
            ),
            Some("counter") if !counter => (
                (
                    -w * 0.2 + (rank % 5) as f32 * 1.7,
                    l * 0.12 + (rank / 5) as f32 * 1.4,
                ),
                (0., 1.),
                false,
            ),
            Some("rounds") if r.key == "kitt-boatshed" => {
                let x = -12. + rank as f32 * 1.4;
                route(&[(x, -6.5), (x, 2.), (x + 1., 2.), (x + 1., -6.5)], phase)
            }
            Some("rounds") => {
                let (x0, z0) = (-w * 0.28, -l * 0.28);
                route(
                    &[(x0, z0), (-x0, z0), (-x0, l * 0.18), (x0, l * 0.18)],
                    phase,
                )
            }
            Some("carry") => {
                let x0 = -w * 0.3 + (rank % 8) as f32 * 1.6;
                route(&[(x0, -l * 0.3), (x0, l * 0.22)], phase)
            }
            Some("counter") if let Some(job) = counter_job(d, poses, i) => {
                let (at, dir) = job.place(Vec2::new(w, l), r.door_x as f32);
                ((at.x, at.y), (dir.x, dir.y), false)
            }
            // Whoever the counter has no job left for stands by behind
            // its middle, clear of the ones at work.
            Some("counter")
                if rank >= 5 && shop_counter(d, a.room) && !cafe_server(d, a) =>
            {
                let at = crate::furniture::counter_at(Vec2::new(w, l));
                ((at.x - 0.6 + (rank - 5) as f32 * 1.5, at.y + 2.7), (0., -1.), false)
            }
            Some("counter") if cafe => {
                let counter = crate::furniture::counter_at(Vec2::new(w, l));
                let x = counter.x + 0.5 - rank as f32 * 1.55;
                let z = counter.y + 1.55;
                // A real meal taken at this counter gives the server a reason
                // to move the tray. Keep the aisle clear on a shared shift.
                let serving = (rank == 0
                    && !poses[i + 1..]
                        .iter()
                        .any(|b| b.room == a.room && cafe_server(d, b)))
                .then(|| {
                    poses
                        .iter()
                        .filter(|b| b.room == a.room && b.act == Act::Eat && b.seat.is_some())
                        .map(|b| b.start)
                        .max()
                })
                .flatten();
                let elapsed = serving.map_or(2., |start| feed.view.visual_time() - start as f64);
                if (0. ..1.).contains(&elapsed) {
                    ((x - 1.45 * elapsed as f32, z), (-1., 0.), true)
                } else if (1. ..2.).contains(&elapsed) {
                    ((x - 1.45 * (2. - elapsed) as f32, z), (1., 0.), true)
                } else {
                    ((x, z), (0., -1.), false)
                }
            }
            Some("range") if cafe => (
                (
                    crate::furniture::range_at(Vec2::new(w, l), r.door_x as f32).x - 2.65,
                    l / 2. - 1.35 - rank as f32 * 1.45,
                ),
                (1., 0.),
                false,
            ),
            _ if cafe && counter => (
                (
                    crate::furniture::counter_at(Vec2::new(w, l)).x - 3.6 - rank as f32 * 1.5,
                    crate::furniture::counter_at(Vec2::new(w, l)).y + 1.55,
                ),
                (0., -1.),
                false,
            ),
            _ if counter => (
                (
                    crate::furniture::counter_at(Vec2::new(w, l)).x
                        + ((rank % 4) as f32 - 1.5) * 1.5,
                    crate::furniture::counter_at(Vec2::new(w, l)).y + 1.9 + (rank / 4) as f32 * 1.4,
                ),
                (0., -1.),
                false,
            ),
            _ => (
                (bench_x(rank % BENCHES), -l * 0.38 + 1.5 + row * 1.4),
                (0., -1.),
                false,
            ),
        }
    };
    let yaw = d.yaw(a.room) as f32;
    let at = center(r) + Quat::from_rotation_y(yaw) * Vec3::new(x, 0., z);
    // Facing is the yaw plus the angle of the local direction; a bench faces
    // local -z, which is yaw + pi in the preview's frame.
    let facing = yaw + dir.0.atan2(dir.1);
    Some((at, std::f64::consts::FRAC_PI_2 - facing as f64, moving))
}

fn smokehouse_station(d: &Content, a: &Pose) -> Option<(Vec3, f64, bool)> {
    use crate::furniture::*;
    let progress = a.smokehouse_progress?;
    let room = &d.rooms[a.room];
    let size = Vec2::new(room.width as f32, room.depth as f32);
    let stand = |anchor| {
        let point = smoker_anchor(size, anchor);
        Vec2::new(point.x, point.z)
    };
    let load = stand(Vec3::new(0.16, 0., 0.64));
    let stoke = stand(Vec3::new(0.06, 0., 0.85));
    let prep_aisle = Vec2::new(load.x, SMOKE_PREP.y);
    let (at, front, walking) = if progress < 0.10 {
        (SMOKE_PREP, Vec2::NEG_Y, false)
    } else if progress < 0.20 {
        (
            SMOKE_PREP.lerp(prep_aisle, (progress - 0.10) / 0.10),
            Vec2::NEG_X,
            true,
        )
    } else if progress < SMOKE_LOADED {
        (
            prep_aisle.lerp(load, (progress - 0.20) / (SMOKE_LOADED - 0.20)),
            Vec2::NEG_Y,
            true,
        )
    } else if progress < SMOKE_UNLOAD {
        (stoke, Vec2::NEG_X, false)
    } else if progress < 0.83 {
        (
            load.lerp(
                prep_aisle,
                (progress - SMOKE_UNLOAD) / (0.83 - SMOKE_UNLOAD),
            ),
            Vec2::Y,
            true,
        )
    } else if progress < SMOKE_SHELVED {
        (
            prep_aisle.lerp(SMOKE_DISPATCH, (progress - 0.83) / (SMOKE_SHELVED - 0.83)),
            Vec2::X,
            true,
        )
    } else {
        (SMOKE_DISPATCH, Vec2::NEG_Y, false)
    };
    let yaw = d.yaw(a.room) as f32;
    let world = center(room) + Quat::from_rotation_y(yaw) * Vec3::new(at.x, 0., at.y);
    let heading = std::f64::consts::FRAC_PI_2 - f64::from(yaw + front.x.atan2(front.y));
    Some((world, heading, walking))
}

/// Where the weather observer works in the Kittiwake hut, by the duty the
/// shift is on: under the barometer at the recording console to read the
/// glass, at the log desk to relay the report, at the instrument bay's bench
/// to service the gauges. The mast check and the tide reading walk outside,
/// to the mast and down to the tide staff on the strand
/// (`landmark::weather_round_pose`); when that cannot be drawn the observer
/// waits at the console.
fn weather_station(feed: &Feed, a: &Pose) -> Option<(Vec3, f64, bool)> {
    use crate::furniture::{WEATHER_HUT, WeatherStand, weather_stand};
    let d = &feed.data;
    let r = &d.rooms[a.room];
    if r.key != WEATHER_HUT || a.act != Act::Work {
        return None;
    }
    let size = Vec2::new(r.width as f32, r.depth as f32);
    let stand = |at| weather_stand(size, at);
    let ((x, z), dir, moving) = match d.duties[a.duty?].key.as_str() {
        "kitt-weather-hut-glass" | "kitt-weather-hut-mast" | "kitt-weather-hut-tide" => {
            let (p, f) = stand(WeatherStand::Console);
            ((p.x, p.y), (f.x, f.y), false)
        }
        "kitt-weather-hut-radio" => {
            let (p, f) = stand(WeatherStand::LogDesk);
            ((p.x, p.y), (f.x, f.y), false)
        }
        "kitt-weather-hut-instruments" => {
            let (p, f) = stand(WeatherStand::Bench);
            ((p.x, p.y), (f.x, f.y), false)
        }
        _ => return None,
    };
    let yaw = d.yaw(a.room) as f32;
    let at = center(r) + Quat::from_rotation_y(yaw) * Vec3::new(x, 0., z);
    let facing = yaw + dir.0.atan2(dir.1);
    Some((at, std::f64::consts::FRAC_PI_2 - facing as f64, moving))
}

/// Short, deliberate Sunbeam stride. Both limbs and arms use the same
/// phase; this also bounds the toe's downward travel during footfall.
pub(crate) fn sunbeam_step(now: f32, id: usize) -> f32 {
    (now * 7.4 + id as f32 * 0.31).sin()
}


pub(crate) fn sunbeam_watch(d: &Content, a: &Pose, id: usize) -> bool {
    a.hand_object.is_none()
        && a.order.is_none()
        && a.chisel_lesson.is_none()
        && crate::cast::is_sunbeam(&d.people[id])
        && d.rooms[a.room].key == "reach-lookout"
        && matches!(a.act, Act::Work | Act::Assist)
        && a.duty.is_none_or(|i| {
            matches!(
                d.duties[i].key.as_str(),
                "reach-lookout-watch" | "reach-lookout-perimeter"
            )
        })
}

// Keep the elbow near the ribs and the hand ahead of the muzzle.
pub const UMBRELLA_SHOULDER: f32 = -0.36;
pub const UMBRELLA_ELBOW: f32 = -1.34;

/// Shoulder angle for one arm. Negative raises the hand forward.
pub fn arm(d: &Content, a: &Pose, i: usize, side: f32, walking: bool, now: f32) -> f32 {
    if side > 0. && a.umbrella_open {
        return UMBRELLA_SHOULDER;
    }
    if side > 0.
        && let Some(grip) = grip_pose(d, a, walking)
    {
        return grip.shoulder(now);
    }
    let phase = now + i as f32 * 0.37;
    if walking {
        if crate::cast::is_sunbeam(&d.people[i]) {
            return -side * sunbeam_step(now, i) * 0.22;
        }
        return -side * (now * 11.).sin() * 0.62;
    }
    if sunbeam_watch(d, a, i) {
        return 0.;
    }
    let right = side > 0.;
    let tool = held(d, a);
    if a.road_patch.is_some_and(|patch| patch.working()) {
        return if right {
            -1.1 + 0.6 * (phase * 7.).sin().max(-0.4)
        } else {
            -0.9
        };
    }
    // Inspecting the runway is watch work, not the generic two-arm bench
    // action. Keep tool use and real carrying poses ahead of this fallback.
    if matches!(a.act, Act::Work | Act::Assist)
        && d.rooms[a.room].key == "reach-airstrip"
        && d.people[i]
            .machine
            .as_ref()
            .is_some_and(|m| m.platform == "doglike interceptor")
        && tool.is_none()
        && a.hand_object.is_none()
        && a.order.is_none()
        && a.chisel_lesson.is_none()
        && stance(d, a) != Some("carry")
    {
        return 0.;
    }
    if a.chisel_lesson.is_some_and(|lesson| !lesson.working()) {
        return -0.25;
    }
    if let Some(arm) = crate::yard::arm(a, phase, side).filter(|_| crate::yard::outdoors(d, a)) {
        return arm;
    }
    match a.act {
        // A hand lent to a friend, between the offer and the work (`haul`
        // has the arms while there is a crate in them): nothing is held out.
        Act::Assist if tool.is_none() && a.partner.is_some() && a.duty.is_none() && a.bench.is_none() => {
            idle_arm(phase, side)
        }
        Act::Work | Act::Assist => match (tool, right) {
            (Some(Kind::Hammer), true) => -1.1 + 0.6 * (phase * 7.).sin().max(-0.4),
            (Some(Kind::Rod), true) => -1.0 + 0.12 * (phase * 1.3).sin(),
            (Some(Kind::Book), _) => -1.0 + 0.05 * (phase * 2.).sin(),
            // Unnamed work: both hands at the bench, a small steady motion.
            (None, _) => -0.95 + 0.18 * (phase * 3. + side).sin(),
            (_, false) => -0.9,
            _ => -0.6,
        },
        Act::Personal => match (tool, pastime(d, a).map(|h| h.key.as_str())) {
            (Some(Kind::Book), Some("painting" | "sketching")) if right => -1.2,
            (Some(Kind::Book), Some("painting")) => -1.16 + 0.11 * (phase * 2.2).sin(),
            (Some(Kind::Book), Some("sketching")) => -1.16 + 0.05 * (phase * 5.5).sin(),
            (Some(Kind::Hammer), Some("sculpture" | "carving")) if right => {
                -1.2 + 0.15 * (phase * 6.).sin()
            }
            (Some(Kind::Hammer), Some("sculpture" | "carving")) => -1.05,
            (Some(Kind::Hammer), _) if right => -1.0 + 0.4 * (phase * 4.).sin().max(-0.5),
            (Some(Kind::Rod), _) if right => -1.0 + 0.1 * (phase * 1.1).sin(),
            (Some(Kind::Book | Kind::OpenComic), _) => -0.9,
            (None, _) if hobby_domain(d, a) == Some("social") => {
                -1.8 + 0.7 * (phase * 3. + side).sin()
            }
            (None, _) if hobby_domain(d, a) == Some("land") => 0.3 * side * (phase * 2.).sin(),
            // Hands in the lap when seated; otherwise the arms hang at the
            // sides with a slow shift of weight, not held out in front.
            _ if a.seat.is_some() || crate::hall_yard::seat(d, a) => -0.35,
            _ => idle_arm(phase, side),
        },
        Act::Eat
            if a.seat.is_some() && d.rooms[a.room].key == sim_core::table_game::VENUE && right =>
        {
            -1.02 - 1.12 * (phase * 1.45).sin().max(0.).powi(2)
        }
        Act::Rest if a.hall_warming => -0.95 + 0.12 * (phase * 3. + side).sin(),
        Act::Rest if a.hall_chair.is_some() => -0.35,
        Act::Eat | Act::Rest if at_table(d, a) && right => -1.05 + 0.45 * (phase * 1.7).sin(),
        Act::Eat if at_table(d, a) => -0.5,
        Act::Talk if d.rooms[a.room].key == sim_core::table_game::VENUE => {
            let Some(peer) = a.partner else {
                return 0.;
            };
            let turn = ((now - a.start as f32) / 2.).floor() as u64 % 2 == 0;
            if right && turn == (i < peer) {
                -0.55 - 0.65 * (phase * 3.2).sin().max(0.)
            } else {
                -0.12
            }
        }
        Act::Talk => {
            if right {
                -0.5 + 0.5 * (phase * 2.6).sin().max(-0.2)
            } else {
                0.1 * (phase * 1.9).sin()
            }
        }
        Act::Sleep => 0.,
        _ => idle_arm(phase, side),
    }
}

/// Arms hanging loose at the sides: each drifts a little on its own slow
/// beat, so someone standing about is not a statue.
pub(crate) fn idle_arm(phase: f32, side: f32) -> f32 {
    0.02 + 0.045 * (phase * 0.7 + side * 1.3).sin()
}

/// The opening gesture belongs to this particular meeting, even if the
/// residents talk again later in the same room.
pub(crate) fn kindness(f: &Frame, i: usize) -> Option<(&sim_core::Event, usize, f32)> {
    let a = &f.poses[i];
    let j = a.partner?;
    let b = f.poses.get(j)?;
    let elapsed = (f.visual_time() - a.start as f64) as f32;
    if !(0. ..8.).contains(&elapsed)
        || a.room != b.room
        || a.start != b.start
        || b.partner != Some(i)
        || ![a, b].iter().all(|p| {
            matches!(p.act, Act::Talk | Act::Eat)
                && !p.umbrella_open
                && p.hand_object.is_none()
                && p.seat.is_none()
        })
    {
        return None;
    }
    let event = f.events.iter().find(|e| {
        e.time == a.start
            && e.room == a.room
            && ((e.actor == i && e.peer == Some(j)) || (e.actor == j && e.peer == Some(i)))
            && (matches!(
                e.payload,
                sim_core::Payload::Visit {
                    moment: sim_core::VisitMoment::Welcomed { .. },
                    ..
                }
            ) && a.act == Act::Talk
                && b.act == Act::Talk
                || e.kind == "supper"
                    && matches!(e.payload, sim_core::Payload::Welcome { .. })
                    && e.peer
                        .and_then(|guest| f.poses.get(guest))
                        .is_some_and(|guest| guest.eating.is_some()))
    })?;
    Some((event, j, elapsed))
}

pub(crate) fn supper_spot(f: &Frame, i: usize, j: usize) -> Option<Vec3> {
    let low = i.min(j);
    let (_, origin) = f.poses[low].spot?;
    let angle = low as f32 * 1.13;
    let offset = Vec3::new(angle.cos(), 0., angle.sin()) * 1.25;
    Some(if i == low { origin } else { origin + offset })
}

fn return_arm(f: &Frame, i: usize, side: f32) -> Option<f32> {
    if side <= 0. {
        return None;
    }
    let pose = &f.poses[i];
    if pose.umbrella_open || pose.hand_object.is_some() {
        return None;
    }
    f.lost_story_events.iter().find_map(|event| {
        let elapsed = (f.visual_time() - event.time as f64) as f32;
        if !(0. ..6.).contains(&elapsed) || pose.room != event.room {
            return None;
        }
        let owner = event.peer?;
        if !crate::observer::news::witnessed_return(event)
            || (i != event.actor && i != owner)
            || f.poses.get(owner)?.room != event.room
            || f.poses.get(event.actor)?.room != event.room
        {
            return None;
        }
        Some(reach_arm(elapsed, i == event.actor))
    })
}

fn reach_arm(elapsed: f32, giver: bool) -> f32 {
    let t = (elapsed - if giver { 0. } else { 2. }).clamp(0., 4.) / 4.;
    -1.75 * (std::f32::consts::PI * t).sin()
}

fn kindness_arm(f: &Frame, i: usize, side: f32) -> Option<f32> {
    let (event, j, elapsed) = kindness(f, i)?;
    let giver = event.actor == i;
    if event.kind == "supper" {
        supper_spot(f, i, j)?;
        let reach = if giver {
            (elapsed / 2.).clamp(0., 1.) * ((5. - elapsed) / 1.5).clamp(0., 1.)
        } else {
            ((elapsed - 2.) / 2.).clamp(0., 1.) * ((8. - elapsed) / 1.5).clamp(0., 1.)
        };
        Some(-0.45 - 0.95 * reach)
    } else if side > 0. {
        Some(reach_arm(elapsed, giver))
    } else {
        Some(0.)
    }
}

type CupPart = (Mesh3d, MeshMaterial3d<StandardMaterial>, Transform);

/// The handle surrounds the grip origin. Share this small set of meshes
/// across the island, instantiating it only when someone first has a drink.
fn enamel_mug(meshes: &mut Assets<Mesh>, paints: &mut Assets<StandardMaterial>) -> Vec<CupPart> {
    let mut part = |mesh: Mesh, colour, offset: Transform| {
        (
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(paints.add(crate::style::raw(colour))),
            offset,
        )
    };
    let ring = |inner, outer| {
        Torus::new(inner, outer)
            .mesh()
            .minor_resolution(6)
            .major_resolution(16)
            .build()
    };
    let body = -0.085;
    vec![
        part(
            Cylinder::new(0.061, 0.124).into(),
            0xf4e6ca,
            Transform::from_xyz(body, 0., 0.),
        ),
        part(
            ring(0.054, 0.064),
            0x265564,
            Transform::from_xyz(body, 0.062, 0.),
        ),
        part(
            Cylinder::new(0.054, 0.002).into(),
            0x6c3923,
            Transform::from_xyz(body, 0.062, 0.),
        ),
        part(
            ring(0.029, 0.045),
            0xf4e6ca,
            Transform::from_xyz(-0.028, 0., 0.)
                .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        ),
    ]
}

/// Cancel wrist roll and pitch after animation, including all the bones
/// between a skinned character's shoulders and the hand socket.
pub fn cups(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<StandardMaterial>>,
    mut mug: Local<Option<Vec<CupPart>>>,
    parents: Query<(&Transform, Option<&ChildOf>, Has<crate::scene::Figure>), Without<Tool>>,
    mut tools: Query<(Entity, &Tool, &Visibility, &ChildOf, &mut Transform, Has<Children>)>,
) {
    for (entity, tool, visibility, parent, mut tr, built) in &mut tools {
        if tool.1 != Kind::Cup || *visibility == Visibility::Hidden {
            continue;
        }
        if !built {
            let parts = mug.get_or_insert_with(|| enamel_mug(&mut meshes, &mut paints));
            commands.entity(entity).with_children(|cup| {
                for part in parts.iter() {
                    cup.spawn(part.clone());
                }
            });
        }
        tr.rotation = level_grip(&parents, parent.parent());
    }
}

/// Keep a held object upright through the figure's forward lean as well
/// as the wrist rotation. Only the resident's heading is inherited.
pub(crate) fn level_grip<T: Component>(
    parents: &Query<(&Transform, Option<&ChildOf>, Has<crate::scene::Figure>), Without<T>>,
    mut joint: Entity,
) -> Quat {
    let mut wrist = Quat::IDENTITY;
    while let Ok((local, parent, figure)) = parents.get(joint) {
        if figure {
            let yaw = local.rotation.to_euler(EulerRot::YXZ).0;
            return (local.rotation * wrist).inverse() * Quat::from_rotation_y(yaw);
        }
        wrist = local.rotation * wrist;
        let Some(parent) = parent else { break };
        joint = parent.parent();
    }
    Quat::IDENTITY
}

/// How fast an arm follows a change of speaker, per second.
const TALK_EASE: f32 = 7.;
/// The speaker's leading hand: how far it is held up, and how far it beats.
const SPEAK_HOLD: f32 = 0.6;
const SPEAK_BEAT: f32 = 0.28;

/// Shoulder angle of a talker whose line is on screen (`speaking`) or who is
/// listening to one. Negative raises the hand forward.
pub(crate) fn talk_arm(speaking: bool, right: bool, phase: f32) -> f32 {
    if !speaking {
        // Hands down, almost still: the attention is in the head and ears.
        let rest: f32 = if right { -0.06 } else { 0. };
        return rest + 0.025 * (phase * 0.8).sin();
    }
    let beat = (phase * 4.1).sin() * (0.6 + 0.4 * (phase * 1.3).sin());
    if right {
        -SPEAK_HOLD + SPEAK_BEAT * beat
    } else {
        // The other hand joins in for some phrases and hangs for the rest.
        let join = ((phase * 0.55).sin() * 2.).clamp(0., 1.);
        -join * (0.42 - 0.2 * beat)
    }
}

/// How far a speaking hand opens away from the body, and turns in before it.
const SPEAK_OPEN: f32 = 0.34;
const SPEAK_IN: f32 = 0.12;

/// Sideways turn of the same arm, toward the figure's right when positive. A
/// speaker's raised hand opens outward over a phrase and comes back in front
/// of the chest; the joining hand mirrors it. A listener's does not turn.
pub(crate) fn talk_sweep(speaking: bool, right: bool, phase: f32) -> f32 {
    if !speaking {
        return 0.;
    }
    // Slower than the beat, so the hand travels while it marks the words.
    let open = (phase * 1.3).sin() * 0.5 + 0.5;
    let turn = -SPEAK_IN + (SPEAK_OPEN + SPEAK_IN) * open * open;
    if right {
        turn
    } else {
        let join = ((phase * 0.55).sin() * 2.).clamp(0., 1.);
        -turn * join
    }
}

pub fn swing(
    view: Res<crate::View>,
    feed: Res<Feed>,
    mut arms: Query<(&Arm, &mut Transform, Has<RelayArm>), Without<Tool>>,
    mut tools: Query<(&Tool, &mut Visibility, &mut Transform), Without<Arm>>,
    walking: Res<Walking>,
    time: Res<Time>,
    mut contexts: bevy_egui::EguiContexts,
    stage: Res<crate::cast::acting::Stage>,
    mut folds: ResMut<crate::cast::acting::Folds>,
    labours: Res<crate::labour::Labours>,
) {
    let d = &feed.data;
    let now = crate::tempo::beat();
    let ctx = contexts.ctx_mut().ok();
    let ease = (time.delta_secs() * TALK_EASE).min(1.);
    let wash_motion = crate::laundry::motion(&feed.view);
    for (Arm(i, side), mut tr, relay) in &mut arms {
        if let Some(row) = wash_motion.filter(|_| crate::laundry::washing(&feed.view, *i).is_some())
        {
            let [angle, reach] = if *side > 0. { row.arm_r } else { row.arm_l };
            tr.rotation = Quat::from_rotation_x(angle);
            tr.scale.y = reach;
            continue;
        }
        tr.scale.y = 1.;
        if let Some(angle) = crate::tumble::arm(&feed, *i, *side, time.elapsed_secs()) {
            // Thrown off balance, the arms belong to staying up.
            let ease = (time.delta_secs() * 14.).min(1.);
            let from = tr.rotation;
            tr.rotation = from.slerp(Quat::from_rotation_x(angle), ease);
            continue;
        }
        if let Some(shoulder) = crate::field_game::throw_arm(&feed, *i, *side) {
            tr.rotation = shoulder;
            continue;
        }
        // At bodily work both arms go where the stroke puts the hands.
        if let Some(work) = labours.get(*i).filter(|_| !relay) {
            let limb = work.arms[(*side > 0.) as usize];
            let ease = 1. - (-20. * time.delta_secs()).exp();
            tr.rotation = tr.rotation.slerp(limb.shoulder, ease);
            let slot = folds.slot(*i, *side);
            slot.0 += (limb.fold - slot.0) * if slot.1 < 0.01 { 1. } else { ease };
            slot.1 += (1. - slot.1) * ease;
            continue;
        }
        let a = &feed.view.poses[*i];
        let w = walking.0.get(*i).copied().unwrap_or(false);
        let chore = a.chore.map(|k| d.chores[k].kind.as_str());
        let mut eased = false;
        let mut turn = 0.;
        // The line's own figure for this arm, when the hand is free for it.
        let mut acted = None;
        let angle = if *side > 0. && a.umbrella_open {
            UMBRELLA_SHOULDER
        } else if relay {
            if w {
                0.0
            } else if matches!(a.act, Act::Work | Act::Assist) || held(d, a).is_some() {
                // Lower the clamp toward a load rather than swinging it
                // on a humanoid gait. The dish has its own independent scan.
                0.22 + (now * 2.1).sin() * 0.10
            } else {
                0.0
            }
        } else if !w
            && let Some(angle) =
                return_arm(&feed.view, *i, *side).or_else(|| kindness_arm(&feed.view, *i, *side))
        {
            angle
        } else if let Some(angle) = feed.fleet.arm(*i, *side, now) {
            angle
        } else if a.act == Act::Travel
            && let Some(angle) = crate::cycling::arm(*i, *side)
        {
            angle
        } else if a.act == Act::Travel
            && let Some(angle) = crate::lifts::arm(&feed, *i)
        {
            angle
        } else if a.act == Act::Travel
            && let Some((phase, t)) = crate::road_rides::rider_phase(&feed, *i)
            && let Some(angle) = crate::road_rides::arm(phase, t, *side, now)
        {
            angle
        } else if let Some(angle) = crate::school::arms(&feed, *i, *side) {
            angle
        } else if let Some(angle) = crate::tug::arms(&feed, *i, *side) {
            angle
        } else if let Some(angle) = crate::field_game::arms(&feed, *i, *side) {
            angle
        } else if let Some(angle) = crate::ring::arms(&feed, *i, *side) {
            angle
        } else if let Some(slot) = crate::table_game::seated(&feed, *i) {
            let game = feed.view.table_game.unwrap();
            let remaining = game.deadline as f64 - feed.view.visual_time();
            match game.status {
                sim_core::table_game::TableStatus::Playing
                    if slot == game.turn && *side > 0. && (0. ..=2.).contains(&remaining) =>
                {
                    -0.45 - 0.8 * (remaining as f32 * std::f32::consts::FRAC_PI_2).sin()
                }
                sim_core::table_game::TableStatus::Won { side: winner, .. } if slot == winner => {
                    -0.4 - 0.9 * (now * 2.5).sin().max(0.)
                }
                _ => -0.38,
            }
        } else if !w && let Some(angle) = crate::snow::arm(&feed, *i, *side, now) {
            angle
        } else if !w && let Some(angle) = crate::cords::arm(&feed, *i, *side, now) {
            angle
        } else if !w && chore == Some("sweep") && *side > 0. {
            -0.3 + 0.15 * (now * 4.).sin()
        } else if !w && chore == Some("wash") {
            -0.85 + 0.16 * (now * 5. + *side).sin()
        } else if !w && crate::hydroponics::tending(&feed, *i).is_some() {
            // Both hands down among the leaves, one reaching as the other
            // draws back.
            -0.95 + 0.24 * (now * 1.7 + *side * 1.4 + *i as f32).sin()
        } else if let Some(trade) = a.bench.filter(|_| !w) {
            crate::workbenches::arm(trade, *side, now)
        } else if a.load.is_some() && a.hand_object.is_none() {
            // Both arms round the coil or drum, walking or set down.
            -0.75
        } else if a.exercise == Some(sim_core::exercise::Exercise::Workout) {
            -1.35 * squat(now, a.start)
        } else if cafe_server(d, a) && held(d, a) == Some(Kind::ServingTray) {
            TRAY_ARM_PITCH
        } else if *side < 0. && feed.view.household_hands[*i][1].is_some() {
            GripPose::Carry.shoulder(now)
        } else if w && (*side < 0. || grip_pose(d, a, w).is_none()) {
            walking.1.get(*i).map_or(0., |phase| phase.arm(*side))
        } else {
            // A standing or seated talk with free hands follows the line on
            // screen: the speaker's hands mark the words, the listener's rest.
            // Someone left waiting says their line with free hands too.
            let free = !w
                && (a.act == Act::Talk
                    || a.act == Act::Wait && stage.cue(*i).is_some() && held(d, a).is_none()
                    // Stopped in the road for somebody (`passing`).
                    || crate::passing::stood(&feed, *i) && held(d, a).is_none())
                && d.rooms[a.room].key != sim_core::table_game::VENUE
                && !crate::cast::is_sunbeam(&d.people[*i])
                && !(*side > 0. && (a.umbrella_open || grip_pose(d, a, w).is_some()));
            let cue = ctx
                .as_deref()
                .filter(|_| free)
                .and_then(|ctx| crate::cast::mouth::cue(ctx, *i, a.partner))
                // A rehearsed line is on the stage without being on screen.
                .or_else(|| {
                    let cue = stage.cue(*i).filter(|_| free)?;
                    Some(cue.part == crate::cast::acting::Part::Speaking)
                });
            // What the hands do when they have nothing to say is each
            // person's own: folded, on the hips, behind the back. Anything
            // in a hand leaves the arms hanging, and in a seat the hands
            // keep to the lap and the table as they always did.
            let sitting = free
                && (seat(&feed, *i).is_some() || crate::dining_settle(&feed, a).is_some());
            let hearing = stage
                .cue(*i)
                .filter(|cue| cue.part == crate::cast::acting::Part::Hearing)
                .map(|cue| (cue.tone, cue.age));
            // One person, one way of standing: the habit they are in just
            // now (`business`) is the one they talk out of.
            let standing = if sitting || !crate::business::idle(&feed, *i) {
                None
            } else {
                crate::business::chosen(*i, now, crate::business::cold(&feed, a), hearing)
            };
            let habit = crate::cast::acting::Habit::of(standing);
            let phase = now + *i as f32 * 0.37;
            match cue {
                Some(speaking) => {
                    eased = true;
                    let plain = crate::cast::acting::Tone::Plain;
                    acted = stage.cue(*i).filter(|cue| !sitting || cue.tone != plain).map(|cue| {
                        crate::cast::acting::pose_as(cue, *i, phase, habit)
                            .arm(*side, crate::cast::acting::hand(*i))
                    });
                    // An arm the line leaves at rest is held exactly as
                    // the habit holds it (`business`): pouch, hug and all.
                    let hand = crate::cast::acting::hand(*i);
                    let rest = crate::cast::acting::idle(habit, phase).arm(*side, hand);
                    if let Some(own) = standing
                        && acted.is_none_or(|limb| limb == rest)
                    {
                        acted = crate::business::limb(*i, *side, hand, now, false, None, Some(own));
                    }
                    turn = talk_sweep(speaking, *side > 0., phase);
                    talk_arm(speaking, *side > 0., phase)
                }
                None if !w && crate::business::idle(&feed, *i) => {
                    eased = true;
                    let hand = crate::cast::acting::hand(*i);
                    // A talk nobody is reading goes on all the same: one
                    // of the two has the word for a few seconds, then the
                    // other, and whoever listens stands as they do.
                    let speaking = a.act == Act::Talk
                        && a.partner.is_some_and(|j| {
                            let turn = ((now / 4.6) as usize + (*i).min(j)) % 2 == 0;
                            turn == (*i < j)
                        });
                    if speaking {
                        turn = talk_sweep(true, *side > 0., phase);
                        talk_arm(true, *side > 0., phase)
                    } else {
                        acted = crate::business::limb(
                            *i, *side, hand, now, crate::business::cold(&feed, a), None, None,
                        );
                        idle_arm(phase, *side)
                    }
                }
                None => arm(d, a, *i, *side, w, now),
            }
        };
        if !relay {
            let slot = folds.slot(*i, *side);
            match acted {
                Some(limb) => {
                    slot.0 += (limb.fold - slot.0) * if slot.1 < 0.01 { 1. } else { ease };
                    slot.1 += (1. - slot.1) * ease;
                }
                None => slot.1 -= slot.1 * ease,
            }
        }
        let sweep = if !w && chore == Some("sweep") && *side > 0. {
            0.48 * (now * 4.).sin()
        } else if !w && held(d, a) == Some(Kind::Book) {
            match (pastime(d, a).map(|h| h.key.as_str()), *side > 0.) {
                (Some("painting" | "sketching"), true) => -0.24,
                (Some("painting"), false) => 0.48 + 0.24 * (now * 2.2).sin(),
                (Some("sketching"), false) => 0.53 + 0.09 * (now * 5.5).sin(),
                _ => 0.,
            }
        } else {
            turn
        };
        let target = match acted {
            Some(limb) => limb.shoulder(*side),
            None => Quat::from_rotation_y(sweep) * Quat::from_rotation_x(angle),
        };
        // Leave the working hand and anything held in it alone.
        let target = if *side < 0. && !relay
            && let Some((_, weight, beat)) = view.rover.wave_back(*i)
            && a.load.is_none() && a.bench.is_none() && a.carrying_for.is_none()
            && a.hand_object.is_none() && a.work_tool.is_none() && a.chore.is_none()
            && feed.view.household_hands[*i].iter().all(Option::is_none)
            && held(d, a).is_none()
        {
            let salute = Quat::from_rotation_z(0.52 + beat * 0.33)
                * Quat::from_rotation_x(-2.53);
            target.slerp(salute, weight)
        } else {
            target
        };
        // Out at a shop's pad for what the bot is bringing: both arms held
        // out for the bag, then round it.
        let target = match view.rover.holding(*i) {
            Some((angle, weight)) if !relay => target.slerp(
                Quat::from_rotation_z(*side * 0.1) * Quat::from_rotation_x(angle),
                weight,
            ),
            _ => target,
        };
        // Only the change of speaker is eased; every other pose is exact.
        tr.rotation = if eased {
            tr.rotation.slerp(target, ease)
        } else {
            target
        };
    }
    for (Tool(i, kind), mut vis, mut tr) in &mut tools {
        let a = &feed.view.poses[*i];
        // Work the duty's own line names has its own implement (`labour`).
        let show = held(d, a) == Some(*kind)
            && labours.get(*i).is_none()
            && (*kind == Kind::ServingTray || !walking.0.get(*i).copied().unwrap_or(false));
        if show && *kind != Kind::Cup {
            let pitch = match kind {
                Kind::ServingTray => -TRAY_ARM_PITCH,
                // Use the open book's page mesh as the drawing surface.
                Kind::Book
                    if pastime(d, a)
                        .is_some_and(|h| matches!(h.key.as_str(), "painting" | "sketching")) =>
                {
                    1.2
                }
                _ => 0.,
            };
            tr.rotation = Quat::from_rotation_x(pitch);
        }
        vis.set_if_neq(if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Which residents the movement system found walking this frame.
#[derive(Resource, Default)]
pub struct Walking(
    pub Vec<bool>,
    pub(crate) Vec<crate::gait::Frame>,
    /// How far each resident is into sitting down (see [`Sitting`]).
    pub(crate) Vec<Sitting>,
);

/// Sitting down and standing up take time: nobody goes from standing to
/// seated between two frames. Whatever seat it is (a bench, a stool, a bed's
/// edge, a camp log), the hips are lowered to it and the knees fold as this
/// runs from 0 to 1, and it runs back as they rise.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Sitting {
    /// 0 standing, 1 seated; linear in time.
    pub blend: f32,
    /// Whether a seat is under them now.
    pub seated: bool,
    /// How far the hips were lowered when last seated, to rise from.
    pub drop: f32,
}

impl Sitting {
    /// Real seconds to sit down, and to get up.
    const DOWN: f32 = 0.7;
    const UP: f32 = 0.55;

    /// One frame: `seat` is how far the seat would lower the hips, if one
    /// is under them.
    pub fn step(&mut self, seat: Option<f32>, dt: f32) {
        self.seated = seat.is_some();
        if let Some(drop) = seat {
            self.drop = drop;
            self.blend = (self.blend + dt / Self::DOWN).min(1.);
        } else {
            self.blend = (self.blend - dt / Self::UP).max(0.);
        }
    }

    /// Eased progress: slow away from standing, slow onto the seat.
    pub fn ease(&self) -> f32 {
        let t = self.blend;
        t * t * (3. - 2. * t)
    }

    /// How far the hips are lowered this frame.
    pub fn lowered(&self) -> f32 {
        self.drop * self.ease()
    }

    /// The thigh angle this frame, given what the pose asks for: folded
    /// knees on a seat, or a standing pose's angle.
    pub fn thigh(&self, asked: f32) -> f32 {
        let e = self.ease();
        if self.seated {
            asked * e
        } else {
            asked + (SEATED_THIGH - asked) * e
        }
    }
}

/// The thigh angle of someone sitting.
pub const SEATED_THIGH: f32 = -1.32;

pub fn squat(now: f32, start: u64) -> f32 {
    (1. - ((now - start as f32) * std::f32::consts::TAU * 0.65).cos()) * 0.5
}

pub fn carry(feed: Res<Feed>, mut packs: Query<(&Pack, &mut Transform, &mut Visibility)>) {
    for (Pack(i, kind), mut tr, mut vis) in &mut packs {
        let a = &feed.view.poses[*i];
        let n = match kind {
            0 => a.tools,
            1 => a.meals,
            // A covered dish held in front, on its way to someone.
            2 => usize::from(a.carrying_for.is_some_and(|(_, held)| held)),
            _ => 0,
        };
        vis.set_if_neq(if n > 0 && crate::field_game::player(&feed.view, *i).is_none() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let fill = (n as f32 / 3.).min(1.);
        // A tool roll across the back and a lunch pail on the hip.
        tr.scale = match kind {
            1 => Vec3::new(0.22, 0.2 + fill * 0.12, 0.22),
            0 => Vec3::new(0.46, 0.2 + fill * 0.2, 0.16 + fill * 0.12),
            2 => Vec3::new(0.26, 0.1, 0.26),
            _ => Vec3::ONE,
        };
    }
}

/// Eating at a counter seat the kernel assigned, at the household table or
/// on a bench in the hall yard.
pub fn at_table(d: &Content, a: &Pose) -> bool {
    a.seat.is_some()
        || (a.act == Act::Eat && (d.is_home(a.room) || crate::hall_yard::seat(d, a)))
}

/// Whether the resident is at home doing something done sitting at the
/// household table: a seated pastime, or a meal eaten at home.
pub(crate) fn seated_pastime(d: &Content, a: &Pose) -> bool {
    d.is_home(a.room)
        && match a.act {
            Act::Eat => true,
            // A keepsake is shown sitting down at the table.
            Act::Personal if a.chore.is_some_and(|k| d.chores[k].kind == "keepsake") => true,
            Act::Personal => a.hobby.is_some_and(|h| {
                let h = d.hobby(h);
                reading(d, a) || (h.indoor && matches!(h.domain.as_str(), "mind" | "craft"))
            }),
            _ => false,
        }
}

/// The four chairs around a home's table, as offsets from the table centre in
/// the room's frame. `furniture.rs` draws them at the same spots.
pub const STOOLS: [(f32, f32); 4] = [(-1.8, 0.), (1.8, 0.), (0., -1.5), (0., 1.5)];

/// Whether the resident is reading a borrowed comic right now.
fn reading(d: &Content, a: &Pose) -> bool {
    a.act == Act::Personal && a.hobby.is_some_and(|h| d.hobby(h).key == "comics")
}

pub fn open_comic(server: &AssetServer, resident: usize) -> impl Bundle {
    (
        Tool(resident, Kind::OpenComic),
        SceneRoot(server.load("models/tango/props/open_comic.glb#Scene0")),
        implement_transform(Kind::OpenComic),
        Visibility::Hidden,
    )
}

/// How a held implement sits in the paw; only the open comic is turned.
pub fn implement_transform(kind: Kind) -> Transform {
    if kind == Kind::OpenComic {
        // Centre the spread between the paws and tip the pages towards the reader.
        Transform::from_xyz(-0.4, -0.07, 0.12).with_rotation(Quat::from_rotation_x(0.55))
    } else {
        Transform::IDENTITY
    }
}

/// Which of the household table's four stools this resident sits on, while a
/// seated pastime or a home meal keeps them there. `goods::home_plates` sets
/// a meal's dish in front of the same stool.
pub fn home_stool(feed: &Feed, i: usize) -> Option<usize> {
    let claim = feed.view.poses[i].activity_spot?;
    (claim.kind == crate::occupancy::ActivityKind::Stool).then_some(claim.slot)
}

/// A stool at the household table, turned to face it, for a seated pastime.
pub fn seat(feed: &Feed, i: usize) -> Option<(Vec3, f64)> {
    // Nobody at the rope is sitting down, whatever the yard has benches for.
    if crate::ring::at_rope(&feed.view, i).is_some() {
        return None;
    }
    let (d, poses) = (&feed.data, &feed.view.poses);
    let a = &poses[i];
    let r = &d.rooms[a.room];
    if let Some(slot) = a.hall_chair {
        let &[x, z] = sim_core::HALL_CHAIRS.get(slot)?;
        let yaw = d.yaw(a.room);
        let at = center(r) + Quat::from_rotation_y(yaw as f32) * Vec3::new(x, 0., z);
        return Some((at, -yaw));
    }
    let (w, l) = (r.width as f32, r.depth as f32);
    let (center_at, offset) = if a.stove_rest {
        let rank = poses[..i]
            .iter()
            .filter(|b| b.room == a.room && b.stove_rest)
            .count();
        let &[x, z] = sim_core::Room::stove_seats(r.width, r.depth).get(rank)?;
        let [sx, sz] = sim_core::Room::stove_anchor(r.width, r.depth);
        (
            Vec2::new(sx as f32, sz as f32),
            Vec2::new(x as f32, z as f32),
        )
    } else {
        let (x, z) = STOOLS[home_stool(feed, i)?];
        (
            crate::furniture::home_table(Vec2::new(w, l)),
            Vec2::new(x, z),
        )
    };
    let spot = center_at + offset;
    let yaw = d.yaw(a.room) as f32;
    let at = center(r) + Quat::from_rotation_y(yaw) * Vec3::new(spot.x, 0., spot.y);
    let facing = yaw + (-offset.x).atan2(-offset.y);
    Some((at, std::f64::consts::FRAC_PI_2 - facing as f64))
}

#[test]
fn mug_stays_level_through_a_bent_wrist() {
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Update, cups);
    let body = Quat::from_euler(EulerRot::YXZ, 1.1, 0.22, 0.);
    let figure = app
        .world_mut()
        .spawn((crate::scene::Figure(0), Transform::from_rotation(body)))
        .id();
    let arm = Quat::from_rotation_x(-0.9);
    let elbow = app
        .world_mut()
        .spawn((ChildOf(figure), Transform::from_rotation(arm)))
        .id();
    let grip = app
        .world_mut()
        .spawn((ChildOf(elbow), Transform::IDENTITY))
        .id();
    let cup = app
        .world_mut()
        .spawn((
            ChildOf(grip),
            Tool(0, Kind::Cup),
            Visibility::Inherited,
            Transform::IDENTITY,
        ))
        .id();
    for roll in [-0.8, 0.6] {
        let wrist = Quat::from_rotation_z(roll);
        app.world_mut().get_mut::<Transform>(grip).unwrap().rotation = wrist;
        app.update();
        let local = app.world().get::<Transform>(cup).unwrap();
        let up = body * arm * wrist * local.rotation * Vec3::Y;
        assert!(up.distance(Vec3::Y) < 1e-5);
        assert_eq!(app.world().get::<Children>(cup).unwrap().len(), 4);
    }
}

#[test]
fn a_speaker_gestures_and_a_listener_keeps_the_hands_down() {
    let (mut high, mut low, mut joined, mut still) = (0f32, 0f32, false, 0f32);
    for k in 0..4000 {
        let phase = k as f32 * 0.01;
        let speak = talk_arm(true, true, phase);
        // Past 0.9 rad the elbow straightens for tools: stay under it.
        assert!((-0.9..=-0.3).contains(&speak), "{speak}");
        high = high.min(speak);
        low = low.max(speak);
        let other = talk_arm(true, false, phase);
        assert!((-0.65..=0.).contains(&other), "{other}");
        joined |= other < -0.4;
        for right in [true, false] {
            still = still.max(talk_arm(false, right, phase).abs());
        }
    }
    let (mut out, mut inward) = (0f32, 0f32);
    for k in 0..4000 {
        let phase = k as f32 * 0.01;
        let turn = talk_sweep(true, true, phase);
        out = out.max(turn);
        inward = inward.min(turn);
        // The joining hand mirrors the leading one and never turns further.
        let other = talk_sweep(true, false, phase);
        assert!(other * turn <= 0. && other.abs() <= turn.abs() + 1e-6);
        assert_eq!(talk_sweep(false, true, phase), 0.);
        assert_eq!(talk_sweep(false, false, phase), 0.);
    }
    assert!(out > 0.3 && out < 0.4, "the hand opens outward: {out}");
    assert!(inward < -0.1 && inward > -0.2, "and comes back in: {inward}");
    assert!(low - high > 0.4, "the leading hand marks the words");
    assert!(joined, "the other hand joins in sometimes");
    assert!(still < 0.1, "a listener's hands rest");
}

#[cfg(test)]
mod sitting_tests {
    use super::*;

    #[test]
    fn sitting_down_and_getting_up_take_time_and_never_jump() {
        let mut sit = Sitting::default();
        let dt = 1. / 60.;
        let (mut last_drop, mut last_thigh) = (0f32, 0f32);
        let mut frames = 0;
        // Sit: the hips go down and the knees fold a little each frame.
        while sit.blend < 1. {
            sit.step(Some(-0.4), dt);
            let (drop, thigh) = (sit.lowered(), sit.thigh(SEATED_THIGH));
            assert!((drop - last_drop).abs() < 0.02 && (thigh - last_thigh).abs() < 0.06);
            (last_drop, last_thigh) = (drop, thigh);
            frames += 1;
        }
        assert!((30..60).contains(&frames));
        assert_eq!((sit.lowered(), sit.thigh(SEATED_THIGH)), (-0.4, SEATED_THIGH));
        // Stand: the seat is gone at once, the body is not.
        frames = 0;
        while sit.blend > 0. {
            sit.step(None, dt);
            let (drop, thigh) = (sit.lowered(), sit.thigh(0.));
            assert!((drop - last_drop).abs() < 0.02 && (thigh - last_thigh).abs() < 0.07);
            (last_drop, last_thigh) = (drop, thigh);
            frames += 1;
        }
        assert!((25..45).contains(&frames));
        assert_eq!((sit.lowered(), sit.thigh(0.)), (0., 0.));
    }
}
