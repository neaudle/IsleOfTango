//! Pocket IDs use the same storage slots as cabinets. A stack portion lives in
//! exactly one slot and a serial's only location is still Place::Stored.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackSize {
    pub length_mm: u64,
    pub mass_g: u64,
    pub volume_ml: u64,
}

impl PackSize {
    const fn new(length_mm: u64, mass_g: u64, volume_ml: u64) -> Self {
        Self {
            length_mm,
            mass_g,
            volume_ml,
        }
    }

    fn add(&mut self, size: Self, count: usize) {
        self.length_mm = self.length_mm.max(size.length_mm);
        self.mass_g = self
            .mass_g
            .saturating_add(size.mass_g.saturating_mul(count as u64));
        self.volume_ml = self
            .volume_ml
            .saturating_add(size.volume_ml.saturating_mul(count as u64));
    }

    fn room_for(self, limit: Self, size: Self) -> usize {
        if size.length_mm > limit.length_mm {
            return 0;
        }
        let mass = limit.mass_g.saturating_sub(self.mass_g) / size.mass_g.max(1);
        let volume = limit.volume_ml.saturating_sub(self.volume_ml) / size.volume_ml.max(1);
        mass.min(volume).min(usize::MAX as u64) as usize
    }

    fn exceeds(self, limit: Self) -> bool {
        self.length_mm > limit.length_mm
            || self.mass_g > limit.mass_g
            || self.volume_ml > limit.volume_ml
    }
}

/// The pouch is sewn inside the main compartment. Its soft shell expands with
/// its contents. The side pocket is separate, outside the main compartment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PocketMount {
    Side(Id),
    Pouch(Id),
    Coat(u32),
    // An older save could already contain items that wouldn't fit today.
    // Give those items a place to be retrieved without allowing new deposits.
    Legacy(Id),
}

impl PocketMount {
    pub(super) fn bag(self) -> Option<Id> {
        match self {
            Self::Side(bag) | Self::Pouch(bag) | Self::Legacy(bag) => Some(bag),
            Self::Coat(_) => None,
        }
    }
}

const COAT_POCKET: PackSize = PackSize::new(180, 700, 650);
const POUCH_SHELL: PackSize = PackSize::new(160, 90, 120);

impl Item {
    fn pack_size(&self) -> PackSize {
        self.size.unwrap_or(match self.category.as_str() {
            "outerwear" => PackSize::new(400, 900, 3000),
            "tool" | "equipment" => PackSize::new(250, 650, 900),
            "meal" | "grocery" => PackSize::new(140, 350, 450),
            _ => PackSize::new(100, 150, 200),
        })
    }
}

fn size_of(data: &Content, item: Option<Id>) -> PackSize {
    item.map_or(PackSize::new(500, 2500, 4000), |id| {
        data.items[id].pack_size()
    })
}

impl Container {
    fn bag(&self) -> bool {
        matches!(self.category.as_str(), "bag" | "backpack")
    }

    fn pocket_limit(&self) -> Option<PackSize> {
        match self.pocket {
            Some(PocketMount::Coat(_)) => Some(COAT_POCKET),
            Some(PocketMount::Side(_)) => Some(PackSize::new(220, 1100, 1250)),
            Some(PocketMount::Pouch(_)) => Some(PackSize::new(155, 450, 480)),
            Some(PocketMount::Legacy(_)) => None,
            None if self.category == "backpack" => Some(PackSize::new(520, 4500, 7200)),
            None if self.category == "bag" => Some(PackSize::new(350, 3500, 5000)),
            None => None,
        }
    }
}

impl State {
    pub(super) fn with_initial_pockets(mut self) -> Self {
        self.initialize_pockets(true);
        self
    }

    fn add_pocket(&mut self, key: String, name: String, capacity: usize, mount: PocketMount) -> Id {
        let id = self.data.containers.len();
        self.data.containers.push(Container {
            key,
            name,
            category: "pocket".into(),
            capacity,
            location: None,
            owner: None,
            room: None,
            pocket: Some(mount),
        });
        self.container_inventory
            .push(vec![ItemStack::default(); self.data.items.len()]);
        id
    }

