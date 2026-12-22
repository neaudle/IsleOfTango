use super::*;

pub const RAINCOAT: &str = "fogbank-oilskin";
pub(super) const PARKA: &str = "windbreak-poncho";
/// The one shop that keeps a coat rail: Lin Oka's Market at the Bay. A coat
/// is bought there, paid to the shopkeeper, or not at all.
pub const OUTFITTER: &str = "bay-market";
/// The outfitter's rail, one of each label and size. The original two come
/// first so older seeds keep their stock order. A sold piece is not
/// restocked yet, so a size that sells out stays out.
pub const RAIL_OUTERWEAR: [&str; 5] = [
    RAINCOAT,
    PARKA,
    "tidewalk-shell",
    "saltmarsh-smock",
    "ridgeline-broad-parka",
];

pub fn garment_worn(left: i32, uses: usize) -> bool {
    left <= uses as i32 / 3
}

/// A garment past saving: spent, or worn thin again after its one patch.
/// Its owner keeps wearing it while it has any use left, but wants another.
pub fn garment_past_mending(left: i32, uses: usize, mended: bool) -> bool {
    left <= 0 || (mended && garment_worn(left, uses))
}

pub const UMBRELLA: &str = "folding-umbrella";

/// The weather a piece of outerwear is for, from its authored cut.
pub fn shelter(item: &Item) -> Option<&str> {
    item.garment.as_ref().map(|g| g.shelter.as_str())
}

/// How much tail a body has or a garment leaves room for.
fn tail_size(tail: &str) -> u8 {
    match tail {
        "thick" => 2,
        "slender" => 1,
        _ => 0,
    }
}

/// Why a garment does not fit this resident, in plain words, or `None` when
/// it does. Fit comes from the resident's authored frame and the body plan's
/// tail and stance, never from the species name alone.
pub fn misfit(person: &Person, body: &Body, garment: &Garment) -> Option<String> {
    let stature: &str = if person.stature.is_empty() {
        "middle"
    } else {
        person.stature.as_str()
    };
    let build: &str = if person.build.is_empty() {
        "middle"
    } else {
        person.build.as_str()
    };
    let cut = &garment.cut;
    if !garment.statures.is_empty() && !garment.statures.iter().any(|s| s == stature) {
        return Some(match stature {
            "short" => format!("the {cut} drags on a short frame"),
            "tall" => format!("the {cut} rides up on a tall frame"),
            _ => format!("the {cut} is not cut for a {stature} frame"),
        });
    }
    if !garment.builds.is_empty() && !garment.builds.iter().any(|b| b == build) {
        return Some(match build {
            "broad" => format!("the {cut} binds across a broad back"),
            "narrow" => format!("the {cut} hangs off narrow shoulders"),
            _ => format!("the {cut} is not cut for a {build} build"),
        });
    }
    if tail_size(&body.tail) > tail_size(&garment.tail) {
        return Some(if tail_size(&garment.tail) == 0 {
            format!("the {cut} has no opening for a {} tail", body.tail)
        } else {
            format!(
                "the {cut}'s tail slit is too tight for a {} tail",
                body.tail
            )
        });
    }
    if body.stance == "digitigrade" && !garment.digitigrade {
        return Some(format!("the {cut}'s hem catches on digitigrade heels"));
    }
    None
}

