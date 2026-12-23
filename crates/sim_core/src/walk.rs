use super::*;
mod open_ground;
mod roads;
pub use open_ground::{Crossing, CrossingLine, OpenGroundMiss, OpenGroundTally};
pub(crate) use open_ground::{Hop, OpenGround};
pub use roads::RoadPatchView;
pub(crate) use roads::{ROAD_WORN, RoadPatch};
pub use roads::{Street, Surface, TrailSummary};

pub type Waypoint = [f64; 3];

/// The only island the content describes so far. Namespacing starts here.
pub const HOME_ISLAND: u16 = 0;

#[derive(Clone, Debug)]
pub(super) struct Link {
    yaw: f64,
    anchor: Waypoint,
    door: Option<Waypoint>,
    outward: Leg,
    inward: Leg,
    segments: Vec<usize>,
    seats: Vec<Leg>,
}

/// One directed room edge. Distances are cumulative metres, independent of the clock.
#[derive(Clone, Debug, Default)]
pub struct Leg {
    points: Vec<Waypoint>,
    distances: Vec<f64>,
}

impl Leg {
    /// A leg along any polyline; distances are measured in 3D metres.
    pub fn new(points: Vec<Waypoint>) -> Self {
        let mut distances = vec![0.];
        for pair in points.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let length = (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
            distances.push(distances.last().unwrap() + length);
        }
        Self { points, distances }
    }
    fn distance(&self, t: f64) -> f64 {
        self.distances.last().unwrap() * t.clamp(0., 1.)
    }
    pub fn remaining(&self, t: f64) -> &[Waypoint] {
        let distance = self.distance(t);
        &self.points[self.distances.partition_point(|&d| d <= distance)..]
    }
    /// Total length in metres.
    pub fn length(&self) -> f64 {
        *self.distances.last().unwrap()
    }
    /// Metres climbed along the leg, counting only the way up.
    pub fn ascent(&self) -> f64 {
        self.points
            .windows(2)
            .map(|w| (w[1][2] - w[0][2]).max(0.))
            .sum()
    }
    pub fn points(&self) -> &[Waypoint] {
        &self.points
    }
    pub fn sample(&self, t: f64) -> (Waypoint, f64) {
        let distance = self.distance(t);
        let i = self.distances.partition_point(|&d| d < distance).max(1);
        let (a, b) = (self.points[i - 1], self.points[i]);
        let span = self.distances[i] - self.distances[i - 1];
        let u = if span > 0. {
            (distance - self.distances[i - 1]) / span
        } else {
            0.
        };
        (
            std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u),
            (b[1] - a[1]).atan2(b[0] - a[0]),
        )
    }
}

impl Room {
    fn local(&self, yaw: f64, x: f64, y: f64) -> Waypoint {
        let (s, c) = yaw.sin_cos();
        [self.x + x * c + y * s, self.y - x * s + y * c, self.z]
    }
}