    pub(super) fn ensure_coat_pocket(&mut self, garment: &ThingRecord) {
        let mount = PocketMount::Coat(garment.serial);
        if self.data.containers.iter().any(|c| c.pocket == Some(mount)) {
            return;
        }
        self.add_pocket(
            format!("coat-pocket-{}", garment.serial),
            format!("{} pocket", garment.name),
            4,
            mount,
        );
    }

    pub(super) fn initialize_pockets(&mut self, fresh: bool) {
        if self.pockets_initialized {
            return;
        }
        for bag in 0..self.data.containers.len() {
            let c = &self.data.containers[bag];
            if !c.bag() {
                continue;
            }
            let (key, name, capacity, backpack) = (
                c.key.clone(),
                c.name.clone(),
                c.capacity,
                c.category == "backpack",
            );
            if backpack {
                self.add_pocket(
                    format!("{key}-side"),
                    format!("{name} side pocket"),
                    4,
                    PocketMount::Side(bag),
                );
                let pouch = self.add_pocket(
                    format!("{key}-pouch"),
                    format!("{name} inner pouch"),
                    3,
                    PocketMount::Pouch(bag),
                );
                if fresh
                    && key == "tao-backpack"
                    && let Some(twine) = self.data.item_id("tarred-twine")
                {
                    self.container_inventory[pouch][twine].count = 1;
                }
            }
            if !fresh
                && (self
                    .saved_pocket_load(bag)
                    .exceeds(self.data.containers[bag].pocket_limit().unwrap())
                    || self.things.iter().any(|r| {
                        r.place == Place::Stored(bag)
                            && r.item
                                .is_some_and(|i| self.data.items[i].category == "outerwear")
                    }))
            {
                let old = self.add_pocket(
                    format!("{key}-legacy"),
                    format!("{name} old packing"),
                    capacity,
                    PocketMount::Legacy(bag),
                );
                self.container_inventory.swap(bag, old);
                for r in &mut self.things {
                    if r.place == Place::Stored(bag) {
                        r.place = Place::Stored(old);
                    }
                }
            }
        }
        self.pockets_initialized = true;
    }

    fn pocket_load(&self, id: Id, objects: impl Fn(Id) -> PackSize) -> PackSize {
        let direct = |id: Id| {
            let mut used = objects(id);
            for (item, slot) in self.container_inventory[id].iter().enumerate() {
                if slot.count > 0 {
                    used.add(size_of(&self.data, Some(item)), slot.count);
                }
            }
            used
        };
        let mut used = direct(id);
        if self.data.containers[id].category == "backpack"
            && let Some(pouch) = self
                .data
                .containers
                .iter()
                .position(|c| c.pocket == Some(PocketMount::Pouch(id)))
        {
            let contents = direct(pouch);
            used.add(POUCH_SHELL, 1);
            // Contents contribute bulk and mass. The shell defines the length
            // of the pouch assembly at the enclosing opening.
            used.add(PackSize::new(0, contents.mass_g, contents.volume_ml), 1);
        }
        used
    }

    fn saved_pocket_load(&self, id: Id) -> PackSize {
        self.pocket_load(id, |pocket| {
            let mut used = PackSize::new(0, 0, 0);
            for r in self
                .things
                .iter()
                .filter(|r| r.place == Place::Stored(pocket))
            {
                used.add(size_of(&self.data, r.item), 1);
            }
            used
        })
    }

