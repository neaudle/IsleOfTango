//! Daily supply, workplace incentives, crafting, harvest and tool wear.

use super::*;

/// What a body carries in one trip, kilograms.
pub(crate) const HAND_KG: usize = 12;
/// Minutes of a shift a haul has to spend on the road.
const HAUL_SHIFT: u64 = 100;
/// A shift is spent hauling once this many shifts' harvest lies at the source.
const HAUL_AT: usize = 4;
/// Harvesting stops when this many shifts' harvest lies at the source.
const FIELD_FULL: usize = 10;
/// Minutes of walking one fetched kilogram has to be worth. A walk for a pinch
/// of material is a shift wasted, the way a haul is only worth the shift it
/// spends on the road.
const FETCH_MINUTES_PER_KG: u64 = 40;

impl Sim {
    pub(super) fn complete_work(&mut self, i: Id, work: Id) {
        // At a far harvest site only the harvest is done; the workplace keeps
        // its crafting, repairs and hauling for the days spent at its bench.
        let job = self.s.data.people[i].job;
        if self.s.data.field_workplace(work, job) {
            return self.harvest(i, job);
        }
        if !self.craft_at(i, work)
            && !self.tend_boats(i, work)
            && !self.maintain(i, work)
            && !self.haul(i, work)
        {
            self.harvest(i, work);
        }
    }

