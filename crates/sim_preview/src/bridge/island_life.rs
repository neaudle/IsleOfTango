use sim_core::{Id, Lack, Payload, Place, Sim};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Section {
    #[default]
    Supplies,
    Harvests,
    Work,
    Households,
    Weather,
}

impl Section {
    pub(crate) const ALL: [Self; 5] = [
        Self::Supplies,
        Self::Harvests,
        Self::Work,
        Self::Households,
        Self::Weather,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Supplies => "Supplies",
            Self::Harvests => "Harvests",
            Self::Work => "Work & repairs",
            Self::Households => "Households",
            Self::Weather => "Weather",
        }
    }

    pub(crate) fn empty(self) -> &'static str {
        match self {
            Self::Supplies => "No local stock readings are available.",
            Self::Harvests => "No harvest readings are available.",
            Self::Work => "No outstanding work or repairs are recorded here.",
            Self::Households => "No household circumstances are recorded here.",
            Self::Weather => "No weather readings are available.",
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Fact {
    pub(crate) text: String,
    pub(crate) room: Option<Id>,
    pub(crate) other_room: Option<Id>,
    pub(crate) people: Vec<Id>,
    pub(crate) event: Option<u64>,
    pub(crate) road_wear: Option<u8>,
}

impl Fact {
    fn at(room: Id, text: String) -> Self {
        Self {
            text,
            room: Some(room),
            ..Self::default()
        }
    }

    pub(crate) fn concerns(&self, room: Option<Id>, resident: Option<Id>) -> bool {
        room.is_some_and(|id| [self.room, self.other_room].contains(&Some(id)))
            || resident.is_some_and(|id| self.people.contains(&id))
    }
}

#[derive(Default)]
pub(crate) struct IslandLife {
    supplies: Vec<Fact>,
    harvests: Vec<Fact>,
    work: Vec<Fact>,
    households: Vec<Fact>,
    weather: Vec<Fact>,
}

impl IslandLife {
    pub(crate) fn facts(&self, section: Section) -> &[Fact] {
        match section {
            Section::Supplies => &self.supplies,
            Section::Harvests => &self.harvests,
            Section::Work => &self.work,
            Section::Households => &self.households,
            Section::Weather => &self.weather,
        }
    }

    pub(super) fn accounts(&self) -> impl Iterator<Item = u64> + '_ {
        Section::ALL
            .into_iter()
            .flat_map(|section| self.facts(section).iter().filter_map(|fact| fact.event))
    }

    pub(super) fn read(s: &Sim) -> Self {
        let state = s.state();
        let d = &state.data;
        let mut life = Self::default();
        for (id, counter) in d.objects.iter().enumerate().filter(|(_, o)| o.supply > 0) {
            let text = match state.stock.get(id) {
                Some(0) => format!("{} has run out of prepared portions.", counter.name),
                Some(n) => format!("{} has {n} prepared portions.", counter.name),
                None => format!("Stock at {} is unknown.", counter.name),
            };
            life.supplies.push(Fact::at(counter.room, text));
        }
        if let Some(counter) = s.salt_counter() {
            let text = match counter.bags {
                0 => "The salt counter is out of bags.".into(),
                n => format!("The salt counter has {n} bags."),
            };
            life.supplies.push(Fact::at(counter.room, text));
        }

        // Public shop cabinets and the provision shelf keep physical tools
        // alongside counted goods. Count what's actually on each shelf.
        for (container, store) in d.containers.iter().enumerate().filter(|(_, store)| {
            matches!(
                store.key.as_str(),
                "bay-market-cabinet" | "reach-shop-cabinet" | "light-store-shelf"
            )
        }) {
            let (Some(room), Some(stock)) = (store.room, state.container_inventory.get(container))
            else {
                continue;
            };
            let mut inventory = BTreeMap::<Id, usize>::new();
            for (id, (item, stack)) in d.items.iter().zip(stock).enumerate() {
                if !item.is_individual() && item.key != "coarse-salt" && stack.count > 0 {
                    inventory.insert(id, stack.count);
                }
            }
            for thing in s
                .things()
                .iter()
                .filter(|thing| thing.place == Place::Stored(container))
            {
                if let Some(item) = thing.item
                    && !s.spoken_for(thing.serial)
                {
                    *inventory.entry(item).or_default() += 1;
                }
            }
            let goods: Vec<_> = inventory
                .into_iter()
                .map(|(item, count)| format!("{count} × {}", d.items[item].name))
                .collect();
            let text = if goods.is_empty() {
                format!("{} has no other stock available.", store.name)
            } else {
                format!("{} · {}.", store.name, goods.join(", "))
            };
            life.supplies.push(Fact::at(room, text));
        }

        for (id, resource) in d.resources.iter().enumerate() {
            let Some(stock) = state.resources.get(id) else {
                continue;
            };
            let store = resource.destination_room.unwrap_or(resource.work);
            let mut fact = Fact::at(
                store,
                format!(
                    "{} · {} kg in store at {}. {} kg gathered at {} and awaiting use or transfer.",
                    resource.name,
                    stock.stored,
                    d.rooms[store].name,
                    stock.gathered,
                    d.rooms[resource.work].name
                ),
            );
            fact.other_room = (resource.work != store).then_some(resource.work);
            life.supplies.push(fact);
            if resource.origin != sim_core::ResourceOrigin::Natural {
                continue;
            }
            let site = &d.landmarks[resource.site];
            let mut text = format!(
                "{} at {} · {} kg available to gather.",
                resource.name, site.name, stock.source
            );
            if let Some(species) = sim_core::ecology::stock_of(&resource.key) {
                if state.ecology.counts == [0; 4] {
                    text.push_str(" No seasonal stock reading yet.");
                } else {
                    let percent = state
                        .ecology
                        .stock_abundance(species, state.clock.now / 1440);
                    let name = sim_core::ecology::SPECIES[species];
                    text.push_str(&format!(" Current {name} abundance puts harvest yield at {percent}% of normal before other limits."));
                }
            }
            if s.sea(resource.site).is_some_and(|sea| sea.closed) {
                text.push_str(" Rough seas are stopping the harvest here.");
            }
            let mut fact = Fact::at(resource.work, text);
            fact.other_room = resource
                .destination_room
                .filter(|&room| room != resource.work);
            life.harvests.push(fact);
        }
        if let Some(event) = state.events.iter().rev().find(|event| {
            event.system == "nature" && matches!(event.kind.as_str(), "scarce" | "sighting")
        }) {
            life.harvests.insert(
                0,
                Fact {
                    text: format!("Day {} · {}", event.time / 1440 + 1, event.detail),
                    event: Some(event.id),
                    ..Fact::default()
                },
            );
        }

        for order in state.orders.iter().filter(|order| order.filled.is_none()) {
            let Some(item) = d.items.get(order.part) else {
                continue;
            };
            let mut fact = Fact::at(
                order.station,
                match order.carrier {
                    Some(who) => format!(
                        "{} is assigned to bring {} from the depot.",
                        d.people[who].name, item.name
                    ),
                    None => format!("Waiting for {} from the depot.", item.name),
                },
            );
            fact.other_room = Some(order.depot);
            fact.people.extend(order.carrier);
            life.supplies.insert(0, fact);
        }
        life.read_people(s);
        life.read_weather(s);
        life
    }

    fn read_people(&mut self, s: &Sim) {
        let d = &s.state().data;
        let now = s.state().clock.now;
        let mut homes = BTreeMap::<Id, Vec<Id>>::new();
        let mut benches = BTreeMap::<(Id, Id, Id, usize), Vec<Id>>::new();
        let workplaces: BTreeSet<_> = d.recipes.iter().map(|recipe| recipe.work_room).collect();
        for person in d.active_residents() {
            let i = person.id;
            let a = s.get(i);
            if person.machine.is_none() {
                homes.entry(person.home).or_default().push(i);
                if a.ill_until > now {
                    let mut fact = Fact::at(
                        person.home,
                        format!("{} is recovering from a cold.", person.name),
                    );
                    fact.people.push(i);
                    self.households.push(fact);
                }
            }
            if let Some((lack, since)) = &a.lacks {
                let missing = match lack {
                    Lack::Item(item) => d.items.get(*item).map(|item| item.name.clone()),
                    Lack::Function(function) => {
                        Some(format!("equipment for {}", function.replace('-', " ")))
                    }
                };
                if let Some(missing) = missing {
                    let mut fact = Fact::at(
                        person.home,
                        format!(
                            "{} last needed {missing} for a chore on day {}.",
                            person.name,
                            since / 1440 + 1
                        ),
                    );
                    fact.people.push(i);
                    self.households.push(fact);
                }
            }
            if let Some(task) = &a.task
                && let Some(chore) = d.chores.get(task.chore)
            {
                let action = if a.chore_run == Some(task.chore) {
                    "Working on"
                } else {
                    "Paused with work left"
                };
                let mut fact = Fact::at(
                    task.room,
                    format!(
                        "{action} · {} · {} of {} min done.",
                        chore.name, task.done, chore.minutes
                    ),
                );
                fact.people.push(i);
                fact.people.extend(task.with);
                fact.event = s.state().event(task.cause).map(|event| event.id);
                self.households.push(fact);
            }
            if let Some(ask) = &a.repair_ask
                && let Some(repairer) = d.people.get(ask.repairer)
                && let Some(tool) = s.thing(ask.thing)
            {
                let text = if ask.accepted.is_none() {
                    format!(
                        "{} needs to ask {} to mend {}.",
                        person.name, repairer.name, tool.name
                    )
                } else if tool.left > 0 {
                    format!(
                        "{} has mended {}. {} still has to collect it.",
                        repairer.name, tool.name, person.name
                    )
                } else {
                    format!(
                        "{} is waiting for {} to mend {}.",
                        person.name, repairer.name, tool.name
                    )
                };
                let mut fact = Fact::at(repairer.job, text);
                fact.people.extend([i, ask.repairer]);
                fact.event = ask
                    .accepted
                    .and_then(|(id, _)| s.state().event(id))
                    .map(|event| event.id);
                self.work.push(fact);
            }
            if let Some(load) = a.carried {
                let resource = &d.resources[load.resource];
                let text = if load.recipe.is_none() {
                    format!(
                        "{} is carrying a cable drum from the {} to the {}.",
                        person.name, d.rooms[load.from].name, d.rooms[load.to].name
                    )
                } else if load.lifted == u64::MAX {
                    format!(
                        "{} is going to collect {} for the waiting bench.",
                        person.name, resource.name
                    )
                } else {
                    format!(
                        "{} is bringing {} kg of {} to the waiting bench.",
                        person.name, load.kg, resource.name
                    )
                };
                let mut fact = Fact::at(load.to, text);
                fact.other_room = Some(load.from);
                fact.people.push(i);
                fact.event = s.state().event(load.request).map(|event| event.id);
                self.work.push(fact);
            }
            if workplaces.contains(&person.job)
                && let Some((recipe, resource, kg)) = s.bench_waiting_on(i)
            {
                benches
                    .entry((person.job, recipe, resource, kg))
                    .or_default()
                    .push(i);
            }
        }
        for ((room, recipe, resource, kg), people) in benches {
            let item = &d.items[d.recipes[recipe].output_item].name;
            let r = &d.resources[resource];
            let mut fact = Fact::at(
                room,
                format!("Making {item} is waiting for {kg} kg of {}.", r.name),
            );
            fact.other_room = r.destination_room.filter(|&id| id != room);
            fact.people = people;
            self.work.push(fact);
        }
        for (home, people) in homes.into_iter().rev() {
            let upkeep = s.upkeep(home);
            let meals = if let Some(larder) = s.larder(home)
                && let Some(stock) = s.state().container_inventory.get(larder)
            {
                let groceries: Vec<_> = d
                    .items
                    .iter()
                    .zip(stock)
                    .filter(|(item, stack)| item.category == "grocery" && stack.count > 0)
                    .map(|(item, stack)| format!("{} × {}", stack.count, item.name))
                    .collect();
                let larder = if groceries.is_empty() {
                    "no groceries in the larder".into()
                } else {
                    groceries.join(", ")
                };
                // Freshness and restock in one clause: what has gone off,
                // else what is being eaten first, then an empty kitchen.
                let f = s.larder_freshness(home);
                let fresh = if f.spoiled > 0 {
                    format!(" · {} gone off, waiting to be thrown out", f.spoiled)
                } else if f.use_first > 0
                    && let Some((item, age)) = f.oldest
                {
                    format!(
                        " · eat first: {} from {}h ago",
                        d.items[item].name.to_lowercase(),
                        age / 60
                    )
                } else {
                    String::new()
                };
                let restock = if s.kitchen_short(home) {
                    " · nothing left to cook: needs a shop run"
                } else {
                    ""
                };
                format!(
                    "{} portions ready at home{fresh} · {larder}{restock}",
                    s.meals_ready(home)
                )
            } else {
                "No recorded larder stock".into()
            };
            // The floor, the butt and whoever last cared for the room, in
            // that order: what is true now first, then who did the work.
            let floor = match upkeep.dirt {
                0..20 => "the floor is swept",
                20..60 => "mud tracked across the floor",
                _ => "the floor is thick with muck",
            };
            let water = s.house_water(home);
            let butt = if let Some(carrier) = upkeep.pail {
                format!(
                    "water butt {water}/{}, {} is carrying a pail home",
                    sim_core::BUTT_FULL,
                    d.people[carrier].name
                )
            } else if s.water_short(home) > 0 {
                format!(
                    "water butt {water}/{}: too low to wash the dishes",
                    sim_core::BUTT_FULL
                )
            } else {
                format!("water butt {water}/{}", sim_core::BUTT_FULL)
            };
            let cared = upkeep
                .cleaned
                .map(|(who, at)| {
                    format!(
                        " · last cleaned by {} {}h ago",
                        d.people[who].name,
                        s.state().clock.now.saturating_sub(at) / 60
                    )
                })
                .unwrap_or_default();
            let mut fact = Fact::at(
                home,
                format!(
                    "{meals} · {} dishes to wash · {floor} · {butt}{cared}.",
                    upkeep.dishes
                ),
            );
            fact.people = people;
            self.households.insert(0, fact);
        }
        if s.bay_gangway_closed()
            && let Some(room) = d.rooms.iter().position(|room| room.key == "bay-ferry")
        {
            let mut fact = Fact::at(
                room,
                "The damaged gangway is keeping the Lantern Bay ferry landing closed.".into(),
            );
            fact.people.extend(s.bay_gangway_worker());
            self.work.insert(0, fact);
        }
        let grid = &s.state().power;
        if grid.workshop_isolated()
            && let Some(room) = d
                .rooms
                .iter()
                .position(|room| room.key == sim_core::power::SITE)
        {
            let mut fact = Fact::at(room, "The workshop feeder is isolated. Powered workshop jobs have to wait for the repair.".into());
            fact.other_room = d.rooms.iter().position(|room| room.key == "reach-workshop");
            fact.people = d
                .active_residents()
                .filter(|person| grid.repair_activity(person.id).is_some())
                .map(|person| person.id)
                .collect();
            self.work.insert(0, fact);
        }
        for (section, (edge, surface)) in d.streets().iter().zip(&s.state().surfaces).enumerate() {
            if edge.road && surface.worn != 0 {
                // The street has geometry but no room. Link the actual wear
                // report, and group the entry with the settlement it serves.
                let mut fact = Fact::at(
                    d.center(edge.town),
                    format!(
                        "Road section {} needs repair · {}% wear.",
                        section + 1,
                        surface.wear
                    ),
                );
                fact.event = s.state().event(surface.worn).map(|event| event.id);
                fact.road_wear = Some(surface.wear);
                self.work.push(fact);
            }
        }
    }

    fn read_weather(&mut self, s: &Sim) {
        let now = s.state().clock.now;
        if let Some(spell) = s.spell().or_else(|| s.spell_forecast()) {
            let active = spell.active(now);
            let time = if active { spell.ends } else { spell.starts };
            let event = s.state().events.iter().rev().find(|event| {
                event.kind == if active { "damage" } else { "forecast" }
                    && matches!(event.payload, Payload::Weather { starts, .. } if starts == spell.starts)
            });
            let status = if active {
                "under way until"
            } else {
                "expected on"
            };
            self.weather.push(Fact {
                text: format!(
                    "A {} is {status} day {}, {}. {}",
                    spell.name(),
                    time / 1440 + 1,
                    sim_core::narrative::hm(time),
                    event.map_or(
                        if active {
                            "Local travel may be disrupted."
                        } else {
                            "Residents may prepare or change their plans."
                        },
                        |event| event.detail.as_str(),
                    )
                ),
                people: event.map(|event| event.actor).into_iter().collect(),
                event: event.map(|event| event.id),
                ..Fact::default()
            });
        } else {
            self.weather.push(Fact {
                text: "No storm or cold snap forecast in the next 36 hours.".into(),
                ..Fact::default()
            });
        }
        let outlook = s.forecast(12 * 60);
        self.weather.push(Fact {
            text: format!(
                "Next 12 hours · {}–{} °C, {}% chance of precipitation, {}% chance of fog, peak wind around {} km/h.",
                outlook.celsius_low, outlook.celsius_high, outlook.precip_chance_pct,
                outlook.fog_chance_pct, outlook.wind_peak_kmh
            ),
            ..Fact::default()
        });
        if s.kittiwake_outlook_current() {
            let event = s
                .state()
                .events
                .iter()
                .rev()
                .take_while(|event| event.time >= s.bulletin_issued())
                .find(|event| matches!(event.payload, Payload::FerryOutlookPosted));
            self.weather.push(Fact {
                text: format!(
                    "Kittiwake has posted a wind outlook of {} km/h for its ferry.",
                    s.wind_outlook(now)
                ),
                room: event.map(|event| event.room),
                people: event.map(|event| event.actor).into_iter().collect(),
                event: event.map(|event| event.id),
                ..Fact::default()
            });
        }
    }
}
