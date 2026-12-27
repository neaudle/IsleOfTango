//! Daily supply, workplace incentives, crafting, harvest and tool wear.

use super::*;

/// How many of a household good a shop shelf is kept stocked to.
pub(super) const SHELF_TARGET: usize = 3;

/// What a body carries in one trip, kilograms.
pub(crate) const HAND_KG: usize = 12;
/// The reason a walked workplace haul has on its plan.
pub const WALKED_HAUL: &str = "haul";
/// A workplace's material on its way to the room that keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WalkedHaul {
    pub resource: Id,
    pub kg: usize,
    pub from: Id,
    pub to: Id,
    /// The cart it is in, as an item ordinal; on a shoulder without one.
    pub cart: Option<Id>,
}

/// Kilograms lying at a workplace beyond which a shift clears them at once
/// rather than leave them for the walks.
const WALK_BACKLOG: usize = 4 * HAND_KG;
/// Carts that one body pushes or pulls along a lane.
pub const WHEELED: [&str; 3] = ["hand-cart", "water-cart", "wheel-barrow"];
/// Minutes of a shift a haul has to spend on the road.
const HAUL_SHIFT: u64 = 100;
/// A shift is spent hauling once this many shifts' harvest lies at the source.
const HAUL_AT: usize = 4;
const KITT_SMOKE_RECIPE: &str = "smoked-fish-kitt";
pub(super) const KITT_SALTING: &str = "kitt-smokehouse-salt";
const BAY_KELP_CURE: &str = "dried-kelp-bay";
pub(crate) const CABLE: &str = "salvaged-cable";
/// Harvesting stops when this many shifts' harvest lies at the source.
const FIELD_FULL: usize = 10;
/// Minutes of walking one fetched kilogram has to be worth. A walk for a pinch
/// of material is a shift wasted, the way a haul is only worth the shift it
/// spends on the road.
const FETCH_MINUTES_PER_KG: u64 = 40;

impl Sim {
    pub(super) fn complete_work(&mut self, i: Id, work: Id) {
        if self.s.data.rooms[work].key == "kitt-smokehouse" {
            self.complete_smokehouse_work(i);
            return;
        }
        if self.work_coop_greenhouse(i, work) {
            return;
        }
        if self.s.data.rooms[work].key == BEER_HALL
            && let Some(k) = self.s.data.index.counters[work]
        {
            let batch = 6.min(self.s.data.objects[k].slots.saturating_sub(self.s.stock[k]));
            if batch > 0 {
                self.s.stock[k] += batch;
                let now = self.s.clock.now;
                self.put_pot_on(i, k, batch, now, crate::kitchen::How::Stove);
                self.log(
                    i,
                    "items",
                    "stocked",
                    None,
                    format!("Set out {batch} suppers with beer at the Lantern Beer Hall"),
                    Payload::Item {
                        item: self.s.data.objects[k].resolved_meals[0],
                        container: None,
                        quantity: batch,
                        used: false,
                    },
                    vec![],
                );
            }
            return;
        }
        let job = self.s.data.people[i].job;
        if self.sea_work_mooring(job) == Some(work) && work != job {
            self.tend_boats(i, work, false);
            return;
        }
        // The bench keeps its crafting and hauling when the crew is out harvesting.
        if self.s.data.field_workplace(work, job) {
            self.unpack_field_tool(i, work);
            return self.harvest(i, job);
        }
        if self.basalt_cart_ready(i, work) && self.haul(i, work) {
            return;
        }
        // Steel repairs still use the bench shift. Basalt leaves with the road crew at dispatch.
        if !self.finish_forge_repair(i, work)
            && !self.finish_net_repair(i, work)
            && !self.maintain(i, work)
            && !self.craft_at(i, work)
            && !self.tend_boats(i, work, false)
            && !self.haul(i, work)
        {
            self.harvest(i, work);
        }
    }

    pub(super) fn smokehouse_batch(&self) -> Option<Id> {
        self.s
            .data
            .recipes
            .iter()
            .position(|r| r.key == KITT_SMOKE_RECIPE)
    }

