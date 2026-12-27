//! Rebuild derived state and verify occupancy, reservations and resident invariants.

use super::*;

impl Sim {
    pub fn restore(mut s: State, agents: Vec<Agent>) -> Result<Self, String> {
        s.data.resolve()?;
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
        if s.rover_favors.iter().any(|r| {
            r.who >= s.data.people.len()
                || r.station >= s.data.rooms.len()
                || r.last_minute > s.clock.now
                || r.runs == 0
                || r.runs > r.delivery
                || r.delivery > s.rover_deliveries
        }) {
            return Err("invalid rover delivery history".into());
        }
        if s.rover_pile > crate::PILE || (s.rover_pile > 0 && !s.rover_loaded) {
            return Err("invalid rover pile".into());
        }
        if s.rover_meals.iter().any(|r| {
            r.who >= s.data.people.len()
                || r.dish >= s.data.items.len()
                || r.cook >= s.data.people.len()
                || r.last_minute > s.clock.now
                || r.meals == 0
                || r.delivery > s.rover_deliveries
        }) || s.rover_meal.is_some_and(|m| {
            s.rover_loaded
                || m.dish >= s.data.items.len()
                || m.cook >= s.data.people.len()
                || m.counter >= s.data.objects.len()
                || m.took > s.clock.now
        }) {
            return Err("invalid rover meal history".into());
        }
        let people = s.data.people.len();
        if s.rover_knocks.iter().any(|k| k.who >= people || k.last > s.clock.now)
            || s.rover_bell.is_some_and(|b| b.by >= people || b.deliveries > s.rover_deliveries)
            || s.rover_dents > crate::BENT
            || s.rover_bench.is_some_and(|b| b.by.is_some_and(|who| who >= people))
            || s.rover_grounded.is_some_and(|g| g.by >= people)
        {
            return Err("invalid rover knock history".into());
        }
        s.validate_town_bots()?;
        Sim::validate_rover_sheds(&s)?;
        s.validate_rover_shift()?;
        let kit = &s.rover_kit;
        if kit.charge > crate::CELL * 2
            || kit.ledger.iter().any(|t| t.who >= people)
            || kit.fitting.is_some_and(|f| f.by >= people)
            || kit.fitted.iter().any(|f| !kit.owned.contains(f))
            || kit.soil > crate::FILTH
            || !s.rover_looks.valid(people, s.clock.now)
        {
            return Err("invalid rover kit".into());
        }
        RoadRide::validate(&s.road_rides, &s.data, &agents)?;
        crate::walk::RoadPatch::validate(&s.data, &agents)?;
        s.field_games.validate(&s.data, &agents, s.clock.now)?;
        s.tugs.validate(&s.data, &agents, s.clock.now)?;
        s.rings.validate(&s.data, &agents, s.clock.now)?;
        s.target_range.validate(&s.data, &agents, s.clock.now)?;
        s.table_games.validate(&s.data, &agents, s.clock.now)?;
        s.cups.validate(&s.data, &agents, s.clock.now)?;
        s.clinic.validate(agents.len(), s.road_rides.len())?;
        if !s.wash_house.valid(agents.len()) {
            return Err("invalid wash house".into());
        }
        // Derived geography depends only on the seed and content: build it concurrently.
        // `collect` on an indexed parallel iterator keeps landmark order.
        // The roads go round the drainage model's lakes, so they are built after it.
        let ((drainage, network), fetch) = rayon::join(
            || {
                let drainage = geography::Drainage::new(s.seed, &s.data);
                let network = geography::network::RoadNetwork::new(
                    s.seed,
                    &s.data.road_sites(),
                    &drainage,
                    &geography::ground::Ground::survey(s.seed, &s.data),
                );
                (drainage, network)
            },
            || {
                use rayon::prelude::*;
                s.data
                    .landmarks
                    .par_iter()
                    .map(|site| geography::fetch(s.seed, site))
                    .collect::<Vec<_>>()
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
        s.validate_freight(&agents)?;
        s.validate_parcels(&agents)?;
        s.birthdays.validate(&s.data, s.clock.now)?;
        s.validate_families(&agents)?;
        s.validate_visits(&agents)?;
        s.validate_inn(agents.len())?;

        let meal = |item: Id| s.data.items.get(item).is_some_and(|m| m.category == "meal");
        for (id, a) in agents.iter().enumerate() {
            if let Some(crate::plate::BerryRyeRecipe::Known { origin, teacher }) =
                a.berry_rye_recipe
                && (origin >= s.data.people.len()
                    || teacher
                        .is_some_and(|teacher| teacher >= s.data.people.len() || teacher == id)
                    || teacher.is_none() != (origin == id))
            {
                return Err(format!("invalid berry rye recipe for resident {id}"));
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
                    || d.route_answer(id, a.room, plan.to).is_err()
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
        let mut present = vec![BTreeSet::new(); s.data.rooms.len()];
        let mut reserved = vec![0; present.len()];
        let mut ferry_reserved = vec![0; present.len()];
        let mut seats = vec![0; s.data.objects.len()];
        let mut counter_queues = vec![0; s.data.objects.len()];
        let mut occupied = BTreeSet::new();
        s.clock.queue.clear();
        for (i, a) in agents.iter().enumerate() {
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
            bike_ground: Default::default(),
            bike_courses: Default::default(),
            snow_memo: Default::default(),
            stream_sites: Default::default(),
            built_crossings: Default::default(),
            fetch,
            clinic_nurse: Self::clinic_nurse(&s.data),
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
            field_venue: field_game::venue(&s.data),
            tug_venue: tug::venue(&s.data),
            ring_venue: ring::venue(&s.data),
            range_venue: s.data.rooms.iter().position(|r| {
                r.key == target_range::VENUE && r.outdoor && !r.private && r.rule() == Entry::Public
            }),
            table_venue: s.data.rooms.iter().position(|r| {
                r.key == table_game::VENUE && !r.private && r.rule() == Entry::Public
            }),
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
        sim.seed_wishes();
        sim.seed_legends();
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
