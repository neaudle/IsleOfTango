//! The island logbook follows physical events through the existing chronicle reader.
use sim_core::Catch;
use sim_core::{Act, Event, Minute, Payload, Sim};
use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Section {
    Sea,
    Repairs,
    Weather,
    Goods,
    Errands,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::Sea => "At sea",
            Self::Repairs => "Alongside for repairs",
            Self::Weather => "When the weather turned",
            Self::Goods => "Island goods",
            Self::Errands => "Off the clock",
        }
    }
}

pub(super) struct Logbook {
    follow: String,
    limit: usize,
    entries: BTreeMap<Section, VecDeque<String>>,
    faults: BTreeMap<(u32, usize), Event>,
    choices: BTreeMap<usize, Event>,
    voyages: BTreeMap<usize, Event>,
}

impl Logbook {
    pub fn new(follow: Option<&str>, limit: usize) -> Self {
        Self {
            follow: follow.unwrap_or_default().to_lowercase(),
            limit,
            entries: BTreeMap::new(),
            faults: BTreeMap::new(),
            choices: BTreeMap::new(),
            voyages: BTreeMap::new(),
        }
    }

    pub fn observe(&mut self, sim: &Sim, event: &Event) {
        let data = &sim.state().data;
        let resident = |id: usize| data.people[id].name.as_str();
        let place = |id: usize| {
            format!(
                "{}, {}",
                data.rooms[id].name,
                data.settlements[data.district(id)].name
            )
        };
        let vessel = |serial: u32| sim.things().iter().find(|boat| boat.serial == serial);
        let who = resident(event.actor);
        let mut origin = None;
        let (section, text) = match &event.payload {
            Payload::Voyage {
                thing,
                from,
                to,
                minutes,
            } => {
                self.voyages.insert(event.actor, event.clone());
                let boat = vessel(*thing).map_or("a skiff", |boat| boat.name.as_str());
                (
                    Section::Sea,
                    format!(
                        "{who} put out in {boat} from {} for {}. The planned leg was {minutes} min.",
                        place(*from),
                        place(*to),
                    ),
                )
            }
            Payload::Harvest { .. } => {
                let Some(catch) = Catch::of(data, event) else {
                    return;
                };
                let trip = self
                    .voyages
                    .get(&catch.crew)
                    .and_then(|voyage| match voyage.payload {
                        Payload::Voyage {
                            thing, from, to, ..
                        } if to == catch.water => Some((voyage.id, thing, from)),
                        _ => None,
                    });
                let Some(serial) = catch.boat.or_else(|| trip.map(|(_, thing, _)| thing)) else {
                    return;
                };
                let boat = vessel(serial).map_or("a skiff", |boat| boat.name.as_str());
                let water = place(catch.water);
                let resource = &data.resources[catch.resource].name;
                let kg = catch.kg;
                let text = if let Some((id, _, from)) = trip {
                    origin = Some(id);
                    format!(
                        "{who} took {boat} out from {} and harvested {kg} kg of {resource} at {water}.",
                        place(from)
                    )
                } else {
                    format!("{who} caught {kg} kg of {resource} aboard {boat} at {water}.")
                };
                (Section::Sea, text)
            }
            Payload::Fault { thing, fault, .. } => {
                self.faults.insert((*thing, *fault), event.clone());
                let Some(boat) = vessel(*thing) else { return };
                let defect = &data.thing_kinds[boat.kind].faults[*fault].name;
                (
                    Section::Repairs,
                    format!(
                        "{boat} developed a fault ({defect}) while {who} was using it.",
                        boat = boat.name,
                    ),
                )
            }
            Payload::Mend { thing, fault, .. } => {
                let Some(boat) = vessel(*thing) else { return };
                let job = if let Some(fault) = fault {
                    let detail = &data.thing_kinds[boat.kind].faults[*fault].name;
                    if let Some(failed) = self.faults.remove(&(*thing, *fault)) {
                        origin = Some(failed.id);
                        format!(
                            "put right {detail} on {}. The fault was logged while {} was using the boat on day {}",
                            boat.name,
                            resident(failed.actor),
                            failed.time / 1440 + 1,
                        )
                    } else {
                        format!("put right {detail} on {}", boat.name)
                    }
                } else {
                    format!("went over {}'s worn hull", boat.name)
                };
                (
                    Section::Repairs,
                    format!("At {}, {who} {job}.", place(event.room)),
                )
            }
            Payload::Decision(_) => {
                self.choices.insert(event.actor, event.clone());
                return;
            }
            Payload::Heed {
                instead,
                wind_kmh,
                limit,
            } => {
                let Some(choice) = self
                    .choices
                    .get(&event.actor)
                    .filter(|choice| event.parents.contains(&choice.id))
                else {
                    return;
                };
                let Payload::Decision(plan) = &choice.payload else {
                    return;
                };
                origin = Some(choice.id);
                (
                    Section::Weather,
                    format!(
                        "At {}, the bulletin warned of {wind_kmh} km/h wind against a {limit} km/h crossing limit. {who} changed plans from {} to {} at {}.",
                        place(event.room),
                        activity(*instead),
                        activity(plan.act),
                        place(plan.to),
                    ),
                )
            }
            Payload::Craft {
                inputs,
                item,
                container,
                ..
            } => {
                let stock = inputs
                    .iter()
                    .map(|(resource, kg)| format!("{kg} kg of {}", data.resources[*resource].name))
                    .collect::<Vec<_>>()
                    .join(" and ");
                (
                    Section::Goods,
                    format!(
                        "At {}, {who} made {} using {stock} and put it in {}.",
                        place(event.room),
                        data.items[*item].name,
                        data.containers[*container].name,
                    ),
                )
            }
            Payload::Trade {
                seller,
                buyer,
                item,
                quantity,
                price,
            } => (
                Section::Goods,
                format!(
                    "At {}, {} paid {} {price} in local currency for {quantity} ? {}.",
                    place(event.room),
                    resident(*buyer),
                    resident(*seller),
                    data.items[*item].name,
                ),
            ),
            Payload::Barter {
                first,
                second,
                first_item,
                second_item,
            } => (
                Section::Goods,
                format!(
                    "At {}, {} traded {} to {} for {}.",
                    place(event.room),
                    resident(*first),
                    data.items[*first_item].name,
                    resident(*second),
                    data.items[*second_item].name,
                ),
            ),
            Payload::Item { item, .. } if event.kind == "handover" => {
                let Some(giver) = event.peer else { return };
                (
                    Section::Goods,
                    format!(
                        "At {}, {} passed {} to {who}.",
                        place(event.room),
                        resident(giver),
                        data.items[*item].name,
                    ),
                )
            }
            Payload::Errand {
                errand,
                minutes,
                good,
            } => {
                let task = &data.errands[*errand].name;
                let result = if *good {
                    "It went well."
                } else {
                    "It came to nothing."
                };
                (
                    Section::Errands,
                    format!(
                        "{who} spent {minutes} min at {} on {}. {result}",
                        place(event.room),
                        task.to_lowercase(),
                    ),
                )
            }
            _ => return,
        };

        if section.title().to_lowercase().contains(&self.follow)
            || text.to_lowercase().contains(&self.follow)
        {
            let entries = self.entries.entry(section).or_default();
            let citation = origin.map_or_else(
                || format!("#{}", event.id),
                |first| format!("#{first}, #{}", event.id),
            );
            entries.push_back(format!("{}  {text}  ({citation})", log_time(event.time)));
            if entries.len() > self.limit {
                entries.pop_front();
            }
        }
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        for (section, entries) in &self.entries {
            if entries.is_empty() {
                continue;
            }
            writeln!(out, "\n## {}", section.title()).unwrap();
            for entry in entries {
                writeln!(out, "\n- {entry}").unwrap();
            }
        }
        if out.is_empty() {
            out.push_str("No matching logbook entries in this interval.\n");
        }
        out
    }
}

