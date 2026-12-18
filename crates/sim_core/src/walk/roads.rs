//! Shared approaches to a room graph junction. Geometry is derived, wear persists.
use super::*;

#[derive(Clone, Debug)]
pub struct Street {
    pub a: Waypoint,
    pub b: Waypoint,
    pub town: Id,
    pub road: bool,
    /// Part of a regional trail between places, not a street inside a town.
    pub trail: bool,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Surface {
    pub passes: u64,
    pub today: u32,
    pub tread: u8,
    pub wear: u8,
    pub repairs: u32,
}

fn length(a: Waypoint, b: Waypoint) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

struct Block {
    center: Waypoint,
    radius: [f64; 2],
    rotation: (f64, f64),
}

impl Block {
    fn crosses(&self, a: Waypoint, b: Waypoint) -> bool {
        let (s, c) = self.rotation;
        let local = |p: Waypoint| {
            let x = p[0] - self.center[0];
            let y = p[1] - self.center[1];
            [x * c - y * s, x * s + y * c]
        };
        let (a, b) = (local(a), local(b));
        let (mut start, mut end) = (0_f64, 1_f64);
        for k in 0..2 {
            let d = b[k] - a[k];
            let r = self.radius[k];
            if d.abs() < 1e-8 {
                if a[k].abs() > r {
                    return false;
                }
                continue;
            }
            let (u, v) = ((-r - a[k]) / d, (r - a[k]) / d);
            start = start.max(u.min(v));
            end = end.min(u.max(v));
            if start > end {
                return false;
            }
        }
        true
    }
}

// A visibility graph only needs extra vertices when an obstacle blocks the join.
fn connect(a: Waypoint, b: Waypoint, blocks: &[Block]) -> Option<Vec<Waypoint>> {
    let clear = |x, y| !blocks.iter().any(|o| o.crosses(x, y));
    if clear(a, b) {
        return Some(vec![a, b]);
    }
    let mut nodes = vec![a, b];
    for block in blocks {
        let (s, c) = block.rotation;
        for dx in [-1., 1.] {
            for dy in [-1., 1.] {
                let x = dx * (block.radius[0] + 2.);
                let y = dy * (block.radius[1] + 2.);
                nodes.push([
                    block.center[0] + x * c + y * s,
                    block.center[1] - x * s + y * c,
                    0.,
                ]);
            }
        }
    }
    let mut dist = vec![f64::INFINITY; nodes.len()];
    let mut prev = vec![0; nodes.len()];
    let mut visited = vec![false; nodes.len()];
    dist[0] = 0.;
    loop {
        let i = (0..nodes.len())
            .filter(|&i| !visited[i] && dist[i].is_finite())
            .min_by(|&i, &j| {
                (dist[i] + length(nodes[i], b)).total_cmp(&(dist[j] + length(nodes[j], b)))
            })?;
        if i == 1 {
            break;
        }
        visited[i] = true;
        for (j, &pt) in nodes.iter().enumerate() {
            let cost = dist[i] + length(nodes[i], pt);
            if !visited[j] && cost < dist[j] && clear(nodes[i], pt) {
                prev[j] = i;
                dist[j] = cost;
            }
        }
    }
    let mut path = vec![b];
    let mut i = 1;
    while i != 0 {
        i = prev[i];
        path.push(nodes[i]);
    }
    path.reverse();
    Some(path)
}

struct Join {
    point: Waypoint,
    distance: f64,
    route: Vec<usize>,
}

impl Content {
    pub fn streets(&self) -> &[Street] {
        &self.index.streets
    }
    pub fn approach(&self, from: Id, to: Id) -> &[usize] {
        let child = if self.rooms[from].parent == to {
            from
        } else {
            to
        };
        &self.index.walks[child].segments
    }
    pub(crate) fn build_streets(&self, links: &mut [Link], districts: &[Id]) -> Vec<Street> {
        let mut streets = vec![];
        for (parent, hub) in self.rooms.iter().enumerate() {
            if !hub.outdoor {
                continue;
            }
            let town = districts[parent];
            let root = links[parent].anchor;
            let mut joins = vec![Join {
                point: root,
                distance: 0.,
                route: vec![],
            }];
            let mut children: Vec<_> = (0..links.len())
                .filter(|&i| {
                    let r = &self.rooms[i];
                    i != parent
                        && r.parent == parent
                        && r.z == 0.
                        && districts[i] == town
                        && !matches!(r.portal, Portal::Trail | Portal::Sea)
                })
                .collect();
            // Establish civic streets first, then attach homes in increasing distance.
            children.sort_by_key(|&i| {
                (
                    self.rooms[i].rule() == Entry::Household,
                    length(links[i].anchor, root) as u64,
                )
            });
            for i in children {
                let r = &self.rooms[i];
                let road = r.rule() != Entry::Household;
                let blocks: Vec<_> = self
                    .rooms
                    .iter()
                    .enumerate()
                    .filter(|(j, b)| {
                        districts[*j] == town && *j != parent && b.z == 0. && !b.outdoor
                    })
                    .map(|(j, b)| Block {
                        center: [b.x, b.y, 0.],
                        radius: [b.width / 2. + 2., b.depth / 2. + 2.],
                        rotation: links[j].yaw.sin_cos(),
                    })
                    .collect();
                let link = &mut links[i];
                let mut points = vec![link.anchor];
                if let Some(door) = link.door {
                    points.extend([r.local(link.yaw, r.door_x, r.depth / 2. - 3.), door]);
                }
                let start = if link.door.is_some() {
                    r.local(link.yaw, r.door_x, r.depth / 2. + 5.)
                } else {
                    link.anchor
                };
                let mut options: Vec<_> = joins
                    .iter()
                    .enumerate()
                    .map(|(k, j)| (length(start, j.point) + 0.38 * j.distance, k))
                    .collect();
                options.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut best = f64::INFINITY;
                let mut choice = None;
                for (bound, k) in options {
                    if bound >= best {
                        break;
                    }
                    let j = &joins[k];
                    if let Some(path) = connect(start, j.point, &blocks) {
                        let cost = path.windows(2).map(|w| length(w[0], w[1])).sum::<f64>()
                            + 0.38 * j.distance;
                        if cost < best {
                            best = cost;
                            choice = Some((path, k));
                        }
                    }
                }
                let Some((path, k)) = choice else { continue };
                let mut route = joins[k].route.clone();
                let mut distance = joins[k].distance;
                for pair in path.windows(2).rev() {
                    let [a, b] = [pair[0], pair[1]];
                    let n = (length(a, b) / 32.).ceil() as usize;
                    let mut end = b;
                    for step in 1..=n {
                        let point = if step == n {
                            a
                        } else {
                            std::array::from_fn(|k| b[k] + (a[k] - b[k]) * step as f64 / n as f64)
                        };
                        distance += length(point, end);
                        route.insert(0, streets.len());
                        streets.push(Street {
                            a: point,
                            b: end,
                            town,
                            road,
                            trail: false,
                        });
                        if point != start || link.door.is_none() {
                            joins.push(Join {
                                point,
                                distance,
                                route: route.clone(),
                            });
                        }
                        end = point;
                    }
                }
                if let Some(door) = link.door {
                    route.insert(0, streets.len());
                    streets.push(Street {
                        a: door,
                        b: start,
                        town,
                        road,
                        trail: false,
                    });
                }
                for &id in &route {
                    points.push(streets[id].b);
                }
                link.segments = route;
                link.outward = Leg::new(points.clone());
                points.reverse();
                link.inward = Leg::new(points);
            }
        }
        // Regional trails are streets too: the same ground, worn by the same
        // feet, however far from a door it lies.
        for (id, r) in self.rooms.iter().enumerate() {
            if !matches!(r.portal, Portal::Trail) || r.trail.len() < 2 {
                continue;
            }
            let leg = links[id].outward.points().to_vec();
            let mut route = vec![];
            for w in leg.windows(2) {
                if w[0] == w[1] {
                    continue;
                }
                route.push(streets.len());
                streets.push(Street {
                    a: w[0],
                    b: w[1],
                    town: districts[id],
                    road: false,
                    trail: true,
                });
            }
            links[id].segments = route;
        }
        streets
    }
}

impl Sim {
    pub(crate) fn walk_minutes(&self, from: Id, to: Id) -> Option<u64> {
        let ids = self.s.data.approach(from, to);
        if ids.is_empty() {
            return None;
        }
        let rain = geography::rain_mm(self.s.seed, self.s.clock.now / 1440) as f64;
        let mut equivalent_m = 0.;
        for &id in ids {
            let edge = &self.s.data.streets()[id];
            let state = self.s.surfaces[id];
            let penalty = if edge.road {
                state.wear as f64 / 150.
            } else {
                (100 - state.tread.min(100)) as f64 / 180. + rain / 60.
            };
            equivalent_m += length(edge.a, edge.b) * (1. + penalty);
        }
        Some(1 + (equivalent_m / 70.) as u64)
    }

