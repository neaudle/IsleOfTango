use super::*;

#[derive(Default, Clone, Debug)]
pub struct Index {
    pub(super) walks: Vec<crate::walk::Link>,
    pub(super) beds: Vec<Option<(Id, Leg)>>,
    districts: Vec<Id>,
    pub(super) counters: Vec<Option<Id>>,
    pub(super) diners: Vec<usize>,
    pub(super) towns: Vec<Resolved>,
}
#[derive(Clone, Debug)]
pub(super) struct Resolved {
    pub center: Id,
    pub gather: Id,
    pub visit: Id,
    pub primary: Id,
    pub backup: Id,
}

fn keys<'a>(items: impl Iterator<Item = &'a String>) -> Result<BTreeMap<&'a str, Id>, String> {
    let mut map = BTreeMap::new();
    for (id, key) in items.enumerate() {
        if key.trim().is_empty() || map.insert(key.as_str(), id).is_some() {
            return Err(format!("empty or duplicate key {key:?}"));
        }
    }
    Ok(map)
}
fn lookup(map: &BTreeMap<&str, Id>, key: &str) -> Result<Id, String> {
    map.get(key)
        .copied()
        .ok_or_else(|| format!("unknown key {key:?}"))
}

impl Content {
    pub fn parse(source: &str) -> Result<Self, String> {
        let mut data: Self = toml::from_str(source).map_err(|e| e.to_string())?;
        data.resolve()?;
        Ok(data)
    }

    pub(super) fn resolve(&mut self) -> Result<(), String> {
        if self.version != 2 || self.settlements.is_empty() {
            return Err("expected v2 settlements".into());
        }
        let towns = keys(self.settlements.iter().map(|t| &t.key))?;
        let rooms = keys(self.rooms.iter().map(|r| &r.key))?;
        let mut index = Index {
            counters: vec![None; rooms.len()],
            ..Default::default()
        };
        for r in &self.rooms {
            if r.parent >= rooms.len() {
                return Err(format!("invalid parent for {}", r.key));
            }
            let town = lookup(&towns, &r.town)?;
            let parent_town = lookup(&towns, &self.rooms[r.parent].town)?;
            let is_ferry = matches!(r.portal, Portal::Ferry);
            if (r.ferry.is_some() && !is_ferry)
                || (is_ferry && town == parent_town)
                || r.ferry.as_ref().is_some_and(|service| {
                    service.capacity == 0 || service.fog_delay_minutes > 1440
                })
            {
                return Err(format!("invalid ferry service for {}", r.key));
            }
            index.districts.push(town);
        }
        for (id, o) in self.objects.iter_mut().enumerate() {
            o.room = lookup(&rooms, &o.location)?;
            let room = &self.rooms[o.room];
            if o.tables.is_empty()
                || (self.people.len() <= VILLAGE && o.slots > o.tables.len() * 6)
                || self.settlements[index.districts[o.room]].full_slots > o.tables.len() * 6
                || o.tables.iter().enumerate().any(|(i, &[x, y])| {
                    !x.is_finite()
                        || !y.is_finite()
                        || x.abs() + 2.65 > room.width / 2.
                        || y.abs() + 1.8 > room.depth / 2.
                        || o.tables[..i]
                            .iter()
                            .any(|[a, b]| (a - x).abs() < 5.3 && (b - y).abs() < 3.6)
                })
            {
                return Err(format!("invalid dining layout for {}", o.key));
            }
            if index.counters[o.room].replace(id).is_some()
                || o.minutes == 0
                || o.slots == 0
                || o.supply.checked_mul(self.people.len()).is_none()
            {
                return Err(format!("invalid or overlapping service {}", o.key));
            }
        }
        let services = keys(self.objects.iter().map(|o| &o.key))?;
        for (id, t) in self.settlements.iter().enumerate() {
            let primary = lookup(&services, &t.primary)?;
            let backup = lookup(&services, &t.backup)?;
            let center = lookup(&rooms, &t.center)?;
            let gather = lookup(&rooms, &t.gather)?;
            if primary == backup
                || t.full_slots == 0
                || [
                    center,
                    gather,
                    self.objects[primary].room,
                    self.objects[backup].room,
                ]
                .iter()
                .any(|&r| index.districts[r] != id || self.rooms[r].rule() != Entry::Public)
            {
                return Err(format!("invalid local destinations for {}", t.key));
            }
            index.towns.push(Resolved {
                center,
                gather,
                primary,
                backup,
                visit: lookup(&towns, &t.visit)?,
            });
        }
        if services.len() != 2 * towns.len() {
            return Err("unassigned meal service".into());
        }
        for (id, p) in self.people.iter().enumerate() {
            if p.id != id
                || p.home >= rooms.len()
                || p.job >= rooms.len()
                || p.body >= self.bodies.len()
                || p.friend >= self.people.len()
            {
                return Err(format!("invalid resident references for {id}"));
            }
        }
        // Residents cook at home, so a settlement plans its meals for the people
        // who live there. Icons serve frames instead of eating.
        let mut diners = vec![0; towns.len()];
        for p in self.people.iter().filter(|p| p.machine.is_none()) {
            diners[index.districts[p.home]] += 1;
        }
        index.diners = diners;
        if self.resources.len() > 4 {
            return Err("too many resources".into());
        }
        for resource in &mut self.resources {
            if resource.work >= rooms.len()
                || resource.site >= self.landmarks.len()
                || resource.limit == 0
                || resource.kg > resource.limit
                || resource.renew > resource.limit
                || resource.take == 0
                || (resource.edible && resource.daily_use != 0)
                || resource.storage_capacity == Some(0)
                || (resource.edible && resource.storage_capacity.is_some())
                || (resource.destination.is_some()
                    && !resource.edible
                    && resource.storage_capacity.is_none())
            {
                return Err(format!("invalid resource references for {}", resource.name));
            }
            let destination = if let Some(key) = &resource.destination {
                lookup(&rooms, key)?
            } else if resource.edible {
                self.objects[index.towns[index.districts[resource.work]].primary].room
            } else {
                index.towns[index.districts[resource.work]].center
            };
            let service = index.counters[destination];
            if index.districts[destination] != index.districts[resource.work]
                || self.rooms[destination].rule() != Entry::Public
                || (resource.edible && service.is_none())
            {
                return Err(format!(
                    "invalid resource destination for {}",
                    resource.name
                ));
            }
            resource.destination_room = Some(destination);
            resource.service = if resource.edible { service } else { None };
        }
        index.walks = self.build_walks()?;
        index.beds = self.build_beds(&index.walks)?;
        self.index = index;
        self.validate_access()
    }

