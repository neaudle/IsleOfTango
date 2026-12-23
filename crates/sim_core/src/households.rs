//! Homes and shops as places that hold things.
//!
//! Every home has a larder (food and household stores, counted) and a
//! cupboard (equipment, one object each). Every settlement's reserve shop has
//! a shelf. The containers are generated from the roster of homes so a new
//! household brings its own, and are stocked at the start from the seed;
//! afterwards stock only moves by what residents and workplaces do with it.

use super::*;

pub(super) const LARDER: usize = 32;
pub(super) const CUPBOARD: usize = 24;

/// What every kitchen starts from, in the order stock is drawn.
const STAPLES: [&str; 5] = [
    "smoked-fish",
    "dried-kelp",
    "berry-preserve",
    "rye-flour",
    "coarse-salt",
];
const STORES: [&str; 4] = ["stove-wood", "lye-soap", "tarred-twine", "tool-oil"];
/// Equipment and the chance in a hundred that a household owns one.
const EQUIPMENT: [(&str, u64); 5] = [
    ("cooking-pot", 90),
    ("straw-broom", 85),
    ("wash-basin", 70),
    ("mending-kit", 40),
    ("whetstone", 30),
];

impl Content {
    pub fn favorite_dish(&self, who: Id, resident: &Agent) -> Option<Id> {
        self.people[who]
            .favorite_meal
            .as_deref()
            .and_then(|key| self.item_id(key))
            .or(resident.learned_favorite)
            .filter(|&item| {
                self.items
                    .get(item)
                    .is_some_and(|dish| dish.category == "meal")
            })
    }

    pub fn item_id(&self, key: &str) -> Option<Id> {
        self.items.iter().position(|i| i.key == key)
    }

    /// Give every home a larder and a cupboard, and every settlement's shop a
    /// shelf. Keys are `<room>-larder`, `<room>-cupboard`, `<room>-stand`.
    pub(super) fn add_households(&mut self) {
        let mut homes: Vec<Id> = self.people.iter().map(|p| p.home).collect();
        homes.sort();
        homes.dedup();
        // Offer the vacant bedroom the same storage as an occupied home.
        homes.extend(self.rooms.iter().enumerate().filter_map(|(id, room)| {
            (room.key == room_move::BEDROOM && !self.people.iter().any(|p| p.home == id))
                .then_some(id)
        }));
        let mut shops: Vec<Id> = self
            .index
            .towns
            .iter()
            .map(|t| self.objects[t.backup].room)
            .collect();
        shops.sort();
        let add = |this: &mut Content, room: Id, suffix: &str, label: &str, capacity: usize| {
            let key = format!("{}-{suffix}", this.rooms[room].key);
            if this.containers.iter().any(|c| c.key == key) {
                return;
            }
            this.containers.push(Container {
                name: format!("{} {label}", this.rooms[room].name),
                key,
                category: "storage".into(),
                capacity,
                location: Some(this.rooms[room].key.clone()),
                owner: None,
                room: None,
                pocket: None,
            });
        };
        for home in homes {
            add(self, home, "larder", "larder", LARDER);
            add(self, home, "cupboard", "cupboard", CUPBOARD);
        }
        for shop in shops {
            let has_shelf = self.containers.iter().any(|c| {
                c.location.as_deref() == Some(self.rooms[shop].key.as_str())
                    && (c.key.ends_with("-pantry") || c.key.ends_with("-stand"))
            });
            if !has_shelf {
                add(self, shop, "stand", "shelf", 48);
            }
        }
    }
}

impl Sim {
    /// The people who live in a home room.
    pub fn household(&self, home: Id) -> Vec<Id> {
        self.active_residents()
            .filter(|p| p.home == home && p.machine.is_none())
            .map(|p| p.id)
            .collect()
    }
    pub fn larder(&self, room: Id) -> Option<Id> {
        self.s.data.index.larders.get(room).copied().flatten()
    }
    pub fn cupboard(&self, room: Id) -> Option<Id> {
        self.s.data.index.cupboards.get(room).copied().flatten()
    }
    pub fn shelf(&self, room: Id) -> Option<Id> {
        self.s.data.index.shelves.get(room).copied().flatten()
    }
    pub fn upkeep(&self, room: Id) -> Upkeep {
        self.s.upkeep.get(&room).copied().unwrap_or_default()
    }
    pub(super) fn soil(&mut self, room: Id, dirt: i32, dishes: i32) {
        let u = self.s.upkeep.entry(room).or_default();
        u.dirt = (u.dirt + dirt).clamp(0, 100);
        u.dishes = (u.dishes + dishes).clamp(0, 30);
    }
    /// Units of a stackable good in a home's larder and cupboard.
    /// Food gone off in the larder is not stock (`freshness.rs`).
    pub fn stores_of(&self, home: Id, item: Id) -> usize {
        [self.larder(home), self.cupboard(home)]
            .into_iter()
            .flatten()
            .map(|c| self.fresh_in(c, item))
            .sum()
    }
    /// Portions of cooked food a home has ready.
    pub fn meals_ready(&self, home: Id) -> usize {
        let Some(l) = self.larder(home) else {
            return 0;
        };
        self.s.container_inventory[l]
            .iter()
            .zip(&self.s.data.items)
            .enumerate()
            .filter(|(_, (slot, item))| item.category == "meal" && slot.count > 0)
            .map(|(k, _)| self.fresh_in(l, k))
            .sum()
    }
    /// A neutral choice for jobs like packing a potluck: fullest serving first.
    pub(super) fn larder_meal(&self, home: Id) -> Option<Id> {
        self.larder_choice(home, None)
    }

