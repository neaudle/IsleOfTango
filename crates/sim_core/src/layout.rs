use super::*;

mod tree;
pub(crate) use tree::AUTHORED_RESIDENT_COUNT;
// The island is assembled from the `content/` tree by key; see `tree.rs`.
pub(super) use tree::village_toml;

#[derive(Default, Clone, Debug)]
pub struct Index {
    pub(super) sites: Vec<Site>,
    pub(super) streets: Vec<Street>,
    pub(super) roads_by_town: Vec<Vec<Id>>,
    pub(super) walks: Vec<crate::walk::Link>,
    /// Open-ground lines between places, resolved from `Content::crossings`.
    pub(super) crossings: Vec<crate::walk::Crossing>,
    pub(super) ferry_bypass: Option<(Id, Id, Leg, Leg)>,
    pub(super) beds: Vec<Option<(Id, Id, Leg)>>,
    districts: Vec<Id>,
    pub(super) counters: Vec<Option<Id>>,
    pub(super) diners: Vec<usize>,
    pub(super) towns: Vec<Resolved>,
    /// A home's larder and cupboard, and a shop's shelf, by room.
    pub(super) larders: Vec<Option<Id>>,
    pub(super) cupboards: Vec<Option<Id>>,
    pub(super) shelves: Vec<Option<Id>>,
    /// Shared room-route trees; starts cold on clone and checks the room
    /// graph at the start of each advance or standalone lookup (`access/cache.rs`).
    pub(super) routes: crate::access::RouteCache,
    owners: Owners,
}

/// Who lives where and whose bag is whose. These are asked many times a
/// minute and change only with a birth or a new pocket, so they are kept
/// rather than searched for. Anything asked while the roster or the
/// containers have changed size is searched for the old way.
#[derive(Default, Clone, Debug)]
struct Owners {
    sizes: (usize, usize, usize),
    items: BTreeMap<String, Id>,
    meals: Vec<Id>,
    homes: BTreeMap<Id, Vec<Id>>,
    bags: Vec<Vec<Id>>,
    cabinets: BTreeMap<Id, Vec<Id>>,
    pockets: BTreeMap<Id, Vec<Id>>,
    coats: BTreeMap<u32, Id>,
}

impl Content {
    pub(super) fn index_owners(&mut self) {
        let mut o = Owners { sizes: self.sizes(), ..Default::default() };
        for (k, item) in self.items.iter().enumerate() {
            o.items.entry(item.key.clone()).or_insert(k);
            if item.category == "meal" {
                o.meals.push(k);
            }
        }
        o.bags = vec![vec![]; self.people.len()];
        for p in self.active_residents().filter(|p| p.machine.is_none()) {
            o.homes.entry(p.home).or_default().push(p.id);
        }
        for (k, c) in self.containers.iter().enumerate() {
            if let Some(i) = c.owner.filter(|&i| i < o.bags.len() && matches!(c.category.as_str(), "bag" | "backpack")) {
                o.bags[i].push(k);
            }
            if let Some(room) = c.room.filter(|_| c.category == "storage") {
                o.cabinets.entry(room).or_default().push(k);
            }
            match c.pocket {
                Some(crate::pockets::PocketMount::Coat(serial)) => {
                    o.coats.entry(serial).or_insert(k);
                }
                Some(mount) => o.pockets.entry(mount.bag().unwrap()).or_default().push(k),
                None => {}
            }
        }
        self.index.owners = o;
    }

    /// Catches a roster or a set of containers changed outside the simulation.
    pub(super) fn refresh_owners(&mut self) {
        if self.owners().is_none() {
            self.index_owners();
        }
    }

    fn owners(&self) -> Option<&Owners> {
        let o = &self.index.owners;
        (o.sizes == self.sizes()).then_some(o)
    }

    fn sizes(&self) -> (usize, usize, usize) {
        (self.people.len(), self.containers.len(), self.items.len())
    }

