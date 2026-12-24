//! Laundry uses the wash-house tank and keeps each garment's serial and owner.

use super::*;

pub(crate) const WASH: &str = "wash clothes";
pub(crate) const COLLECT: &str = "collect dry clothes";
const WASH_MINUTES: Minute = 20;
const DIRTY: u8 = 24;
/// Days before anyone says a second quiet word about washing to someone.
const WORD_LASTS: u64 = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Soil {
    pub dirt: u8,
    pub odour: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Laundry {
    pub owner: Id,
    pub serial: u32,
    pub washed_at: Minute,
    pub dry_at: Minute,
    pub sheltered: bool,
}

impl Sim {
    pub fn garment_soil(&self, serial: u32) -> Soil {
        self.s
            .wash_house
            .soil
            .get(&serial)
            .copied()
            .unwrap_or_default()
    }

    pub fn laundry(&self) -> impl Iterator<Item = Laundry> + '_ {
        self.s.wash_house.laundry.values().copied().filter(|load| {
            self.thing(load.serial).is_some_and(|coat| {
                coat.owner == Owner::Person(load.owner)
                    && self
                        .wash_house_room()
                        .is_some_and(|room| coat.place == Place::Room(room))
            })
        })
    }

    pub(super) fn laundry_water(&self, room: Id) -> bool {
        self.copper_hot() && self.wastewater_room_open(room) && self.s.wash_house.water.tank > 0
    }

    pub(crate) fn soil_clothes(&mut self, i: Id, act: Act, start: Minute, rain: bool) {
        let now = self.s.clock.now;
        let hauling = act == Travel && self.get(i).carried.is_some();
        let effort = if act == Work || hauling {
            now / 15 - start / 15
        } else {
            0
        };
        let mud = if rain && act == Travel {
            now / 10 - start / 10
        } else {
            0
        };
        if effort + mud == 0 {
            return;
        }
        if effort > 0 && self.s.data.people[i].machine.is_none() {
            let odour = self.s.wash_house.personal_odour.entry(i).or_default();
            *odour = (u64::from(*odour) + effort).min(40) as u8;
        }
        let worn: Vec<_> = self
            .things
            .at(Place::Worn(i))
            .filter(|&serial| {
                self.item_of(serial).is_some_and(|item| {
                    item.category == "outerwear" || item.key == crate::trends::NECKERCHIEF
                })
            })
            .collect();
        for serial in worn {
            let soil = self.s.wash_house.soil.entry(serial).or_default();
            soil.dirt = (u64::from(soil.dirt) + effort + mud * 2).min(100) as u8;
            soil.odour = (u64::from(soil.odour) + effort + mud).min(100) as u8;
        }
    }

    /// The household wash takes the coats along with the linen: whatever the
    /// household is wearing or has hanging at home comes out clean. Without
    /// this only the Kittiwake wash house ever cleaned a garment, and the
    /// rest of the island wore the same smell for good.
    pub(crate) fn launder_household(&mut self, home: Id) {
        let serials: Vec<u32> = self
            .household(home)
            .into_iter()
            .flat_map(|j| {
                self.things
                    .at(Place::Worn(j))
                    .chain(self.wardrobe_at_home(j))
                    .collect::<Vec<_>>()
            })
            .filter(|&serial| !self.garment_in_laundry(serial))
            .collect();
        for serial in serials {
            self.s.wash_house.soil.remove(&serial);
        }
    }

    /// A wash at home, in the bathroom or at the basin, takes the day's work
    /// off the skin as a soak does.
    pub(crate) fn wash_off(&mut self, i: Id) {
        self.s.wash_house.personal_odour.remove(&i);
    }

    pub(crate) fn washing_clothes(&self, i: Id) -> bool {
        self.s
            .wash_house
            .laundry
            .get(&i)
            .is_some_and(|load| self.s.clock.now < load.washed_at)
    }

    pub(crate) fn garment_in_laundry(&self, serial: u32) -> bool {
        self.s
            .wash_house
            .laundry
            .values()
            .any(|load| load.serial == serial)
    }

    fn laundry_station_free(&self) -> bool {
        !self.laundry().any(|load| self.s.clock.now < load.washed_at)
    }

    fn dirty_coat(&self, i: Id, at_home: bool) -> Option<u32> {
        self.things
            .at(Place::Worn(i))
            .chain(self.things.at(Place::Carried(i)))
            .chain(self.wardrobe_at_home(i).filter(|_| at_home))
            .filter(|&serial| {
                self.item_of(serial)
                    .is_some_and(|item| item.category == "outerwear")
                    && self.thing(serial).is_some_and(|coat| {
                        coat.owner == Owner::Person(i)
                            && coat.left > 0
                            && coat.loan.is_none()
                            && coat.user.is_none()
                    })
                    && !self.spoken_for(serial)
                    && self.garment_soil(serial).dirt >= DIRTY
            })
            .max_by_key(|&serial| (self.garment_soil(serial).dirt, std::cmp::Reverse(serial)))
    }

    pub(crate) fn laundry_offer(&self, i: Id, provider: &str) -> Option<(Id, i32)> {
        let room = self.wash_house_room()?;
        let a = self.get(i);
        let now = self.s.clock.now;
        if a.hunger > 300 || a.fatigue > 780 || self.on_shift(i) {
            return None;
        }
        let load = self.s.wash_house.laundry.get(&i);
        let score = match (provider, load) {
            (COLLECT, Some(load))
                if now >= load.dry_at
                    && self.wastewater_room_open(room)
                    && self.can_hold(i, load.serial) =>
            {
                190
            }
            (WASH, None) if self.laundry_water(room) && self.laundry_station_free() => {
                let coat = self.dirty_coat(i, a.room == self.s.data.people[i].home)?;
                165 + i32::from(self.garment_soil(coat).dirt)
            }
            _ => return None,
        };
        self.s.data.route_for(i, a.room, room)?;
        let walk = self.travel_minutes(i, a.room, room);
        (provider == COLLECT || now % 1440 + walk + WASH_MINUTES < CLOSES)
            .then_some((room, score - walk as i32))
    }

    pub(crate) fn note_laundry_shortage(&mut self, i: Id) {
        let now = self.s.clock.now;
        let day = now / 1440;
        if !(15 * 60..CLOSES - WASH_MINUTES).contains(&(now % 1440))
            || self.on_shift(i)
            || self.s.wash_house.laundry_postponed.get(&i) == Some(&day)
            || self.s.wash_house.laundry.contains_key(&i)
        {
            return;
        }
        let here = self.get(i).room;
        if self
            .dirty_coat(i, here == self.s.data.people[i].home)
            .is_none()
        {
            return;
        }
        let Some(room) = self.wash_house_room() else {
            return;
        };
        if self.laundry_water(room)
            || !self.wastewater_room_open(room)
            || self.s.data.route_for(i, here, room).is_none()
            || self.travel_minutes(i, here, room) > 35
        {
            return;
        }
        self.record_laundry_delay(i);
    }

    fn record_laundry_delay(&mut self, i: Id) {
        let day = self.s.clock.now / 1440;
        if self.s.wash_house.laundry_postponed.insert(i, day) == Some(day) {
            return;
        }
        self.log(
            i,
            "wash house",
            "laundry postponed",
            None,
            format!(
                "{} kept their laundry for later. There was no hot wash water available.",
                self.s.data.people[i].name
            ),
            Payload::WashHouse { tubs: 0 },
            vec![],
        );
    }

    pub(crate) fn pack_laundry(&mut self, i: Id, plan: &Plan) {
        if !plan.why.as_ref().is_some_and(|why| why.provider == WASH)
            || self.get(i).room != self.s.data.people[i].home
        {
            return;
        }
        if let Some(serial) = self.dirty_coat(i, true) {
            let from = self.thing(serial).unwrap().place;
            if matches!(from, Place::Room(_) | Place::Stored(_)) {
                self.transfer_thing(serial, from, Place::Carried(i), i);
            }
        }
    }

    pub(crate) fn arrive_for_laundry(&mut self, i: Id, plan: &Plan) -> bool {
        let Some(why) = plan
            .why
            .as_ref()
            .filter(|why| [WASH, COLLECT].contains(&why.provider.as_str()))
        else {
            return false;
        };
        let room = plan.to;
        let now = self.s.clock.now;
        if self.wash_house_room() != Some(room) {
            return false;
        }
        if why.provider == COLLECT {
            let load = self
                .laundry()
                .find(|load| load.owner == i && now >= load.dry_at);
            if let Some(load) = load {
                let from = Place::Room(room);
                if self.transfer_thing(load.serial, from, Place::Carried(i), i) {
                    self.s.wash_house.laundry.remove(&i);
                    self.laundry_event(
                        i,
                        load.serial,
                        from,
                        "collected dry clothes",
                        "picked up their clean",
                    );
                }
            }
            self.start(i, Personal, room, 5);
            return true;
        }
        if !self.laundry_water(room) || now % 1440 + WASH_MINUTES >= CLOSES {
            self.record_laundry_delay(i);
            self.start(i, Wait, room, 5);
            return true;
        }
        if !self.laundry_station_free() {
            self.start(i, Wait, room, 5);
            return true;
        }
        if let Some(serial) = self
            .dirty_coat(i, false)
            .filter(|_| !self.s.wash_house.laundry.contains_key(&i))
        {
            let from = self.thing(serial).unwrap().place;
            let washed_at = now + WASH_MINUTES;
            let sheltered = (washed_at..washed_at + 75).any(|at| self.weather_at(at).precip);
            self.s.wash_house.water.tank -= 1;
            self.set_place(serial, Place::Room(room));
            self.s.wash_house.laundry.insert(
                i,
                Laundry {
                    owner: i,
                    serial,
                    washed_at,
                    dry_at: washed_at + if sheltered { 180 } else { 75 },
                    sheltered,
                },
            );
            self.start(i, Personal, room, WASH_MINUTES);
            self.edit(i).session = None;
            self.edit(i).activity_reason = Some(ActivityReason {
                hall_chair: None,
                act: Personal,
                start: now,
                reason: why.clone(),
            });
            self.laundry_event(i, serial, from, "washing clothes", "started washing their");
        } else {
            self.start(i, Wait, room, 5);
        }
        true
    }

    fn laundry_event(&mut self, i: Id, serial: u32, from: Place, kind: &str, action: &str) {
        let note = format!(
            "{} {action} {}.",
            self.s.data.people[i].name,
            self.thing(serial).unwrap().name
        );
        self.log_object(i, None, kind, serial, from, ObjectAct::Hung, note);
    }

    pub(crate) fn laundry_deadline(&self) -> Minute {
        let now = self.s.clock.now;
        self.laundry()
            .flat_map(|load| [load.washed_at, load.dry_at])
            .filter(|&at| at > now)
            .min()
            .unwrap_or(Minute::MAX)
    }

    pub(crate) fn settle_laundry(&mut self, previous: Minute) {
        let now = self.s.clock.now;
        let loads: Vec<_> = self
            .laundry()
            .filter(|load| {
                (previous < load.washed_at && load.washed_at <= now)
                    || (previous < load.dry_at && load.dry_at <= now)
            })
            .collect();
        for load in loads {
            let from = self.thing(load.serial).unwrap().place;
            if previous < load.washed_at && load.washed_at <= now {
                self.s.wash_house.soil.remove(&load.serial);
                self.wash_discharge();
                let action = if load.sheltered {
                    "left under cover to dry their clean"
                } else {
                    "hung out to dry their clean"
                };
                self.laundry_event(load.owner, load.serial, from, "drying clothes", action);
            }
            if previous < load.dry_at && load.dry_at <= now {
                self.laundry_event(
                    load.owner,
                    load.serial,
                    from,
                    "clothes dry",
                    "can now collect their",
                );
            }
        }
    }

    pub(crate) fn notices_laundry_odour(&self, listener: Id, wearer: Id, room: Id) -> bool {
        let person = &self.s.data.people[listener];
        let threshold = if self.rain_exposed(room) { 48 } else { 25 }
            + (draw(self.s.seed, listener, 339) % 16) as u8;
        let familiar = person.friend == wearer
            || self
                .get(listener)
                .bonds
                .get(&wearer)
                .is_some_and(|bond| bond.familiar >= 5);
        let clothing = self
            .things
            .at(Place::Worn(wearer))
            .map(|serial| self.garment_soil(serial).odour)
            .max()
            .unwrap_or(0);
        let personal = self
            .s
            .wash_house
            .personal_odour
            .get(&wearer)
            .copied()
            .unwrap_or(0);
        familiar && clothing.saturating_add(personal) >= threshold
    }

    /// A familiar listener who smells the wearer's clothes says so quietly.
    /// The remark is logged as an exchange that moves neither side's trust.
    pub(crate) fn suggest_wash(&mut self, listener: Id, wearer: Id, room: Id) -> Option<u64> {
        // One quiet word is enough: nobody repeats it for a few days.
        let day = self.s.clock.now / 1440;
        if self
            .s
            .wash_house
            .word_had
            .get(&wearer)
            .is_some_and(|&told| day < told + WORD_LASTS)
            || !self.notices_laundry_odour(listener, wearer, room)
        {
            return None;
        }
        self.s.wash_house.word_had.insert(wearer, day);
        let detail = format!(
            "{} quietly suggested to {} that it might be time for a wash.",
            self.name(listener),
            self.name(wearer)
        );
        Some(self.log(
            listener,
            "social",
            "quiet word about washing",
            Some(wearer),
            detail,
            Payload::Exchange {
                intent: "suggested a wash".into(),
                aid: None,
                trust_delta: [0, 0],
            },
            vec![],
        ))
    }
}