    pub(super) fn favorite_meal(&self, i: Id) -> Option<Id> {
        self.s.data.favorite_dish(i, self.get(i))
    }

    pub(super) fn larder_meal_for(&self, i: Id, home: Id) -> Option<Id> {
        self.larder_choice(home, self.favorite_meal(i))
    }

    /// Never substitutes a preference for a portion that is not actually in
    /// stock, and never offers one that has gone off. A dish that has sat a
    /// day is eaten up before a favourite (`freshness.rs`).
    pub(super) fn larder_choice(&self, home: Id, preferred: Option<Id>) -> Option<Id> {
        let l = self.larder(home)?;
        self.s.container_inventory[l]
            .iter()
            .zip(&self.s.data.items)
            .enumerate()
            .filter(|(k, (slot, item))| {
                slot.count > 0 && item.category == "meal" && self.fresh_in(l, *k) > 0
            })
            .max_by_key(|(k, (_, item))| {
                (
                    self.eat_first(l, *k),
                    // A pot that burnt on is passed over for another dish.
                    !self.next_portion_scorched(l, *k),
                    Some(*k) == preferred,
                    item.hunger,
                    std::cmp::Reverse(*k),
                )
            })
            .map(|(k, _)| k)
    }

    /// The opening stock of every home and shop, from the seed alone.
    pub(super) fn stock_households(
        data: &Content,
        seed: u64,
        stacks: &mut [Vec<ItemStack>],
        things: &mut Vec<ThingRecord>,
    ) {
        let implement = data.implement_kind();
        let id = |key: &str| data.item_id(key).expect("household item authored");
        let mut homes: Vec<Id> = data.people.iter().map(|p| p.home).collect();
        homes.sort();
        homes.dedup();
        let spawn = |things: &mut Vec<ThingRecord>, item: Id, owner: Owner, c: Id| {
            things.push(ThingRecord {
                serial: things.len() as u32,
                kind: implement,
                name: data.items[item].name.clone(),
                left: data.items[item].uses as i32,
                defects: vec![],
                place: Place::Stored(c),
                user: None,
                item: Some(item),
                owner,
                loan: None,
                handler: None,
                refit: None,
                garment_mended: false,
            });
        };
        for home in homes {
            let (Some(larder), Some(cupboard)) =
                (data.index.larders[home], data.index.cupboards[home])
            else {
                continue;
            };
            let size = data.people.iter().filter(|p| p.home == home).count();
            for (k, &key) in STAPLES.iter().enumerate() {
                let n = (draw(seed, home, 700 + k as u64) % 3) as usize + size.min(2) - 1;
                if key != "coarse-salt" || data.rooms[home].key != "alder-sill-house" {
                    stacks[larder][id(key)].count = n.min(4);
                }
            }
            for (k, key) in STORES.iter().enumerate() {
                stacks[cupboard][id(key)].count =
                    (draw(seed, home, 800 + k as u64) % 3) as usize + 1;
            }
            for (k, (key, chance)) in EQUIPMENT.iter().enumerate() {
                if draw(seed, home, 900 + k as u64) % 100 < *chance {
                    spawn(things, id(key), Owner::Household(home), cupboard);
                }
            }
        }
        for (room, shelf) in data.index.shelves.iter().enumerate() {
            let Some(shelf) = *shelf else { continue };
            // The island store shelf starts empty and receives salt by ferry.
            if data.rooms[room].key == supply::ISLAND_STORE {
                continue;
            }
            for key in STAPLES {
                // Alder's pantry sells staples. Curing salt comes from the Bay.
                if key != "coarse-salt" || data.rooms[room].key != "alder-pantry" {
                    stacks[shelf][id(key)].count += 3;
                }
            }
            for key in STORES {
                stacks[shelf][id(key)].count += 2;
            }
            // Only the outfitter keeps a coat rail: one of each label and
            // size, so residents of different frames and tastes choose from
            // the same stock and a sold size is really gone.
            if data.rooms[room].key == wardrobe::OUTFITTER {
                for key in wardrobe::RAIL_OUTERWEAR {
                    if let Some(item) = data.item_id(key) {
                        spawn(things, item, Owner::Workplace(room), shelf);
                    }
                }
            }
            for (key, _) in EQUIPMENT {
                spawn(
                    things,
                    id(key),
                    Owner::Workplace(data.containers[shelf].room.unwrap()),
                    shelf,
                );
            }
        }
    }
}