impl Sim {
    pub(super) fn rain_exposed(&self, room: Id) -> bool {
        let room = &self.s.data.rooms[room];
        (room.outdoor || room.building == "outside") && room.key != "kitt-ferry"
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
                shelter(item) == Some("rain")
                    && !garment_worn(self.thing(serial).unwrap().left, item.uses)
            })
        })
    }

    /// Why this resident cannot wear the item, or `None` when it fits.
    pub fn garment_misfit(&self, i: Id, item: &Item) -> Option<String> {
        let garment = item.garment.as_ref()?;
        let person = &self.s.data.people[i];
        misfit(person, &self.s.data.bodies[person.body], garment)
    }

    /// Pick one garment from fitting `candidates` by this resident's taste,
    /// with the reasons that decided it. Taste is personal colour, fabric and
    /// brand, the brand their friend wears, hard wear for work out in the
    /// weather and, when `money` is given, a cheaper choice on a thin purse.
    pub(super) fn garment_by_taste(
        &self,
        i: Id,
        candidates: &[u32],
        money: Option<u64>,
    ) -> Option<(u32, Vec<String>)> {
        let p = &self.s.data.people[i];
        let looks = |serial: u32| {
            let item = self.item_of(serial)?;
            Some((item, item.garment.as_ref()?))
        };
        let toughest = candidates
            .iter()
            .filter_map(|&c| self.item_of(c).map(|item| item.uses))
            .max()
            .unwrap_or(0);
        let cheapest = candidates
            .iter()
            .filter_map(|&c| self.item_of(c).map(|item| item.price.max(1)))
            .min()
            .unwrap_or(1);
        let dearest = candidates
            .iter()
            .filter_map(|&c| self.item_of(c).map(|item| item.price.max(1)))
            .max()
            .unwrap_or(1);
        let friend_brands: Vec<&str> = if p.friend == i {
            vec![]
        } else {
            self.things
                .at(Place::Worn(p.friend))
                .chain(self.wardrobe_at_home(p.friend))
                .filter_map(|serial| looks(serial).map(|(_, g)| g.brand.as_str()))
                .collect()
        };
        let outdoor_work = self.rain_exposed(p.job);
        let distinct = |pick: fn(&Garment) -> &str| {
            let mut seen: Vec<&str> = candidates
                .iter()
                .filter_map(|&c| looks(c).map(|(_, g)| pick(g)))
                .collect();
            seen.sort();
            seen.dedup();
            seen.len() > 1
        };
        let score = |serial: u32| -> (i32, Vec<String>) {
            let Some((item, g)) = looks(serial) else {
                return (i32::MIN, vec![]);
            };
            let mut points = 0;
            let mut why = vec![];
            if candidates.len() > 1 {
                if !p.favorite_colour.is_empty() && g.colour == p.favorite_colour {
                    points += 3;
                    why.push(format!("{} is their colour", g.colour));
                }
                if !p.favorite_fabric.is_empty() && g.fabric == p.favorite_fabric {
                    points += 2;
                    why.push(format!("they like {}", g.fabric));
                }
                if !p.favorite_brand.is_empty() && g.brand == p.favorite_brand {
                    points += 2;
                    why.push(format!("they trust {}", g.brand));
                }
                if distinct(|g| g.brand.as_str()) && friend_brands.contains(&g.brand.as_str()) {
                    points += 1;
                    why.push(format!(
                        "{} wears {}",
                        self.s.data.people[p.friend].name, g.brand
                    ));
                }
                if outdoor_work && item.uses == toughest && distinct(|g| g.fabric.as_str()) {
                    points += 2;
                    why.push(format!("{} wears hard out in the weather", g.fabric));
                }
                if let Some(money) = money
                    && money < 2 * dearest
                    && item.price.max(1) == cheapest
                    && cheapest < dearest
                {
                    points += 2;
                    why.push(format!("it is the cheaper one on {money} to spend"));
                }
            }
            (points, why)
        };
        candidates
            .iter()
            .map(|&serial| {
                let (points, why) = score(serial);
                let thing = self.thing(serial);
                let price = self.item_of(serial).map_or(0, |item| item.price);
                let fresh = thing.as_ref().map_or(0, |t| t.left);
                // Dressing prefers a sound garment; buying, the lower price on a tie.
                let tie = if money.is_some() {
                    -(price as i32)
                } else {
                    fresh
                };
                ((points, tie, std::cmp::Reverse(serial)), why)
            })
            .max_by(|a, b| a.0.cmp(&b.0))
            .map(|((_, _, std::cmp::Reverse(serial)), why)| (serial, why))
    }

    /// The outfitter's room and its rail, when the island has one.
    pub fn outfitter_rail(&self) -> Option<(Id, Id)> {
        let room = self.s.data.rooms.iter().position(|r| r.key == OUTFITTER)?;
        Some((room, self.shelf(room)?))
    }

    fn outfitter_name(&self) -> String {
        self.outfitter_rail().map_or("shop".into(), |(room, _)| {
            self.s.data.rooms[room].name.clone()
        })
    }

    /// Whether the outfitter's rail holds a coat for the same weather as
    /// `key` cut to fit this resident right now.
    pub(super) fn outfitter_fits(&self, i: Id, key: &str) -> bool {
        let (Some((_, rail)), Some(item)) = (self.outfitter_rail(), self.s.data.item_id(key))
        else {
            return false;
        };
        self.garment_stock(rail, item, Some(i)).next().is_some()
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

    /// True when the resident keeps outerwear for the same weather as `key`
    /// but none of it is both serviceable and a fit: a worn-out coat, one
    /// worn thin again after its patch, or one that never fitted. A resident
    /// who owns none for that weather is not shopping for it.
    pub(super) fn replacement_outerwear(&self, i: Id, key: &str) -> bool {
        let Some(wanted) = self
            .s
            .data
            .item_id(key)
            .and_then(|k| shelter(&self.s.data.items[k]))
        else {
            return false;
        };
        let mut owned = false;
        for serial in self
            .wardrobe_at_home(i)
            .chain(self.things.at(Place::Worn(i)))
            .chain(self.things.at(Place::Carried(i)))
        {
            let Some(item) = self.item_of(serial) else {
                continue;
            };
            if shelter(item) != Some(wanted) {
                continue;
            }
            owned = true;
            let coat = self.thing(serial).unwrap();
            if !garment_past_mending(coat.left, item.uses, coat.garment_mended)
                && self.garment_misfit(i, item).is_none()
            {
                return false;
            }
        }
        owned
    }

    pub(super) fn dress_for_departure(&mut self, resident: Id) {
        let home = self.s.data.people[resident].home;
        let weather = self.weather();
        if self.get(resident).room != home || self.worn_outerwear(resident).is_some() {
            return;
        }
        // Rain first; a cold coat still keeps off some rain when it is cold.
        let mut needs = vec![];
        if weather.precip {
            needs.push("rain");
        }
        if weather.celsius <= 6 {
            needs.push("cold");
        }
        for need in needs {
            let owned: Vec<u32> = self
                .wardrobe_at_home(resident)
                .filter(|&serial| {
                    self.item_of(serial)
                        .is_some_and(|item| shelter(item) == Some(need))
                        && self.thing(serial).is_some_and(|coat| coat.left > 0)
                })
                .collect();
            let fitting: Vec<u32> = owned
                .iter()
                .copied()
                .filter(|&serial| {
                    self.item_of(serial)
                        .is_some_and(|item| self.garment_misfit(resident, item).is_none())
                })
                .collect();
            // A sound coat beats a thin one whatever the taste, so a new
            // purchase goes on ahead of the patched coat it replaced.
            let sound: Vec<u32> = fitting
                .iter()
                .copied()
                .filter(|&serial| {
                    let coat = self.thing(serial).unwrap();
                    !garment_worn(coat.left, self.item_of(serial).unwrap().uses)
                })
                .collect();
            let choose = if sound.is_empty() { &fitting } else { &sound };
            if let Some((serial, mut why)) = self.garment_by_taste(resident, choose, None) {
                let coat = self.thing(serial).unwrap();
                let uses = self.item_of(serial).unwrap().uses;
                if garment_worn(coat.left, uses) {
                    why.push(if coat.garment_mended {
                        "worn thin again through its patch".to_string()
                    } else {
                        "worn thin".to_string()
                    });
                    // Making do: say what the rail would have to hold for
                    // this resident to stop wearing it.
                    if garment_past_mending(coat.left, uses, coat.garment_mended)
                        && let Some(key) = self.item_of(serial).map(|item| item.key.clone())
                        && !self.outfitter_fits(resident, &key)
                    {
                        why.push(format!(
                            "no {need} coat in their size on the {} rail",
                            self.outfitter_name()
                        ));
                    }
                }
                self.set_place(serial, Place::Worn(resident));
                let name = &self.s.data.people[resident].name;
                let because = if why.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", why.join("; "))
                };
                self.log_object(
                    resident,
                    None,
                    "put on",
                    serial,
                    coat.place,
                    ObjectAct::Dressed,
                    format!(
                        "{name} put on their {} before going outside{because}.",
                        coat.name
                    ),
                );
                return;
            }
            // Owned, but nothing fits: the coat stays on its hook. Say so the
            // first time, so an observer can see why this resident goes without.
            for serial in owned {
                let said = self
                    .s
                    .history
                    .of_object(serial)
                    .any(|m| m.actor == resident && m.what == "objects/left unworn");
                if said {
                    continue;
                }
                let item = self.item_of(serial).unwrap();
                let why = self.garment_misfit(resident, item).unwrap_or_default();
                let coat = self.thing(serial).unwrap();
                let name = &self.s.data.people[resident].name;
                let weather = if need == "rain" { "rain" } else { "cold" };
                self.log_object(
                    resident,
                    None,
                    "left unworn",
                    serial,
                    coat.place,
                    ObjectAct::Hung,
                    format!(
                        "{name} left their {} on the hook and went out into the {weather} without it: {why}.",
                        coat.name
                    ),
                );
            }
        }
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
        let named = |sim: &Sim, name: &str| {
            sim.s
                .data
                .people
                .iter()
                .find(|p| p.name == name)
                .unwrap()
                .id
        };
        let joy = named(&sim, "Joy Lim");
        let home = sim.s.data.people[joy].home;
        let cold = (0..7 * 1440)
            .step_by(60)
            .find(|&minute| {
                let weather = sim.weather_at(minute);
                weather.celsius <= 6 && !weather.precip
            })
            .unwrap();
        sim.s.clock.now = cold;
        sim.edit(joy).room = home;
        let parka_of = |sim: &Sim, who: Id| {
            let home = sim.s.data.people[who].home;
            sim.things_at(Place::Room(home))
                .into_iter()
                .find_map(|serial| {
                    sim.thing(serial).filter(|coat| {
                        coat.owner == Owner::Person(who)
                            && sim.item_of(serial).is_some_and(|item| item.key == PARKA)
                    })
                })
                .unwrap()
        };
        let coat = parka_of(&sim, joy);

        sim.dress_for_departure(joy);
        assert_eq!(sim.worn_outerwear(joy), Some(coat.serial));
        assert!(!sim.carried_things(joy).contains(&coat.serial));
        sim.hang_outerwear(joy, home);
        let hung = sim.thing(coat.serial).unwrap();
        assert_eq!(hung.place, Place::Room(home));
        assert_eq!(hung.owner, coat.owner);
        assert_eq!(hung.left, coat.left - 1);

        let visitor = sim
            .s
            .data
            .people
            .iter()
            .find(|p| p.id != joy && p.home != home)
            .unwrap()
            .id;
        sim.set_owner(coat.serial, Owner::Person(visitor));
        sim.dress_for_departure(joy);
        assert_eq!(sim.worn_outerwear(joy), None);
        assert_eq!(sim.thing(coat.serial).unwrap().place, Place::Room(home));

        // Control: the same parka cut on Ada's broad, thick-tailed frame stays
        // on the hook, and the reason is said once.
        let ada = named(&sim, "Ada Cho");
        let theirs = parka_of(&sim, ada);
        sim.edit(ada).room = sim.s.data.people[ada].home;
        sim.dress_for_departure(ada);
        sim.dress_for_departure(ada);
        assert_eq!(sim.worn_outerwear(ada), None);
        let said: Vec<_> = sim
            .history()
            .of_object(theirs.serial)
            .filter(|m| m.what == "objects/left unworn")
            .collect();
        assert_eq!(said.len(), 1);
        assert!(said[0].detail.contains("broad back"), "{}", said[0].detail);
    }
}
