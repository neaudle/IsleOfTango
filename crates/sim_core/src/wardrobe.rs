use super::*;

pub const RAINCOAT: &str = "fogbank-oilskin";
pub(super) const PARKA: &str = "windbreak-poncho";

pub fn garment_worn(left: i32, uses: usize) -> bool {
    left <= uses as i32 / 3
}

pub const UMBRELLA: &str = "folding-umbrella";

impl Sim {
    pub(super) fn rain_exposed(&self, room: Id) -> bool {
        let room = &self.s.data.rooms[room];
        room.outdoor || room.building == "outside"
    }

    fn owns_usable_gear(&self, i: Id, serial: u32) -> bool {
        self.thing(serial).is_some_and(|thing| {
            thing.owner == Owner::Person(i)
                && thing.user.is_none()
                && thing.loan.is_none()
                && thing.left > 0
        }) && !self.spoken_for(serial)
    }

    pub fn open_umbrella(&self, i: Id) -> Option<u32> {
        self.get(i).open_umbrella.filter(|&serial| {
            self.thing(serial).is_some_and(|thing| {
                thing.place == Place::Carried(i)
                    && thing.owner == Owner::Person(i)
                    && thing.loan.is_none()
                    && thing.left > 0
            }) && self
                .item_of(serial)
                .is_some_and(|item| item.key == UMBRELLA)
        })
    }