impl Content {
    pub(super) fn build_walks(&self) -> Result<Vec<Link>, String> {
        let mut links = Vec::with_capacity(self.rooms.len());
        for (id, r) in self.rooms.iter().enumerate() {
            let parent = &self.rooms[r.parent];
            let stairs = matches!(r.portal, Portal::Stairs);
            let trail = matches!(r.portal, Portal::Trail | Portal::Sea);
            let lower = self
                .rooms
                .iter()
                .any(|other| other.parent == id && matches!(other.portal, Portal::Stairs));
            // A door looks toward its authored `face` point (a home in a row
            // faces its street), else toward the room it opens onto.
            let yaw = if stairs || lower {
                0.
            } else if let Some([x, y]) = r.face {
                (x - r.x).atan2(y - r.y)
            } else {
                (parent.x - r.x).atan2(parent.y - r.y)
            };
            let anchor = if stairs {
                r.local(yaw, 0., -5.)
            } else if lower {
                r.local(yaw, 3., 0.)
            } else {
                [r.x, r.y, r.z]
            };
            let enclosed = matches!(r.portal, Portal::Door) && !r.outdoor;
            let half_gap = if self
                .people
                .iter()
                .any(|p| p.machine.is_some() && p.home == id)
            {
                6.
            } else {
                1.5
            };
            if ![r.x, r.y, r.z, r.width, r.depth, r.door_x]
                .iter()
                .chain(r.face.iter().flatten())
                .all(|v| v.is_finite())
                || r.face.is_some_and(|[x, y]| x == r.x && y == r.y)
                || r.width <= 0.
                || r.depth <= 0.
                || (!enclosed && r.door_x != 0.)
                || (enclosed && (r.door_x.abs() + half_gap >= r.width / 2. || r.depth <= 6.))
                || (stairs
                    && (r.x != parent.x
                        || r.y != parent.y
                        || r.z - parent.z != 4.
                        || r.depth <= 10.
                        || parent.depth <= 10.))
                || (!stairs && !trail && r.z != parent.z)
            {
                return Err(format!("invalid portal geometry for {}", r.key));
            }
            if !r.street.is_empty()
                && (id == r.parent
                    || !parent.outdoor
                    || r.z != 0.
                    || parent.z != 0.
                    || matches!(
                        r.portal,
                        Portal::Trail | Portal::Sea | Portal::Ferry | Portal::Stairs
                    )
                    || !r.street.iter().flatten().all(|v| v.is_finite()))
            {
                return Err(format!("invalid street geometry for {}", r.key));
            }
            let door = enclosed.then(|| r.local(yaw, r.door_x, r.depth / 2.));
            links.push(Link {
                yaw,
                anchor,
                door,
                outward: Leg::default(),
                inward: Leg::default(),
                segments: vec![],
                seats: vec![],
            });
        }
        for (id, r) in self.rooms.iter().enumerate() {
            let link = &links[id];
            let mut points = vec![link.anchor];
            if let Some(door) = link.door {
                points.extend([
                    r.local(link.yaw, r.door_x, r.depth / 2. - 3.),
                    door,
                    r.local(link.yaw, r.door_x, r.depth / 2. + 1.),
                ]);
            } else if matches!(r.portal, Portal::Stairs) {
                let lower = &self.rooms[r.parent];
                points.extend([
                    r.local(0., 0., -4.),
                    lower.local(0., 0., 4.),
                    lower.local(0., 0., 5.),
                    lower.local(0., 3., 5.),
                ]);
            }
            if matches!(r.portal, Portal::Trail | Portal::Sea) && r.trail.len() >= 2 {
                // Regional ground, walked from the parent out to this room.
                points = r.trail.iter().rev().copied().collect();
                points[0] = link.anchor;
            }
            if inn::is_guest_room(r)
                && let Some(door) = links[r.parent].door
            {
                points.push(door);
            }
            points.push(links[r.parent].anchor);
            links[id].outward = Leg::new(points.clone());
            points.reverse();
            links[id].inward = Leg::new(points);
        }
        // Each table row joins the central aisle. Approach chairs from behind,
        // keeping the horizontal run outside the table and its occupied seats.
        // Every blocked seat is reported at once, naming the service and table
        // to move, so one content fix clears them all.
        let mut blocked_seats = Vec::new();
        for o in &self.objects {
            let r = &self.rooms[o.room];
            let link = &mut links[o.room];
            for slot in 0..o.slots.min(o.tables.len() * 6) {
                let table = o.tables[slot / 6];
                let ([x, y], back) = Object::chair_at(table, slot);
                let aisle = y + back * 1.1;
                let blocker = o.tables.iter().find(|&&[tx, ty]| {
                    let crosses_spine =
                        tx.abs() < 3.1 && ty + 2.1 > aisle.min(0.) && ty - 2.1 < aisle.max(0.);
                    let crosses_row =
                        (ty - aisle).abs() < 2.1 && tx + 3.1 > x.min(0.) && tx - 3.1 < x.max(0.);
                    crosses_spine || crosses_row
                });
                let reason = if let Some(&[tx, ty]) = blocker {
                    Some(format!(
                        "table [{tx}, {ty}] stands across the walk to the chair; keep tables \
                         at least 3.1 m off the room's centre line (x) and their rows 2.1 m apart"
                    ))
                } else if aisle.abs() + 0.4 > r.depth / 2. {
                    Some(format!(
                        "the aisle behind the chair at y = {aisle:.2} runs past the wall of a \
                         room {} m deep; move table [{}, {}] toward the centre",
                        r.depth, table[0], table[1]
                    ))
                } else {
                    None
                };
                if let Some(reason) = reason {
                    blocked_seats.push(format!(
                        "blocked aisle in {} at seat {} of service {}: {}",
                        r.key, slot, o.key, reason
                    ));
                    continue;
                }
                link.seats.push(Leg::new(vec![
                    link.anchor,
                    r.local(link.yaw, 0., aisle),
                    r.local(link.yaw, x, aisle),
                    r.local(link.yaw, x, y),
                ]));
            }
        }
        if !blocked_seats.is_empty() {
            return Err(blocked_seats.join("\n"));
        }
        Ok(links)
    }
    /// Why an authored bed cannot be used, or `None` when it fits its room.
    pub(super) fn bed_problem(r: &Room, slot: usize) -> Option<String> {
        let [x, y] = r.beds[slot];
        // The bed's foot must stay behind the door approach line.
        let approach = if r.z > 0. { -5. } else { 0. };
        let reason = if r.rule() != Entry::Household && !inn::is_guest_room(r) {
            "room is neither a household nor a guest room".to_string()
        } else if !x.is_finite() || !y.is_finite() {
            "position is not finite".to_string()
        } else if x.abs() + 1. > r.width / 2. {
            format!("x {x} crosses a side wall of width {}", r.width)
        } else if y.abs() + 1.75 > r.depth / 2. {
            format!("y {y} crosses the back or front wall of depth {}", r.depth)
        } else if y + 1.75 > approach {
            format!("y {y} reaches the door approach; foot must stay at or behind {approach}")
        } else if let Some(other) = r.beds[..slot]
            .iter()
            .position(|[other, _]| (x - other).abs() < 2.)
        {
            format!("overlaps bed {other}")
        } else {
            return None;
        };
        Some(format!("invalid bed {} in {}: {}", slot, r.key, reason))
    }
    pub(super) fn build_beds(&self, links: &[Link]) -> Result<Vec<Option<(Id, Id, Leg)>>, String> {
        for r in &self.rooms {
            if let Some(problem) = (0..r.beds.len()).find_map(|slot| Self::bed_problem(r, slot)) {
                return Err(problem);
            }
        }
        let mut next = vec![0; self.rooms.len()];
        let mut beds = vec![None; self.people.len()];
        // A visitor sleeps in the inn bed their stay holds, not a home bed.
        for p in self
            .active_residents()
            .filter(|p| p.machine.is_none() && !p.is_tourist())
        {
            let mut rooms = self.home_bed_rooms(p.home).peekable();
            if rooms.peek().is_none() {
                continue;
            }
            // Stable roster order keeps each resident in the same bed on reload.
            let Some(room) = rooms.find(|&room| next[room] < self.rooms[room].beds.len()) else {
                if p.id >= ISLAND && self.people.len() > ISLAND {
                    continue;
                }
                return Err(format!(
                    "missing bed for {} in {}",
                    p.name, self.rooms[p.home].key
                ));
            };
            let slot = next[room];
            next[room] += 1;
            let r = &self.rooms[room];
            let [x, y] = r.beds[slot];
            let link = &links[room];
            let mut points = vec![link.anchor];
            if x != 0. {
                points.push(r.local(link.yaw, x, if r.z > 0. { -5. } else { 0. }));
            }
            points.push(r.local(link.yaw, x, y + 1.3));
            beds[p.id] = Some((room, slot, Leg::new(points)));
        }
        Ok(beds)
    }
    pub fn bed(&self, person: Id) -> Option<Id> {
        self.bed_location(person).map(|(_, slot)| slot)
    }

