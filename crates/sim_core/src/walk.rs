use super::*;

pub type Waypoint = [f64; 3];

#[derive(Clone, Debug)]
pub(super) struct Link {
    yaw: f64,
    anchor: Waypoint,
    door: Option<Waypoint>,
    outward: Leg,
    inward: Leg,
    seats: Vec<Leg>,
}

/// One directed room edge. Distances are cumulative metres, independent of the clock.
#[derive(Clone, Debug, Default)]
pub struct Leg {
    points: Vec<Waypoint>,
    distances: Vec<f64>,
}

impl Leg {
    fn new(points: Vec<Waypoint>) -> Self {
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
            let lower = self
                .rooms
                .iter()
                .any(|other| other.parent == id && matches!(other.portal, Portal::Stairs));
            let yaw = if stairs || lower {
                0.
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
                .all(|v| v.is_finite())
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
                || (!stairs && r.z != parent.z)
            {
                return Err(format!("invalid portal geometry for {}", r.key));
            }
            let door = enclosed.then(|| r.local(yaw, r.door_x, r.depth / 2.));
            links.push(Link {
                yaw,
                anchor,
                door,
                outward: Leg::default(),
                inward: Leg::default(),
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
            points.push(links[r.parent].anchor);
            links[id].outward = Leg::new(points.clone());
            points.reverse();
            links[id].inward = Leg::new(points);
        }
        // Each table row joins the central aisle. Approach chairs from behind,
        // keeping the horizontal run outside the table and its occupied seats.
        for o in &self.objects {
            let r = &self.rooms[o.room];
            let link = &mut links[o.room];
            for slot in 0..o.slots.min(o.tables.len() * 6) {
                let [x, y] = o.chair(slot).unwrap();
                let aisle = y + if slot % 6 < 3 { -1.1 } else { 1.1 };
                let blocked = o.tables.iter().any(|&[tx, ty]| {
                    let crosses_spine =
                        tx.abs() < 3.1 && ty + 2.1 > aisle.min(0.) && ty - 2.1 < aisle.max(0.);
                    let crosses_row =
                        (ty - aisle).abs() < 2.1 && tx + 3.1 > x.min(0.) && tx - 3.1 < x.max(0.);
                    crosses_spine || crosses_row
                });
                if blocked || aisle.abs() + 0.4 > r.depth / 2. {
                    return Err(format!("blocked aisle in {} at seat {}", r.key, slot));
                }
                link.seats.push(Leg::new(vec![
                    link.anchor,
                    r.local(link.yaw, 0., aisle),
                    r.local(link.yaw, x, aisle),
                    r.local(link.yaw, x, y),
                ]));
            }
        }
        Ok(links)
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
    /// Call only on adjacent rooms from a permitted route.
    pub fn leg(&self, from: Id, to: Id) -> &Leg {
        if self.rooms[from].parent == to {
            &self.index.walks[from].outward
        } else {
            assert_eq!(self.rooms[to].parent, from);
            &self.index.walks[to].inward
        }
    }
    pub fn seat_path(&self, room: Id, slot: Id) -> Option<&Leg> {
        self.index.walks[room].seats.get(slot)
    }
    /// The reservation covers the walk in, meal and walk out. Walk for up to
    /// half a minute at each end without changing the service duration.
    pub fn dining_pose(&self, room: Id, slot: Id, t: f64) -> Option<(Waypoint, f64, bool)> {
        let leg = self.seat_path(room, slot)?;
        let minutes = self.objects[self.index.counters[room]?].minutes as f64;
        let phase = t.min(1. - t) * (2. * minutes).max(4.);
        let (point, mut heading) = leg.sample(phase);
        if t > 0.5 && phase < 1. {
            heading += std::f64::consts::PI;
        }
        Some((point, heading, phase < 1.))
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
        let mut doors = 0;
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
            if let Some(door) = d.door(j) {
                doors += 1;
                let (s, c) = d.yaw(j).sin_cos();
                let (x, y) = (door[0] - r.x, door[1] - r.y);
                assert!((x * c - y * s - r.door_x).abs() < 1e-8);
                assert!((x * s + y * c - r.depth / 2.).abs() < 1e-8);
                let t = out.distances[2] / out.distances.last().unwrap();
                near(out.sample(t).0, door);
                assert_eq!(out.remaining(0.).len(), 4);
                assert!(out.remaining(1.).is_empty());
            }
            if matches!(r.portal, Portal::Stairs) {
                assert_eq!(out.points()[1], [r.x, r.y - 4., 4.]);
                assert_eq!(out.points()[2], [r.x, r.y + 4., 0.]);
                assert!(d.door(j).is_none());
            }
        }
        assert_eq!(doors, 48);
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
