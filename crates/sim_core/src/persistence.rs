//! Rebuild derived state and verify occupancy, reservations and resident invariants.

use super::*;

impl Sim {
    pub fn restore(mut s: State, mut agents: Vec<Agent>) -> Result<Self, String> {
        s.data.resolve()?;
        if s.surfaces.is_empty() {
            s.surfaces
                .resize(s.data.streets().len(), Surface::default());
        } else if s.surfaces.len() != s.data.streets().len() {
            return Err("incompatible street network".into());
        }
        s.rebase_food();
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
        s.validate_inventories(&agents)?;
        let meal = |item: Id| s.data.items.get(item).is_some_and(|m| m.category == "meal");
        for (id, a) in agents.iter_mut().enumerate() {
            if let Some(task) = a.workshop_task {
                let valid_thing = s.things.iter().any(|r| {
                    r.serial == task.thing
                        && r.place == Place::Carried(id)
                        && r.owner == Owner::Workplace(s.data.people[id].job)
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
            if a.room >= s.data.rooms.len()
                || a.packed.is_some_and(|k| {
                    a.act != Eat || a.seat.is_some() || !meal(k) || a.inventory[k].count == 0
                })
                || a.target >= s.data.rooms.len()
                || !s.data.can_enter(id, a.room)
                || !s.data.can_enter(id, a.target)
                || (a.act == Travel && !s.data.adjacent(a.room, a.target))
                || a.plan
                    .as_ref()
                    .is_some_and(|p| s.data.route_for(id, a.room, p.to).is_none())
                || a.plan.as_ref().is_some_and(|p| {
                    p.to >= s.data.rooms.len() || p.packed.is_some_and(|k| p.act != Eat || !meal(k))
                })
                || a.errand
                    .is_some_and(|k| k >= s.data.errands.len() || a.act != Personal)
                || a.errands.keys().any(|&k| k >= s.data.errands.len())
                || a.chore_run
                    .is_some_and(|k| k >= s.data.chores.len() || a.act != Personal)
                || a.chores.keys().any(|&k| k >= s.data.chores.len())
                || a.task
                    .as_ref()
                    .is_some_and(|t| t.chore >= s.data.chores.len() || t.room >= s.data.rooms.len())
                || a.plan
                    .as_ref()
                    .is_some_and(|p| p.chore.is_some_and(|k| k >= s.data.chores.len()))
                || a.plan
                    .as_ref()
                    .is_some_and(|p| p.errand.is_some_and(|k| k >= s.data.errands.len()))
                || a.belief
                    .as_ref()
                    .is_some_and(|b| b.district >= s.data.settlements.len())
            {
                return Err("invalid activity or belief reference".into());
            }
            if a.carried.is_some_and(|asked| {
                asked.kg == 0
                    || asked.resource >= s.data.resources.len()
                    || asked.from >= s.data.rooms.len()
                    || asked.to >= s.data.rooms.len()
                    || (asked.lifted != Minute::MAX && asked.lifted > s.clock.now)
            }) {
                return Err(format!("invalid carried material for resident {id}"));
            }
        }
        let mut present = vec![BTreeSet::new(); s.data.rooms.len()];
        let mut reserved = vec![0; present.len()];
        let mut ferry_reserved = vec![0; present.len()];
        let mut seats = vec![0; s.data.objects.len()];
        let mut occupied = BTreeSet::new();
        s.clock.queue.clear();
        for (i, a) in agents.iter_mut().enumerate() {
            if a.start > s.clock.now || a.end <= s.clock.now {
                return Err(format!("invalid activity times for resident {i}"));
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
        let sim = Self {
            drainage: std::sync::Arc::new(geography::Drainage::new(s.seed)),
            network: std::sync::Arc::new(geography::network::RoadNetwork::new(
                s.seed,
                &s.data.road_sites(),
            )),
            fetch: s
                .data
                .landmarks
                .iter()
                .map(|site| geography::fetch(s.seed, site))
                .collect(),
            s,
            agents,
            present,
            reserved,
            ferry_reserved,
            seats,
            things,
            parallel: false,
            eval_ns: 0,
            commit_ns: 0,
        };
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
    pub fn check(&self) {
        if let Err(e) = self.food_audit() {
            panic!("{e}");
        }
        assert_eq!(self.agents.len(), self.s.data.people.len());
        assert_eq!(self.s.resources.len(), self.s.data.resources.len());
        assert_eq!(self.s.stats.harvested.len(), self.s.data.resources.len());
        assert!(
            (-90.0..=90.0).contains(&self.s.data.latitude)
                && (-180.0..=180.0).contains(&self.s.data.longitude)
        );
        let mut occupied = BTreeSet::new();
        let mut seats = vec![0; self.s.data.objects.len()];
        let mut reserved = vec![0; self.present.len()];
        let mut ferry_reserved = vec![0; self.present.len()];
        for i in 0..self.agents.len() {
            let a = self.get(i);
            let p = &self.s.data.people[i];
            assert!(self.s.data.can_enter(i, a.room) && self.s.data.can_enter(i, a.target));
            if a.act == Travel {
                reserved[a.target] += 1;
                if let Some(ferry) = self.s.data.ferry_between(a.room, a.target) {
                    ferry_reserved[ferry] += 1;
                    assert!(ferry_reserved[ferry] <= self.s.data.ferry_capacity(ferry));
                }
                assert!(
                    self.s.data.rooms[a.room].parent == a.target
                        || self.s.data.rooms[a.target].parent == a.room
                )
            }
            if a.act == Eat && a.seat.is_some() {
                let k = self.s.data.counter(a.room);
                let slot = a.seat.unwrap();
                assert!(slot < self.s.data.objects[k].slots && occupied.insert((k, slot)));
                seats[k] += 1
            }
            if p.machine.is_some() {
                assert!(a.hunger == 0 && !matches!(a.act, Eat | Sleep))
            }
            if a.act == Work {
                assert!(a.room == p.job || self.s.data.field_workplace(a.room, p.job))
            }
            if a.act == Sleep {
                assert_eq!(a.room, p.home)
            }
        }
        assert_eq!(reserved, self.reserved);
        assert_eq!(ferry_reserved, self.ferry_reserved);
        assert_eq!(seats, self.seats);
        assert_eq!(self.s.clock.queue.len(), self.agents.len());
        assert_eq!(
            self.present.iter().map(|x| x.len()).sum::<usize>(),
            self.agents.len()
        );
        for (j, r) in self.s.data.rooms.iter().enumerate() {
            assert!(r.width > 0.0 && r.depth > 0.0);
            assert!(r.x.is_finite() && r.y.is_finite() && r.z.is_finite());
            assert!(self.present[j].len() + self.reserved[j] <= r.capacity)
        }
        for (j, o) in self.s.data.objects.iter().enumerate() {
            assert!(self.seats[j] <= o.slots)
        }
        self.s.validate_inventories(&self.agents).unwrap();
        self.check_things();
        for room in self.s.upkeep.keys() {
            assert!(*room < self.s.data.rooms.len());
        }
        for (j, r) in self.s.data.resources.iter().enumerate() {
            assert!(self.s.resources[j].source <= r.limit);
            assert!(
                r.storage_capacity
                    .is_none_or(|capacity| self.s.resources[j].stored <= capacity)
            );
        }
        for i in 0..self.agents.len() {
            let a = self.get(i);
            assert!(
                self.present[a.room].contains(&i)
                    && a.start <= self.s.clock.now
                    && a.end > self.s.clock.now
                    && self.s.clock.queue.contains(&(a.end, i))
            );
            assert!(
                a.hunger >= 0 && a.fatigue >= 0 && a.strain >= 0 && a.memories.len() <= 32,
                "invalid state for resident {i}: hunger {}, fatigue {}, strain {}, memories {}",
                a.hunger,
                a.fatigue,
                a.strain,
                a.memories.len()
            );

            // News and quarrels name real residents, and what is held is bounded.
            let n = self.agents.len();
            assert!(a.tidings.len() <= 10, "resident {i} holds too many tidings");
            for t in &a.tidings {
                assert!(t.who < n && t.other < n && t.from < n && t.blame.is_none_or(|b| b < n));
                assert!(t.who != t.other && t.confidence > 0);
            }
            for (&j, b) in &a.bonds {
                assert!(j < n && j != i, "resident {i} has a bond with {j}");
                if let Some(r) = b.rift {
                    assert!(r.blame < n && (r.blame == i || r.blame == j));
                    assert!(r.mediator.is_none_or(|m| m < n));
                }
            }
            if let Some(k) = a.packed {
                assert!(a.act == Eat && a.seat.is_none() && a.inventory[k].count > 0);
            }
            // A load carried for a deferred job is one hand-load of one real
            // material, between two real rooms.
            if let Some(asked) = a.carried {
                assert!(
                    asked.kg > 0
                        && asked.kg <= crate::production::HAND_KG
                        && asked.resource < self.s.data.resources.len()
                        && asked.from < self.s.data.rooms.len()
                        && asked.to < self.s.data.rooms.len()
                        && (asked.lifted == Minute::MAX || asked.lifted <= self.s.clock.now),
                    "invalid carried load for resident {i}: {asked:?}"
                );
            }
            if a.act != Eat {
                assert!(a.seat.is_none())
            }
        }
    }
}
