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

    /// Key of the room on open water over a submerged landmark.
    pub fn sea_key(name: &str) -> String {
        format!("sea-{}", slug(name))
    }

    /// Open water over a submerged landmark becomes a room of the nearest
    /// harbor whose straight run of sea to it is clear of land. A boat is how
    /// anyone gets there: the room is joined to its harbor by the water line
    /// itself, and holds only as many people as the town's boats carry.
    pub(super) fn add_sea_rooms(&mut self, ground: &Ground) {
        let mut rooms = vec![];
        for (j, site) in self.landmark_sites().iter().enumerate() {
            let m = &self.landmarks[j];
            if site.part_of.is_some() || m.z >= 0. {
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
                    let len = (m.x - at.x).hypot(m.y - at.y);
                    let steps = (len / 100.) as usize;
                    let clear = (1..steps).all(|s| {
                        let u = s as f64 / steps as f64;
                        ground.height(at.x + (m.x - at.x) * u, at.y + (m.y - at.y) * u) < 0.
                    });
                    clear.then_some((len, k, harbor))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, k, parent)) = best else {
                continue;
            };
            let at = &self.rooms[parent];
            rooms.push(Room {
                beds: vec![],
                ferry: None,
                entry: None,
                door_x: 0.,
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
                trail: vec![[at.x, at.y, at.z], [m.x, m.y, 0.]],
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
        assert_eq!(sea.len(), 2, "both fishing grounds have a harbor");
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

#[cfg(test)]
mod station_tests {
    use super::*;
    use std::collections::BTreeMap;

    /// The stations only count as places if the villages go to them. This reads
    /// what a Kettle Reach or Lantern Bay resident actually sets out for Storm
    /// Cape Light or Kittiwake for, and what they are recorded doing once they
    /// get there. It changes nothing: a measurement, not an assertion of routine.
    /// Run with:
    /// `cargo test --release -p sim_core station_visits -- --ignored --nocapture`
    #[test]
    #[ignore = "a measurement: cargo test --release -p sim_core station_visits -- --ignored --nocapture"]
    fn station_visits() {
        const DAYS: u64 = 60;
        let mut sim = Sim::new(42, VILLAGE);
        let stations: Vec<usize> = (0..sim.s.data.settlements.len())
            .filter(|&k| !matches!(sim.s.data.settlements[k].key.as_str(), "reach" | "bay"))
            .collect();
        let station = |sim: &Sim, room: Id| -> Option<String> {
            let k = sim.s.data.district(room);
            stations
                .contains(&k)
                .then(|| sim.s.data.settlements[k].key.clone())
        };
        // A village resident's own word for why they left home, kept from the
        // minute they choose it until they are next seen in a station.
        let mut reason: BTreeMap<Id, String> = BTreeMap::new();
        let mut visiting: BTreeMap<Id, String> = BTreeMap::new();
        let mut trips: BTreeMap<(String, String), u64> = BTreeMap::new();
        let mut doing: BTreeMap<(String, String), u64> = BTreeMap::new();
        let mut villagers = 0;
        // The first visit to each station is written out event by event.
        let mut one: BTreeMap<String, String> = BTreeMap::new();
        let mut logs: BTreeMap<String, Vec<String>> = BTreeMap::new();
        // The first few times the notice at the cape's landing place reaches
        // somebody, with the event each one was recorded under.
        let mut notice: Vec<String> = vec![];
        let mut note = |logs: &mut BTreeMap<String, Vec<String>>, to: &str, line: String| {
            let log = logs.entry(to.to_string()).or_default();
            if log.len() < 44 {
                log.push(line);
            }
        };
        let mut last = 0;
        for step in 1..=DAYS * 48 {
            sim.advance(step * 30);
            let fresh: Vec<Event> = sim
                .state()
                .events
                .iter()
                .filter(|e| e.id > last)
                .cloned()
                .collect();
            last = sim.state().stats.events;
            for e in fresh {
                let i = e.actor;
                if sim.s.data.district(sim.s.data.people[i].home) >= 2
                    || sim.s.data.people[i].machine.is_some()
                {
                    continue;
                }
                let name = sim.s.data.people[i].name.clone();
                let here = station(&sim, e.room);
                let watched = here
                    .as_ref()
                    .and_then(|to| one.get(to).cloned())
                    .is_some_and(|n| n == name);
                if watched && visiting.get(&i) == here.as_ref() {
                    note(
                        &mut logs,
                        here.as_ref().unwrap(),
                        format!(
                            "  day {:>3} {:>4} #{:<5} {:<20} {:<18} {}",
                            e.time / 1440 + 1,
                            e.time % 1440 / 60,
                            e.id,
                            format!("{}/{}", e.system, e.kind),
                            sim.s.data.rooms[e.room].key,
                            e.detail
                        ),
                    );
                }
                match &here {
                    Some(to) => {
                        let kind = match &e.payload {
                            Payload::Heard { channel } => {
                                format!("{}/heard {channel}", e.system)
                            }
                            _ => format!("{}/{}", e.system, e.kind),
                        };
                        if visiting.contains_key(&i) {
                            *doing.entry((to.clone(), kind)).or_default() += 1;
                        }
                        if let Some(why) = reason.remove(&i) {
                            visiting.insert(i, to.clone());
                            *trips.entry((to.clone(), why.clone())).or_default() += 1;
                            villagers += 1;
                            if !one.contains_key(to) {
                                one.insert(to.clone(), name.clone());
                                note(&mut logs, to, format!("day {} {why}", e.time / 1440 + 1));
                            }
                        }
                    }
                    None => {
                        if let Some(to) = visiting.remove(&i)
                            && one.get(&to).is_some_and(|n| *n == name)
                        {
                            note(
                                &mut logs,
                                &to,
                                format!(
                                    "  day {:>3} {} is back in {}",
                                    e.time / 1440 + 1,
                                    name,
                                    sim.s.data.settlements[sim.s.data.district(e.room)].key
                                ),
                            );
                        }
                    }
                }
                if e.kind == "heard"
                    && matches!(e.payload, Payload::Heard { channel: 3 })
                    && notice.len() < 3
                {
                    notice.push(format!(
                        "  day {:>3} {:>4} #{:<6} {} reads the notice at the {}",
                        e.time / 1440 + 1,
                        e.time % 1440 / 60,
                        e.id,
                        name,
                        sim.s.data.rooms[e.room].key
                    ));
                }
                if let Payload::Decision(plan) = &e.payload
                    && here.is_none()
                    && plan.act == Personal
                    && station(&sim, plan.to).is_some()
                {
                    reason.insert(
                        i,
                        format!(
                            "day {}: {} chose a free day at {}",
                            e.time / 1440 + 1,
                            sim.s.data.people[i].name,
                            sim.s.data.rooms[plan.to].key
                        ),
                    );
                }
            }
        }
        println!(
            "{villagers} visits to a station by a resident of the two villages in {DAYS} days"
        );
        for ((to, why), n) in &trips {
            println!("  {n:>3} {to:<10} {why}");
        }
        println!("what those residents are recorded doing while at a station:");
        let mut doing: Vec<_> = doing.into_iter().collect::<Vec<_>>();
        doing.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        for ((to, kind), n) in doing.iter().filter(|(_, n)| *n > 2) {
            println!("  {n:>4} {to:<10} {kind}");
        }
        if !notice.is_empty() {
            println!("who read the notice at the lighthouse, and when:");
            for line in &notice {
                println!("{line}");
            }
        }
        for (to, log) in &logs {
            println!("the first recorded visit to {to}, by {}:", one[to]);
            for line in log {
                println!("{line}");
            }
        }
        sim.check();
    }
}