    /// A resident's assigned room and the bed's slot within it.
    pub fn bed_location(&self, person: Id) -> Option<(Id, Id)> {
        self.index
            .beds
            .get(person)?
            .as_ref()
            .map(|&(room, slot, _)| (room, slot))
    }

    pub fn bed_pose(
        &self,
        person: Id,
        act: Act,
        t: f64,
        minutes: f64,
    ) -> Option<(Waypoint, f64, bool)> {
        if !matches!(act, Act::Sleep | Act::Wake) {
            return None;
        }
        let (_, _, leg) = self.index.beds.get(person)?.as_ref()?;
        Some(Self::sample_bed(leg, act, t, minutes))
    }

    /// A bedroll along the front wall, clear of permanent beds and the door.
    pub fn storm_bedroll(&self, room: Id, slot: Id) -> Option<Waypoint> {
        let r = self.rooms.get(room)?;
        if r.outdoor || r.depth < 5. || slot >= r.capacity {
            return None;
        }
        let x = (0..)
            .map(|n| -r.width / 2. + 1.35 + f64::from(n) * 1.8)
            .take_while(|x| *x <= r.width / 2. - 1.35)
            .filter(|x| (*x - r.door_x).abs() >= 2.)
            .nth(slot)?;
        Some(r.local(self.yaw(room), x, r.depth / 2. - 1.5))
    }