    pub(crate) fn traffic(&mut self, from: Id, to: Id) {
        for &id in self.s.data.approach(from, to) {
            let state = &mut self.s.surfaces[id];
            state.passes = state.passes.saturating_add(1);
            state.today = state.today.saturating_add(1);
            if !self.s.data.streets()[id].road {
                state.tread = state.tread.saturating_add(3).min(100);
            }
        }
    }

    pub(crate) fn weather_streets(&mut self, day: u64) {
        let rain = geography::rain_mm(self.s.seed, day);
        for (street, s) in self.s.data.streets().iter().zip(&mut self.s.surfaces) {
            if street.road {
                let wear = rain / 4 + s.today.min(500) * (3 + rain) / 180;
                s.wear = s.wear.saturating_add(wear.min(100) as u8).min(100);
            } else {
                s.tread = s.tread.saturating_sub(6 + (rain / 4) as u8);
            }
            s.today = 0;
        }
    }

    // A workshop shift can patch one section instead of extracting more material.
    pub(crate) fn maintain(&mut self, i: Id, work: Id) -> bool {
        let Some((resource, r)) = self.s.data.resources.iter().enumerate().find(|(_, r)| {
            r.work == work && matches!(r.key.as_str(), "basalt" | "reclaimed-steel")
        }) else {
            return false;
        };
        if self.s.resources[resource]
            .stored
            .saturating_sub(r.daily_use)
            < 2
        {
            return false;
        }
        let town = self.s.data.district(work);
        let Some((id, s)) = self
            .s
            .surfaces
            .iter_mut()
            .enumerate()
            .filter(|(j, s)| {
                s.wear >= 55
                    && self.s.data.streets()[*j].town == town
                    && self.s.data.streets()[*j].road
            })
            .max_by_key(|(_, s)| (s.wear, s.passes))
        else {
            return false;
        };
        self.s.resources[resource].stored -= 2;
        s.wear -= 50;
        s.repairs = s.repairs.saturating_add(1);
        let note = format!(
            "Section {} patched with 2 kg {}. Wear now {}%",
            id + 1,
            r.name,
            s.wear
        );
        self.log(
            i,
            "roads",
            "repair",
            None,
            note,
            Payload::Repair {
                section: id,
                resource,
                kg: 2,
            },
            vec![],
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_approaches_reach_every_local_door() {
        let sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        let mut usage = vec![0; d.streets().len()];
        for (i, r) in d.rooms.iter().enumerate() {
            if r.parent == i
                || d.district(i) != d.district(r.parent)
                || r.z != 0.
                || matches!(r.portal, Portal::Sea)
            {
                continue;
            }
            let route = d.approach(i, r.parent);
            if !d.rooms[r.parent].outdoor {
                // Indoor rooms connect by a walking leg, not a street.
                assert!(route.is_empty(), "{}", r.name);
                continue;
            }
            assert!(!route.is_empty(), "{}", r.name);
            let mut point = d.door(i).unwrap_or(d.anchor(i));
            for &j in route {
                usage[j] += 1;
                let edge = &d.streets()[j];
                assert_eq!(point, edge.a);
                assert_eq!(d.district(i), edge.town);
                assert!(length(edge.a, edge.b) > 0.);
                point = edge.b;
            }
            assert_eq!(point, d.anchor(r.parent));
        }
        assert!(usage.iter().any(|&n| n >= 4));
    }

    #[test]
    fn passage_speeds_a_trail_and_abandonment_erases_it() {
        let mut sim = Sim::new(42, VILLAGE);
        let home = sim.s.data.people[0].home;
        let parent = sim.s.data.rooms[home].parent;
        let before = sim.walk_minutes(home, parent).unwrap();
        for _ in 0..40 {
            sim.traffic(home, parent);
        }
        assert!(sim.walk_minutes(home, parent).unwrap() < before);
        for day in 0..20 {
            sim.weather_streets(day);
        }
        assert_eq!(sim.walk_minutes(home, parent), Some(before));
    }

    #[test]
    fn repairs_spend_local_supplies_and_persist() {
        let mut sim = Sim::new(42, VILLAGE);
        let id = sim
            .s
            .data
            .streets()
            .iter()
            .position(|s| s.town == 0 && s.road)
            .unwrap();
        let resource = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.key == "basalt")
            .unwrap();
        let work = sim.s.data.resources[resource].work;
        let worker = sim
            .s
            .data
            .people
            .iter()
            .position(|p| p.job == work)
            .unwrap();
        sim.s.surfaces[id].wear = 80;
        sim.s.resources[resource].stored = 0;
        assert!(!sim.maintain(worker, work));
        sim.s.resources[resource].stored = 20;
        assert!(sim.maintain(worker, work));
        assert_eq!(sim.s.resources[resource].stored, 18);
        assert_eq!(sim.s.surfaces[id].wear, 30);
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(sim.s.surfaces, restored.s.surfaces);
    }
}