    pub(super) fn validate_pockets(&self) -> Result<(), String> {
        let mut mounts = Vec::new();
        for (id, c) in self.data.containers.iter().enumerate() {
            if let Some(mount) = c.pocket {
                if mounts.contains(&mount) {
                    return Err(format!("duplicate pocket mount for {}", c.key));
                }
                mounts.push(mount);
                let valid = match mount {
                    PocketMount::Coat(serial) => {
                        match self.things.iter().find(|r| r.serial == serial) {
                            Some(r) => r
                                .item
                                .is_some_and(|i| self.data.items[i].category == "outerwear"),
                            // Pocket ids are container slots and are never reused.
                            // Once its coat is gone, an empty pocket is just an
                            // unused slot. One that still holds something would
                            // strand what it holds.
                            None => {
                                self.container_inventory
                                    .get(id)
                                    .is_some_and(|stacks| stacks.iter().all(|s| s.count == 0))
                                    && !self.things.iter().any(|r| r.place == Place::Stored(id))
                            }
                        }
                    }
                    PocketMount::Pouch(bag) | PocketMount::Side(bag) => self
                        .data
                        .containers
                        .get(bag)
                        .is_some_and(|c| c.category == "backpack" && c.pocket.is_none()),
                    PocketMount::Legacy(bag) => self
                        .data
                        .containers
                        .get(bag)
                        .is_some_and(|c| c.bag() && c.pocket.is_none()),
                };
                if !valid {
                    return Err(format!("invalid pocket mount for {}", c.key));
                }
            }
            if let Some(limit) = c.pocket_limit()
                && (self.saved_pocket_load(id).exceeds(limit)
                    || self.things.iter().any(|r| {
                        r.place == Place::Stored(id)
                            && r.item
                                .is_some_and(|i| self.data.items[i].category == "outerwear")
                    }))
            {
                return Err(format!("invalid pocket load for {}", c.key));
            }
        }
        Ok(())
    }
}

impl Sim {
    pub(super) fn worn_pocket(&self, resident: Id) -> Option<Id> {
        let mount = PocketMount::Coat(self.worn_outerwear(resident)?);
        self.s
            .data
            .containers
            .iter()
            .position(|c| c.pocket == Some(mount))
    }

    pub(super) fn too_long_for_coat_pocket(&self, item: Option<Id>) -> bool {
        size_of(&self.s.data, item).length_mm > COAT_POCKET.length_mm
    }

    fn pocket_load(&self, id: Id) -> PackSize {
        self.s.pocket_load(id, |pocket| {
            let mut used = PackSize::new(0, 0, 0);
            for serial in self.things.at(Place::Stored(pocket)) {
                used.add(size_of(&self.s.data, self.thing_item(serial)), 1);
            }
            used
        })
    }

    pub(super) fn pocket_room_for(&self, id: Id, item: Option<Id>) -> usize {
        let c = &self.s.data.containers[id];
        if matches!(c.pocket, Some(PocketMount::Legacy(_))) {
            return 0;
        }
        let Some(limit) = c.pocket_limit() else {
            return usize::MAX;
        };
        if item.is_some_and(|i| self.s.data.items[i].category == "outerwear") {
            // Garments with pockets travel on their wearer or in hand.
            return 0;
        }
        let size = size_of(&self.s.data, item);
        let own = self.pocket_load(id).room_for(limit, size);
        if let Some(PocketMount::Pouch(bag)) = c.pocket {
            let extra = PackSize::new(0, size.mass_g, size.volume_ml);
            own.min(
                self.pocket_load(bag)
                    .room_for(self.s.data.containers[bag].pocket_limit().unwrap(), extra),
            )
        } else {
            own
        }
    }