    pub(super) fn refresh_supplies(&mut self, day: u64) {
        self.s.stock = self.s.data.supplies(self.agents.len());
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
    fn recipe_ready(&self, recipe: &Recipe) -> bool {
        let output = recipe.output_item;
        let container = recipe.output_container;
        let has_room = self.s.container_inventory[container]
            .iter()
            .map(|slot| slot.count)
            .sum::<usize>()
            < self.s.data.containers[container].capacity;
        let output_available = self.s.container_inventory[container][output].count == 0;
        has_room
            && output_available
            && recipe.inputs.iter().all(|input| {
                let resource = &self.s.data.resources[input.resource_id];
                self.s.resources[input.resource_id].stored
                    >= input.kg.saturating_add(resource.daily_use)
            })
    }
    fn craft_at(&mut self, i: Id, work: Id) -> bool {
        let Some(recipe_id) = self.s.data.recipes.iter().position(|recipe| {
            recipe.work_room == work && self.may_make(i, recipe) && self.recipe_ready(recipe)
        }) else {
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
        self.s.container_inventory[container][item] = ItemStack::one(&self.s.data.items[item]);
        self.s.stats.crafted += 1;
        self.log(
            i,
            "production",
            "crafted",
            None,
            detail,
            Payload::Craft {
                recipe: recipe_id,
                inputs,
                item,
                container,
            },
            vec![],
        );
        true
    }
    /// The outpost room a resident should work at instead of their workplace:
    /// when the shift would be spent harvesting at a far landmark and nothing
    /// at the workplace itself (a recipe to make, a road to patch, a load to
    /// haul) is waiting on them.
    pub(super) fn field_trip(&self, i: Id, work: Id) -> Option<Id> {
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
        let town = self.s.data.district(work);
        let repair = stock.stored.saturating_sub(r.daily_use) >= 2
            && matches!(r.key.as_str(), "basalt" | "reclaimed-steel")
            && self
                .s
                .data
                .streets()
                .iter()
                .zip(&self.s.surfaces)
                .any(|(s, w)| w.wear >= 55 && s.town == town && s.road);
        let haul = r.service.is_none() && stock.gathered >= r.take * HAUL_AT;
        let full = r
            .storage_capacity
            .is_some_and(|c| stock.stored + stock.gathered >= c)
            || (r.service.is_none() && stock.gathered >= r.take * FIELD_FULL);
        let boats = r.field.is_some_and(|f| {
            let harbor = self.s.data.rooms[f].parent;
            matches!(self.s.data.rooms[f].portal, Portal::Sea)
                && (!self.boat_free_at(harbor) || self.boats_need_tending(work))
        });
        (!craft
            && !repair
            && !haul
            && !full
            && !boats
            && stock.source > 0
            && self.sea_closure(id).is_none())
        .then_some(r.field?)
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
        let craft_bonus = if self.craft_ready(who, work) { 45 } else { 0 };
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
        let vehicle = self.best_tool(i, work, ItemAbilityKind::Carry);
        let (load, pace) = vehicle.map_or((HAND_KG, 100), |(item, cabinet)| {
            let v = &self.s.data.items[item];
            (
                self.tool_ability(i, item, cabinet, ItemAbilityKind::Carry),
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
        let how = if let Some((item, cabinet)) = vehicle {
            let uses = self.wear_tool(i, item, cabinet);
            format!(
                "by {} ({uses} uses remaining)",
                self.s.data.items[item].name
            )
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
                vehicle: vehicle.map(|(item, _)| item),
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
        let has_room = |container: Id| {
            self.s.container_inventory[container]
                .iter()
                .map(|slot| slot.count)
                .sum::<usize>()
                < self.s.data.containers[container].capacity
        };
        let (id, recipe) = self.s.data.recipes.iter().enumerate().find(|(_, recipe)| {
            recipe.work_room == work
                && self.may_make(i, recipe)
                && has_room(recipe.output_container)
                && self.s.container_inventory[recipe.output_container][recipe.output_item].count
                    == 0
        })?;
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
        let source = self.s.data.resources[resource].destination_room?;
        let here = self.get(i).room;
        let room = self.s.data.resources[resource]
            .storage_capacity
            .map_or(usize::MAX, |capacity| {
                capacity.saturating_sub(self.s.resources[resource].stored)
            });
        let kg = HAND_KG
            .min(self.s.resources[resource].gathered)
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
            recipe,
            lifted: Minute::MAX,
        })
    }
    /// Lift the asked-for material into the resident's hands where it lies and
    /// send them back the way they came, load in hand. A source that came empty
    /// while they were walking is a trip spent, and the island says so.
    pub(super) fn lift(&mut self, i: Id, asked: Carried) {
        let here = self.get(i).room;
        let name = self.s.data.resources[asked.resource].name.clone();
        let kg = asked.kg.min(self.s.resources[asked.resource].gathered);
        if kg == 0 {
            self.edit(i).carried = None;
            return self.fail(
                i,
                &format!(
                    "{name}: nothing lying at the {}",
                    self.s.data.rooms[here].name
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
                "{name}: {kg} kg lifted at the {}, {} kg left where it lay, for the {} to be worked",
                self.s.data.rooms[here].name,
                self.s.resources[asked.resource].gathered,
                self.s.data.recipes[asked.recipe].key
            ),
            Payload::Fetch {
                resource: asked.resource,
                kg,
                from: here,
                to: asked.to,
                recipe: asked.recipe,
                request: asked.request,
            },
            vec![asked.request],
        );
        let to = asked.to;
        self.run_plan(
            i,
            Plan {
                packed: None,
                errand: None,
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
        let room = self.s.data.resources[resource]
            .storage_capacity
            .map_or(usize::MAX, |capacity| {
                capacity.saturating_sub(self.s.resources[resource].stored)
            });
        let kg = carried.kg.min(room);
        self.s.resources[resource].stored += kg;
        self.s.stats.fetched += kg as u64;
        self.log(
            i,
            "resources",
            "deliver",
            None,
            format!(
                "{name}: {} kg carried from the {} to the {}, {} kg in the store for the {}",
                kg,
                self.s.data.rooms[carried.from].name,
                self.s.data.rooms[carried.to].name,
                self.s.resources[resource].stored,
                self.s.data.recipes[carried.recipe].key
            ),
            // The room is the one the load was promised to, read from the ask
            // itself: a walk that ended in a ferry arrival is finished before
            // the resident is written into their new room.
            Payload::Deliver {
                resource,
                kg,
                from: carried.from,
                to: carried.to,
                recipe: carried.recipe,
                request: carried.request,
            },
            vec![carried.request],
        );
    }
    /// The other end of a heavy load. A request for help that the island
    /// ACCEPTED is answered with hands when the hands that asked are standing
    /// with a full hand-load in them: the one pair of hands that very request
    /// named - by id, off the telling the island just wrote, and off nobody's
    /// nearness - takes half of that load into their own hands and walks it to
    /// the room whose work is waiting on it, where the delivery above puts it in
    /// the same store the first pair of hands walk theirs into. Nothing is
    /// asked, lifted, weighed or planned by it: the material, the source, the
    /// job and the whole weight are the ones the deferred job asked for, and
    /// each pair of hands ends up carrying less than a hand-load. The half hour
    /// the accepted help is spent on is spent walking, for these hands.
    pub(super) fn share_the_load(&mut self, helper: Id, carrier: Id, said: u64) -> bool {
        // The heavy load is the island's own heaviest: the full hand-load
        // `material_request` asks of one pair of hands, and `lift` puts in their
        // hands. A pinch is not what has them stooped, and a load that is not in
        // anybody's hands yet is carried by nobody.
        let Some(load) = self
            .get(carrier)
            .carried
            .filter(|carried| carried.lifted < Minute::MAX && carried.kg == HAND_KG)
        else {
            return false;
        };
        let room = self.get(carrier).room;
        // The road has to be one the clock can count for BOTH pairs of hands:
        // the island's own travel rule refuses a walk of no minutes at all, and
        // a store room built over the shop the load is kept for is walked to in
        // no minutes at all.
        let first_leg = |sim: &Self, who: Id| {
            sim.s
                .data
                .route_for(who, room, load.to)
                .and_then(|path| path.first().copied())
                .map_or(0, |next| sim.leg_minutes(room, next))
        };
        let (for_the_helper, for_the_asking) = (first_leg(self, helper), first_leg(self, carrier));
        // The hands that take the other end stand where the load was lifted,
        // carry nothing of their own - the island's own rule that a pair of
        // hands carries one thing at a time - and are flesh the way the hands
        // that asked are.
        if for_the_helper == 0
            || for_the_asking == 0
            || self.get(helper).room != room
            || self.get(helper).carried.is_some()
            || self.s.data.people[helper].machine.is_some()
            || self.s.data.people[carrier].machine.is_some()
        {
            return false;
        }
        // One load, two pairs of hands: the hands that asked for help are the
        // ones it is a relief to, so the heavier end goes with the helper.
        let (mine, theirs) = (load.kg / 2, load.kg - load.kg / 2);
        let now = self.s.clock.now;
        self.edit(carrier).carried = Some(Carried { kg: mine, ..load });
        self.edit(helper).carried = Some(Carried {
            kg: theirs,
            lifted: now,
            ..load
        });
        let (name, from, to, job) = (
            self.s.data.resources[load.resource].name.clone(),
            self.s.data.rooms[load.from].name.clone(),
            self.s.data.rooms[load.to].name.clone(),
            self.s.data.recipes[load.recipe].key.clone(),
        );
        let (helper_name, carrier_name) = (
            self.s.data.people[helper].name.clone(),
            self.s.data.people[carrier].name.clone(),
        );
        let told = format!(
            "{helper_name} took {theirs} kg of {name} off {carrier_name} at the {from}: {mine} kg \
             left in the hands that lifted them for the {to} to work the {job}"
        );
        let id = self.log(
            helper,
            "resources",
            "co-carried",
            Some(carrier),
            told.clone(),
            Payload::CoCarried {
                resource: load.resource,
                kg: theirs,
                from: load.from,
                to: load.to,
                recipe: load.recipe,
                carrier,
                helper,
            },
            vec![said],
        );
        self.s.stats.co_carried += 1;
        self.remember(helper, id, told);
        self.remember(
            carrier,
            id,
            format!("{helper_name} took the other end of the {name} he was carrying"),
        );
        // The walk is the walk the load was already being walked: the same fetch
        // to the same bench, so the second pair of hands arrive where the load
        // was promised and put their half in the same store, by the rule that
        // already lands a fetched load. The half hour the accepted help would
        // have spent at the asker's side is spent walking, so these hands come
        // off that half hour first - the same lifting out of the clock the
        // accepted request itself does when it interrupts a body.
        let until = self.get(helper).end;
        assert!(self.s.clock.queue.remove(&(until, helper)));
        self.run_plan(
            helper,
            Plan {
                packed: None,
                act: Act::Fetch,
                to: load.to,
                peer: None,
                score: 1,
                errand: None,
            },
        );
        true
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
                load.kg, room, self.s.data.recipes[load.recipe].key
            ),
            Payload::Fetch {
                resource: load.resource,
                kg: 0,
                from: load.from,
                to: load.to,
                recipe: load.recipe,
                request: load.request,
            },
            vec![load.request],
        );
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
                Payload::Failure,
                vec![],
            );
            return;
        }
        let inventory = self.s.resources[j].stored;
        let tool = self.best_tool(i, work, ItemAbilityKind::Harvest);
        let (kg, site, name, remaining, destination, service, tool) = {
            let resource = &self.s.data.resources[j];
            let reserve = if resource.edible {
                resource.limit / 4
            } else {
                0
            };
            let storage = resource.storage_capacity.map_or(usize::MAX, |capacity| {
                capacity.saturating_sub(inventory + self.s.resources[j].gathered)
            });
            let available = self.s.resources[j].source.saturating_sub(reserve);
            let base_kg = available.min(resource.take).min(storage);
            let bonus = tool.map_or(0, |(item, cabinet)| {
                self.tool_ability(i, item, cabinet, ItemAbilityKind::Harvest)
            });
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
                let uses_remaining = self.wear_tool(i, item, container);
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
        self.log(i,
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
            Payload::Harvest {
            site,
            kg,
            destination: Some(destination),
            tool: tool_item,
            uses_remaining,
            tool_container,
        },vec![]);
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