    pub fn storm_bed_pose(
        &self,
        lodging: StormLodging,
        t: f64,
        minutes: f64,
    ) -> Option<(Waypoint, f64, bool)> {
        let room = lodging.room;
        let center = self.storm_bedroll(room, lodging.slot)?;
        let r = &self.rooms[room];
        let yaw = self.yaw(room);
        let (s, c) = yaw.sin_cos();
        let aisle = [center[0] - 2.4 * s, center[1] - 2.4 * c, r.z];
        let foot = [center[0] - 0.85 * s, center[1] - 0.85 * c, r.z];
        let leg = Leg::new(vec![self.anchor(room), aisle, foot]);
        Some(Self::sample_bed(&leg, Act::Sleep, t, minutes))
    }

    fn sample_bed(leg: &Leg, act: Act, t: f64, minutes: f64) -> (Waypoint, f64, bool) {
        let leaving = t > 0.5 || act == Act::Wake;
        let phase = if leaving { 1. - t } else { t } * (minutes * 4.).max(4.);
        let (point, heading) = leg.sample(phase);
        (
            point,
            heading
                + if leaving && phase < 1. {
                    std::f64::consts::PI
                } else {
                    0.
                },
            phase < 1.,
        )
    }
    pub fn guest_bed_pose(&self, room: Id, slot: Id) -> Option<Waypoint> {
        let r = self.rooms.get(room)?;
        let &[x, y] = r.beds.get(slot)?;
        Some(r.local(self.yaw(room), x, y + 1.3))
    }
    pub fn anchor(&self, id: Id) -> Waypoint {
        self.index.walks[id].anchor
    }
    pub fn yaw(&self, id: Id) -> f64 {
        self.index.walks[id].yaw
    }
    pub fn door(&self, id: Id) -> Option<Waypoint> {
        self.index.walks[id].door
    }
    /// Call only on adjacent rooms from a permitted route, or on the two
    /// ends of an open-ground line (see `travel_leg` when both apply).
    pub fn leg(&self, from: Id, to: Id) -> &Leg {
        if let Some(leg) = self.ferry_bypass_leg(from, to) {
            leg
        } else if self.rooms[from].parent == to {
            &self.index.walks[from].outward
        } else if self.rooms[to].parent == from {
            &self.index.walks[to].inward
        } else {
            let c = self
                .crossing_between(from, to)
                .expect("rooms are neither adjacent nor joined by open ground");
            self.crossing_leg(c, from)
        }
    }
    pub fn seat_path(&self, room: Id, slot: Id) -> Option<&Leg> {
        self.index.walks[room].seats.get(slot)
    }
    /// The reservation covers the walk in, meal and walk out. Walk for up to
    /// half a minute at each end without changing the service duration.
    pub fn dining_pose(&self, room: Id, slot: Id, t: f64) -> Option<(Waypoint, f64, bool)> {
        let leg = self.seat_path(room, slot)?;
        let phase = self.dining_phase(room, t)?;
        let (point, mut heading) = leg.sample(phase);
        if t > 0.5 && phase < 1. {
            heading += std::f64::consts::PI;
        }
        Some((point, heading, phase < 1.))
    }