fn log_time(t: Minute) -> String {
    format!("Day {} {:02}:{:02}", t / 1440 + 1, t / 60 % 24, t % 60)
}

fn activity(act: Act) -> &'static str {
    match act {
        Act::Eat => "a meal",
        Act::Work => "work",
        Act::Personal => "time off",
        Act::Rest => "rest",
        Act::Sleep => "sleep",
        Act::Talk => "a conversation",
        Act::Fetch => "fetching supplies",
        _ => "another activity",
    }
}

#[test]
fn the_logbook_follows_real_boats_and_limits_each_section() {
    let mut sim = Sim::new(42, sim_core::VILLAGE);
    let mut book = Logbook::new(None, 3);
    let mut full_book = Logbook::new(None, usize::MAX);
    let mut fulmar = Logbook::new(Some("FuLmAr"), 30);
    let mut catches = Logbook::new(Some("harvested"), 30);
    let mut last = 0;
    let chunk = crate::audit::audit_chunk(sim.state().data.people.len());
    let end = 15 * 1440;
    while sim.state().clock.now < end {
        sim.advance(end.min(sim.state().clock.now + chunk));
        let events = &sim.state().events;
        assert!(sim.state().stats.events - last <= events.len() as u64);
        for event in events.iter().filter(|event| event.id > last) {
            book.observe(&sim, event);
            full_book.observe(&sim, event);
            fulmar.observe(&sim, event);
            catches.observe(&sim, event);
        }
        last = sim.state().stats.events;
    }

    assert_eq!(book.entries.len(), 5);
    assert!(full_book.entries.values().any(|entries| entries.len() > 3));
    for (section, all_entries) in &full_book.entries {
        let latest = all_entries.iter().skip(all_entries.len().saturating_sub(3));
        assert!(
            book.entries[section].iter().eq(latest),
            "{} should keep the latest entries up to the limit",
            section.title()
        );
    }
    let followed = fulmar.render();
    assert!(followed.contains("put out in Fulmar"));
    let recorded_catches = catches.render();
    assert!(
        recorded_catches.lines().any(|line| {
            (line.contains("kg of groundfish") || line.contains("kg of shellfish"))
                && line.contains(" took ")
                && line.contains(", #")
        }),
        "{recorded_catches}"
    );
    assert!(
        followed
            .lines()
            .filter(|line| line.starts_with("- "))
            .all(|line| line.contains("Fulmar"))
    );

    // Follow a real breakdown from the staged Shoals voyage. Which vessel
    // needs repairs in the ordinary run can change with the fleet's usage.
    let scene = Sim::boat_assist_scene(false);
    let fault = scene
        .state()
        .events
        .iter()
        .find_map(|event| match event.payload {
            Payload::Fault { thing, .. } => Some(thing),
            _ => None,
        })
        .expect("the outbound skiff developed a fault");
    let boat = scene
        .things()
        .iter()
        .find(|boat| boat.serial == fault)
        .unwrap();
    let mut repairs = Logbook::new(Some(&boat.name.to_uppercase()), 30);
    for event in &scene.state().events {
        repairs.observe(&scene, event);
    }
    let followed = repairs.render();
    assert!(followed.contains(&format!("put out in {}", boat.name)));
    assert!(followed.contains("## Alongside for repairs"));
    assert!(followed.contains(&format!("{} developed a fault", boat.name)));
    assert!(
        followed
            .lines()
            .filter(|line| line.starts_with("- "))
            .all(|line| line.contains(&boat.name))
    );
}
