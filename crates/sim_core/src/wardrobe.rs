use super::*;

impl Sim {
    pub(super) fn worn_outerwear(&self, resident: Id) -> Option<u32> {
        self.things.at(Place::Worn(resident)).next()
    }

    pub(super) fn dress_for_departure(&mut self, resident: Id) {
        let home = self.s.data.people[resident].home;
        let weather = self.weather();
        if self.get(resident).room != home
            || self.worn_outerwear(resident).is_some()
            || weather.celsius > 6
        {
            return;
        }
        let Some(coat) = self.things.at(Place::Room(home)).find_map(|serial| {
            self.thing(serial).filter(|coat| {
                coat.owner == Owner::Person(resident)
                    && coat.user.is_none()
                    && coat.loan.is_none()
                    && coat.left > 0
                    && self
                        .item_of(serial)
                        .is_some_and(|item| item.category == "outerwear")
            })
        }) else {
            return;
        };
        self.set_place(coat.serial, Place::Worn(resident));
        self.log_object(
            resident,
            None,
            "put on",
            coat.serial,
            coat.place,
            ObjectAct::Dressed,
            format!(
                "{} put on their {} before going out in the cold.",
                self.s.data.people[resident].name, coat.name
            ),
        );
    }

    pub(super) fn hang_outerwear(&mut self, resident: Id, home: Id) {
        let Some(serial) = self.worn_outerwear(resident) else {
            return;
        };
        let coat = self.thing(serial).unwrap();
        let left = (coat.left - 1).max(0);
        self.things
            .set::<things::Durability>(serial, |wear| wear.0 = left);
        self.set_place(serial, Place::Room(home));
        let name = &self.s.data.people[resident].name;
        let room = &self.s.data.rooms[home].name;
        self.log_object(
            resident,
            None,
            "hung up",
            serial,
            coat.place,
            if left == 0 {
                ObjectAct::Broke
            } else {
                ObjectAct::Hung
            },
            format!(
                "{name} hung up their {} at {room} ({left} outings left).",
                coat.name
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            .find(|&minute| sim.weather_at(minute).celsius <= 6)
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
