//! Rebuild derived state and verify occupancy, reservations and resident invariants.

use super::*;

impl Sim {
    pub fn restore(mut s: State, mut agents: Vec<Agent>) -> Result<Self, String> {
        Self::restore_hunt_item(&mut s, &mut agents);
        // Saved plans reference chore indices, so add the new errand at the end.
        if !s.data.chores.iter().any(|chore| chore.key == "fetch-water") {
            for chore in &mut s.data.chores {
                if chore.water == 0 {
                    chore.water = match chore.key.as_str() {
                        "wash-up" => 2,
                        "wash-linen" => 3,
                        _ => 0,
                    };
                }
            }
            s.data.chores.push(
                toml::from_str(include_str!(
                    "../../../content/craft/chores/0029-fetch-water.toml"
                ))
                .map_err(|e| e.to_string())?,
            );
        }
        s.data.resolve()?;
        // Older saves carry their own item definitions. Restore missing
        // measurements before migrating their bags to the new fit limits.
        let needs_cut = |item: &Item| item.category == "outerwear" && item.garment.is_none();
        let needs_size = |item: &Item| {
            item.size.is_none() && matches!(item.key.as_str(), "stone-chisel" | "hand-sledge")
        };
        if s.data
            .items
            .iter()
            .any(|item| needs_cut(item) || needs_size(item))
        {
            let fresh: Content =
                toml::from_str(layout::village_toml()).map_err(|e| e.to_string())?;
            for item in s
                .data
                .items
                .iter_mut()
                .filter(|item| needs_cut(item) || needs_size(item))
            {
                if let Some(current) = fresh.items.iter().find(|current| current.key == item.key) {
                    if needs_cut(item) {
                        item.garment = current.garment.clone();
                    }
                    if needs_size(item) {
                        item.size = current.size;
                    }
                }
            }
        }
        if s.surfaces.is_empty() {
            s.surfaces
                .resize(s.data.streets().len(), Surface::default());
        } else if s.surfaces.len() != s.data.streets().len() {
            return Err("incompatible street network".into());
        }
        if s.stats.harvested.is_empty() {
            s.stats.harvested = vec![0; s.data.resources.len()];
        } else if s.stats.harvested.len() != s.data.resources.len() {
            return Err("incompatible resource harvest statistics".into());
        }
        if s.version != SAVE_VERSION
            || s.stock.len() != s.data.objects.len()
            || s.resources.len() != s.data.resources.len()
            || s.resources
                .iter()
                .zip(&s.data.resources)
                .any(|(stock, r)| stock.source > r.limit)
            || agents.len() != s.data.people.len()
        {
            return Err("incompatible state".into());
        }
        RoadRide::validate(&s.road_rides, &s.data, &agents)?;
        crate::walk::RoadPatch::validate(&s.data, &agents)?;
        s.field_games.validate(&s.data, &agents, s.clock.now)?;
        s.target_range.validate(&s.data, &agents, s.clock.now)?;
        s.table_games.validate(&s.data, &agents, s.clock.now)?;
        s.cups.validate(&s.data, &agents, s.clock.now)?;
        s.clinic.validate(agents.len(), s.road_rides.len())?;
        if !s.wash_house.valid(agents.len()) {
            return Err("invalid wash house".into());
        }
        if !s.wastewater.valid(&s) {
            return Err("invalid wastewater branch".into());
        }
        // Derived geography depends only on the seed and content: build it concurrently.
        // `collect` on an indexed parallel iterator keeps landmark order.
        let (drainage, (network, fetch)) = rayon::join(
            || geography::Drainage::new(s.seed),
            || {
                rayon::join(
                    || geography::network::RoadNetwork::new(s.seed, &s.data.road_sites()),
                    || {
                        use rayon::prelude::*;
                        s.data
                            .landmarks
                            .par_iter()
                            .map(|site| geography::fetch(s.seed, site))
                            .collect::<Vec<_>>()
                    },
                )
            },
        );
        s.data.connect_ferry_bypass(s.seed, &network);
        s.validate_object_identities()?;
        s.validate_inventories(&agents)?;
        s.initialize_pockets(false);
        s.validate_pockets()?;
        let d = &s.data;
        if s.beds.iter().any(|b| !b.valid(d, s.clock.now))
            || s.assigned.iter().any(|(&i, p)| {
                i >= agents.len()
                    || p.to >= d.rooms.len()
                    || p.chore.is_some_and(|k| k >= d.chores.len())
                    || p.packed.is_some_and(|k| k >= d.items.len())
            })
        {
            return Err("invalid grow beds or assignments".into());
        }
        s.transport.validate(agents.len())?;
        Self::validate_cart_assembly(&s)?;
        if s.yard_shelter_demand
            .is_some_and(|(i, day)| i >= agents.len() || day > s.clock.now / 1440)
        {
            return Err("invalid yard shelter demand".into());
        }
        if s.construction
            .as_ref()
            .is_some_and(|project| !project.valid(d, &agents, s.clock.now))
        {
            return Err("invalid construction project".into());
        }
        s.validate_freight(&agents)?;
        s.validate_parcels(&agents)?;
        s.validate_bed_shortages()?;
        s.potluck.validate(&s.data, s.clock.now)?;
        s.birthdays.validate(&s.data, s.clock.now)?;
        s.validate_families(&agents)?;
        s.validate_visits(&agents)?;
        s.validate_inn(agents.len())?;
        s.validate_tourists(agents.len())?;
        s.validate_room_claim(&agents)?;
        for (&owner, call) in &s.boat_assists {
            let valid_boat = s.things.iter().any(|boat| {
                boat.serial == call.boat
                    && boat.user == Some(owner)
                    && boat.place == Place::Room(call.water)
                    && s.data.thing_kinds.get(boat.kind).is_some_and(|kind| {
                        kind.class == "vessel" && call.fault < kind.faults.len()
                    })
                    && (call.repaired || boat.defects.contains(&(call.fault, call.stopped)))
            });
            if !agents
                .get(owner)
                .is_some_and(|a| a.boat == Some(call.boat) && a.room == call.water)
                || !s
                    .data
                    .rooms
                    .get(call.water)
                    .is_some_and(|r| matches!(r.portal, Portal::Sea))
                || call.stopped > s.clock.now
                || !valid_boat
                || call.responder.is_some_and(|(helper, craft)| {
                    helper == owner || craft == call.boat || helper >= agents.len()
                })
            {
                return Err(format!("invalid offshore assistance for resident {owner}"));
            }
        }

        let meal = |item: Id| s.data.items.get(item).is_some_and(|m| m.category == "meal");
        let mut bedrolls = BTreeSet::new();
        for (id, a) in agents.iter_mut().enumerate() {
            if let Some(crate::plate::BerryRyeRecipe::Known { origin, teacher }) =
                a.berry_rye_recipe
                && (origin >= s.data.people.len()
                    || teacher
                        .is_some_and(|teacher| teacher >= s.data.people.len() || teacher == id)
                    || teacher.is_none() != (origin == id))
            {
                return Err(format!("invalid berry rye recipe for resident {id}"));
            }
            if let Some(bed) = a.storm_lodging
                && !bedrolls.insert((bed.room, bed.slot))
            {
                return Err(format!("duplicate storm bedroll for resident {id}"));
            }
            if !Self::validate_tool_lesson(&s.data, id, a) {
                return Err(format!("invalid bench lesson for resident {id}"));
            }
            if let Some(task) = a.workshop_task {
                // A workshop mends its own tools, or one it agreed to mend.
                let promised = a.repair_job.is_some_and(|job| job.thing == task.thing);
                let valid_thing = s.things.iter().any(|r| {
                    r.serial == task.thing
                        && r.place == Place::Carried(id)
                        && (promised || r.owner == Owner::Workplace(s.data.people[id].job))
                });
                let active = matches!(
                    task.stage,
                    WorkshopStage::Preparing | WorkshopStage::Repairing
                );
                if !valid_thing
                    || task.cabinet >= s.data.containers.len()
                    || s.data.containers[task.cabinet].room != Some(s.data.people[id].job)
                    || (active && a.act != Wait)
                {
                    return Err(format!("invalid workshop task for resident {id}"));
                }
            }
            if a.act == Eat
                && a.room == s.data.people[id].home
                && a.packed.is_none()
                && a.seat.is_none()
            {
                // Old saves left the home meal implicit.
                a.packed = a
                    .inventory
                    .iter()
                    .enumerate()
                    .position(|(k, x)| x.count > 0 && meal(k));
            }
            if a.packed.is_some_and(|k| {
                a.act != Eat || a.seat.is_some() || !meal(k) || a.inventory[k].count == 0
            }) {
                return Err(format!(
                    "invalid packed meal for resident {id}: {:?} item {:?} held {} seat {:?} in {}",
                    a.act,
                    a.packed,
                    a.packed
                        .and_then(|k| a.inventory.get(k))
                        .map_or(0, |x| x.count),
                    a.seat,
                    a.room
                ));
            }
            if a.room >= s.data.rooms.len()
                || a.target >= s.data.rooms.len()
                || !s.data.lodging_location_ok(id, a, s.inn_sleep_room(id))
                || (a.act == Travel && !s.data.travel_step(a.room, a.target, a.crossing))
            {
                return Err(format!(
                    "invalid location for resident {id}: {:?} from {} to {}",
                    a.act, a.room, a.target
                ));
            }
            if a.crowd_wait.is_some_and(|wait| {
                a.act != Wait
                    || a.target != a.room
                    || a.plan.is_none()
                    || wait.next >= d.rooms.len()
                    || wait.next == a.room
                    || a.end > wait.until
            }) {
                return Err(format!("invalid crowd wait for resident {id}"));
            }
            if let Some(plan) = &a.plan
                && (plan.to >= s.data.rooms.len()
                    || plan.packed.is_some_and(|k| plan.act != Eat || !meal(k))
                    || {
                        let room = a.storm_lodging.map(|bed| bed.room);
                        d.lodging_route(
                            id,
                            a.room,
                            plan.to,
                            room,
                            room.filter(|_| plan.act == Sleep),
                        )
                        .is_err()
                    }
                    || plan.chore.is_some_and(|k| k >= s.data.chores.len())
                    || plan.errand.is_some_and(|k| k >= s.data.errands.len()))
            {
                return Err(format!(
                    "invalid plan for resident {id}: {:?} from {} to {}",
                    plan.act, a.room, plan.to
                ));
            }
            if a.errand
                .is_some_and(|k| k >= s.data.errands.len() || a.act != Personal)
                || a.errands.keys().any(|&k| k >= s.data.errands.len())
                || a.chore_run
                    .is_some_and(|k| k >= s.data.chores.len() || a.act != Personal)
                || a.chores.keys().any(|&k| k >= s.data.chores.len())
                || a.task
                    .as_ref()
                    .is_some_and(|t| t.chore >= s.data.chores.len() || t.room >= s.data.rooms.len())
                || a.belief
                    .as_ref()
                    .is_some_and(|b| b.district >= s.data.settlements.len())
            {
                return Err(format!("invalid errand, chore or belief for resident {id}"));
            }
            if a.harbor_account.is_some_and(|account| {
                account.harbor >= s.data.rooms.len()
                    || account.witness >= s.data.people.len()
                    || account.at > s.clock.now
            }) {
                return Err(format!("invalid harbor account for resident {id}"));
            }
            if a.carried.is_some_and(|asked| {
                asked.kg == 0
                    || asked.resource >= s.data.resources.len()
                    || asked.from >= s.data.rooms.len()
                    || asked.to >= s.data.rooms.len()
                    || asked
                        .recipe
                        .is_some_and(|recipe| recipe >= s.data.recipes.len())
                    || (asked.recipe.is_none() && asked.lifted == Minute::MAX)
                    || (asked.lifted != Minute::MAX && asked.lifted > s.clock.now)
            }) {
                return Err(format!("invalid carried material for resident {id}"));
            }
        }
        for piece in s.things.iter().filter(|r| r.refit.is_some()) {
            let item = piece.item.and_then(|k| s.data.items.get(k));
            let Some(work) = item
                .filter(|x| x.key == "hand-sledge")
                .and_then(|x| x.work_room)
            else {
                return Err("invalid workshop commission item".into());
            };
            let task = |i: Id| {
                agents
                    .get(i)
                    .and_then(|a| a.workshop_task)
                    .filter(|t| t.thing == piece.serial && s.data.people[i].job == work)
                    .map(|t| t.stage)
            };
            let valid = match (piece.refit.unwrap(), piece.place) {
                (SledgeRefit::Loose, Place::Stored(c)) => s
                    .data
                    .containers
                    .get(c)
                    .is_some_and(|c| c.room == Some(work)),
                (SledgeRefit::Loose, Place::Room(room)) => room == work,
                (SledgeRefit::Loose, Place::Carried(i)) => matches!(
                    task(i),
                    Some(WorkshopStage::ToPrep | WorkshopStage::Preparing)
                ),
                (SledgeRefit::Prepared { by, .. }, place) => {
                    s.data.people.get(by).is_some_and(|p| p.job == work)
                        && match place {
                            Place::Room(room) => s
                                .data
                                .rooms
                                .get(room)
                                .is_some_and(|r| r.key == "reach-prep-room" && r.parent == work),
                            Place::Carried(i) => {
                                i != by
                                    && matches!(
                                        task(i),
                                        Some(WorkshopStage::ToRepair | WorkshopStage::Repairing)
                                    )
                            }
                            _ => false,
                        }
                }
                (SledgeRefit::Fitted, Place::Carried(i)) => task(i) == Some(WorkshopStage::ToStore),
                _ => false,
            };
            if !valid
                || piece.owner != Owner::Workplace(work)
                || piece.loan.is_some()
                || (piece.left > 0) != (piece.refit == Some(SledgeRefit::Fitted))
            {
                return Err("invalid workshop commission progress".into());
            }
        }
        let mut present = vec![BTreeSet::new(); s.data.rooms.len()];
        let mut reserved = vec![0; present.len()];
        let mut ferry_reserved = vec![0; present.len()];
        let mut seats = vec![0; s.data.objects.len()];
        let mut counter_queues = vec![0; s.data.objects.len()];
        let mut occupied = BTreeSet::new();
        s.clock.queue.clear();
        for (i, a) in agents.iter_mut().enumerate() {
            // Keep the roster slot for old events, but don't restore an inactive
            // resident to the schedule, room occupancy, or trip reservations.
            if !d.people[i].is_active() {
                if a.act != Wake
                    || a.start != 0
                    || a.seat.is_some()
                    || a.partner.is_some()
                    || a.counter_wait.is_some()
                {
                    return Err(format!("inactive resident {i} has an activity in progress"));
                }
                continue;
            }
            if a.start > s.clock.now || a.end <= s.clock.now {
                return Err(format!("invalid activity times for resident {i}"));
            }
            if let Some(wait) = &a.counter_wait {
                let Some(k) = d.index.counters[a.room] else {
                    return Err(format!("resident {i} waits away from a meal counter"));
                };
                counter_queues[k] += 1;
                if !wait.valid(a, s.clock.now)
                    || d.objects[k].slots == 0
                    || counter_queues[k] > COUNTER_QUEUE_PLACES
                {
                    return Err(format!("invalid counter wait for resident {i}"));
                }
            }
            s.clock.schedule(a.end, i);
            present[a.room].insert(i);
            if a.act == Travel {
                reserved[a.target] += 1;
                if let Some(ferry) = s.data.ferry_between(a.room, a.target) {
                    ferry_reserved[ferry] += 1;
                    if ferry_reserved[ferry] > s.data.ferry_capacity(ferry) {
                        return Err("ferry capacity exceeded".into());
                    }
                }
            }
            if a.act == Eat && a.seat.is_some() && s.data.index.counters[a.room].is_some() {
                let k = s.data.counter(a.room);
                let slot = a.seat.unwrap();
                if slot >= s.data.objects[k].slots || !occupied.insert((k, slot)) {
                    return Err("duplicate or invalid meal seat".into());
                }
                seats[k] += 1
            } else if a.seat.is_some() {
                return Err("seat outside meal".into());
            }
        }
        let things = Sim::things_from(&s);
        let mut sim = Self {
            thermal: thermal::Zones::new(&s.data, s.power.home_service()),
            drainage: std::sync::Arc::new(drainage),
            network: std::sync::Arc::new(network),
            wildlife_habitats: Default::default(),
            flood_sites: Default::default(),
            built_crossings: Default::default(),
            fetch,
            clinic_nurse: Self::clinic_nurse(&s.data),
            swim_venue: swimming::venue(s.seed, &s.data, Self::clinic_nurse(&s.data)),
            angle_venue: angling::venue(s.seed, &s.data),
            rod_hand: None,
            range_hand: None,
            cup_hand: None,
            steady: false,
            cups_venue: s.data.rooms.iter().position(|r| {
                r.key == cups::VENUE && !r.private && r.rule() == Entry::Public
            }),
            stove_hand: None,
            stove_wait: None,
            service_line: transport::Line::new(&s.data),
            surge_site: surge::SurgeSite::new(&s.data),
            field_venue: field_game::venue(&s.data),
            range_venue: s.data.rooms.iter().position(|r| {
                r.key == target_range::VENUE && r.outdoor && !r.private && r.rule() == Entry::Public
            }),
            table_venue: s.data.rooms.iter().position(|r| {
                r.key == table_game::VENUE && !r.private && r.rule() == Entry::Public
            }),
            trade_sites: second_trade::TradeSite::all(&s.data),
            s,
            agents,
            present,
            reserved,
            ferry_reserved,
            seats,
            things,
            violations: vec![],
            parallel: false,
            skip_unroutable: true,
            eval_ns: 0,
            commit_ns: 0,
            finish_ns: 0,
            daily_ns: 0,
            batches: Default::default(),
            open_ground_tally: Default::default(),
        };
        sim.migrate_thermal();
        // A traveler on the mainland or stuck in the aircraft is held at the
        // strip with a Wait there, which never moves room occupancy. Anyone
        // restored elsewhere would be moved without leaving their old room.
        if let Some(strip) = sim.air_strip() {
            for (&i, trip) in &sim.s.air_trips {
                if i >= sim.agents.len() {
                    return Err(format!("air trip for missing resident {i}"));
                }
                if matches!(trip.stage, TripStage::Away | TripStage::Stranded)
                    && sim.agents[i].room != strip
                {
                    return Err(format!(
                        "resident {i} is on an air trip but not at {}",
                        sim.s.data.rooms[strip].key
                    ));
                }
            }
        }
        sim.check();
        Ok(sim)
    }
    /// Borrow the save representation for serialization without cloning the island.
    pub fn save_view(&self) -> (&State, &[Agent]) {
        (&self.s, &self.agents)
    }

    pub fn snapshot(&self) -> (State, Vec<Agent>) {
        let mut state = self.s.clone();
        state.things = self.things.records();
        state.thing_next = self.things.next;
        (state, self.agents.clone())
    }
    /// The asserting form of `Sim::audit`: panics, naming every violation.
    /// Use `audit` where a broken world should be reported instead.
    pub fn check(&self) {
        let d = &self.s.data;
        assert!((-90.0..=90.0).contains(&d.latitude) && (-180.0..=180.0).contains(&d.longitude));
        for r in &d.rooms {
            assert!(r.width > 0.0 && r.depth > 0.0);
            assert!(r.x.is_finite() && r.y.is_finite() && r.z.is_finite());
        }
        let found = self.audit();
        assert!(
            found.is_empty(),
            "the world breaks {} invariants:\n{}",
            found.len(),
            found
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}
