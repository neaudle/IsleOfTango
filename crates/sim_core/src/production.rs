//! Daily supply, workplace incentives, crafting, harvest and tool wear.

use super::*;

/// What a body carries in one trip, kilograms.
const HAND_KG: usize = 12;
/// Minutes of a shift a haul has to spend on the road.
const HAUL_SHIFT: u64 = 100;
/// A shift is spent hauling once this many shifts' harvest lies at the source.
const HAUL_AT: usize = 4;
/// Harvesting stops when this many shifts' harvest lies at the source.
const FIELD_FULL: usize = 10;

impl Sim {
    pub(super) fn complete_work(&mut self, i: Id, work: Id) {
        if !self.craft_at(i, work) && !self.maintain(i, work) && !self.haul(i, work) {
            self.harvest(i, work);
        }
    }

    pub(super) fn refresh_supplies(&mut self, day: u64) {
        self.s.stock = self.s.data.supplies(self.agents.len());
        for (j, r) in self.s.data.resources.iter().enumerate() {
            let supply = self.drainage.renewal(self.s.seed, day, r, &self.s.data.landmarks[r.site]);
            self.s.resources[j].source = self.s.resources[j].source.saturating_add(supply).min(r.limit);
            if !r.edible {
                self.s.resources[j].stored = self.s.resources[j].stored.saturating_sub(r.daily_use);
            }
        }
    }
    fn recipe_ready(&self, recipe: &Recipe) -> bool {
        let output = recipe.output_item;
        let container = recipe.output_container;
        let has_room = self.s.container_inventory[container].iter().sum::<usize>()
            < self.s.data.containers[container].capacity;
        let output_available = self.s.container_inventory[container][output] == 0;
        has_room
            && output_available
            && recipe.inputs.iter().all(|input| {
                let resource = &self.s.data.resources[input.resource_id];
                self.s.resources[input.resource_id].stored >= input.kg.saturating_add(resource.daily_use)
            })
    }
    fn craft_at(&mut self, i: Id, work: Id) -> bool {
        let Some(recipe_id) = self
            .s
            .data
            .recipes
            .iter()
            .position(|recipe| {
                recipe.work_room == work && self.may_make(i, recipe) && self.recipe_ready(recipe)
            })
        else {
            return false;
        };
        let recipe = &self.s.data.recipes[recipe_id];
        let inputs: Vec<_> = recipe
            .inputs
            .iter()
            .map(|input| (input.resource_id, input.kg))
            .collect();
        let item = recipe.output_item;
        let container = recipe.output_container;
        let detail = format!(
            "{}: made {} using {}",
            recipe.key,
            self.s.data.items[item].name,
            inputs
                .iter()
                .map(|(resource, kg)| format!(
                    "{} {} kg",
                    kg, self.s.data.resources[*resource].name
                ))
                .collect::<Vec<_>>()
                .join(", ")
        );
        for &(resource, kg) in &inputs {
            self.s.resources[resource].stored -= kg;
        }
        self.s.container_inventory[container][item] = 1;
        self.s.container_uses[container][item] = self.s.data.items[item].uses;
        self.s.stats.crafted += 1;
        self.log(i, "production", "crafted", None, detail, vec![]);
        self.s.events.back_mut().unwrap().payload = Payload::Craft {
            recipe: recipe_id,
            inputs,
            item,
            container,
        };
        true
    }
    #[cfg(test)]
    pub(super) fn work_supply_adjustment(&self, work: Id) -> i32 {
        self.supply_adjustment(None, work)
    }
    /// What the work is worth to this resident: a recipe they may not make adds
    /// nothing to it.
    pub(super) fn work_supply_adjustment_for(&self, i: Id, work: Id) -> i32 {
        self.supply_adjustment(Some(i), work)
    }
    fn supply_adjustment(&self, who: Option<Id>, work: Id) -> i32 {
        let craft_bonus = if self.s.data.recipes.iter().any(|recipe| {
            recipe.work_room == work
                && who.is_none_or(|i| self.may_make(i, recipe))
                && self.recipe_ready(recipe)
        }) {
            45
        } else {
            0
        };
        let Some((id, resource)) = self
            .s
            .data
            .resources
            .iter()
            .enumerate()
            .find(|(_, resource)| resource.work == work)
        else {
            return craft_bonus;
        };
        let reserve = if resource.edible {
            resource.limit / 4
        } else {
            0
        };
        if resource.service.is_none() && self.s.resources[id].gathered >= resource.take * HAUL_AT {
            return 35 + craft_bonus;
        }
        if self.s.resources[id].source <= reserve
            || self.sea_closure(id).is_some()
            || resource
                .storage_capacity
                .is_some_and(|capacity| self.s.resources[id].stored >= capacity)
            || (resource.service.is_none() && self.s.resources[id].gathered >= resource.take * FIELD_FULL)
        {
            return if craft_bonus > 0 { craft_bonus } else { -200 };
        }
        if let Some(service) = resource.service {
            if self.s.stock[service] < self.s.data.people.len() {
                40 + craft_bonus
            } else {
                craft_bonus
            }
        } else if resource
            .storage_capacity
            .is_some_and(|capacity| self.s.resources[id].stored < capacity / 4)
        {
            25 + craft_bonus
        } else {
            craft_bonus
        }
    }