    pub(super) fn smokehouse_delay(&self) -> Option<&'static str> {
        let recipe = &self.s.data.recipes[self.smokehouse_batch()?];
        if self.agents.iter().any(|a| a.smokehouse_intake.is_some()) {
            Some("the cabinet was already in use")
        } else if !self.curing_salt_ready(recipe) {
            Some("there was no salt at the bench")
        } else if !self.output_vacant(recipe) {
            Some("the store shelf had no room for another batch")
        } else if !self.recipe_ready_except_salt(recipe) {
            Some("there was too little cod available")
        } else {
            None
        }
    }

    pub(super) fn begin_smokehouse_batch(&mut self, i: Id) {
        if !self
            .get(i)
            .duty
            .is_some_and(|d| self.s.data.duties[d].key == KITT_SALTING)
            || self.smokehouse_delay().is_some()
        {
            return;
        }
        let Some(recipe) = self.smokehouse_batch() else {
            return;
        };
        let salt = self.smokehouse_salt_run().expect("ready bench salt");
        let parent = self.latest_salt_delivery(salt);
        let inputs = self.s.data.recipes[recipe].inputs.clone();
        for input in &inputs {
            self.s.resources[input.resource_id].source -= input.kg;
        }
        self.s.container_inventory[salt.shelf][salt.part].count -= 1;
        let event = self.log(
            i,
            "production",
            "smokehouse intake",
            None,
            format!(
                "{} took {} kg of cod and one bag of salt to the salting bench.",
                self.s.data.people[i].name,
                inputs.iter().map(|input| input.kg).sum::<usize>()
            ),
            Payload::Item {
                item: salt.part,
                container: Some(salt.shelf),
                quantity: 1,
                used: true,
            },
            parent.into_iter().collect(),
        );
        self.edit(i).smokehouse_intake = Some(event);
    }

    pub(super) fn cancel_smokehouse_batch(&mut self, i: Id) {
        let Some(event) = self.edit(i).smokehouse_intake.take() else {
            return;
        };
        let recipe = self.smokehouse_batch().expect("active smokehouse recipe");
        let salt = self
            .smokehouse_salt_run()
            .expect("active smokehouse salt bin");
        for input in &self.s.data.recipes[recipe].inputs {
            self.s.resources[input.resource_id].source += input.kg;
        }
        self.s.container_inventory[salt.shelf][salt.part].count += 1;
        self.log(
            i,
            "production",
            "smokehouse interrupted",
            None,
            "Returned the batch inputs after the shift was interrupted.".into(),
            Payload::Item {
                item: salt.part,
                container: Some(salt.shelf),
                quantity: 1,
                used: false,
            },
            vec![event],
        );
    }

    /// Progress through the batch owned by this worker's active shift.
    pub fn smokehouse_progress(&self, i: Id) -> Option<f32> {
        let a = self.get(i);
        (a.act == Act::Work && a.smokehouse_intake.is_some()).then(|| {
            self.s.clock.now.saturating_sub(a.start) as f32 / (a.end - a.start).max(1) as f32
        })
    }

    fn complete_smokehouse_work(&mut self, i: Id) {
        let Some(intake) = self.edit(i).smokehouse_intake.take() else {
            return;
        };
        let recipe = self.smokehouse_batch().expect("active smokehouse recipe");
        self.finish_recipe(i, recipe, None, Some(intake));
    }

    /// Called after checking seat or takeaway availability. Both draw oldest first.
    pub(super) fn take_serving(&mut self, counter: Id) {
        self.s.stock[counter] -= 1;
        if self.s.data.objects[counter].key == "reach-main" {
            self.s.reach_aged = self.s.reach_aged.saturating_sub(1);
        }
    }

    pub(super) fn refresh_supplies(&mut self, day: u64) {
        for (k, object) in self.s.data.objects.iter().enumerate() {
            if object.key == "reach-main" {
                // Reach starts with the configured opening supply. After that
                // only routed harvests replenish it. Discard two-dawn leftovers.
                self.s.power.works.scraps(None, self.s.clock.now, self.s.reach_aged);
                self.s.stock[k] = self.s.stock[k].saturating_sub(self.s.reach_aged);
                self.s.reach_aged = self.s.stock[k];
                self.s.power.cafe_warm_age = 0;
            } else if object.key == BEER_HALL {
                // The keeper sets out batches during the evening shift.
                self.s.stock[k] = 0;
            } else if object.key == "bay-main" {
                // Bay bakers use the harvest already delivered to this counter.
                // Keep a day's worth of leftovers at most.
                self.s.stock[k] = self.s.stock[k].min(object.supply * self.agents.len());
            } else {
                self.s.stock[k] = object.supply * self.agents.len();
            }
        }
        self.turn_kitchens();
        for (j, r) in self.s.data.resources.iter().enumerate() {
            let supply = self
                .drainage
                .renewal(self.s.seed, day, r, &self.s.data.landmarks[r.site]);
            self.s.resources[j].source = self.s.resources[j]
                .source
                .saturating_add(supply)
                .min(r.limit);
            if !r.edible {
                self.s.resources[j].stored = self.s.resources[j].stored.saturating_sub(r.daily_use);
            }
        }
    }
    /// Whether the shelf has room for another batch of this output. A tool is
    /// made one at a time; shop goods are kept stocked to a small target.
    pub(super) fn smokehouse_dispatch_space(&self, container: Id) -> usize {
        if self.s.data.containers[container].key != "kitt-store-pantry"
            || !self.agents.iter().any(|a| a.smokehouse_intake.is_some())
        {
            return 0;
        }
        self.smokehouse_batch()
            .map(|id| &self.s.data.recipes[id])
            .filter(|recipe| recipe.output_container == container)
            .map_or(0, |recipe| recipe.count)
    }

    fn output_vacant(&self, recipe: &Recipe) -> bool {
        let container = recipe.output_container;
        let output = recipe.output_item;
        if self.container_room_for(container, Some(output)) < recipe.count {
            return false;
        }
        if self.s.data.containers[container].key == "reach-tool-cabinet" {
            // Spare production must leave room for the Workshop's tools in use
            // or at the repair bench.
            let away = self
                .things
                .owned_by_workplace(recipe.work_room)
                .filter(|&serial| {
                    self.things.place(serial) != Some(Place::Stored(container))
                        && self.item_of(serial).is_some_and(|item| {
                            item.category == "tool" && item.work_room == Some(recipe.work_room)
                        })
                })
                .count();
            if self
                .container_room_for(container, Some(output))
                .saturating_sub(away)
                < recipe.count
            {
                return false;
            }
        }
        let item = &self.s.data.items[output];
        if item.category == "tool" {
            // A working cart stays in the crew's inventory while in use or
            // parked beside a full cabinet.
            if item.key == "hand-cart"
                && let Some(room) = item.work_room
                && self.things.index.keys().any(|&t| {
                    self.thing_item(t) == Some(output)
                        && self
                            .thing(t)
                            .is_some_and(|r| r.owner == Owner::Workplace(room))
                })
            {
                return false;
            }
            // A tool signed out for the far site is still the shelf's one.
            if self.signed_out(output) {
                return false;
            }
            !self
                .things_at(Place::Stored(container))
                .into_iter()
                .any(|t| self.thing_item(t) == Some(output))
        } else {
            let stock = if item.is_individual() {
                self.things_at(Place::Stored(container))
                    .into_iter()
                    .filter(|&t| self.thing_item(t) == Some(output))
                    .count()
            } else {
                self.s.container_inventory[container][output].count
            };
            recipe.stock_limit.map_or_else(
                || {
                    stock
                        < if item.is_individual() {
                            SHELF_TARGET
                        } else {
                            SHELF_TARGET * 3
                        }
                },
                |limit| stock.saturating_add(recipe.count) <= limit,
            )
        }
    }
    /// A recipe that takes its input fresh from the catch asks nobody to fetch it.
    fn draws_fresh(&self, recipe: &Recipe) -> bool {
        recipe
            .inputs
            .iter()
            .any(|input| self.s.data.resources[input.resource_id].edible)
    }
    fn curing_salt_ready(&self, recipe: &Recipe) -> bool {
        match recipe.key.as_str() {
            KITT_SMOKE_RECIPE => self
                .smokehouse_salt_run()
                .is_some_and(|run| self.s.container_inventory[run.shelf][run.part].count > 0),
            BAY_KELP_CURE => self
                .curing_salt_bin(recipe.work_room)
                .is_some_and(|(bin, salt)| self.s.container_inventory[bin][salt].count > 0),
            _ => true,
        }
    }

    fn recipe_service_ready(&self, recipe: &Recipe) -> bool {
        match recipe.key.as_str() {
            "basalt-drill" | "core-bit-virtanen" => self.s.power.room_powered(power::WORKSHOP),
            power::PART => self.feeder_replacement_due(),
            key if self.s.data.containers[recipe.output_container].key == ferry_parts::SPARES => {
                self.ferry_replacement_due(key)
            }
            _ => true,
        }
    }

    pub(super) fn recipe_ready(&self, recipe: &Recipe) -> bool {
        self.curing_salt_ready(recipe) && self.recipe_ready_except_salt(recipe)
    }

    fn recipe_ready_except_salt(&self, recipe: &Recipe) -> bool {
        if !self.recipe_service_ready(recipe) {
            return false;
        }
        self.output_vacant(recipe) && self.recipe_has_inputs(recipe)
    }

    fn recipe_has_inputs(&self, recipe: &Recipe) -> bool {
        recipe.inputs.iter().all(|input| {
            let resource = &self.s.data.resources[input.resource_id];
            if resource.edible {
                // Fresh off the catch: taken from the stock in the water,
                // above the reserve the counters live on.
                self.s.resources[input.resource_id].source >= input.kg + resource.limit / 4
            } else {
                self.s.resources[input.resource_id].stored
                    >= input.kg.saturating_add(resource.daily_use)
            }
        })
    }

    pub(super) fn net_bench_has_inputs(&self, i: Id, work: Id) -> bool {
        self.s.data.recipes.iter().any(|recipe| {
            recipe.work_room == work
                && recipe
                    .inputs
                    .iter()
                    .any(|input| self.s.data.resources[input.resource_id].key == CABLE)
                && self.may_make(i, recipe)
                && self.recipe_has_inputs(recipe)
        })
    }

    fn craft_at(&mut self, i: Id, work: Id) -> bool {
        let Some((recipe_id, _)) = self
            .s
            .data
            .recipes
            .iter()
            .enumerate()
            .filter(|(_, recipe)| {
                recipe.work_room == work && self.may_make(i, recipe) && self.recipe_ready(recipe)
            })
            .min_by_key(|(_, recipe)| recipe.key != power::PART)
        else {
            if self.s.data.recipes.iter().any(|recipe| {
                recipe.work_room == work
                    && recipe.key == BAY_KELP_CURE
                    && self.may_make(i, recipe)
                    && !self.curing_salt_ready(recipe)
                    && self.recipe_ready_except_salt(recipe)
            }) {
                self.log(
                    i,
                    "production",
                    "curing delayed",
                    None,
                    format!(
                        "{} left the kelp uncured because the shed's salt bin was empty.",
                        self.s.data.people[i].name
                    ),
                    Payload::Failure,
                    vec![],
                );
            }
            return false;
        };
        self.craft_recipe(i, recipe_id);
        true
    }
    /// Make one batch of a ready recipe: the inputs leave the stock, the
    /// output goes on its shelf. Returns the craft event.
    pub(super) fn craft_recipe(&mut self, i: Id, recipe_id: Id) -> u64 {
        self.finish_recipe(i, recipe_id, None, None)
    }

    fn finish_recipe(
        &mut self,
        i: Id,
        recipe_id: Id,
        landing: Option<u64>,
        smokehouse_intake: Option<u64>,
    ) -> u64 {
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
        if landing.is_none() && smokehouse_intake.is_none() {
            for &(resource, kg) in &inputs {
                if self.s.data.resources[resource].edible {
                    self.s.resources[resource].source -= kg;
                } else {
                    self.s.resources[resource].stored -= kg;
                }
            }
        }
        for &(resource, kg) in &inputs {
            if self.s.data.resources[resource].key == "kelp" {
                self.s.power.works.trim(i, self.s.clock.now, kg);
            }
        }
        let count = recipe.count;
        let island_salt = (recipe.key == KITT_SMOKE_RECIPE).then(|| {
            self.smokehouse_salt_run()
                .expect("smoking needs salt at the bench")
        });
        let intake = island_salt.and_then(|run| self.latest_salt_delivery(run));
        if let Some(run) = island_salt.filter(|_| smokehouse_intake.is_none()) {
            self.s.container_inventory[run.shelf][run.part].count -= 1;
        }
        let salt_left = if recipe.key == BAY_KELP_CURE {
            let (bin, salt) = self
                .curing_salt_bin(recipe.work_room)
                .expect("curing needs a salt bin");
            let stock = &mut self.s.container_inventory[bin][salt].count;
            *stock -= 1;
            Some(*stock)
        } else {
            None
        };
        if self.s.data.items[item].is_individual() && count > 0 {
            let owner = Owner::Workplace(self.s.data.recipes[recipe_id].work_room);
            for _ in 0..count {
                let made = self.spawn_object(item, owner, Place::Stored(container));
                let note = format!(
                    "{} made {}",
                    self.s.data.people[i].name, self.s.data.items[item].name
                );
                self.log_object_made(i, made, note);
            }
        } else {
            self.s.container_inventory[container][item].count += count;
        }
        self.s.stats.crafted += 1;
        let (kind, detail) = if landing.is_some() {
            (
                "preserved catch",
                format!(
                    "{} turned {} kg of {} into {count} units of {} for {} before the storm.",
                    self.s.data.people[i].name,
                    inputs[0].1,
                    self.s.data.resources[inputs[0].0].name,
                    self.s.data.items[item].name.to_lowercase(),
                    self.s.data.containers[container].name,
                ),
            )
        } else if island_salt.is_some() {
            (
                "smoked fish",
                format!(
                    "{} dispatched {count} portions of smoked fish to {} after salting {} kg of cod with one bag of salt.",
                    self.s.data.people[i].name,
                    self.s.data.containers[container].name,
                    inputs.iter().map(|&(_, kg)| kg).sum::<usize>()
                ),
            )
        } else if let Some(left) = salt_left {
            (
                "cured kelp",
                format!(
                    "{} cured {count} portions of kelp with one bag of salt from the shed. The batch went to {}. Salt bags left in the shed: {left}.",
                    self.s.data.people[i].name, self.s.data.containers[container].name,
                ),
            )
        } else {
            ("crafted", detail)
        };
        let detail = match (landing, salt_left) {
            (Some(_), Some(left)) => format!(
                "{detail} One bag of salt came from the shed. Salt bags left in the shed: {left}."
            ),
            _ => detail,
        };
        let craft = self.log(
            i,
            "production",
            kind,
            None,
            detail,
            Payload::Craft {
                recipe: recipe_id,
                inputs,
                item,
                container,
            },
            landing
                .into_iter()
                .chain(smokehouse_intake.or(intake))
                .collect(),
        );
        craft
    }
    /// The fleet for a sea harvest is serviced at its launch point.
    pub(super) fn sea_work_mooring(&self, work: Id) -> Option<Id> {
        let data = &self.s.data;
        data.resources
            .iter()
            .filter(|r| r.work == work)
            .filter_map(|r| r.field)
            .find(|&field| matches!(data.rooms[field].portal, Portal::Sea))
            .map(|field| data.rooms[field].parent)
    }

    /// The outpost room a resident should work at instead of their workplace:
    /// when the shift would be spent harvesting at a far landmark and nothing
    /// at the workplace itself (a recipe to make, a road to patch, a load to
    /// haul) is waiting on them.
    pub(super) fn field_trip(&self, i: Id, work: Id) -> Option<Id> {
        if self.tool_lesson_at_bench(i, work) {
            return None;
        }
        let (id, r) = self
            .s
            .data
            .resources
            .iter()
            .enumerate()
            .find(|(_, r)| r.work == work && r.field.is_some())?;
        let stock = &self.s.resources[id];
        let craft = self.s.data.recipes.iter().any(|recipe| {
            recipe.work_room == work && self.may_make(i, recipe) && self.recipe_ready(recipe)
        });
        // A crew with a cart can keep cutting until it has a pooled load,
        // even while road crews can still draw basalt from the store.
        let repair = self.road_work(work).is_some() && !self.has_basalt_cart(i, work, id);
        // A pile reserved for the cutters' return cannot occupy a haul shift.
        let haul = r.service.is_none() && self.shift_haul_available(i, work, id) > 0;
        let full = r
            .storage_capacity
            .is_some_and(|c| stock.stored + stock.gathered >= c)
            || (r.service.is_none() && stock.gathered >= r.take * FIELD_FULL);
        let harbor = self.sea_work_mooring(work);
        if let Some(mooring) = harbor
            && mooring != work
            && !craft
            && !repair
            && !haul
            && self.boats_need_tending(mooring, false)
        {
            return Some(mooring);
        }
        let boats = harbor.is_some_and(|harbor| {
            !self.boat_free_at(harbor) || self.boats_need_tending(work, false)
        });
        let reserve = if r.edible { r.limit / 4 } else { 0 };
        (!craft
            && !repair
            && !haul
            && !full
            && !boats
            && stock.source > reserve
            && self.sea_closure(id).is_none())
        .then_some(r.field?)
    }
    /// The far site this resident can spend the next shift at, if they can
    /// last the day: fed well enough for the walk out (by way of `via`, if
    /// they stop there first), the shift and the walk back, and home before
    /// dark.
    pub(super) fn field_day(&self, i: Id, via: Option<Id>) -> Option<Id> {
        let (a, p, now) = (self.get(i), &self.s.data.people[i], self.s.clock.now);
        self.field_trip(i, p.job).filter(|&field| {
            let out = match via {
                Some(stop) => {
                    self.travel_minutes(i, a.room, stop) + self.travel_minutes(i, stop, field)
                }
                None => self.travel_minutes(i, a.room, field),
            };
            let back = self.travel_minutes(i, field, p.home);
            a.hunger as u64 + out + 100 + back < 420
                && now % 1440 + out + 100 + back < 19 * 60
                && !(matches!(self.s.data.rooms[field].portal, Portal::Sea)
                    && self.bulletin_warns_of_sea(i, out + 100 + back))
        })
    }
    /// What the work is worth to this resident: a recipe they may not make adds
    /// nothing to it.
    pub(super) fn work_supply_adjustment_for(&self, i: Id, work: Id) -> i32 {
        self.supply_adjustment(Some(i), work)
    }
    fn supply_adjustment(&self, who: Option<Id>, work: Id) -> i32 {
        // A worn road the bench can patch is work worth turning up for, the
        // way a recipe ready to make is.
        let mend_bonus = if self.road_work(work).is_some() {
            30
        } else {
            0
        };
        let craft_bonus = (if self.craft_ready(who, work) { 45 } else { 0 }) + mend_bonus;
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
        if resource.service.is_none() && self.haul_available(id) > 0 {
            return 35 + craft_bonus;
        }
        if self.s.resources[id].source <= reserve
            || self.sea_closure(id).is_some()
            || resource
                .storage_capacity
                .is_some_and(|capacity| self.s.resources[id].stored >= capacity)
            || (resource.service.is_none()
                && self.s.resources[id].gathered >= resource.take * FIELD_FULL)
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

    /// A cart lets the crew pool small cuts for a shared haul to the store.
    pub(super) fn has_basalt_cart(&self, i: Id, work: Id, resource: Id) -> bool {
        self.s.data.resources[resource].key == "basalt"
            && self
                .best_tool(i, work, ItemAbilityKind::Carry)
                .is_some_and(|cart| self.tool_ability(cart, ItemAbilityKind::Carry) > HAND_KG)
    }

    pub(super) fn basalt_cart_ready(&self, i: Id, work: Id) -> bool {
        self.s.data.resources.iter().enumerate().any(|(id, r)| {
            r.work == work
                && r.key == "basalt"
                && self.has_basalt_cart(i, work, id)
                && self.shift_haul_available(i, work, id) > 0
        })
    }

    fn shift_haul_available(&self, i: Id, work: Id, resource: Id) -> usize {
        // A partial cart load can put basalt back into an empty store while
        // the smaller cuts are still accumulating at the quarry.
        if self.s.resources[resource].stored == 0 && self.has_basalt_cart(i, work, resource) {
            return self
                .unreserved_harvest(resource)
                .min(self.resource_store_room(resource));
        }
        self.haul_available(resource)
    }

    fn haul_available(&self, resource: Id) -> usize {
        let r = &self.s.data.resources[resource];
        let stock = &self.s.resources[resource];
        let reserve = if r.edible { r.limit / 4 } else { 0 };
        if stock.gathered < r.take * HAUL_AT && stock.source > reserve {
            return 0;
        }
        self.unreserved_harvest(resource)
            .min(self.resource_store_room(resource))
    }

    pub(crate) fn unreserved_harvest(&self, resource: Id) -> usize {
        self.s.resources[resource]
            .gathered
            .saturating_sub(self.cut_awaiting_its_cutter(resource))
    }

    /// Kilograms at the far site that a resident with a signed-out tool will
    /// carry back by hand when they return it (`check_in`). A cart that came
    /// first used to take the whole pile, so the cutter came home empty-handed.
    fn cut_awaiting_its_cutter(&self, resource: Id) -> usize {
        let Some(field) = self.s.data.resources[resource].field else {
            return 0;
        };
        // Everyone with a tool out, once each and in resident order.
        let holders: BTreeSet<Id> =
            self.things.on_trips().filter_map(|t| Some(self.things.loan(t)?.to)).collect();
        holders
            .into_iter()
            .filter_map(|i| self.checked_out(i))
            .filter_map(|t| self.thing(t)?.loan?.trip)
            .filter(|trip| trip.field == field)
            .map(|trip| (trip.cut as usize).min(HAND_KG))
            .sum()
    }

    pub(crate) fn resource_store_room(&self, resource: Id) -> usize {
        self.s.data.resources[resource]
            .storage_capacity
            .map_or(usize::MAX, |c| {
                c.saturating_sub(self.s.resources[resource].stored)
            })
    }

    /// A yard shift can be spent bringing one drum to the cooperative.
    pub(super) fn start_cable_haul(&mut self, i: Id, work: Id) -> bool {
        let Some((resource, cable)) = self
            .s
            .data
            .resources
            .iter()
            .enumerate()
            .find(|(_, r)| r.work == work && r.key == CABLE && r.service.is_none())
        else {
            return false;
        };
        let Some(to) = cable.destination_room.filter(|&to| to != work) else {
            return false;
        };
        let incoming: usize = self
            .s
            .data
            .people
            .iter()
            .filter_map(|p| self.get(p.id).carried)
            .filter(|load| load.resource == resource && load.recipe.is_none())
            .map(|load| load.kg)
            .sum();
        let kg = HAND_KG
            .min(self.haul_available(resource))
            .min(self.resource_store_room(resource).saturating_sub(incoming));
        if kg == 0
            || self.s.data.people[i].job != work
            || self.get(i).carried.is_some()
            || self.tool_lesson_at_bench(i, work)
            || self.road_work(work).is_some()
            || self.craft_ready(Some(i), work)
        {
            return false;
        }
        self.s.resources[resource].gathered -= kg;
        self.edit(i).carried = Some(Carried {
            resource,
            kg,
            from: work,
            to,
            request: self.get(i).cause,
            recipe: None,
            lifted: self.s.clock.now,
            vehicle: None,
        });
        self.run_plan(
            i,
            Plan {
                act: Fetch,
                to,
                why: Some(Reason {
                    provider: "cable haul".into(),
                    need: Need::Purpose,
                    committed: true,
                    ..Reason::default()
                }),
                packed: None,
                errand: None,
                chore: None,
                visit: None,
                peer: None,
                score: 1,
            },
        );
        true
    }

    /// A shift's haul, walked. What a workplace has gathered goes to the room
    /// that keeps it on somebody's shoulder or in the workplace's cart, along
    /// the lane, where it can be met, helped and got in the way of. One walk
    /// carries what one body or one cart carries; the store fills a load at
    /// a time and the hauler comes back for the next.
    ///
    /// Only a haul with a lane to walk is walked: a store in the same room,
    /// across the water, or reached by boat or sled stays the shift's ledger
    /// haul (`haul`).
    pub(super) fn start_walked_haul(&mut self, i: Id, work: Id) -> bool {
        let job = self.s.data.people[i].job;
        if self.get(i).carried.is_some()
            || self.s.data.people[i].machine.is_some()
            || self.s.data.field_workplace(work, job)
            || (self.sea_work_mooring(job) == Some(work) && work != job)
            || self.tool_lesson_at_bench(i, work)
            // A loaded cart goes before the bench, as it does at a shift's end.
            || (self.craft_ready(Some(i), work) && !self.basalt_cart_ready(i, work))
        {
            return false;
        }
        let Some(resource) = self
            .s
            .data
            .resources
            .iter()
            .position(|r| r.work == work && r.service.is_none() && r.key != CABLE)
        else {
            return false;
        };
        let Some((to, vehicle)) = self.haul_lane(i, work, resource) else {
            return false;
        };
        let load =
            vehicle.map_or(HAND_KG, |t| self.tool_ability(t, ItemAbilityKind::Carry).max(HAND_KG));
        let incoming: usize = self
            .agents
            .iter()
            .filter_map(|a| a.carried)
            .filter(|c| c.resource == resource && c.recipe.is_none())
            .map(|c| c.kg)
            .sum();
        let kg = load
            .min(self.shift_haul_available(i, work, resource))
            .min(self.resource_store_room(resource).saturating_sub(incoming));
        if kg == 0 {
            return false;
        }
        self.s.resources[resource].gathered -= kg;
        if let Some(t) = vehicle {
            self.wear_tool(i, t, 1);
        }
        self.traffic(work, to);
        self.edit(i).carried = Some(Carried {
            resource,
            kg,
            from: work,
            to,
            request: self.get(i).cause,
            recipe: None,
            lifted: self.s.clock.now,
            vehicle,
        });
        self.run_plan(
            i,
            Plan {
                act: Fetch,
                to,
                why: Some(Reason {
                    provider: WALKED_HAUL.into(),
                    need: Need::Purpose,
                    committed: true,
                    ..Reason::default()
                }),
                packed: None,
                errand: None,
                chore: None,
                visit: None,
                peer: None,
                score: 1,
            },
        );
        true
    }

    /// What this resident is walking from a workplace to its store just now.
    pub fn walked_haul(&self, i: Id) -> Option<WalkedHaul> {
        let c = self.get(i).carried.filter(|c| c.recipe.is_none() && c.lifted != Minute::MAX)?;
        Some(WalkedHaul {
            resource: c.resource,
            kg: c.kg,
            from: c.from,
            to: c.to,
            cart: c.vehicle.and_then(|t| self.thing_item(t)),
        })
    }

    /// The room a workplace's material is walked to and the cart it goes in,
    /// when there is a lane between the two for this resident to walk.
    fn haul_lane(&self, i: Id, work: Id, resource: Id) -> Option<(Id, Option<u32>)> {        let to = self.s.data.resources[resource]
            .destination_room
            .filter(|&to| to != work)?;
        if self.s.data.district(work) != self.s.data.district(to)
            || matches!(self.s.data.rooms[to].portal, Portal::Sea)
            || self.s.data.route_for(i, work, to).is_none()
        {
            return None;
        }
        // The workplace's cart, unless somebody is already out with it.
        let out: Vec<u32> = self.agents.iter().filter_map(|a| a.carried?.vehicle).collect();
        let tool = self
            .best_tool(i, work, ItemAbilityKind::Carry)
            .filter(|t| !out.contains(t));
        let vehicle = tool.filter(|&t| {
            self.item_of(t)
                .is_some_and(|item| WHEELED.contains(&item.key.as_str()))
        });
        // A skiff or a sled is not walked up the lane.
        (tool.is_none() || vehicle.is_some()).then_some((to, vehicle))
    }

    pub(super) fn cancel_cable_haul(&mut self, i: Id) {
        if self
            .get(i)
            .carried
            .is_some_and(|load| load.recipe.is_none())
        {
            self.drop_ask(i);
            self.edit(i).plan = None;
        }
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
            .position(|r| r.work == work && r.service.is_none() && r.key != CABLE)
        else {
            return false;
        };
        let available = self.shift_haul_available(i, work, j);
        if available == 0 {
            return false;
        }
        // What can be walked waits for the next pair of legs
        // (`start_walked_haul`), unless more has piled up than a few walks
        // will shift.
        if available <= WALK_BACKLOG
            && self.haul_lane(i, work, j).is_some_and(|(_, cart)| cart.is_none())
        {
            return false;
        }
        let r = &self.s.data.resources[j];
        let destination = r.destination_room.unwrap_or(work);
        let name = r.name.clone();
        let vehicle = self.best_tool(i, work, ItemAbilityKind::Carry);
        let (load, pace) = vehicle.map_or((HAND_KG, 100), |t| {
            let v = self.item_of(t).expect("vehicle is an item");
            (
                self.tool_ability(t, ItemAbilityKind::Carry),
                if v.pace == 0 { 100 } else { v.pace },
            )
        });
        let body = self.s.data.bodies[self.s.data.people[i].body].pace.max(25);
        let one_way = if self.s.data.district(work) != self.s.data.district(destination) {
            36
        } else {
            self.walk_minutes(work, destination).unwrap_or(5)
        };
        let round = (2 * one_way * 100 * 100 / (pace as u64 * body as u64)).max(2);
        let trips = ((HAUL_SHIFT / round).max(1) as usize).min(available.div_ceil(load));
        let kg = available.min(trips * load);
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
        let vehicle_item = vehicle.and_then(|t| self.thing_item(t));
        let how = if let Some(t) = vehicle {
            let name = self.things.name(t);
            let uses = self.wear_tool(i, t, 1);
            format!("by {name} ({uses} uses remaining)")
        } else {
            "by hand".to_string()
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
            Payload::Haul {
                resource: j,
                kg,
                trips,
                destination,
                vehicle: vehicle_item,
            },
            vec![],
        );
        true
    }
    /// Whether the sea over this offshore room is too high to put out into.
    /// A boat has its own limit; the sea's own closing wind holds for all.
    pub(super) fn rough_water(&self, room: Id, boat: Option<u32>) -> bool {
        let key = &self.s.data.rooms[room].key;
        let limit = self.boat_wind_limit(boat);
        self.s
            .data
            .landmarks
            .iter()
            .position(|l| &Content::sea_key(&l.name) == key)
            .and_then(|site| self.sea(site))
            .is_some_and(|sea| {
                sea.closed || self.weather().wind_kmh as i64 > limit - sea.fetch_m as i64 / 1000
            })
    }
    /// Whether this resident has anything to make where they work: the same
    /// read of the bench the work itself is scored on.
    pub(super) fn craft_ready(&self, who: Option<Id>, work: Id) -> bool {
        self.s.data.recipes.iter().any(|recipe| {
            recipe.work_room == work
                && who.is_none_or(|i| self.may_make(i, recipe))
                && self.recipe_ready(recipe)
        })
    }
    /// The job at this resident's own bench that cannot be worked for want of
    /// one material: the first recipe they are allowed to make there that has
    /// room for its output, and the first input the store is short of, with the
    /// kilograms it lacks. A bench with nothing on the list asks for nothing.
    pub(super) fn deferred_job(&self, i: Id) -> Option<(Id, Id, usize)> {
        let person = &self.s.data.people[i];
        if person.machine.is_some() {
            return None;
        }
        let work = person.job;
        let (id, recipe) = self
            .s
            .data
            .recipes
            .iter()
            .enumerate()
            .filter(|(_, recipe)| {
                recipe.work_room == work
                    && self.may_make(i, recipe)
                    && self.recipe_service_ready(recipe)
                    && !self.draws_fresh(recipe)
                    && self.output_vacant(recipe)
            })
            .min_by_key(|(_, recipe)| recipe.key != power::PART)?;
        for input in &recipe.inputs {
            let j = input.resource_id;
            let need = input.kg.saturating_add(self.s.data.resources[j].daily_use);
            let have = self.s.resources[j].stored;
            if have < need {
                return Some((id, j, need - have));
            }
        }
        None
    }
    /// What stops this resident's own bench: the recipe they would make next,
    /// the material its store is short of and by how many kilograms. `None`
    /// while the bench has something it can make, the same reading the
    /// fetch is asked on (`material_request`). Read-only, for observers.
    pub fn bench_waiting_on(&self, i: Id) -> Option<(Id, Id, usize)> {
        if self.craft_ready(Some(i), self.s.data.people[i].job) {
            return None;
        }
        self.deferred_job(i)
    }
    /// The material a deferred job is waiting on, lying in a room this resident
    /// may walk to, and the finite amount one pair of hands can bring back: the
    /// least of what the bench lacks, what lies at the source, a hand-load and
    /// room in the store. Nothing is asked for while the bench has work to do,
    /// from a room the resident may not enter, or from the room they stand in.
    pub(super) fn material_request(&self, i: Id) -> Option<Carried> {
        let (recipe, resource, deficit) = self.deferred_job(i)?;
        if self.craft_ready(Some(i), self.s.data.people[i].job) {
            return None;
        }
        let material = &self.s.data.resources[resource];
        // The pooled basalt is still at the cut. Benches use it once the cart
        // puts it into the store, where it is available to all their recipes.
        if self.has_basalt_cart(i, material.work, resource) {
            return None;
        }
        let source = material.destination_room?;
        let here = self.get(i).room;
        let room = self.s.data.resources[resource]
            .storage_capacity
            .map_or(usize::MAX, |capacity| {
                capacity.saturating_sub(self.s.resources[resource].stored)
            });
        let kg = HAND_KG
            .min(self.unreserved_harvest(resource))
            .min(deficit)
            .min(room);
        if kg == 0 || source == here || self.s.data.route_for(i, here, source).is_none() {
            return None;
        }
        // The walk is the walk the work itself is walked on, and the kilograms
        // in hand have to be worth the minutes afoot.
        let one_way = if self.s.data.district(here) != self.s.data.district(source) {
            36
        } else {
            self.walk_minutes(here, source).unwrap_or(5)
        };
        if (kg as u64) * FETCH_MINUTES_PER_KG < one_way {
            return None;
        }
        Some(Carried {
            resource,
            kg,
            from: source,
            to: self.s.data.people[i].job,
            request: 0,
            recipe: Some(recipe),
            lifted: Minute::MAX,
            vehicle: None,
        })
    }
    /// Lift the asked-for material into the resident's hands where it lies and
    /// send them back the way they came, load in hand. A source that came empty
    /// while they were walking is a trip spent, and the island says so.
    pub(super) fn lift(&mut self, i: Id, asked: Carried) {
        let recipe = asked.recipe.expect("a fetch names the recipe it unblocks");
        let here = self.get(i).room;
        let name = self.s.data.resources[asked.resource].name.clone();
        let kg = asked.kg.min(self.unreserved_harvest(asked.resource));
        if kg == 0 {
            self.edit(i).carried = None;
            return self.fail(
                i,
                &format!(
                    "{name}: nothing lying at {}",
                    self.s.data.rooms[here].spoken()
                ),
            );
        }
        self.s.resources[asked.resource].gathered -= kg;
        let load = Carried {
            kg,
            lifted: self.s.clock.now,
            ..asked
        };
        self.edit(i).carried = Some(load);
        self.log(
            i,
            "resources",
            "fetch",
            None,
            format!(
                "{name}: {kg} kg lifted at {}, {} kg left where it lay, for the {} to be worked",
                self.s.data.rooms[here].spoken(),
                self.s.resources[asked.resource].gathered,
                self.s.data.recipes[recipe].key
            ),
            Payload::Fetch {
                resource: asked.resource,
                kg,
                from: here,
                to: asked.to,
                recipe,
                request: asked.request,
            },
            vec![asked.request],
        );
        let to = asked.to;
        self.run_plan(
            i,
            Plan {
                why: None,
                packed: None,
                errand: None,
                chore: None,
                visit: None,
                act: Act::Fetch,
                to,
                peer: None,
                score: 1,
            },
        );
    }
    /// Put the carried material into the store of the room whose work is waiting
    /// on it. The job itself is worked by whoever next works the bench.
    pub(super) fn deliver(&mut self, i: Id) {
        let Some(carried) = self.edit(i).carried.take() else {
            return;
        };
        // Only a load that was lifted at its room is put down anywhere: an ask
        // that was never walked to its source moves no material.
        if carried.lifted == Minute::MAX {
            return;
        }
        let resource = carried.resource;
        let name = self.s.data.resources[resource].name.clone();
        let kg = carried.kg.min(self.resource_store_room(resource));
        self.s.resources[resource].stored += kg;
        let Some(recipe) = carried.recipe else {
            // A competing delivery may have filled the store during the walk.
            self.s.resources[resource].gathered += carried.kg - kg;
            self.edit(i).plan = None;
            if kg > 0 {
                self.s.stats.hauled += kg as u64;
                self.log(
                    i,
                    "resources",
                    "haul",
                    None,
                    if self.s.data.resources[resource].key == CABLE {
                        format!(
                            "{name}: carried a {kg} kg drum to {}",
                            self.s.data.rooms[carried.to].spoken()
                        )
                    } else {
                        let how = carried.vehicle.map_or_else(
                            || "on a shoulder".to_string(),
                            |t| format!("by {}", self.things.name(t)),
                        );
                        format!(
                            "{name}: {kg} kg walked {how} from {} to {}",
                            self.s.data.rooms[carried.from].spoken(),
                            self.s.data.rooms[carried.to].spoken()
                        )
                    },
                    Payload::Haul {
                        resource,
                        kg,
                        trips: 1,
                        destination: carried.to,
                        vehicle: carried.vehicle.and_then(|t| self.thing_item(t)),
                    },
                    vec![carried.request],
                );
                self.pay_work(i);
            }
            return;
        };
        self.s.stats.fetched += kg as u64;
        self.log(
            i,
            "resources",
            "deliver",
            None,
            format!(
                "{name}: {} kg carried from {} to {}, {} kg in the store for the {}",
                kg,
                self.s.data.rooms[carried.from].spoken(),
                self.s.data.rooms[carried.to].spoken(),
                self.s.resources[resource].stored,
                self.s.data.recipes[recipe].key
            ),
            // The room is the one the load was promised to, read from the ask
            // itself: a walk that ended in a ferry arrival is finished before
            // the resident is written into their new room.
            Payload::Deliver {
                resource,
                kg,
                from: carried.from,
                to: carried.to,
                recipe,
                request: carried.request,
            },
            vec![carried.request],
        );
    }
    /// A resident who turns from a fetch leaves the ask behind them. A load
    /// already lifted goes back to the room it was lifted from, so a material
    /// is neither lost nor doubled by a walk given up on.
    pub(super) fn drop_ask(&mut self, i: Id) {
        let Some(load) = self
            .edit(i)
            .carried
            .take()
            .filter(|asked| asked.lifted < Minute::MAX)
        else {
            return;
        };
        self.s.resources[load.resource].gathered += load.kg;
        let Some(recipe) = load.recipe else {
            return;
        };
        let (name, room) = (
            self.s.data.resources[load.resource].name.clone(),
            self.s.data.rooms[load.from].name.clone(),
        );
        self.log(
            i,
            "resources",
            "fetch",
            None,
            format!(
                "{name}: {} kg left where they lie at the {}, the {} still waiting",
                load.kg, room, self.s.data.recipes[recipe].key
            ),
            Payload::Fetch {
                resource: load.resource,
                kg: 0,
                from: load.from,
                to: load.to,
                recipe,
                request: load.request,
            },
            vec![load.request],
        );
    }
    fn sea_closure(&self, id: Id) -> Option<geography::Sea> {
        self.sea(self.s.data.resources[id].site)
            .filter(|s| s.closed)
    }
    fn surplus_preservation(&self, i: Id, resource: Id, kg: usize) -> Option<(Id, usize)> {
        let r = &self.s.data.resources[resource];
        let counter = r.service?;
        let output = match r.key.as_str() {
            "cod" => "smoked-fish",
            "kelp" => "dried-kelp",
            _ => return None,
        };
        // Keep two ordinary hauls' worth available for today's counter trade.
        // Only divert fresh catch, even when some of the counter stock is aged.
        if self.s.stock[counter] < 2 * r.take
            || !storms::spell_ahead(self.s.seed, self.s.clock.now, 1440)
                .is_some_and(|spell| spell.kind == storms::SpellKind::Gale)
        {
            return None;
        }
        self.s
            .data
            .recipes
            .iter()
            .enumerate()
            .find_map(|(id, recipe)| {
                let [input] = recipe.inputs.as_slice() else {
                    return None;
                };
                (recipe.work_room == r.work
                    && input.resource_id == resource
                    && input.kg < kg
                    && self.s.data.items[recipe.output_item].key == output
                    && self.may_make(i, recipe)
                    && self.recipe_service_ready(recipe)
                    && self.curing_salt_ready(recipe)
                    && self.output_vacant(recipe))
                .then_some((id, input.kg))
            })
    }

    pub(super) fn land_boat_catch(&mut self, i: Id) {
        let harbor = self.get(i).room;
        let loads = std::mem::take(&mut self.edit(i).boat_catch);
        // Who is on the pier to haul the basket up, and whether a gull gets
        // into it first (`landing.rs`): what it takes is never counted.
        let aboard: usize = loads.iter().map(|load| load.kg).sum();
        let hands = self.landing_hands(i, harbor, aboard);
        let mut gull = hands.lost;
        let mut basket: Option<(Id, Option<u32>, usize, u64)> = None;
        for load in loads {
            let preservation = self.surplus_preservation(i, load.resource, load.kg);
            let mut counter_kg = load.kg - preservation.map_or(0, |(_, kg)| kg);
            if gull > 0 && counter_kg > gull {
                counter_kg -= gull;
                gull = 0;
            }
            self.receive_harvest(i, load.resource, counter_kg);
            let resource = &self.s.data.resources[load.resource];
            let destination = resource.destination_room.unwrap_or(harbor);
            let boat = self.s.events.iter().rev().find_map(|event| {
                if event.id == load.event {
                    crate::Catch::of(&self.s.data, event).and_then(|catch| catch.boat)
                } else {
                    None
                }
            });
            let landing = self.log(
                i,
                "resources",
                "landed catch",
                None,
                format!(
                    "{} unloaded {} kg of {} at {} for {}.",
                    self.s.data.people[i].name,
                    counter_kg,
                    resource.name,
                    self.s.data.rooms[harbor].spoken(),
                    self.s.data.rooms[destination].spoken(),
                ),
                Payload::Harvest {
                    site: resource.site,
                    resource: Some(load.resource),
                    kg: counter_kg,
                    destination: Some(destination),
                    tool: None,
                    uses_remaining: None,
                    tool_container: None,
                    boat,
                },
                vec![load.event],
            );
            self.note_landing(i, load.resource, counter_kg, landing);
            if let Some((recipe, _)) = preservation {
                self.finish_recipe(i, recipe, Some(landing), None);
            }
            let b = basket.get_or_insert((load.resource, boat, 0, landing));
            b.2 += counter_kg;
        }
        if let Some((resource, boat, kg, landing)) = basket {
            // A gull that found nothing worth taking took nothing.
            let hands = crate::landing::Hands { lost: hands.lost - gull, ..hands };
            let boat = boat.or(self.s.baskets.docked.filter(|&(who, _)| who == i).map(|(_, boat)| boat));
            self.weigh_basket(i, harbor, resource, boat, kg, hands, landing);
        }
    }

    fn receive_harvest(&mut self, i: Id, resource: Id, kg: usize) {
        if self.s.data.resources[resource].key == "kelp" {
            self.s.power.works.trim(i, self.s.clock.now, kg);
        }
        if let Some(service) = self.s.data.resources[resource].service {
            self.s.stock[service] += kg;
        } else {
            self.s.resources[resource].gathered += kg;
        }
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
                    "{} called off the {} haul: {} wind {} km/h over {} m of open water.",
                    self.s.data.people[i].name,
                    self.s.data.resources[j].name,
                    sea.from,
                    self.weather().wind_kmh,
                    sea.fetch_m
                ),
                Payload::Failure,
                vec![],
            );
            return;
        }
        let field = self.s.data.resources[j]
            .field
            .filter(|&room| matches!(self.s.data.rooms[room].portal, Portal::Trail | Portal::Sea));
        let offshore = field.filter(|&room| matches!(self.s.data.rooms[room].portal, Portal::Sea));
        // A bench shift can haul stone already cut, but it cannot add to
        // the pile at the quarry. That requires a shift at the actual site.
        if field.is_some_and(|room| self.get(i).room != room)
            || (offshore.is_some() && self.get(i).boat.is_none())
        {
            return;
        }
        let aboard: usize = if offshore.is_some() {
            self.agents
                .iter()
                .flat_map(|a| &a.boat_catch)
                .filter(|load| load.resource == j)
                .map(|load| load.kg)
                .sum()
        } else {
            0
        };
        let storage = self
            .resource_store_room(j)
            .saturating_sub(self.s.resources[j].gathered)
            .saturating_sub(aboard);
        // A tool signed out of the cabinet for this trip is the one in hand.
        let tool = self
            .checked_out(i)
            .filter(|&t| {
                self.field_tool_in_hand(i, t, j)
                    && self.tool_ability(t, ItemAbilityKind::Harvest) > 0
            })
            .or_else(|| self.best_tool(i, work, ItemAbilityKind::Harvest));
        let (kg, site, name, remaining, destination, tool) = {
            let resource = &self.s.data.resources[j];
            let reserve = if resource.edible {
                resource.limit / 4
            } else {
                0
            };
            let available = self.s.resources[j].source.saturating_sub(reserve);
            let base_kg = available.min(resource.take).min(storage);
            let bonus = tool.map_or(0, |t| self.tool_ability(t, ItemAbilityKind::Harvest));
            let kg = available
                .min(resource.take.saturating_add(bonus))
                .min(storage);
            // A crew hauling its signed-out net wears it even on a small
            // catch. For optional tools compare capacity before stock
            // abundance scales the catch, so a lean season doesn't erase
            // the work the tool did (or a rich one invent it).
            let tool = tool.filter(|&t| {
                kg > base_kg || (offshore.is_some() && self.field_tool_in_hand(i, t, j))
            });
            // Only fish and shellfish follow the wild stocks (ecology::SEAFOOD).
            let doy = self.ecology_doy();
            let kg = self.s.ecology.harvest(&resource.key, kg, doy);
            if kg == 0 {
                return;
            }
            self.s.resources[j].source -= kg;
            (
                kg,
                resource.site,
                resource.name.clone(),
                self.s.resources[j].source,
                resource
                    .destination_room
                    .expect("resolved resource destination"),
                tool,
            )
        };
        let (tool_name, uses_remaining, tool_item, tool_container) = if let Some(t) = tool {
            let item = self.thing_item(t).expect("tool is an item");
            let container = self.stored_in(t);
            let name = self.things.name(t);
            let label = match container {
                Some(c) => format!("{name} from {}", self.s.data.containers[c].name),
                None => name,
            };
            if self.field_tool_in_hand(i, t, j) {
                self.note_field_cut(i, t, j, kg);
            }
            let uses_remaining = self.wear_tool(i, t, 1);
            (
                Some(label),
                Some(uses_remaining.max(0) as usize),
                Some(item),
                container,
            )
        } else {
            (None, None, None, None)
        };
        if offshore.is_none() {
            self.receive_harvest(i, j, kg);
        }
        self.s.stats.harvested[j] += kg;
        let handoff = offshore.map_or_else(
            || format!("to {}", self.s.data.rooms[destination].key),
            |_| "aboard".into(),
        );
        let detail = match (&tool_name, uses_remaining) {
            (Some(tool), Some(uses)) => format!(
                "{name}: {kg} kg using {tool} ({uses} uses remaining) {handoff}, {remaining} kg remaining"
            ),
            _ => format!("{name}: {kg} kg {handoff}, {remaining} kg remaining"),
        };
        let event = self.log(
            i,
            "resources",
            "harvest",
            None,
            detail,
            Payload::Harvest {
                site,
                resource: Some(j),
                kg,
                destination: Some(
                    offshore.map_or(destination, |water| self.s.data.rooms[water].parent),
                ),
                tool: tool_item,
                uses_remaining,
                tool_container,
                boat: offshore.and(self.get(i).boat),
            },
            vec![],
        );
        if offshore.is_none() {
            self.note_landing(i, j, kg, event);
        }
        if offshore.is_some() {
            self.edit(i).boat_catch.push(crate::voyage::BoatCatch {
                resource: j,
                kg,
                event,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Over four days a workplace's material reaches its store on somebody's
    /// shoulder or in the cart: a load at a time, walked the whole way by
    /// one resident who is on the lane with it, and never more than a body
    /// or the cart carries.
    #[test]
    fn a_haul_is_walked_a_load_at_a_time() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let mut out: BTreeMap<Id, (WalkedHaul, bool)> = BTreeMap::new();
        let (mut walked, mut carted, mut on_the_lane) = (0, 0, 0);
        for minute in 0..4 * 1440 {
            sim.advance(minute);
            let hauling: BTreeMap<Id, WalkedHaul> =
                (0..sim.agents.len()).filter_map(|i| Some((i, sim.walked_haul(i)?))).collect();
            for (&i, h) in &hauling {
                let d = &sim.s.data;
                if d.resources[h.resource].key == CABLE {
                    continue;
                }
                assert!(h.kg > 0 && (h.kg <= HAND_KG || h.cart.is_some()), "{h:?}");
                assert_eq!(d.district(h.from), d.district(h.to));
                assert_ne!(h.from, h.to);
                if let Some(cart) = h.cart {
                    assert!(WHEELED.contains(&d.items[cart].key.as_str()));
                }
                let travelling = sim.get(i).act == Act::Travel;
                out.entry(i).or_insert((*h, false)).1 |= travelling;
            }
            // Whoever has put a load down put down the one they set out with.
            let done: Vec<Id> = out.keys().copied().filter(|i| !hauling.contains_key(i)).collect();
            for i in done {
                let (h, travelled) = out.remove(&i).unwrap();
                walked += 1;
                carted += usize::from(h.cart.is_some());
                on_the_lane += usize::from(travelled);
            }
        }
        assert!(walked >= 40, "{walked} hauls walked in four days");
        assert!(carted >= 2, "{carted} of them in a cart");
        assert!(on_the_lane * 10 >= walked * 9, "{on_the_lane} of {walked} were seen on the lane");
    }

    /// `rehearse` aims a camera at a minute and a place; this lists the
    /// first days' walked hauls with where the carrier is each minute.
    #[test]
    #[ignore]
    fn where_to_look() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        for minute in 0..5 * 1440 {
            sim.advance(minute);
            if minute < 3 * 1440 + 600 {
                continue;
            }
            for i in 0..sim.agents.len() {
                let Some(h) = sim.walked_haul(i) else { continue };
                let (d, a) = (&sim.s.data, sim.get(i));
                if d.resources[h.resource].key == CABLE || a.act != Act::Travel {
                    continue;
                }
                let t = (minute - a.start) as f64 / (a.end - a.start).max(1) as f64;
                let ([x, z, _], _) = d.travel_leg(a.room, a.target, a.crossing).sample(t);
                println!(
                    "minute {minute} x {x:.1} z {z:.1}: {} with {} kg {} to {}{}",
                    d.people[i].name,
                    h.kg,
                    d.resources[h.resource].name,
                    d.rooms[h.to].key,
                    if h.cart.is_some() { " (cart)" } else { "" }
                );
            }
        }
    }
}