    fn umbrella_bags(&self, i: Id) -> impl Iterator<Item = Id> + '_ {
        self.s
            .data
            .containers
            .iter()
            .enumerate()
            .filter_map(move |(id, bag)| {
                (bag.owner == Some(i)
                    && bag.room.is_none()
                    && matches!(bag.category.as_str(), "bag" | "backpack"))
                .then_some(id)
            })
    }

    pub(super) fn take_umbrella(&mut self, i: Id, target: Id, duration: u64) {
        let a = self.get(i);
        let now = self.s.clock.now;
        let suitable = |minute| {
            let weather = self.weather_at(minute);
            weather.precip && weather.wind_kmh <= 38
        };
        if !(self.rain_exposed(a.room) || self.rain_exposed(target))
            || self.s.data.people[i].machine.is_some()
            || !suitable(now)
            || self.driving_freight(i, a.room, target)
            || self.riding_service(i)
            || self.s.data.ferry_between(a.room, target).is_some()
            || [a.room, target]
                .into_iter()
                .any(|room| matches!(self.s.data.rooms[room].portal, Portal::Sea))
            || a.carried.is_some()
            || a.order.is_some()
            || a.hunt_cargo.is_some()
            || a.packed.is_some()
            || self
                .carried_things(i)
                .into_iter()
                .any(|serial| !self.item_of(serial).is_some_and(|item| item.pocket))
            || self.wearing_raincoat(i)
        {
            return;
        }
        let umbrella = self
            .umbrella_bags(i)
            .flat_map(|bag| self.things.at(Place::Stored(bag)))
            .find(|&serial| {
                self.owns_usable_gear(i, serial)
                    && self
                        .item_of(serial)
                        .is_some_and(|item| item.key == UMBRELLA)
            });
        let Some(serial) = umbrella else { return };
        // A walk is one action. Keep the umbrella packed if conditions will
        // change before the resident has another chance to put it away.
        if !(now..now + duration).all(suitable) {
            return;
        }
        let from = self.thing(serial).unwrap().place;
        if self.transfer_thing(serial, from, Place::Carried(i), i) {
            self.edit(i).open_umbrella = Some(serial);
            self.log_object(
                i,
                None,
                "opened umbrella",
                serial,
                from,
                ObjectAct::Took,
                format!(
                    "{} opened their umbrella for the walk.",
                    self.s.data.people[i].name
                ),
            );
        }
    }

    pub(super) fn stow_umbrella(&mut self, i: Id, room: Id) {
        let open = self.open_umbrella(i);
        self.edit(i).open_umbrella = None;
        let Some(serial) = open else {
            return;
        };
        let bag = self
            .umbrella_bags(i)
            .find(|&bag| self.container_has_room(bag));
        let from = Place::Carried(i);
        let packed =
            bag.is_some_and(|bag| self.transfer_thing(serial, from, Place::Stored(bag), i));
        if !packed {
            self.set_place(serial, Place::Room(room));
        }
        let where_ = if packed {
            "packed it away"
        } else {
            "set it down"
        };
        self.log_object(
            i,
            None,
            "closed umbrella",
            serial,
            from,
            ObjectAct::Put,
            format!(
                "{} closed their umbrella and {where_}.",
                self.s.data.people[i].name
            ),
        );
    }

    pub(super) fn wearing_raincoat(&self, i: Id) -> bool {
        self.worn_outerwear(i).is_some_and(|serial| {
            self.item_of(serial).is_some_and(|item| {
                item.key == RAINCOAT && !garment_worn(self.thing(serial).unwrap().left, item.uses)
            })
        })
    }

    pub(super) fn worn_outerwear(&self, resident: Id) -> Option<u32> {
        self.things.at(Place::Worn(resident)).next()
    }

    pub(super) fn warm_outerwear(&self, i: Id) -> bool {
        self.worn_outerwear(i).is_some_and(|serial| {
            let coat = self.thing(serial).unwrap();
            self.item_of(serial)
                .is_some_and(|item| !garment_worn(coat.left, item.uses))
        })
    }

    pub(super) fn weather_outerwear(&mut self, i: Id, start: Minute, rain: bool, work: bool) {
        let Some(serial) = self.worn_outerwear(i) else {
            return;
        };
        let now = self.s.clock.now;
        let wear = if rain {
            now / 30 - start / 30
        } else if work {
            now / 60 - start / 60
        } else {
            0
        };
        if wear > 0 {
            self.wear_outerwear(i, serial, wear as i32);
        }
    }

    fn wear_outerwear(&mut self, i: Id, serial: u32, wear: i32) {
        let coat = self.thing(serial).unwrap();
        let uses = self.item_of(serial).unwrap().uses;
        let left = coat.left.saturating_sub(wear).max(0);
        self.things
            .set::<things::Durability>(serial, |value| value.0 = left);
        if coat.left > 0 && left == 0 {
            self.log_object(
                i,
                None,
                "wore out",
                serial,
                coat.place,
                ObjectAct::Broke,
                format!(
                    "{} wore out their {}.",
                    self.s.data.people[i].name, coat.name
                ),
            );
        } else if !garment_worn(coat.left, uses) && garment_worn(left, uses) {
            self.log_object(
                i,
                None,
                "worn thin",
                serial,
                coat.place,
                ObjectAct::Hung,
                format!(
                    "{}'s {} wore thin and gives less shelter.",
                    self.s.data.people[i].name, coat.name
                ),
            );
        }
    }

    fn wardrobe_at_home(&self, i: Id) -> impl Iterator<Item = u32> + '_ {
        let home = self.s.data.people[i].home;
        [
            Some(Place::Room(home)),
            self.cupboard(home).map(Place::Stored),
        ]
        .into_iter()
        .flatten()
        .flat_map(|place| self.things.at(place))
        .filter(move |&serial| {
            self.thing(serial).is_some_and(|thing| {
                thing.owner == Owner::Person(i) && thing.user.is_none() && thing.loan.is_none()
            }) && !self.spoken_for(serial)
        })
    }

    pub(super) fn garment_to_mend(&self, i: Id) -> Option<u32> {
        self.wardrobe_at_home(i)
            .filter_map(|serial| {
                let item = self.item_of(serial)?;
                let coat = self.thing(serial)?;
                (item.category == "outerwear"
                    && !coat.garment_mended
                    && garment_worn(coat.left, item.uses))
                .then_some((coat.left, serial))
            })
            .min()
            .map(|(_, serial)| serial)
    }

    pub(super) fn replacement_outerwear(&self, i: Id, key: &str) -> bool {
        let mut spent = false;
        for serial in self
            .wardrobe_at_home(i)
            .chain(self.things.at(Place::Worn(i)))
            .chain(self.things.at(Place::Carried(i)))
        {
            if self.item_of(serial).is_some_and(|item| item.key == key) {
                if self.thing(serial).unwrap().left > 0 {
                    return false;
                }
                spent = true;
            }
        }
        spent
    }

    pub(super) fn dress_for_departure(&mut self, resident: Id) {
        let home = self.s.data.people[resident].home;
        let weather = self.weather();
        if self.get(resident).room != home || self.worn_outerwear(resident).is_some() {
            return;
        }
        let key = if weather.precip && self.s.data.item_id(RAINCOAT).is_some() {
            RAINCOAT
        } else {
            "windbreak-poncho"
        };
        let coat = [key, "windbreak-poncho"].into_iter().find_map(|key| {
            if key != RAINCOAT && weather.celsius > 6 {
                return None;
            }
            self.wardrobe_at_home(resident)
                .filter(|&serial| self.item_of(serial).is_some_and(|item| item.key == key))
                .filter_map(|serial| self.thing(serial).filter(|coat| coat.left > 0))
                .max_by_key(|coat| (coat.left, std::cmp::Reverse(coat.serial)))
        });
        let Some(coat) = coat else { return };
        self.set_place(coat.serial, Place::Worn(resident));
        self.log_object(
            resident,
            None,
            "put on",
            coat.serial,
            coat.place,
            ObjectAct::Dressed,
            format!(
                "{} put on their {} before going outside.",
                self.s.data.people[resident].name, coat.name
            ),
        );
    }

    pub(super) fn hang_outerwear(&mut self, resident: Id, home: Id) {
        if let Some(serial) = self.worn_outerwear(resident) {
            let coat = self.thing(serial).unwrap();
            self.wear_outerwear(resident, serial, 1);
            let left = self.thing(serial).unwrap().left;
            self.set_place(serial, Place::Room(home));
            let name = &self.s.data.people[resident].name;
            let room = &self.s.data.rooms[home].name;
            self.log_object(
                resident,
                None,
                "hung up",
                serial,
                coat.place,
                ObjectAct::Hung,
                format!(
                    "{name} hung up their {} at {room} ({left} uses left).",
                    coat.name
                ),
            );
        }
        for serial in self.carried_things(resident) {
            if self
                .item_of(serial)
                .is_some_and(|item| item.category == "outerwear")
                && self.owns_usable_gear(resident, serial)
            {
                self.set_place(serial, Place::Room(home));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_gear_uses_owned_objects_and_stows_the_same_umbrella() {
        let mut sim = Sim::new(42, ISLAND);
        let coat_owner = sim
            .s
            .data
            .people
            .iter()
            .find(|p| p.name == "Ada Cho")
            .unwrap()
            .id;
        let (walker, bag, serial) = sim
            .s
            .data
            .containers
            .iter()
            .enumerate()
            .find_map(|(bag, container)| {
                let owner = container.owner?;
                let item = sim.s.data.item_id(UMBRELLA)?;
                let serial = sim
                    .things
                    .at(Place::Stored(bag))
                    .find(|&serial| sim.thing_item(serial) == Some(item))?;
                Some((owner, bag, serial))
            })
            .unwrap();
        let home = sim.s.data.people[walker].home;
        let outside = (0..sim.s.data.rooms.len())
            .find(|&room| {
                room != home
                    && sim.rain_exposed(room)
                    && !matches!(sim.s.data.rooms[room].portal, Portal::Sea)
                    && sim.s.data.ferry_between(home, room).is_none()
            })
            .unwrap();
        let rain = (0..7 * 1440)
            .find(|&minute| {
                let weather = sim.weather_at(minute);
                weather.precip && weather.wind_kmh <= 38
            })
            .unwrap();
        sim.s.clock.now = rain;
        sim.edit(coat_owner).room = sim.s.data.people[coat_owner].home;
        sim.dress_for_departure(coat_owner);
        assert!(sim.wearing_raincoat(coat_owner));

        sim.edit(walker).room = home;
        let held = sim.carried_things(walker);
        for thing in held {
            sim.set_place(thing, Place::Room(home));
        }
        sim.take_umbrella(walker, outside, 1);
        assert_eq!(sim.open_umbrella(walker), Some(serial));
        assert_eq!(sim.thing(serial).unwrap().place, Place::Carried(walker));
        sim.stow_umbrella(walker, home);
        assert_eq!(sim.open_umbrella(walker), None);
        assert_eq!(sim.thing(serial).unwrap().place, Place::Stored(bag));

        sim.s.clock.now = (rain..rain + 7 * 1440)
            .find(|&minute| !sim.weather_at(minute).precip)
            .unwrap();
        sim.take_umbrella(walker, outside, 1);
        assert_eq!(sim.open_umbrella(walker), None);
        assert_eq!(sim.thing(serial).unwrap().place, Place::Stored(bag));

        if let Some(path) = std::env::var_os("ISLE_RAIN_GEAR_TRACE") {
            use std::io::Write;
            let mut trace = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
            for event in &sim.state().events {
                serde_json::to_writer(&mut trace, event).unwrap();
                writeln!(trace).unwrap();
            }
            trace.flush().unwrap();
        }
    }

    #[test]
    fn cold_departure_and_return_keep_the_same_owned_parka() {
        let mut sim = Sim::new(42, ISLAND);
        let ada = sim
            .s
            .data
            .people
            .iter()
            .find(|p| p.name == "Ada Cho")
            .unwrap()
            .id;
        let home = sim.s.data.people[ada].home;
        let cold = (0..7 * 1440)
            .step_by(60)
            .find(|&minute| {
                let weather = sim.weather_at(minute);
                weather.celsius <= 6 && !weather.precip
            })
            .unwrap();
        sim.s.clock.now = cold;
        sim.edit(ada).room = home;
        let coat = sim
            .things_at(Place::Room(home))
            .into_iter()
            .find_map(|serial| {
                sim.thing(serial).filter(|coat| {
                    coat.owner == Owner::Person(ada)
                        && sim
                            .item_of(serial)
                            .is_some_and(|item| item.key == "windbreak-poncho")
                })
            })
            .unwrap();

        sim.dress_for_departure(ada);
        assert_eq!(sim.worn_outerwear(ada), Some(coat.serial));
        assert!(!sim.carried_things(ada).contains(&coat.serial));
        sim.hang_outerwear(ada, home);
        let hung = sim.thing(coat.serial).unwrap();
        assert_eq!(hung.place, Place::Room(home));
        assert_eq!(hung.owner, coat.owner);
        assert_eq!(hung.left, coat.left - 1);

        let visitor = sim
            .s
            .data
            .people
            .iter()
            .find(|p| p.id != ada && p.home != home)
            .unwrap()
            .id;
        sim.set_owner(coat.serial, Owner::Person(visitor));
        sim.dress_for_departure(ada);
        assert_eq!(sim.worn_outerwear(ada), None);
        assert_eq!(sim.thing(coat.serial).unwrap().place, Place::Room(home));
    }
}
