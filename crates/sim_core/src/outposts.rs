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
        format!("outpost-{}", slug(name))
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
            if (m.x, m.y) != (x, y) && m.z >= 0. {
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
                trail,
            });
        }
        self.rooms.extend(rooms);
    }
}