    pub fn item_id(&self, key: &str) -> Option<Id> {
        match self.owners() {
            Some(o) => o.items.get(key).copied(),
            None => self.items.iter().position(|i| i.key == key),
        }
    }

    /// Catalog order breaks ties when choosing a carried meal.
    pub(super) fn meals(&self) -> std::borrow::Cow<'_, [Id]> {
        match self.owners() {
            Some(o) => std::borrow::Cow::Borrowed(&o.meals),
            None => self.items.iter().enumerate()
                .filter_map(|(k, item)| (item.category == "meal").then_some(k))
                .collect::<Vec<_>>().into(),
        }
    }

    /// The people who live in a home room, in resident order.
    pub fn household(&self, home: Id) -> Vec<Id> {
        match self.owners() {
            Some(o) => o.homes.get(&home).cloned().unwrap_or_default(),
            None => self
                .active_residents()
                .filter(|p| p.home == home && p.machine.is_none())
                .map(|p| p.id)
                .collect(),
        }
    }

    /// How many live there, without the list.
    pub fn household_size(&self, home: Id) -> usize {
        match self.owners() {
            Some(o) => o.homes.get(&home).map_or(0, Vec::len),
            None => self.household(home).len(),
        }
    }

    /// Fixed storage in content order, including during setup before indexing.
    pub(super) fn cabinets_in(&self, room: Id) -> Vec<Id> {
        match self.owners() {
            Some(o) => o.cabinets.get(&room).cloned().unwrap_or_default(),
            None => self.containers.iter().enumerate()
                .filter_map(|(id, c)| (c.room == Some(room) && c.category == "storage").then_some(id))
                .collect(),
        }
    }

    /// A resident's own bags, in container order.
    pub(super) fn bags_of(&self, i: Id) -> Vec<Id> {
        match self.owners() {
            Some(o) => o.bags.get(i).cloned().unwrap_or_default(),
            None => self
                .containers
                .iter()
                .enumerate()
                .filter_map(|(k, c)| {
                    (c.owner == Some(i) && matches!(c.category.as_str(), "bag" | "backpack")).then_some(k)
                })
                .collect(),
        }
    }

    /// The pockets sewn to a bag, in container order.
    pub(super) fn pockets_of(&self, bag: Id) -> Vec<Id> {
        match self.owners() {
            Some(o) => o.pockets.get(&bag).cloned().unwrap_or_default(),
            None => self
                .containers
                .iter()
                .enumerate()
                .filter_map(|(id, c)| (c.pocket.and_then(crate::pockets::PocketMount::bag) == Some(bag)).then_some(id))
                .collect(),
        }
    }

    /// The pocket of one coat.
    pub(super) fn coat_pocket(&self, serial: u32) -> Option<Id> {
        match self.owners() {
            Some(o) => o.coats.get(&serial).copied(),
            None => {
                let mount = crate::pockets::PocketMount::Coat(serial);
                self.containers.iter().position(|c| c.pocket == Some(mount))
            }
        }
    }
}
#[derive(Clone, Debug)]
pub(super) struct Resolved {
    pub center: Id,
    pub gather: Id,
    pub visit: Id,
    pub primary: Id,
    pub backup: Id,
    pub trail: Id,
    pub shore: Id,
    /// The nearest far place a trail leads to, or the center without one.
    pub outing: Id,
    /// The nearest fishing ground its boats sail to, or the shore without one.
    pub offshore: Id,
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

    /// The playable subset of the permanent roster, in ID order.
    pub fn active_residents(&self) -> impl Iterator<Item = &Person> {
        self.people.iter().filter(|p| p.is_active())
    }