    /// The best vehicle the work can be hauled with: carried by the resident
    /// or hanging in the cabinet of the room, whichever carries more.
    fn vehicle_for(&self, i: Id, work: Id) -> Option<(Id, Option<Id>)> {
        self.s
            .data
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                item.category == "tool"
                    && item.carry_kg > 0
                    && item.work_room.is_none_or(|room| room == work)
            })
            .filter_map(|(item, _)| {
                if self.get(i).inventory[item] > 0 && self.get(i).item_uses[item] > 0 {
                    Some((item, None))
                } else {
                    self.s.data.containers.iter().enumerate().find_map(
                        |(container, definition)| {
                            (definition.category == "storage"
                                && definition.room == Some(work)
                                && self.s.container_inventory[container][item] > 0
                                && self.s.container_uses[container][item] > 0)
                                .then_some((item, Some(container)))
                        },
                    )
                }
            })
            .max_by_key(|(item, _)| self.s.data.items[*item].carry_kg)
    }
    /// A shift spent carrying what the last shifts gathered to the room that
    /// needs it. A body carries `HAND_KG` a trip; a vehicle carries its own
    /// load and goes at its own pace, so what a shift moves is the trips the
    /// hundred minutes allow: the further the room, the fewer.
    fn haul(&mut self, i: Id, work: Id) -> bool {
        let Some(j) = self
            .s
            .data
            .resources
            .iter()
            .position(|r| r.work == work && r.service.is_none())
        else {
            return false;
        };
        let (take, kg_here, destination, room, name) = {
            let r = &self.s.data.resources[j];
            let room = r
                .storage_capacity
                .map_or(usize::MAX, |c| c.saturating_sub(self.s.resources[j].stored));
            (
                r.take,
                self.s.resources[j].gathered,
                r.destination_room.unwrap_or(work),
                room,
                r.name.clone(),
            )
        };
        let drained = self.s.resources[j].source
            <= if self.s.data.resources[j].edible {
                self.s.data.resources[j].limit / 4
            } else {
                0
            };
        if kg_here == 0 || room == 0 || (kg_here < take * HAUL_AT && !drained) {
            return false;
        }
        let vehicle = self.vehicle_for(i, work);
        let (load, pace) = vehicle.map_or((HAND_KG, 100), |(item, _)| {
            let v = &self.s.data.items[item];
            (v.carry_kg, if v.pace == 0 { 100 } else { v.pace })
        });
        let body = self.s.data.bodies[self.s.data.people[i].body].pace.max(25);
        let one_way = if self.s.data.district(work) != self.s.data.district(destination) {
            36
        } else {
            self.walk_minutes(work, destination).unwrap_or(5)
        };
        let round = (2 * one_way * 100 * 100 / (pace as u64 * body as u64)).max(2);
        let trips = ((HAUL_SHIFT / round).max(1) as usize).min(kg_here.div_ceil(load));
        let kg = kg_here.min(trips * load).min(room);
        if kg == 0 {
            return false;
        }
        let trips = kg.div_ceil(load);
        self.s.resources[j].gathered -= kg;
        self.s.resources[j].stored += kg;
        for _ in 0..trips {
            if self.s.data.district(work) == self.s.data.district(destination) {
                self.traffic(work, destination);
            }
        }
        let mut worn = None;
        if let Some((item, container)) = vehicle {
            let remaining = if let Some(container) = container {
                let uses = &mut self.s.container_uses[container][item];
                *uses = uses.saturating_sub(1);
                let r = *uses;
                if r == 0 {
                    self.s.container_inventory[container][item] = 0;
                }
                r
            } else {
                let uses = &mut self.edit(i).item_uses[item];
                *uses = uses.saturating_sub(1);
                *uses
            };
            self.s.stats.item_used += 1;
            worn = Some(remaining);
        }
        let how = match (vehicle, worn) {
            (Some((item, _)), Some(uses)) => format!(
                "by {} ({uses} uses remaining)",
                self.s.data.items[item].name
            ),
            _ => "by hand".to_string(),
        };
        self.s.stats.hauled += kg as u64;
        self.log(
            i,
            "resources",
            "haul",
            None,
            format!(
                "{name}: {kg} kg in {trips} trip(s) {how} to {}, {} kg still at the source",
                self.s.data.rooms[destination].key, self.s.resources[j].gathered
            ),
            vec![],
        );
        self.s.events.back_mut().unwrap().payload = Payload::Haul {
            resource: j,
            kg,
            trips,
            destination,
            vehicle: vehicle.map(|(item, _)| item),
        };
        true
    }
    fn sea_closure(&self, id: Id) -> Option<geography::Sea> {
        self.sea(self.s.data.resources[id].site)
            .filter(|s| s.closed)
    }
    fn harvest(&mut self, i: Id, work: Id) {
        let Some(j) = self.s.data.resources.iter().position(|r| r.work == work) else {
            return;
        };
        if let Some(sea) = self.sea_closure(j) {
            self.log(
                i,
                "resources",
                "rough_seas",
                None,
                format!(
                    "{} haul cancelled: {} wind {} km/h over {} m of open water",
                    self.s.data.resources[j].name,
                    sea.from,
                    self.weather().wind_kmh,
                    sea.fetch_m
                ),
                vec![],
            );
            return;
        }
        let inventory = self.s.resources[j].stored;
        let tool =
            self.s
                .data
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| {
                    item.category == "tool" && item.work_room.is_none_or(|room| room == work)
                })
                .filter_map(|(item, _)| {
                    if self.get(i).inventory[item] > 0 && self.get(i).item_uses[item] > 0 {
                        Some((item, None))
                    } else {
                        self.s.data.containers.iter().enumerate().find_map(
                            |(container, definition)| {
                                (definition.category == "storage"
                                    && definition.room == Some(work)
                                    && self.s.container_inventory[container][item] > 0
                                    && self.s.container_uses[container][item] > 0)
                                    .then_some((item, Some(container)))
                            },
                        )
                    }
                })
                .max_by_key(|(item, _)| self.s.data.items[*item].harvest_bonus);
        let (kg, site, name, remaining, destination, service, tool) = {
            let resource = &self.s.data.resources[j];
            let reserve = if resource.edible {
                resource.limit / 4
            } else {
                0
            };
            let storage = resource
                .storage_capacity
                .map_or(usize::MAX, |capacity| {
                    capacity.saturating_sub(inventory + self.s.resources[j].gathered)
                });
            let available = self.s.resources[j].source.saturating_sub(reserve);
            let base_kg = available.min(resource.take).min(storage);
            let bonus = tool.map_or(0, |(item, _)| self.s.data.items[item].harvest_bonus);
            let kg = available
                .min(resource.take.saturating_add(bonus))
                .min(storage);
            if kg == 0 {
                return;
            }
            let tool = tool.filter(|_| kg > base_kg);
            self.s.resources[j].source -= kg;
            (
                kg,
                resource.site,
                resource.name.clone(),
                self.s.resources[j].source,
                resource
                    .destination_room
                    .expect("resolved resource destination"),
                resource.service,
                tool,
            )
        };
        let (tool_name, uses_remaining, tool_item, tool_container) =
            if let Some((item, container)) = tool {
                let uses_remaining = if let Some(container) = container {
                    let uses = &mut self.s.container_uses[container][item];
                    *uses -= 1;
                    let remaining = *uses;
                    if remaining == 0 {
                        self.s.container_inventory[container][item] = 0;
                    }
                    remaining
                } else {
                    let uses = &mut self.edit(i).item_uses[item];
                    *uses -= 1;
                    *uses
                };
                self.s.stats.item_used += 1;
                (
                    Some(if let Some(container) = container {
                        format!(
                            "{} from {}",
                            self.s.data.items[item].name, self.s.data.containers[container].name
                        )
                    } else {
                        self.s.data.items[item].name.clone()
                    }),
                    Some(uses_remaining),
                    Some(item),
                    container,
                )
            } else {
                (None, None, None, None)
            };
        if let Some(service) = service {
            self.s.stock[service] += kg;
        } else {
            self.s.resources[j].gathered += kg;
        }
        self.s.stats.harvested[j] += kg;
        self.log(
            i,
            "resources",
            "harvest",
            None,
            match (&tool_name, uses_remaining) {
                (Some(tool), Some(uses)) => format!(
                    "{name}: {kg} kg using {tool} ({uses} uses remaining) to {}, {remaining} kg remaining",
                    self.s.data.rooms[destination].key
                ),
                _ => format!(
                    "{name}: {kg} kg to {}, {remaining} kg remaining",
                    self.s.data.rooms[destination].key
                ),
            },
            vec![],
        );
        self.s.events.back_mut().unwrap().payload = Payload::Harvest {
            site,
            kg,
            destination: Some(destination),
            tool: tool_item,
            uses_remaining,
            tool_container,
        };
    }
}

#[cfg(test)]
mod tests;

#[test]
fn weather_window_lost_mid_shift() {
    let mut sim = Sim::new(42, VILLAGE);
    let fish = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.key == "groundfish")
        .unwrap();
    let work = sim.s.data.resources[fish].work;
    let id = sim
        .s
        .data
        .people
        .iter()
        .position(|p| p.job == work)
        .unwrap();
    for t in (180..14400).step_by(180) {
        sim.s.clock.now = t - 1;
        if sim.sea_closure(fish).is_some() {
            continue;
        }
        let open = sim.work_supply_adjustment(work);
        sim.s.clock.now = t;
        if sim.sea_closure(fish).is_none() {
            continue;
        }
        assert!(sim.work_supply_adjustment(work) < open);
        let before = sim.s.resources[fish].source;
        sim.complete_work(id, work);
        assert_eq!(sim.s.events.back().unwrap().kind, "rough_seas");
        assert_eq!(before, sim.s.resources[fish].source);
        return;
    }
    panic!("no closing window");
}