    pub fn district(&self, room: Id) -> Id {
        self.index.districts[room]
    }
    pub(super) fn ferry_between(&self, from: Id, to: Id) -> Option<Id> {
        if self.district(from) == self.district(to) {
            return None;
        }
        [from, to]
            .into_iter()
            .find(|&room| matches!(self.rooms[room].portal, Portal::Ferry))
    }
    pub(super) fn ferry_capacity(&self, room: Id) -> usize {
        self.rooms[room]
            .ferry
            .as_ref()
            .map_or(self.rooms[room].capacity, |service| service.capacity)
    }
    pub(super) fn ferry_max_wind(&self, room: Id) -> u64 {
        self.rooms[room]
            .ferry
            .as_ref()
            .map_or(self.climate.wind_max, |service| service.max_wind_kmh)
    }
    pub(super) fn ferry_fog_delay(&self, room: Id) -> u64 {
        self.rooms[room]
            .ferry
            .as_ref()
            .map_or(0, |service| service.fog_delay_minutes)
    }
    pub fn center(&self, town: Id) -> Id {
        self.index.towns[town].center
    }
    pub(super) fn counter(&self, room: Id) -> Id {
        self.index.counters[room].expect("expected meal service")
    }
    pub(super) fn primary(&self, room: Id) -> bool {
        self.index.counters[room] == Some(self.index.towns[self.district(room)].primary)
    }
    pub(super) fn supplies(&self, n: usize) -> Vec<usize> {
        self.objects.iter().map(|o| o.supply * n).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_bad_references() {
        let data = Sim::new(42, VILLAGE).s.data;
        for change in [
            (|d: &mut Content| d.rooms[1].key = d.rooms[0].key.clone()) as fn(&mut Content),
            |d| d.settlements[1].key = d.settlements[0].key.clone(),
            |d| d.objects[0].key = d.objects[1].key.clone(),
            |d| d.objects[0].location = "missing".into(),
            |d| d.rooms[1].town.clear(),
            |d| d.settlements[1].primary = d.settlements[0].primary.clone(),
            |d| d.settlements[1].backup = "missing".into(),
            |d| d.settlements[0].visit.clear(),
            |d| d.rooms[2].parent = d.rooms.len(),
            |d| d.people[0].home = d.rooms.len(),
            |d| d.objects[0].tables.clear(),
            |d| d.objects[0].tables[1] = [99., 0.],
            |d| d.objects[0].tables[0] = d.objects[0].tables[1],
            |d| d.resources[0].work = d.rooms.len(),
            |d| d.resources[0].daily_use = 1,
            |d| d.resources[0].destination = Some("missing".into()),
            |d| d.resources[0].destination = Some("reach-cooperative".into()),
            |d| {
                d.rooms
                    .iter_mut()
                    .find(|r| r.key == "bay-ferry")
                    .unwrap()
                    .ferry
                    .as_mut()
                    .unwrap()
                    .capacity = 0
            },
            |d| {
                d.rooms[0].ferry = Some(FerryService {
                    capacity: 1,
                    max_wind_kmh: 48,
                    fog_delay_minutes: 12,
                })
            },
        ] {
            let mut invalid = data.clone();
            change(&mut invalid);
            assert!(invalid.resolve().is_err());
        }
    }

    #[test]
    fn legacy_ferry_without_service_data_keeps_room_capacity() {
        let mut data = Sim::new(42, VILLAGE).s.data;
        let ferry = data
            .rooms
            .iter()
            .position(|r| r.key == "bay-ferry")
            .unwrap();
        data.rooms[ferry].ferry = None;
        data.resolve().unwrap();
        assert_eq!(data.ferry_capacity(ferry), data.rooms[ferry].capacity);
        assert_eq!(data.ferry_max_wind(ferry), data.climate.wind_max);
        assert_eq!(data.ferry_fog_delay(ferry), 0);
    }

    #[test]
    fn legacy_resources_keep_default_local_destinations() {
        let mut data = Sim::new(42, VILLAGE).s.data;
        for resource in &mut data.resources {
            resource.destination = None;
            resource.storage_capacity = None;
        }
        data.resolve().unwrap();
        for resource in &data.resources {
            let destination = resource.destination_room.unwrap();
            if resource.edible {
                assert_eq!(
                    Some(resource.service.unwrap()),
                    data.index.counters[destination]
                );
                let primary = data.index.towns[data.district(resource.work)].primary;
                assert_eq!(destination, data.objects[primary].room);
            } else {
                assert_eq!(
                    destination,
                    data.index.towns[data.district(resource.work)].center
                );
                assert!(resource.service.is_none());
            }
        }
    }

    #[test]
    fn third_town_with_interleaved_rooms_and_shuffled_counters() {
        let (mut state, mut agents) = Sim::new(42, VILLAGE).snapshot();
        let d = &mut state.data;
        let pier = d.rooms.len();
        for (i, key) in ["pier", "annex", "diner", "shop"].iter().enumerate() {
            let mut room = d.rooms[0].clone();
            room.key = key.to_string();
            if i != 1 {
                room.town = "islet".into();
            }
            room.parent = if i < 2 { 0 } else { pier };
            d.rooms.push(room);
        }
        d.settlements.push(Settlement {
            key: "islet".into(),
            name: "Islet".into(),
            origin_x: 30000.,
            center: "pier".into(),
            gather: "pier".into(),
            visit: "reach".into(),
            primary: "hot".into(),
            backup: "cold".into(),
            full_slots: 4,
        });
        for (key, location) in [("cold", "shop"), ("hot", "diner")] {
            let mut o = d.objects[0].clone();
            o.key = key.into();
            o.location = location.into();
            d.objects.insert(1, o);
        }
        d.people[0].home = pier;
        d.people[0].job = pier;
        agents[0].room = pier;
        agents[0].target = pier;
        state.stock = d.supplies(VILLAGE);
        let mut sim = Sim::restore(state, agents).unwrap();
        assert_eq!(sim.s.data.district(pier + 1), 0);
        assert_eq!(sim.s.data.counter(pier + 2), 1);
        sim.advance(1440 * 3);
        sim.check();
        assert!(sim.get(0).counts[&Act::Eat] > 0);
        assert_eq!(sim.get(0).belief.as_ref().unwrap().district, 2);
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.seats, sim.seats);
        assert_eq!(restored.s.stock, sim.s.stock);
    }
}