    pub(super) fn pocket_access(&self, resident: Id, mount: PocketMount) -> bool {
        if let Some(bag) = mount.bag() {
            return self.s.data.containers[bag].owner == Some(resident);
        }
        let PocketMount::Coat(serial) = mount else {
            unreachable!()
        };
        self.thing(serial).is_some_and(|coat| {
            coat.owner == Owner::Person(resident)
                && (coat.place == Place::Worn(resident)
                    || coat.place == Place::Carried(resident)
                    || coat.place == Place::Room(self.get(resident).room))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_bag_and_nested_pouch_keep_one_custody_across_resume() {
        let (mut state, agents) = Sim::initial_state(42, VILLAGE);
        let bag = state
            .data
            .containers
            .iter()
            .position(|c| c.key == "eva-backpack")
            .unwrap();
        let owner = state.data.containers[bag].owner.unwrap();
        let bread = state.data.item_id("pantry-bread").unwrap();
        let sledge = state.data.item_id("hand-sledge").unwrap();
        let sledge_uses = state.data.items[sledge].uses as i32;
        let t = state
            .things
            .iter_mut()
            .find(|r| r.item == Some(sledge))
            .unwrap();
        let serial = t.serial;
        t.place = Place::Stored(bag);
        // Out of the refit story, the sledge is an ordinary working tool.
        t.refit = None;
        t.left = sledge_uses;
        state.container_inventory[bag][bread].count = 1;
        let original_count = state.things.len();

        // Reproduce a pre-pocket save, retaining the original bag ID.
        let original_containers = state
            .data
            .containers
            .iter()
            .position(|c| c.pocket.is_some())
            .unwrap();
        state.data.containers.truncate(original_containers);
        state.container_inventory.truncate(original_containers);
        state.data.items[sledge].size = None;
        state.pockets_initialized = false;
        let mut sim = Sim::restore(state, agents).unwrap();
        let Place::Stored(old) = sim.thing(serial).unwrap().place else {
            panic!("lost sledge")
        };
        assert_eq!(
            sim.s.data.containers[old].pocket,
            Some(PocketMount::Legacy(bag))
        );
        let pouch = sim
            .s
            .data
            .containers
            .iter()
            .position(|c| c.pocket == Some(PocketMount::Pouch(bag)))
            .unwrap();
        assert!(sim.take_thing(owner, serial, old));
        assert!(!sim.put_thing(owner, serial, bag));
        assert!(!sim.put_thing(owner, serial, pouch));
        assert_eq!(sim.thing(serial).unwrap().place, Place::Carried(owner));
        assert_eq!(sim.container_item_count(old, bread), Some(1));

        // The pouch expands into the main pocket. Its own limits would let
        // this in, but the main compartment is already close to full.
        let twine = sim.s.data.item_id("tarred-twine").unwrap();
        sim.s.data.items[bread].size = Some(PackSize::new(140, 400, 1380));
        sim.s.container_inventory[bag][bread].count = 5;
        assert!(sim.take_item_from_container(owner, bread, old));
        assert!(!sim.place_item(owner, bread, pouch));
        sim.edit(owner).inventory[twine].count = 1;
        assert!(!sim.place_item(owner, twine, pouch));
        assert_eq!(sim.get(owner).inventory[twine].count, 1);
        assert!(sim.take_item_from_container(owner, bread, bag));
        let twine_size = sim.s.data.items[twine].size;
        sim.s.data.items[twine].size = Some(PackSize::new(100, 451, 200));
        assert!(!sim.place_item(owner, twine, pouch));
        assert_eq!(sim.get(owner).inventory[twine].count, 1);
        sim.s.data.items[twine].size = twine_size;
        assert!(sim.place_item(owner, twine, pouch));
        assert_eq!(sim.get(owner).inventory[twine].count, 0);
        assert_eq!(sim.container_item_count(pouch, twine), Some(1));

        let (state, agents) = sim.snapshot();
        let bytes = serde_json::to_vec(&(state, agents)).unwrap();
        let (state, agents) = serde_json::from_slice(&bytes).unwrap();
        let mut resumed = Sim::restore(state, agents).unwrap();
        assert_eq!(resumed.things().len(), original_count);
        assert_eq!(resumed.thing(serial).unwrap().place, Place::Carried(owner));
        assert!(resumed.take_item_from_container(owner, twine, pouch));
        assert_eq!(resumed.container_item_count(pouch, twine), Some(0));
        assert_eq!(resumed.get(owner).inventory[twine].count, 1);

        let (mut invalid, agents) = resumed.snapshot();
        invalid.data.containers[pouch].pocket = Some(PocketMount::Pouch(pouch));
        assert!(Sim::restore(invalid, agents).is_err());
    }
}