    pub(super) fn resolve(&mut self) -> Result<(), String> {
        if let Some(site) = self
            .resources
            .iter()
            .find(|resource| resource.key == "spring-water")
            .and_then(|resource| self.landmarks.get_mut(resource.site))
        {
            site.name = "Hot Springs".into();
        }
        if let Some(room) = self
            .rooms
            .iter_mut()
            .find(|room| room.key == crate::thermal::SPRINGS_ROOM)
        {
            room.name = "Hot Springs".into();
        }
        if self.version != 2 || self.settlements.is_empty() {
            return Err("expected v2 settlements".into());
        }
        self.resolve_family()?;
        let towns = keys(self.settlements.iter().map(|t| &t.key))?;
        let rooms = keys(self.rooms.iter().map(|r| &r.key))?;
        keys(self.containers.iter().map(|c| &c.key))?;
        for item in &mut self.items {
            if item.stack == 0
                || item.hunger < 0
                || item.size.is_some_and(|size| {
                    size.length_mm == 0 || size.mass_g == 0 || size.volume_ml == 0
                })
            {
                return Err(format!("invalid item definition for {}", item.name));
            }
            item.work_room = item
                .workplace
                .as_ref()
                .map(|key| lookup(&rooms, key))
                .transpose()?;
            if item.components.iter().any(|c| {
                c.name.trim().is_empty()
                    || c.abilities.iter().any(|a| a.value == 0)
                    || c.faults
                        .iter()
                        .any(|f| f.name.trim().is_empty() || f.at_uses >= item.uses)
            }) || (!item.components.is_empty() && !item.is_individual())
            {
                return Err(format!("invalid item components for {}", item.name));
            }
            match item.category.as_str() {
                "meal" | "clothing" | "grocery" | "supply" | "trinket"
                    if item.workplace.is_none()
                        && item.uses == 0
                        && item.harvest_bonus == 0
                        && item.functions.is_empty() => {}
                "tool"
                    if item.stack == 1
                        && item.uses > 0
                        && (item.ability(ItemAbilityKind::Harvest, item.uses) > 0
                            || item.ability(ItemAbilityKind::Carry, item.uses) > 0
                            || !item.functions.is_empty()) => {}
                "outerwear"
                    if item.stack == 1
                        && item.uses > 0
                        && item.workplace.is_none()
                        && item.hunger == 0
                        && item.harvest_bonus == 0
                        && item.functions.is_empty() => {}
                "equipment" if item.stack == 1 && item.uses > 0 && !item.functions.is_empty() => {}
                // A one-off piece a resident made by hand, kept as an object.
                "handiwork"
                    if item.stack == 1
                        && item.workplace.is_none()
                        && item.uses == 0
                        && item.harvest_bonus == 0
                        && item.functions.is_empty() => {}
                _ => return Err(format!("invalid item definition for {}", item.name)),
            }
        }
        for container in &mut self.containers {
            if container.category == "pocket" && container.pocket.is_some() {
                if container.capacity == 0
                    || container.location.is_some()
                    || container.owner.is_some()
                {
                    return Err(format!("invalid pocket placement for {}", container.name));
                }
                continue;
            }
            if container.pocket.is_some()
                || container.capacity == 0
                || container.category.trim().is_empty()
                || !matches!(container.category.as_str(), "storage" | "backpack" | "bag")
            {
                return Err(format!(
                    "invalid container definition for {}",
                    container.name
                ));
            }
            let room = container
                .location
                .as_ref()
                .map(|key| lookup(&rooms, key))
                .transpose()?;
            let valid_owner = container
                .owner
                .is_some_and(|owner| owner < self.people.len());
            if (container.category == "storage" && (room.is_none() || container.owner.is_some()))
                || (matches!(container.category.as_str(), "backpack" | "bag")
                    && (room.is_some() || !valid_owner))
                || (valid_owner
                    && container.category != "storage"
                    && container
                        .owner
                        .is_some_and(|owner| self.people[owner].machine.is_some()))
            {
                return Err(format!(
                    "invalid container placement for {}",
                    container.name
                ));
            }
            container.room = room;
        }
        let items = keys(self.items.iter().map(|i| &i.key))?;
        for resource in &mut self.resources {
            if resource.key.trim().is_empty() {
                resource.key = resource.name.to_ascii_lowercase().replace(' ', "-");
            }
        }
        // A resource field is the landmark's own outpost room, or the centre of
        // the station that stands on it: a landmark inside a settlement's reach
        // has no outpost, its people are already there.
        let centres: Vec<(f64, f64, Id)> = self
            .settlements
            .iter()
            .filter_map(|t| {
                let room = self.rooms.iter().position(|r| r.key == t.center)?;
                Some((self.rooms[room].x, self.rooms[room].y, room))
            })
            .collect();
        for resource in &mut self.resources {
            resource.field = if resource.expedition {
                let landmark = &self.landmarks[resource.site];
                let sea = Content::sea_key(&landmark.name);
                let key = Content::outpost_key(&landmark.name);
                self.rooms
                    .iter()
                    .position(|r| r.key == sea)
                    .or_else(|| self.rooms.iter().position(|r| r.key == key))
                    .or_else(|| {
                        centres
                            .iter()
                            .find(|(x, y, _)| {
                                (x - landmark.x).hypot(y - landmark.y) < sites::ANNEX_M
                            })
                            .map(|c| c.2)
                    })
            } else {
                None
            };
        }
        let containers = keys(self.containers.iter().map(|container| &container.key))?;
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
            o.resolved_meals = o
                .meals
                .iter()
                .map(|key| lookup(&items, key))
                .collect::<Result<Vec<_>, _>>()?;
            if o.resolved_meals.is_empty()
                || o.resolved_meals
                    .iter()
                    .any(|&item| self.items[item].category != "meal")
            {
                return Err(format!("invalid meal item for {}", o.key));
            }
            let room = &self.rooms[o.room];
            if o.tables.is_empty()
                || (self.people.len() <= ISLAND && o.slots > o.tables.len() * 6)
                || (o.key != BEER_HALL
                    && self.settlements[index.districts[o.room]].full_slots > o.tables.len() * 6)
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
            let trail = t
                .trail
                .as_deref()
                .map_or(Ok(center), |k| lookup(&rooms, k))?;
            let shore = t
                .shore
                .as_deref()
                .map_or(Ok(center), |k| lookup(&rooms, k))?;
            if primary == backup
                || t.full_slots == 0
                || [
                    center,
                    gather,
                    trail,
                    shore,
                    self.objects[primary].room,
                    self.objects[backup].room,
                ]
                .iter()
                .any(|&r| index.districts[r] != id || self.rooms[r].rule() != Entry::Public)
            {
                return Err(format!("invalid local destinations for {}", t.key));
            }
            let from = &self.rooms[center];
            let outing = (0..self.rooms.len())
                .filter(|&r| {
                    matches!(self.rooms[r].portal, Portal::Trail)
                        && index.districts[r] == id
                        && self.rooms[r].rule() == Entry::Public
                })
                .min_by(|&a, &b| {
                    let far = |r: Id| (self.rooms[r].x - from.x).hypot(self.rooms[r].y - from.y);
                    far(a).total_cmp(&far(b))
                })
                .unwrap_or(trail);
            let offshore = (0..self.rooms.len())
                .filter(|&r| {
                    matches!(self.rooms[r].portal, Portal::Sea)
                        && index.districts[r] == id
                        && self.rooms[r].rule() == Entry::Public
                })
                .min_by(|&a, &b| {
                    let far = |r: Id| (self.rooms[r].x - from.x).hypot(self.rooms[r].y - from.y);
                    far(a).total_cmp(&far(b))
                })
                .unwrap_or(shore);
            index.towns.push(Resolved {
                center,
                gather,
                trail,
                shore,
                outing,
                offshore,
                primary,
                backup,
                visit: lookup(&towns, &t.visit)?,
            });
        }
        // Every settlement counter is somebody's main or reserve service, each
        // claimed once. The beer hall is the one service no settlement eats at
        // by default: residents choose it for a night out, so it stands apart.
        let assigned: BTreeSet<Id> = index
            .towns
            .iter()
            .flat_map(|t| [t.primary, t.backup])
            .collect();
        let standalone: BTreeSet<Id> = (0..self.objects.len())
            .filter(|&o| self.objects[o].key == BEER_HALL)
            .collect();
        if assigned.len() != 2 * towns.len()
            || !assigned.is_disjoint(&standalone)
            || assigned.len() + standalone.len() != services.len()
        {
            return Err("unassigned meal service".into());
        }
        // What the island's trades are trades *for*, and where its people take
        // pleasure: both come from content, so the island keeps no craft table
        // of its own. A venue is a kind of room, resolved per settlement.
        let mut skill_domains = BTreeMap::new();
        for family in &self.skill_families {
            if Domain::parse(&family.key).is_none() {
                return Err(format!("unknown skill family {}", family.key));
            }
            for skill in &family.skills {
                if skill.trim().is_empty()
                    || skill_domains
                        .insert(skill.clone(), family.key.clone())
                        .is_some()
                {
                    return Err(format!("trade {} is in two skill families", skill));
                }
            }
        }
        self.skill_domains = skill_domains;
        // A venue is a kind of room and the settlement keeps the room, so the
        // island fills the address in here, once, before anyone is born into
        // it: the room of the kind the activity wants that this settlement
        // keeps and its people may enter.
        let venue_rooms = &self.rooms;
        let objects = &self.objects;
        let mut hobbies = BTreeMap::new();
        for (id, hobby) in self.hobby_list.iter_mut().enumerate() {
            let Some(domain) = Domain::parse(&hobby.domain) else {
                return Err(format!(
                    "{} builds unknown skill family {}",
                    hobby.key, hobby.domain
                ));
            };
            hobby.domain_index = domain.index();
            let venue = match hobby.venue.as_str() {
                "gather" => Some(0),
                "center" => Some(1),
                "shop" => Some(2),
                "market" => Some(3),
                "trail" => Some(4),
                "shore" => Some(5),
                "outing" => Some(6),
                "offshore" => Some(7),
                "home" => None,
                _ => {
                    return Err(format!(
                        "{} needs an unknown venue {}",
                        hobby.key, hobby.venue
                    ));
                }
            };
            hobby.venue_room = venue
                .map(|which| {
                    index
                        .towns
                        .iter()
                        .map(|town| {
                            let want = [
                                town.gather,
                                town.center,
                                // `backup` and `primary` are meal services,
                                // not rooms: the venue is the room each one
                                // stands in (the shop and the main counter).
                                // Read as rooms they named whatever room had
                                // the service's index, which sent every
                                // town's painters to the Reach café.
                                objects[town.backup].room,
                                objects[town.primary].room,
                                town.trail,
                                town.shore,
                                town.outing,
                                town.offshore,
                            ][which];
                            // A room its people may not enter is no venue: the
                            // settlement takes its pleasure in the street.
                            if venue_rooms[want].private
                                || venue_rooms[want].rule() != Entry::Public
                            {
                                town.center
                            } else {
                                want
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            if hobby.rest == 0 || hobby.name.trim().is_empty() {
                return Err(format!("invalid leisure activity {}", hobby.key));
            }
            if hobby.key.trim().is_empty() || hobbies.insert(hobby.key.clone(), id).is_some() {
                return Err(format!("empty or duplicate leisure activity {}", hobby.key));
            }
        }
        self.hobbies = hobbies;
        let mut duty_keys = BTreeSet::new();
        for duty in &self.duties {
            if duty.room >= self.rooms.len()
                || duty.key.trim().is_empty()
                || !duty_keys.insert(duty.key.as_str())
                || duty.name.trim().is_empty()
                || duty.line.trim().is_empty()
                || !Duty::STANCES.contains(&duty.stance.as_str())
                || !(20..=240).contains(&duty.minutes)
                || !(25..=300).contains(&duty.effort)
                || duty.from >= duty.until
                || duty.until > 1440
            {
                return Err(format!("invalid duty {}", duty.key));
            }
        }
        let mut errand_keys = BTreeSet::new();
        for errand in &mut self.errands {
            let Some(domain) = Domain::parse(&errand.domain) else {
                return Err(format!("errand {} builds unknown skill family", errand.key));
            };
            errand.domain_index = domain.index();
            let which = match errand.venue.as_str() {
                "gather" => Some(0),
                "center" => Some(1),
                "shop" => Some(2),
                "market" => Some(3),
                "trail" => Some(4),
                "shore" => Some(5),
                "outing" => Some(6),
                "offshore" => Some(7),
                "home" => None,
                _ => return Err(format!("errand {} needs an unknown venue", errand.key)),
            };
            errand.venue_room = which
                .map(|which| {
                    index
                        .towns
                        .iter()
                        .map(|town| {
                            let want = [
                                town.gather,
                                town.center,
                                self.objects[town.backup].room,
                                self.objects[town.primary].room,
                                town.trail,
                                town.shore,
                                town.outing,
                                town.offshore,
                            ][which];
                            if self.rooms[want].private || self.rooms[want].rule() != Entry::Public
                            {
                                town.center
                            } else {
                                want
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            errand.find_items.clear();
            for key in &errand.finds {
                match self
                    .items
                    .iter()
                    .position(|item| item.key == *key && item.category == "trinket")
                {
                    Some(item) => errand.find_items.push(item),
                    None => {
                        return Err(format!("errand {} finds unknown trinket {key}", errand.key));
                    }
                }
            }
            if errand.key.trim().is_empty()
                || !errand_keys.insert(errand.key.clone())
                || errand.name.trim().is_empty()
                || errand.line.trim().is_empty()
                || errand.thin.trim().is_empty()
                || !Errand::WEIGHTS.contains(&errand.weight.as_str())
                || !(20..=240).contains(&errand.minutes)
                || !(0..=100).contains(&errand.mood)
                || errand.from >= 1380
            {
                return Err(format!("invalid errand {}", errand.key));
            }
        }
        let item_ids = keys(self.items.iter().map(|i| &i.key))?;
        let mut chore_keys = BTreeSet::new();
        for chore in &mut self.chores {
            let Some(domain) = Domain::parse(&chore.domain) else {
                return Err(format!("chore {} builds unknown skill family", chore.key));
            };
            chore.domain_index = domain.index();
            for entry in chore.consumes.iter_mut().chain(chore.produces.iter_mut()) {
                entry.item_id = lookup(&item_ids, &entry.item)?;
                if entry.count == 0 || self.items[entry.item_id].is_individual() {
                    return Err(format!("chore {} has a bad item {}", chore.key, entry.item));
                }
            }
            for function in &chore.needs {
                if !self.items.iter().any(|i| i.can(function)) {
                    return Err(format!(
                        "chore {} needs unknown function {function}",
                        chore.key
                    ));
                }
            }
            chore.venue_room = match chore.venue.as_str() {
                "home" | "neighbour" | "bed" => vec![],
                "shop" => index
                    .towns
                    .iter()
                    .map(|town| self.objects[town.backup].room)
                    .collect(),
                _ => return Err(format!("chore {} has an unknown venue", chore.key)),
            };
            if chore.key.trim().is_empty()
                || !chore_keys.insert(chore.key.clone())
                || chore.line.trim().is_empty()
                || chore.verb.trim().is_empty()
                || !Chore::KINDS.contains(&chore.kind.as_str())
                || !(0..=crate::BUTT_FULL).contains(&chore.water)
                || !(3..=180).contains(&chore.minutes)
                || chore.from >= chore.until
                || chore.until > 1440
                || (chore.kind == "tend") != (chore.venue == "bed")
            {
                return Err(format!("invalid chore {}", chore.key));
            }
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
            // A trade names the skill family the resident works at, so it has
            // to name a real one. A liking may name a leisure activity the
            // island offers, and may equally name a plain liking of the
            // resident's: a liking with no entry is nothing to plan around.
            if !p.skill.trim().is_empty() && self.domain_of(&p.skill).is_none() {
                return Err(format!(
                    "resident {id} works at unknown trade {:?}",
                    p.skill
                ));
            }
            if p.hours.iter().any(|&h| h >= self.hours.len()) {
                return Err(format!(
                    "resident {id} works unauthored hours {:?}",
                    p.hours
                ));
            }
        }
        // Residents cook at home, so a settlement plans its meals for the people
        // who live there. Icons serve frames instead of eating.
        let mut diners = vec![0; towns.len()];
        for p in self
            .active_residents()
            .filter(|p| p.machine.is_none())
        {
            diners[index.districts[p.home]] += 1;
        }
        index.diners = diners;
        let mut resource_workplaces = BTreeSet::new();
        for resource in &mut self.resources {
            if resource.work >= rooms.len()
                || resource.site >= self.landmarks.len()
                || resource.limit == 0
                || resource.initial_kg > resource.limit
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
            if !resource_workplaces.insert(resource.work) {
                return Err(format!(
                    "multiple resources use workplace {}",
                    self.rooms[resource.work].key
                ));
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
        let resources = keys(self.resources.iter().map(|resource| &resource.key))?;
        keys(self.recipes.iter().map(|recipe| &recipe.key))?;
        let mut specialty_keys = BTreeSet::new();
        for s in &self.specialties {
            if s.teach_minutes == 0 || !specialty_keys.insert(s.key.as_str()) {
                return Err(format!("invalid specialty {}", s.key));
            }
        }
        for p in &self.people {
            if let Some(key) = p
                .specialties
                .iter()
                .find(|k| !specialty_keys.contains(k.as_str()))
            {
                return Err(format!("{} holds unknown specialty {key}", p.name));
            }
        }
        for recipe in &mut self.recipes {
            recipe.specialty_id = match &recipe.specialty {
                Some(key) => Some(
                    self.specialties
                        .iter()
                        .position(|s| &s.key == key)
                        .ok_or_else(|| format!("{} needs unknown specialty {key}", recipe.key))?,
                ),
                None => None,
            };
            recipe.work_room = lookup(&rooms, &recipe.workplace)?;
            recipe.output_item = lookup(&items, &recipe.output)?;
            recipe.output_container = lookup(&containers, &recipe.container)?;
            let output = &self.items[recipe.output_item];
            let container = &self.containers[recipe.output_container];
            let workplace_town = index.districts[recipe.work_room];
            let shelf_batch = output.category != "tool";
            let own_bench = output.category == "tool"
                && output.work_room == Some(recipe.work_room)
                && container.room == Some(recipe.work_room)
                && !recipe.inputs.is_empty();
            // A batch of household goods goes onto a shop shelf in the same
            // settlement; a tool hangs in the cabinet of the room that makes it.
            let on_shelf = shelf_batch
                && output.work_room.is_none()
                && recipe.count > 0
                && !recipe.inputs.is_empty()
                && container
                    .room
                    .is_some_and(|r| index.districts[r] == workplace_town)
                && (container.key.ends_with("-pantry")
                    || container.key.ends_with("-stand")
                    || (container.room == Some(recipe.work_room)
                        && container.key.ends_with("-stores")));
            let bench_spare = output.category == "equipment"
                && output.work_room.is_none()
                && container.room == Some(recipe.work_room)
                && container.key.ends_with("-spares")
                && recipe.count == 1
                && !recipe.inputs.is_empty();
            if container.category != "storage"
                || !(own_bench || on_shelf || bench_spare)
                || (output.category == "tool" && recipe.count != 1)
            {
                return Err(format!("invalid recipe definition for {}", recipe.key));
            }
            let fresh_ok = matches!(output.category.as_str(), "grocery" | "supply");
            let mut input_resources = BTreeSet::new();
            for input in &mut recipe.inputs {
                input.resource_id = lookup(&resources, &input.resource)?;
                let resource = &self.resources[input.resource_id];
                if input.kg == 0
                    || (resource.edible && !fresh_ok)
                    || (!resource.edible && resource.storage_capacity.is_none())
                    || !input_resources.insert(input.resource_id)
                {
                    return Err(format!("invalid recipe input for {}", recipe.key));
                }
            }
        }
        let ingredients = self
            .items
            .iter()
            .map(|item| {
                item.ingredients
                    .iter()
                    .map(|key| lookup(&resources, key))
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect::<Result<Vec<_>, _>>()?;
        for (item, ids) in self.items.iter_mut().zip(ingredients) {
            item.resolved_ingredients = ids;
            if item.category != "meal" && !item.ingredients.is_empty()
                || item
                    .resolved_ingredients
                    .iter()
                    .any(|&id| !self.resources[id].edible)
            {
                return Err(format!("invalid ingredients for {}", item.key));
            }
        }
        for o in &self.objects {
            if !o
                .resolved_meals
                .iter()
                .any(|&m| self.items[m].ingredients.is_empty())
            {
                return Err(format!("{} needs a menu dish that needs no harvest", o.key));
            }
        }
        for item in self.items.iter().filter(|item| item.category == "tool") {
            if item
                .work_room
                .is_some_and(|room| !self.resources.iter().any(|resource| resource.work == room))
            {
                return Err(format!(
                    "tool {} has no matching resource workplace",
                    item.key
                ));
            }
        }
        index.walks = self.build_walks()?;
        index.streets = self.build_streets(&mut index.walks, &index.districts);
        index.crossings =
            self.build_crossings(&index.walks, &index.districts, &mut index.streets)?;
        index.roads_by_town = vec![Vec::new(); self.settlements.len()];
        for (id, street) in index.streets.iter().enumerate() {
            if street.road {
                index.roads_by_town[street.town].push(id);
            }
        }
        index.beds = self.build_beds(&index.walks)?;
        index.larders = vec![None; rooms.len()];
        index.cupboards = vec![None; rooms.len()];
        index.shelves = vec![None; rooms.len()];
        for (id, c) in self.containers.iter().enumerate() {
            let Some(room) = c.room.filter(|_| c.category == "storage") else {
                continue;
            };
            if c.key.ends_with("-larder") {
                index.larders[room] = Some(id);
            } else if c.key.ends_with("-cupboard") {
                index.cupboards[room] = Some(id);
            } else if c.key.ends_with("-stand") || c.key.ends_with("-pantry") {
                index.shelves[room] = Some(id);
            }
        }
        self.index = index;
        self.index_owners();
        self.index.sites = self.resolve_sites();
        self.validate_access()
    }

    /// The workplace whose harvest is done in this outpost room, if any.
    pub fn field_workplace(&self, room: Id, job: Id) -> bool {
        self.resources
            .iter()
            .any(|r| r.field == Some(room) && r.work == job)
    }

    pub fn district(&self, room: Id) -> Id {
        self.index.districts[room]
    }
    /// The ferry terminal that serves this leg between districts, if any.
    pub fn ferry_between(&self, from: Id, to: Id) -> Option<Id> {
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
    /// Clear-weather crossing time of the leg a ferry room serves.
    pub(super) fn ferry_minutes(&self, room: Id) -> u64 {
        self.rooms[room]
            .ferry
            .as_ref()
            .map_or(36, |service| service.minutes)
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
