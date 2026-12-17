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
        if s.stats.harvested.is_empty() {
            s.stats.harvested = vec![0; s.data.resources.len()];
        } else if s.stats.harvested.len() != s.data.resources.len() {
            return Err("incompatible resource harvest statistics".into());
        }
        for agent in &mut agents {
            if agent.inventory.is_empty() {
                agent.inventory = vec![0; s.data.items.len()];
            } else if agent.inventory.len() != s.data.items.len() {
                return Err("incompatible carried inventory".into());
            }
            if agent.item_uses.is_empty() {
                agent.item_uses = s.data.initial_tool_uses(&agent.inventory);
            } else if agent.item_uses.len() != s.data.items.len() {
                return Err("incompatible carried tool condition".into());
            }
        }
        if s.inventory.is_empty() {
            s.inventory = vec![0; s.data.resources.len()];
        }
        if s.field.is_empty() {
            s.field = vec![0; s.data.resources.len()];
        }
        if s.container_inventory.is_empty() {
            s.container_inventory = vec![vec![0; s.data.items.len()]; s.data.containers.len()];
        }
        if s.container_inventory.len() != s.data.containers.len()
            || s.container_inventory
                .iter()
                .any(|stock| stock.len() != s.data.items.len())
        {
            return Err("incompatible container inventory".into());
        }
        if s.container_uses.is_empty() {
            s.container_uses = s
                .container_inventory
                .iter()
                .map(|stock| s.data.initial_tool_uses(stock))
                .collect();
        }
        if s.container_uses.len() != s.data.containers.len()
            || s.container_uses
                .iter()
                .any(|uses| uses.len() != s.data.items.len())
        {
            return Err("incompatible container tool condition".into());
        }
        if s.version != 2
            || s.stock.len() != s.data.objects.len()
            || s.inventory.len() != s.data.resources.len()
            || s.field.len() != s.data.resources.len()
            || agents.len() != s.data.people.len()
        {
            return Err("incompatible state".into());
        }
        for (container, stock) in s.container_inventory.iter().enumerate() {
            let uses = &s.container_uses[container];
            if stock.iter().sum::<usize>() > s.data.containers[container].capacity {
                return Err("container capacity exceeded".into());
            }
            if stock.iter().enumerate().any(|(item, &count)| {
                (s.data.items[item].category == "tool" && count > 1)
                    || (s.data.items[item].category != "tool" && uses[item] != 0)
                    || uses[item] > s.data.items[item].uses
                    || (count == 0 && uses[item] != 0)
            }) {
                return Err("invalid container inventory or tool condition".into());
            }
        }
        for (_i, agent) in agents.iter().enumerate() {
            if agent.item_uses.len() != s.data.items.len()
                || agent.item_uses.iter().enumerate().any(|(item, &uses)| {
                    (s.data.items[item].category != "tool" && uses != 0)
                        || uses > s.data.items[item].uses
                        || (agent.inventory[item] == 0 && uses != 0)
                })
            {
                return Err("invalid carried tool condition".into());
            }
            if agent.inventory.iter().enumerate().any(|(item, &count)| {
                (s.data.items[item].category == "tool" && count > 1)
                    || (s.data.items[item].category != "tool" && count > s.data.items[item].stack)
            }) {
                return Err("carried inventory exceeds capacity or item limit".into());
            }
        }
        let valid = |id: Id, room: Id, act: Act| {
            room < s.data.rooms.len()
                && (act != Eat
                    || s.data.index.counters[room].is_some()
                    || room == s.data.people[id].home)
        };
        for (id, a) in agents.iter().enumerate() {
            if !valid(id, a.room, a.act)
                || a.target >= s.data.rooms.len()
                || !s.data.can_enter(id, a.room)
                || !s.data.can_enter(id, a.target)
                || (a.act == Travel && !s.data.adjacent(a.room, a.target))
                || a.plan
                    .as_ref()
                    .is_some_and(|p| s.data.route_for(id, a.room, p.to).is_none())
                || a.plan.as_ref().is_some_and(|p| !valid(id, p.to, p.act))
                || a.belief
                    .as_ref()
                    .is_some_and(|b| b.district >= s.data.settlements.len())
            {
                return Err("invalid activity or belief reference".into());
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
            if a.act == Eat && s.data.index.counters[a.room].is_some() {
                let k = s.data.counter(a.room);
                // Legacy saves displayed diners by resident order.
                let slot = *a.seat.get_or_insert(seats[k]);
                if slot >= s.data.objects[k].slots || !occupied.insert((k, slot)) {
                    return Err("duplicate or invalid meal seat".into());
                }
                seats[k] += 1
            } else if a.seat.is_some() {
                return Err("seat outside meal".into());
            }
        }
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
        (self.s.clone(), self.agents.clone())
    }
    pub fn check(&self) {
        assert_eq!(self.agents.len(), self.s.data.people.len());
        assert_eq!(self.s.inventory.len(), self.s.data.resources.len());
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
            assert_eq!(a.inventory.len(), self.s.data.items.len());
            assert_eq!(a.item_uses.len(), self.s.data.items.len());
            for (item, &count) in a.inventory.iter().enumerate() {
                let definition = &self.s.data.items[item];
                assert!(count <= definition.stack);
                assert!(a.item_uses[item] <= definition.uses);
                assert!(definition.category == "tool" || a.item_uses[item] == 0);
                assert!(count > 0 || a.item_uses[item] == 0);
            }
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
            if a.act == Eat && self.s.data.index.counters[a.room].is_some() {
                let k = self.s.data.counter(a.room);
                let slot = a.seat.unwrap();
                assert!(slot < self.s.data.objects[k].slots && occupied.insert((k, slot)));
                seats[k] += 1
            }
            if p.machine.is_some() {
                assert!(a.hunger == 0 && !matches!(a.act, Eat | Sleep))
            }
            if a.act == Work {
                assert_eq!(a.room, p.job)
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
        assert_eq!(
            self.s.container_inventory.len(),
            self.s.data.containers.len()
        );
        for (container, stock) in self.s.container_inventory.iter().enumerate() {
            assert_eq!(stock.len(), self.s.data.items.len());
            assert!(stock.iter().sum::<usize>() <= self.s.data.containers[container].capacity);
            assert_eq!(
                self.s.container_uses[container].len(),
                self.s.data.items.len()
            );
            for (item, &count) in stock.iter().enumerate() {
                let definition = &self.s.data.items[item];
                let uses = self.s.container_uses[container][item];
                assert!(definition.category != "tool" || count <= 1);
                assert!(uses <= definition.uses);
                assert!(definition.category == "tool" || uses == 0);
                assert!(count > 0 || uses == 0);
            }
        }
        for (j, r) in self.s.data.resources.iter().enumerate() {
            assert!(
                r.storage_capacity
                    .is_none_or(|capacity| self.s.inventory[j] <= capacity)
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

            if a.act == Eat {
                assert!(
                    self.s.data.index.counters[a.room].is_some()
                        || a.room == self.s.data.people[i].home
                )
            } else {
                assert!(a.seat.is_none())
            }
        }
    }
}