    /// Reaches one at the chair, then increases during the meal.
    pub fn dining_phase(&self, room: Id, t: f64) -> Option<f64> {
        let minutes = self.objects[self.index.counters[room]?].minutes as f64;
        Some(t.min(1. - t) * (2. * minutes).max(4.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: Waypoint, b: Waypoint) {
        for k in 0..3 {
            assert!((a[k] - b[k]).abs() < 1e-8, "{a:?} differs from {b:?}")
        }
    }

    #[test]
    fn reversible_portals() {
        let d = Sim::new(42, VILLAGE).s.data;
        for (j, r) in d.rooms.iter().enumerate() {
            if j == r.parent {
                continue;
            }
            let out = d.leg(j, r.parent);
            let back = d.leg(r.parent, j);
            near(out.sample(0.).0, d.anchor(j));
            near(out.sample(1.).0, d.anchor(r.parent));
            for step in 0..=100 {
                let t = step as f64 / 100.;
                near(out.sample(t).0, back.sample(1. - t).0);
            }
            let expects_door = matches!(r.portal, Portal::Door) && !r.outdoor;
            assert_eq!(d.door(j).is_some(), expects_door, "{}", r.name);
            if let Some(door) = d.door(j) {
                let (s, c) = d.yaw(j).sin_cos();
                let (x, y) = (door[0] - r.x, door[1] - r.y);
                assert!((x * c - y * s - r.door_x).abs() < 1e-8);
                assert!((x * s + y * c - r.depth / 2.).abs() < 1e-8);
                let t = out.distances[2] / out.distances.last().unwrap();
                near(out.sample(t).0, door);
                assert!(out.remaining(0.).len() >= 4);
                assert!(out.remaining(1.).is_empty());
            }
            if matches!(r.portal, Portal::Stairs) {
                assert_eq!(out.points()[1], [r.x, r.y - 4., 4.]);
                assert_eq!(out.points()[2], [r.x, r.y + 4., 0.]);
                assert!(d.door(j).is_none());
            }
        }
    }

    #[test]
    fn meal_paths_join_room_and_face_the_table() {
        let d = Sim::new(42, VILLAGE).s.data;
        for o in &d.objects {
            for slot in 0..o.slots {
                let pose = |t| d.dining_pose(o.room, slot, t).unwrap();
                near(pose(0.).0, d.anchor(o.room));
                near(pose(1.).0, d.anchor(o.room));
                near(pose(0.005).0, pose(0.995).0);
                assert!(pose(0.005).2 && pose(0.995).2);
                let (point, heading, walking) = pose(0.5);
                assert!(!walking);
                let [x, y] = o.chair(slot).unwrap();
                let r = &d.rooms[o.room];
                near(point, r.local(d.yaw(o.room), x, y));
                near(
                    [
                        point[0] + 1.35 * heading.cos(),
                        point[1] + 1.35 * heading.sin(),
                        point[2],
                    ],
                    r.local(d.yaw(o.room), x, o.tables[slot / 6][1]),
                );
            }
        }
    }

    #[test]
    fn home_beds_are_unique_and_survive_restore() {
        let sim = Sim::new(42, VILLAGE);
        let (state, agents) = sim.snapshot();
        let copy = Sim::restore(state, agents).unwrap();
        let d = &sim.s.data;
        let mut claimed = BTreeSet::new();
        for p in &d.people {
            let i = p.id;
            if p.machine.is_some() {
                assert!(d.bed(i).is_none());
                continue;
            }
            let (room, slot) = d.bed_location(i).unwrap();
            assert_eq!(d.household_room(room), p.home);
            assert!(claimed.insert((room, slot)));
            assert_eq!(copy.s.data.bed_location(i), Some((room, slot)));
            let bedroom = &d.rooms[room];
            let [x, y] = bedroom.beds[slot];
            let foot = bedroom.local(d.yaw(room), x, y + 1.3);
            near(sim.position(i).xyz, foot);
            near(copy.position(i).xyz, foot);
            near(d.bed_pose(i, Act::Sleep, 0.5, 465.).unwrap().0, foot);
            for t in [0., 1.] {
                let (xyz, _, walking) = d.bed_pose(i, Act::Sleep, t, 465.).unwrap();
                assert!(walking);
                near(xyz, d.anchor(room));
            }
        }
        assert_eq!(claimed.len(), VILLAGE - 4);
    }
    #[test]
    fn reject_missing_or_overlapping_beds() {
        let mut d = Sim::new(42, VILLAGE).s.data;
        let home = d.people[0].home;
        let last = d.rooms[home].beds.pop().unwrap();
        assert!(d.resolve().unwrap_err().contains("missing bed"));
        let first = d.rooms[home].beds[0];
        d.rooms[home].beds.push(first);
        let err = d.resolve().unwrap_err();
        assert!(
            err.contains("invalid bed") && err.contains("overlaps bed 0"),
            "{err}"
        );
        d.rooms[home].beds.pop();
        d.rooms[home].beds.push(last);
        // A bed whose foot reaches the door approach names that rule.
        d.rooms[home].beds[0][1] = 0.;
        let err = d.resolve().unwrap_err();
        assert!(
            err.contains("invalid bed 0") && err.contains("door approach"),
            "{err}"
        );
    }
    /// Every authored bed fits its room. Reads the raw content so one bad bed
    /// cannot hide the next, and lists them all instead of failing at boot.
    #[test]
    fn authored_beds_fit_their_rooms() {
        let raw: Content = toml::from_str(layout::village_toml()).unwrap();
        let mut beds = 0;
        let mut problems = Vec::new();
        for r in &raw.rooms {
            beds += r.beds.len();
            problems.extend((0..r.beds.len()).filter_map(|slot| Content::bed_problem(r, slot)));
        }
        assert!(beds > 0, "no authored beds were read");
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
    #[test]
    fn reject_invalid_walks() {
        let mut d = Sim::new(42, VILLAGE).s.data;
        d.rooms[1].door_x = d.rooms[1].width;
        assert!(d.resolve().is_err());
        d.rooms[1].door_x = 0.;
        d.rooms[12].x += 1.;
        assert!(d.resolve().is_err());
        d.rooms[12].x -= 1.;
        d.objects[0].tables[0] = [0., -4.];
        assert!(d.resolve().is_err());
    }
}

#[derive(Debug)]
pub struct Position<'a> {
    pub settlement: &'a str,
    pub surface: Id,
    pub xyz: [f64; 3],
    pub heading: f64,
    /// The same point in the shared frame that every island's coordinates use.
    pub world: WorldPos,
}
impl Sim {
    pub fn position(&self, i: Id) -> Position<'_> {
        let a = self.get(i);
        let data = &self.s.data;

        let t = (self.s.clock.now - a.start) as f64 / (a.end - a.start) as f64;
        let (xyz, heading) = if let Some((slot, ride)) = self.shared_ride(i) {
            let pose = ride.rider_pose(data, slot, a.target, t, (a.end - a.start) as f64);
            (pose.person, pose.facing)
        } else if let Some(point) = self.roadside_position(i) {
            (point, 0.)
        } else if let Some((xyz, h, _)) = self
            .road_patch_view(i)
            .and_then(|patch| patch.pose(data, a.room, t))
        {
            (xyz, h)
        } else if let Some((xyz, h, _)) = a
            .storm_lodging
            .filter(|bed| a.act == Act::Sleep && a.room == bed.room)
            .and_then(|bed| data.storm_bed_pose(bed, t, (a.end - a.start) as f64))
            .or_else(|| {
                let (room, _) = data.bed_location(i)?;
                (room == a.room)
                    .then(|| data.bed_pose(i, a.act, t, (a.end - a.start) as f64))
                    .flatten()
            })
        {
            (xyz, h)
        } else if a.act == Travel {
            data.travel_leg(a.room, a.target, a.crossing).sample(t)
        } else if let Some(seat) = a.seat {
            data.dining_pose(a.room, seat, t)
                .map(|(xyz, h, _)| (xyz, h))
                .unwrap_or((data.anchor(a.room), 0.))
        } else {
            (data.anchor(a.room), 0.)
        };
        Position {
            settlement: &data.settlements[data.district(a.room)].name,
            surface: a.room,
            xyz,
            heading,
            world: WorldPos::on(HOME_ISLAND, xyz),
        }
    }
}

/// A point anywhere in the world: which island, then metres in that island's
/// frame (x east, y north, z up). Rooms, legs and roads already share one frame
/// per island, so this is the type a resident's position is reported in whether
/// they are in a room, on a street, on a regional road or, later, between islands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldPos {
    pub island: u16,
    pub xyz: [f64; 3],
}

impl WorldPos {
    pub fn on(island: u16, xyz: [f64; 3]) -> Self {
        Self { island, xyz }
    }
    /// Straight-line metres, or `None` across islands until the archipelago
    /// frame (each island's anchor in latitude and longitude) exists.
    pub fn distance(&self, other: &Self) -> Option<f64> {
        (self.island == other.island).then(|| {
            let [a, b] = [self.xyz, other.xyz];
            (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
        })
    }
}
