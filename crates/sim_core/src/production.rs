//! Daily supply, workplace incentives, crafting, harvest and tool wear.

use super::*;

impl Sim {
    pub(super) fn complete_work(&mut self, i: Id, work: Id) {
        if !self.craft_at(i, work) && !self.maintain(i, work) {
            self.harvest(i, work);
        }
    }

    pub(super) fn refresh_supplies(&mut self, now: Minute) {
        if self.s.day != now / 1440 {
            let crossed = (now / 1440).saturating_sub(self.s.day);
            for day in self.s.day..now / 1440 {
                self.weather_streets(day);
            }
            self.s.day = now / 1440;
            let n = self.ids.len();
            self.s.stock = self.s.data.supplies(n);
            for r in &mut self.s.data.resources {
                for day in (self.s.day - crossed + 1)..=self.s.day {
                    let supply =
                        self.drainage
                            .renewal(self.s.seed, day, r, &self.s.data.landmarks[r.site]);
                    r.kg = r.kg.saturating_add(supply).min(r.limit);
                }
            }
            for (j, r) in self.s.data.resources.iter().enumerate() {
                if !r.edible {
                    let crossed = usize::try_from(crossed).unwrap_or(usize::MAX);
                    let used = r.daily_use.saturating_mul(crossed).min(self.s.inventory[j]);
                    self.s.inventory[j] -= used;
                }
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
                self.s.inventory[input.resource_id] >= input.kg.saturating_add(resource.daily_use)
            })
    }
    fn craft_at(&mut self, i: Id, work: Id) -> bool {
        let Some(recipe_id) = self
            .s
            .data
            .recipes
            .iter()
            .position(|recipe| recipe.work_room == work && self.recipe_ready(recipe))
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
            self.s.inventory[resource] -= kg;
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
    pub(super) fn work_supply_adjustment(&self, work: Id) -> i32 {
        let craft_bonus = if self
            .s
            .data
            .recipes
            .iter()
            .any(|recipe| recipe.work_room == work && self.recipe_ready(recipe))
        {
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
        if resource.kg <= reserve
            || self.sea_closure(id).is_some()
            || resource
                .storage_capacity
                .is_some_and(|capacity| self.s.inventory[id] >= capacity)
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
            .is_some_and(|capacity| self.s.inventory[id] < capacity / 4)
        {
            25 + craft_bonus
        } else {
            craft_bonus
        }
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
        let inventory = self.s.inventory[j];
        let onsite = self.shift_split(i, work).0;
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
            let resource = &mut self.s.data.resources[j];
            let reserve = if resource.edible {
                resource.limit / 4
            } else {
                0
            };
            let storage = resource
                .storage_capacity
                .map_or(usize::MAX, |capacity| capacity.saturating_sub(inventory));
            let available = resource.kg.saturating_sub(reserve);
            let take = resource.take * onsite as usize / 100;
            let base_kg = available.min(take).min(storage);
            let bonus = tool.map_or(0, |(item, _)| self.s.data.items[item].harvest_bonus);
            let kg = available.min(take.saturating_add(bonus)).min(storage);
            if kg == 0 {
                return;
            }
            let tool = tool.filter(|_| kg > base_kg);
            resource.kg -= kg;
            (
                kg,
                resource.site,
                resource.name.clone(),
                resource.kg,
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
            self.s.inventory[j] += kg;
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
        let before = sim.s.data.resources[fish].kg;
        sim.complete_work(id, work);
        assert_eq!(sim.s.events.back().unwrap().kind, "rough_seas");
        assert_eq!(before, sim.s.data.resources[fish].kg);
        return;
    }
    panic!("no closing window");
}
