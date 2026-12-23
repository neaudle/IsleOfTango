//! Far places as rooms. A landmark away from every town becomes an outdoor room
//! of the nearest town by road, joined to that town's centre by the regional
//! trail itself, so a resident can stand there or be anywhere along the way.
//! The shape of the ground comes from the seed, so rooms are added when a
//! scenario is built and are saved with it like any authored room.
use super::*;
use geography::ground::Ground;
use geography::network::RoadNetwork;

pub(super) fn slug(name: &str) -> String {
    name.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

impl Content {
    /// Key of the room a landmark becomes.
    pub fn outpost_key(name: &str) -> String {
        if name == "Hot Springs" {
            return crate::thermal::SPRINGS_ROOM.into();
        }
        format!("outpost-{}", slug(name))
    }

    /// Key of the room on open water over a submerged landmark.
    pub fn sea_key(name: &str) -> String {
        format!("sea-{}", slug(name))
    }

    /// Open water over a submerged landmark becomes a room of the nearest
    /// harbor with a clear run to it. A boat is how anyone gets there:
    /// the room is joined to its harbor by the water line
    /// itself, and holds only as many people as the town's boats carry.
    pub(super) fn add_sea_rooms(&mut self, ground: &Ground) {
        let mut rooms = vec![];
        for (j, site) in self.landmark_sites().iter().enumerate() {
            let m = &self.landmarks[j];
            // Settlement proximity can annex a landmark on land, but offshore
            // work still needs a sea room and a boat route from the harbor.
            if m.z >= 0. {
                continue;
            }
            let best = self
                .settlements
                .iter()
                .enumerate()
                .filter_map(|(k, t)| {
                    let harbor = self
                        .rooms
                        .iter()
                        .position(|r| Some(&r.key) == t.harbor.as_ref())?;
                    let at = &self.rooms[harbor];
                    let start = [at.x, at.y, at.z];
                    let end = [m.x, m.y, 0.];
                    // Leave the inlet southbound before turning toward the fishing
                    // ground. A straight line from the landside room can cut across
                    // the harbor apron and the shoulder of the inlet.
                    let crosswind = at.key == geography::ground::CROSSWIND_LANDING;
                    let clearance = if crosswind {
                        geography::ground::SEA_LEVEL - 1.
                    } else {
                        0.
                    };
                    let clear = |from: Waypoint, to: Waypoint| {
                        let steps =
                            ((to[0] - from[0]).hypot(to[1] - from[1]) / 50.).ceil() as usize;
                        (0..=steps.max(1)).all(|step| {
                            let u = step as f64 / steps.max(1) as f64;
                            ground.height(
                                from[0] + (to[0] - from[0]) * u,
                                from[1] + (to[1] - from[1]) * u,
                            ) < clearance
                        })
                    };
                    let island = at.key == "kitt-landing";
                    let shore = if crosswind {
                        ground.crosswind_shore(at.x, at.y)?
                    } else {
                        at.y
                    };
                    let channel = (1..=10)
                        .map(|n| {
                            let distance = f64::from(n) * 50.;
                            if island {
                                [at.x - 180. - distance, at.y - 4.85, 0.]
                            } else if crosswind {
                                [
                                    at.x + geography::ground::CROSSWIND_CHANNEL_X,
                                    shore + 100. + distance,
                                    0.,
                                ]
                            } else {
                                [at.x, at.y + distance, 0.]
                            }
                        })
                        .find(|&point| clear(point, end))?;
                    let len = (channel[0] - at.x).hypot(channel[1] - at.y)
                        + (m.x - channel[0]).hypot(m.y - channel[1]);
                    Some((len, k, harbor, vec![start, channel, end]))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, k, parent, trail)) = best else {
                continue;
            };
            let at = &self.rooms[parent];
            rooms.push(Room {
                beds: vec![],
                ferry: None,
                entry: None,
                door_x: 0.,
                face: None,
                key: Self::sea_key(&site.name),
                town: self.settlements[k].key.clone(),
                outdoor: true,
                width: 80.,
                depth: 80.,
                building: "outside".into(),
                private: false,
                portal: Portal::Sea,
                name: format!("{} offshore", site.name),
                x: m.x,
                y: m.y,
                z: 0.,
                parent,
                capacity: 64,
                temperature: at.temperature - 2,
                restricted: None,
                domain: None,
                street: vec![],
                street_road: false,
                trail,
            });
        }
        self.rooms.extend(rooms);
    }

    pub(super) fn add_outposts(&mut self, network: &RoadNetwork, ground: &Ground) {
        let mut rooms = vec![];
        for (j, site) in self.landmark_sites().iter().enumerate() {
            if site.part_of.is_some() || self.rooms.iter().any(|r| r.name == site.name) {
                continue;
            }
            let road = self.road_name(site);
            let best = (0..self.settlements.len())
                .filter_map(|k| {
                    let (m, _, path) = network.path(&self.town_sites()[k].name, &road)?;
                    Some((m, k, path))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, k, road_points)) = best else {
                continue;
            };
            let parent = self.center(k);
            let at = &self.rooms[parent];
            let end = *road_points.last().unwrap();
            let m = &self.landmarks[j];
            let (x, y, z) = (end[0], end[1], end[2]);
            let mut trail = vec![[at.x, at.y, at.z]];
            trail.extend(road_points);
            if m.name == geography::landmark_forms::OLD_AIRSTRIP {
                use geography::landmark_forms::{AIR_FREIGHT_PICKUP, AIRSTRIP_GATE};
                for [ax, ay] in [AIRSTRIP_GATE, AIR_FREIGHT_PICKUP] {
                    trail.push([ax, ay, end[2]]);
                }
            } else if (m.x, m.y) != (x, y) && m.z >= 0. {
                // An authored form is entered through its own approach.
                for [ax, ay] in geography::landmark_forms::approach(&m.name, [x, y]) {
                    trail.push([ax, ay, end[2]]);
                }
                trail.push([m.x, m.y, end[2]]);
            }
            // The trail lies on the one ground: levelled near doors, natural
            // beyond, and at deck height where a bridge crosses water.
            for p in trail.iter_mut().skip(1) {
                let h = ground.height(p[0], p[1]);
                p[2] = if h >= 0. { h } else { p[2].max(0.) };
            }
            let [x, y, z] = trail.last().copied().unwrap_or([x, y, z]);
            rooms.push(Room {
                beds: vec![],
                ferry: None,
                entry: None,
                door_x: 0.,
                face: None,
                key: Self::outpost_key(&site.name),
                town: self.settlements[k].key.clone(),
                outdoor: true,
                width: 60.,
                depth: 60.,
                building: "outside".into(),
                private: false,
                portal: Portal::Trail,
                name: site.name.clone(),
                x,
                y,
                z,
                parent,
                capacity: 64,
                temperature: at.temperature - (z / 150.) as i32,
                restricted: None,
                domain: None,
                street: vec![],
                street_road: false,
                trail,
            });
        }
        self.rooms.extend(rooms);
        self.lay_station_trails(network, ground);
    }

    /// A station is a small settlement reached on foot: its centre is an
    /// authored `trail` room with no path of its own. The road from the
    /// parent's town to the station's site becomes its trail, ending exactly
    /// at the centre, so the people there walk the same ground as anyone else.
    fn lay_station_trails(&mut self, network: &RoadNetwork, ground: &Ground) {
        for id in 0..self.rooms.len() {
            let room = &self.rooms[id];
            if !matches!(room.portal, Portal::Trail) || !room.trail.is_empty() {
                continue;
            }
            let from = self.rooms[room.parent].town.clone();
            let (Some(a), Some(b)) = (
                self.settlements.iter().position(|t| t.key == from),
                self.settlements.iter().position(|t| t.key == room.town),
            ) else {
                continue;
            };
            let parent = &self.rooms[room.parent];
            let mut trail = vec![[parent.x, parent.y, parent.z]];
            if let Some((_, _, road)) =
                network.path(&self.town_sites()[a].name, &self.town_sites()[b].name)
            {
                trail.extend(road);
            }
            trail.push([room.x, room.y, 0.]);
            for p in trail.iter_mut().skip(1) {
                let h = ground.height(p[0], p[1]);
                p[2] = if h >= 0. { h } else { p[2].max(0.) };
            }
            // The station itself stands on its levelled foundation.
            if let Some(end) = trail.last_mut() {
                end[2] = room.z;
            }
            self.rooms[id].trail = trail;
        }
    }
}

#[cfg(test)]
mod sea_tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Who is out on the water over a month, doing what, and what it cost.
    fn month(seed: u64, days: u64, boats: bool) -> (BTreeMap<String, u32>, u64, u64, u64) {
        let mut sim = Sim::new(seed, VILLAGE);
        if !boats {
            // The same island with nobody putting out: fishing from the shore.
            for r in &mut sim.s.data.resources {
                if r.field
                    .is_some_and(|f| matches!(sim.s.data.rooms[f].portal, Portal::Sea))
                {
                    r.field = None;
                }
            }
            let shores: Vec<Id> = sim.s.data.index.towns.iter().map(|t| t.shore).collect();
            for h in &mut sim.s.data.hobby_list {
                if h.venue == "offshore" {
                    h.venue_room = shores.clone();
                }
            }
        }
        let sea: Vec<Id> = (0..sim.s.data.rooms.len())
            .filter(|&r| matches!(sim.s.data.rooms[r].portal, Portal::Sea))
            .collect();
        let data = &sim.s.data;
        for site in ["South Shoals", "Ribbon Beds", "Kittiwake Outer Water"] {
            let key = Content::sea_key(site);
            assert!(
                sea.iter().any(|&r| data.rooms[r].key == key),
                "{site} has no offshore room"
            );
        }
        for &r in &sea {
            let room = &data.rooms[r];
            let town = &data.settlements[data.district(r)];
            assert_eq!(
                town.harbor.as_deref(),
                Some(data.rooms[room.parent].key.as_str()),
                "{} must connect to its district's harbor",
                room.name
            );
        }
        let sea = if boats { sea } else { vec![] };
        let mut samples: BTreeMap<String, u32> = BTreeMap::new();
        let mut went = std::collections::BTreeSet::new();
        let mut rough = 0;
        let mut afloat = 0;
        for step in 1..=days * 144 {
            let prior = sim.state().stats.events;
            sim.advance(step * 10);
            rough += sim
                .state()
                .events
                .iter()
                .filter(|e| e.id > prior && e.detail == "too rough to put out")
                .count() as u64;
            for i in 0..VILLAGE {
                let a = sim.get(i);
                if sea.contains(&a.room) {
                    assert!(
                        a.boat.is_some(),
                        "resident {i} is offshore without a vessel"
                    );
                    *samples.entry(format!("{:?}", a.act)).or_default() += 1;
                    went.insert(i);
                    afloat += 1;
                    assert!(a.hunger < 520, "{} went hungry afloat", i);
                }
            }
        }
        let hungry: u64 = (0..VILLAGE).map(|i| sim.get(i).hungry).sum();
        sim.check();
        eprintln!(
            "seed {seed} {days} days: {samples:?}; {} residents went out, {afloat} samples afloat, hungry checks {hungry}, rough turn-backs in ring {rough}",
            went.len()
        );
        (samples, went.len() as u64, hungry, rough)
    }

    #[test]
    fn residents_put_out_to_sea_to_work_and_for_pleasure() {
        let (samples, went, _, _) = month(42, 30, true);
        assert!(went > 0, "nobody went to sea in a month");
        assert!(samples.contains_key("Work"), "{samples:?}");
        assert!(samples.contains_key("Personal"), "{samples:?}");
    }

    #[test]
    #[ignore = "a measurement: cargo test --release -p sim_core sea_season -- --ignored --nocapture"]
    fn sea_season() {
        for seed in [42, 7] {
            month(seed, 90, true);
            month(seed, 90, false);
        }
    }
}
