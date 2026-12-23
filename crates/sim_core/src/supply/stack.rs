//! Stacking a ferry consignment at the Island store, alone or with a neighbour.
//!
//! The Island store's salt comes over on the ferry in one store hand's arms
//! (see `freight`). When that hand reaches the store the bags are not on the
//! shelf yet: each one is opened, counted against the ledger and stacked, and
//! that takes the hand `STACK_MINUTES` a bag on the store's "Unloading freight"
//! duty. The order book still owns every bag until the last minute of the
//! stack, when `fill_order` puts them on the shelf as it always has.
//!
//! This is the one place an ordinary favour turns into named work. A neighbour
//! who offers a hand to the store hand while they stack (`social::talk`) joins
//! the real stack: both of them spend what is left of it side by side, which
//! halves it, and the helper's own time goes on it. Nobody can be said to
//! stack freight at the store unless a consignment is really standing there:
//! the "Unloading freight" duty is never picked for an ordinary shift.

use super::*;

/// Minutes one pair of hands spends on one bag: opened, counted and stacked.
pub(crate) const STACK_MINUTES: Minute = 8;
const STRAINED_LIFT_MINUTES: Minute = 12;
const STRAINED: i32 = 120;
/// The store's duty that stacking is done on, as content names it.
pub(crate) const FREIGHT_DUTY: &str = "kitt-store-freight";

/// A consignment standing in the Island store while it is stacked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreStack {
    /// The store hand who carried it over and is stacking it.
    pub keeper: Id,
    pub store: Id,
    /// The order the bags belong to, one-based as events carry it.
    pub order: u64,
    pub part: Id,
    pub units: usize,
    /// The duty the stacking is done on, so Preview can show the carry.
    pub duty: Id,
    pub began: Minute,
    /// The minutes one pair of hands would need for the whole consignment.
    pub alone: Minute,
    /// The event that set the bags down and began the stack.
    pub event: u64,
    /// The neighbour who joined, and the event that says so.
    pub helper: Option<Id>,
    pub joined: Option<u64>,
}

impl Sim {
    /// The consignment being stacked now, if any.
    pub fn store_stack(&self) -> Option<StoreStack> {
        self.s.store_stack
    }

    /// Whether `i` is stacking a consignment on their own at the store now.
    pub(crate) fn stacking_alone(&self, i: Id) -> bool {
        self.s
            .store_stack
            .is_some_and(|stack| stack.keeper == i && stack.helper.is_none())
            && self.get(i).act == Work
    }

    pub(crate) fn can_offer_stacking(&self, helper: Id, keeper: Id) -> bool {
        let now = self.s.clock.now;
        let giver = self.get(helper);
        let receiver = self.get(keeper);
        let bond = giver.bonds.get(&keeper);
        self.stacking_alone(keeper)
            && helper != keeper
            && giver.room == receiver.room
            && self.available(keeper)
            && receiver.end > now + 2
            && giver.hunger < 300
            && giver.fatigue < 900
            && now >= giver.last_chat + 115
            && bond.is_none_or(|b| b.rift.is_none())
            && receiver.bonds.get(&helper).is_none_or(|b| b.rift.is_none())
            && (bond.is_some_and(|b| b.owed > 0 || b.trust > 0 || b.friends.is_some())
                || self.s.data.people[helper].community >= 60)
    }

    /// A store hand has walked a counted consignment into the Island store.
    /// Instead of the bags landing on the shelf at once, the hand sets them
    /// down and starts stacking them. Returns false where there is nothing to
    /// stack, and the caller fills the order as before.
    pub(crate) fn begin_store_stack(&mut self, i: Id, store: Id) -> bool {
        let Some(carried) = self.get(i).order.filter(|line| line.lifted < Minute::MAX) else {
            return false;
        };
        let Some((order, line)) = self.order_of(i) else {
            return false;
        };
        let duty = self
            .s
            .data
            .duties
            .iter()
            .position(|duty| duty.key == FREIGHT_DUTY);
        let Some(duty) = duty else {
            return false;
        };
        if self.s.store_stack.is_some()
            || self.s.data.rooms[store].key != ISLAND_STORE
            || carried.to != store
            || self.s.data.containers[carried.shelf].room != Some(store)
            || !self.counted(carried.part)
            || line.batch == 0
            || self.get(i).room != store
        {
            return false;
        }
        let units = line.batch;
        let per_bag = if self.get(i).strain >= STRAINED {
            STRAINED_LIFT_MINUTES
        } else {
            STACK_MINUTES
        };
        let alone = units as Minute * per_bag;
        let pace = if per_bag == STRAINED_LIFT_MINUTES {
            ", pacing the lifts because of accumulated strain"
        } else {
            ""
        };
        let now = self.s.clock.now;
        let event = self.log(
            i,
            "freight",
            "stacking",
            None,
            format!(
                "set down {} from ferry consignment #{} in the {} and began stacking them{pace}",
                self.cargo_words(carried.part, units),
                order.number(),
                self.s.data.rooms[store].name
            ),
            Payload::Freight {
                order: order.number(),
                to: store,
            },
            vec![carried.request],
        );
        self.s.store_stack = Some(StoreStack {
            keeper: i,
            store,
            order: order.number(),
            part: carried.part,
            units,
            duty,
            began: now,
            alone,
            event,
            helper: None,
            joined: None,
        });
        self.edit(i).duty = Some(duty);
        self.edit(i).cause = event;
        self.start(i, Work, store, alone);
        true
    }

    /// The neighbour `helper` has had their offer accepted by the stacking
    /// hand. Both spend what is left of the stack side by side, which takes
    /// half as long as one pair of hands would. Returns how long they will
    /// work, or `None` when this favour is not stacking.
    pub(crate) fn join_store_stack(
        &mut self,
        helper: Id,
        keeper: Id,
        remaining: Minute,
        favor: u64,
    ) -> Option<Minute> {
        let stack = self.s.store_stack.filter(|stack| {
            stack.keeper == keeper
                && stack.helper.is_none()
                && helper != keeper
                && self.get(helper).room == stack.store
                && self.get(keeper).room == stack.store
        })?;
        let shared = remaining.div_ceil(2);
        if shared == 0 {
            return None;
        }
        let detail = format!(
            "spent the next {shared} minutes splitting the remaining lifts with {} for {} from ferry consignment #{} at the {}",
            self.s.data.people[keeper].name,
            self.cargo_words(stack.part, stack.units),
            stack.order,
            self.s.data.rooms[stack.store].name
        );
        let joined = self.log(
            helper,
            "freight",
            "joined stacking",
            Some(keeper),
            detail,
            Payload::Freight {
                order: stack.order,
                to: stack.store,
            },
            vec![favor, stack.event],
        );
        self.s.store_stack = Some(StoreStack {
            helper: Some(helper),
            joined: Some(joined),
            ..stack
        });
        Some(shared)
    }

    /// The stacking hand's act has ended. If they are still in the store the
    /// bags go on the shelf now, through the order book as any delivery does,
    /// and a shared stack is told as the two-person job it was. Returns true
    /// when this act was the stack, so it is not also paid as a shift.
    pub(crate) fn finish_store_stack(&mut self, i: Id, act: Act, here: Id) -> bool {
        let Some(stack) = self.s.store_stack.filter(|stack| stack.keeper == i) else {
            return false;
        };
        self.s.store_stack = None;
        if here != stack.store {
            // Pulled away from the store: the bags stay with the order and
            // are shelved the next time the hand walks in with them.
            return false;
        }
        let stacking = matches!(act, Work | Assist);
        self.fill_order(i);
        let shelf_event = self.s.events.back().map(|e| e.id);
        if let (true, Some(helper), Some(joined)) = (stacking, stack.helper, stack.joined) {
            let took = self.s.clock.now - stack.began;
            let mut parents = vec![joined, stack.event];
            parents.extend(shelf_event);
            self.log(
                i,
                "freight",
                "stacked",
                Some(helper),
                format!(
                    "and {} finished stacking {} from ferry consignment #{} in the {} after {took} minutes; one pair of hands takes {}",
                    self.s.data.people[helper].name,
                    self.cargo_words(stack.part, stack.units),
                    stack.order,
                    self.s.data.rooms[stack.store].name,
                    stack.alone
                ),
                Payload::Freight {
                    order: stack.order,
                    to: stack.store,
                },
                parents,
            );
        }
        stacking
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::relocate;

    /// Puts `i` in `room` idle since ten minutes ago, ready to be talked to.
    fn stand(sim: &mut Sim, i: Id, room: Id, act: Act) {
        if sim.get(i).room != room {
            relocate(sim, i, room);
        }
        let end = sim.get(i).end;
        assert!(sim.s.clock.queue.remove(&(end, i)));
        sim.start(i, act, room, 60);
        let now = sim.s.clock.now;
        let a = sim.edit(i);
        a.start = now - 10;
        a.last_chat = 0;
    }

    /// A store hand standing in the Island store with a lifted consignment of
    /// four bags for its shelf, as the ferry leg leaves them, and a neighbour.
    fn consignment() -> (Sim, Run, Id, Id) {
        let mut sim = Sim::new(42, ISLAND);
        sim.advance(10 * 60);
        let run = sim.island_store_run().unwrap();
        let store = run.station;
        let people = sim.s.data.people.len();
        let keeper = (0..people)
            .find(|&i| sim.s.data.people[i].job == store && sim.active_resident(i).is_some())
            .expect("the Island store has a hand");
        let neighbour = (0..people)
            .find(|&i| {
                i != keeper
                    && sim.s.data.people[i].job != store
                    && sim.s.data.district(sim.s.data.people[i].home) == sim.s.data.district(store)
                    && sim.active_resident(i).is_some()
                    && sim.s.data.people[i].machine.is_none()
            })
            .expect("a Kittiwake neighbour");
        sim.s.container_inventory[run.shelf][run.part].count = 0;
        let now = sim.s.clock.now;
        sim.s.orders.push(Order {
            part: run.part,
            depot: run.depot,
            station: store,
            asked: now - 300,
            filled: None,
            carrier: Some(keeper),
            reserved: None,
            batch: 4,
            parcel: None,
            spoils: None,
        });
        stand(&mut sim, keeper, store, Act::Supply);
        sim.edit(keeper).strain = 0;
        sim.edit(keeper).order = Some(CarriedPart {
            part: run.part,
            cabinet: run.cabinet,
            from: run.depot,
            to: store,
            shelf: run.shelf,
            request: 0,
            lifted: now - 60,
        });
        // The arrival handler runs with the keeper's own act already over.
        let end = sim.get(keeper).end;
        assert!(sim.s.clock.queue.remove(&(end, keeper)));
        (sim, run, keeper, neighbour)
    }

    fn told(sim: &Sim, kind: &str) -> Vec<Event> {
        sim.s
            .events
            .iter()
            .filter(|e| e.system == "freight" && e.kind == kind)
            .cloned()
            .collect()
    }

    #[test]
    fn delivered_bench_salt_changes_a_smokehouse_shift() {
        for (shelved, caught) in [(false, true), (true, false), (true, true)] {
            let produces = shelved && caught;
            let (mut sim, run, keeper, _) = consignment();
            let recipe = sim.smokehouse_batch().expect("the Kittiwake batch");
            let batch = &sim.s.data.recipes[recipe];
            let (room, fish, catch) = (
                batch.work_room,
                batch.output_item,
                batch.inputs[0].resource_id,
            );
            let worker = sim.s.data.people.iter().find(|p| p.job == room).unwrap().id;
            sim.s.container_inventory[run.shelf][fish].count = 0;
            sim.s.resources[catch].source = sim.s.data.resources[catch].limit;
            assert!(sim.begin_store_stack(keeper, run.station));
            assert_eq!(sim.stock(run.shelf, run.part), 0);
            let intake = if shelved {
                assert!(sim.finish_store_stack(keeper, Work, run.station));
                sim.latest_salt_delivery(run)
            } else {
                None
            };
            assert_eq!(intake.is_some(), shelved);
            let local = sim.smokehouse_salt_run().unwrap();
            relocate(&mut sim, worker, run.station);
            sim.write_orders();
            assert_eq!(sim.reserve_for_order(worker), shelved);
            if shelved {
                assert!(sim.lift_order(worker));
                assert_eq!(sim.stock(local.shelf, run.part), 0);
                let lift = sim
                    .s
                    .events
                    .iter()
                    .rev()
                    .find(|e| e.kind == "carry")
                    .unwrap();
                assert!(lift.parents.contains(&intake.unwrap()));
                assert_eq!(sim.carry_home(worker), Some(room));
                assert_eq!(
                    sim.smokehouse_delay(),
                    Some("there was no salt at the bench")
                );
                let pickup = lift.id;
                relocate(&mut sim, worker, room);
                sim.fill_order(worker);
                let delivery = sim.s.events.back().unwrap();
                assert!(delivery.parents.contains(&pickup));
            } else {
                relocate(&mut sim, worker, room);
            }
            let bench_delivery = sim.latest_salt_delivery(local);
            assert_eq!(bench_delivery.is_some(), shelved);
            assert_eq!(sim.stock(local.shelf, run.part), usize::from(shelved));
            if !caught {
                sim.s.resources[catch].source = 0;
            }
            let before = sim.s.resources[catch].source;
            let minutes = sim.prepare_duty(worker, room);
            let duty = &sim.s.data.duties[sim.get(worker).duty.unwrap()].key;
            if produces {
                assert_eq!(duty, production::KITT_SALTING);
            }
            let began = sim.s.clock.now;
            sim.start(worker, Work, room, minutes);
            assert_eq!(sim.smokehouse_progress(worker), produces.then_some(0.));
            assert_eq!(sim.stock(run.shelf, fish), 0);
            assert_eq!(
                sim.s.resources[catch].source,
                before - if produces { 3 } else { 0 }
            );
            assert_eq!(
                sim.stock(local.shelf, run.part),
                usize::from(shelved && !produces)
            );

            let ended = sim.get(worker).end;
            sim.s.clock.now = began + (ended - began) / 2;
            assert_eq!(sim.smokehouse_progress(worker).is_some(), produces);
            assert_eq!(sim.stock(run.shelf, fish), 0);
            sim.s.clock.now = ended;
            sim.finish(worker);
            assert_eq!(sim.stock(run.shelf, run.part), if shelved { 3 } else { 0 });
            assert_eq!(sim.stock(run.shelf, fish), if produces { 4 } else { 0 });
            assert_eq!(
                sim.s.resources[catch].source,
                before - if produces { 3 } else { 0 }
            );
            assert_eq!(sim.smokehouse_progress(worker), None);
            if produces {
                let event = sim
                    .s
                    .events
                    .iter()
                    .rev()
                    .find(|e| e.kind == "smoked fish")
                    .unwrap();
                let intake = sim
                    .s
                    .events
                    .iter()
                    .rev()
                    .find(|e| e.kind == "smokehouse intake")
                    .unwrap();
                assert!(event.parents.contains(&intake.id));
                assert!(intake.parents.contains(&bench_delivery.unwrap()));
            }
            eprintln!(
                "seed 42, {}, {}, minutes {began}–{ended}, groundfish {} → {} kg, bench salt {} → {}, store fish 0 → {}",
                sim.s.data.rooms[room].name,
                sim.s.data.people[worker].name,
                before,
                sim.s.resources[catch].source,
                usize::from(shelved),
                sim.stock(local.shelf, run.part),
                sim.stock(run.shelf, fish),
            );
        }
    }

    /// The same consignment stacked alone, then with a neighbour who offered a
    /// hand in the store: the helper is beside the hand at the first minute of
    /// shared work, the bags reach the shelf only when the stack ends, and the
    /// shared stack ends sooner. A neighbour elsewhere cannot join it, and no
    /// ordinary shift at the store is spent unloading freight that is not there.
    #[test]
    fn a_neighbour_helps_stack_a_real_consignment_in_the_store() {
        let (mut alone, run, keeper, _) = consignment();
        let store = run.station;
        let began = alone.s.clock.now;
        assert!(alone.begin_store_stack(keeper, store));
        assert_eq!(alone.get(keeper).act, Work);
        assert!(!alone.staffing_shop(keeper, store));
        assert_eq!(alone.stock(run.shelf, run.part), 0, "nothing shelved yet");
        alone.advance(began + 4 * STACK_MINUTES + 1);
        assert_eq!(alone.stock(run.shelf, run.part), 4);
        assert!(alone.store_stack().is_none());
        assert!(told(&alone, "stacked").is_empty(), "nobody helped");

        let (mut sim, _, keeper, neighbour) = consignment();
        assert!(sim.begin_store_stack(keeper, store));
        sim.advance(began + 10);
        let now = sim.s.clock.now;
        // A neighbour in another room cannot take the other end of the bags.
        if sim.get(neighbour).room != store {
            assert!(sim.join_store_stack(neighbour, keeper, 22, 0).is_none());
        }
        // The keeper is already owed a favour by the neighbour, so the talk
        // is an offer to return it; the keeper is in the mood to accept.
        stand(&mut sim, neighbour, store, Rest);
        let end = sim.get(neighbour).end;
        assert!(sim.s.clock.queue.remove(&(end, neighbour)));
        {
            let a = sim.edit(neighbour);
            a.hunger = 0;
            a.fatigue = 0;
            let bond = a.bonds.entry(keeper).or_default();
            bond.owed = 1;
            bond.rift = None;
        }
        {
            let a = sim.edit(keeper);
            a.mood = 100;
            a.hunger = 0;
            a.last_chat = 0;
            let bond = a.bonds.entry(neighbour).or_default();
            bond.trust = 40;
            bond.rift = None;
        }
        sim.talk(neighbour, keeper);
        let joined = told(&sim, "joined stacking");
        assert_eq!(joined.len(), 1, "the offer became the stack");
        assert_eq!((joined[0].actor, joined[0].peer), (neighbour, Some(keeper)));
        for i in [keeper, neighbour] {
            let a = sim.get(i);
            assert_eq!(
                (a.act, a.room, a.start),
                (Assist, store, now),
                "side by side"
            );
        }
        let shared = sim.get(keeper).end;
        assert_eq!(sim.get(neighbour).end, shared);
        assert!(
            shared < began + 4 * STACK_MINUTES,
            "two pairs of hands are quicker"
        );
        assert_eq!(sim.stock(run.shelf, run.part), 0, "still on the floor");
        sim.advance(shared + 1);
        assert_eq!(sim.stock(run.shelf, run.part), 4);
        let stacked = told(&sim, "stacked");
        assert_eq!(stacked.len(), 1);
        assert_eq!(
            (stacked[0].actor, stacked[0].peer),
            (keeper, Some(neighbour))
        );
        assert!(stacked[0].parents.contains(&joined[0].id));

        let (mut declined, _, keeper, neighbour) = consignment();
        declined.edit(keeper).strain = STRAINED;
        assert!(declined.begin_store_stack(keeper, store));
        let solo_end = declined.get(keeper).end;
        assert_eq!(solo_end, began + 4 * STRAINED_LIFT_MINUTES);
        declined.advance(began + 10);
        stand(&mut declined, neighbour, store, Rest);
        let end = declined.get(neighbour).end;
        assert!(declined.s.clock.queue.remove(&(end, neighbour)));
        {
            let a = declined.edit(neighbour);
            a.hunger = 0;
            a.fatigue = 0;
            let bond = a.bonds.entry(keeper).or_default();
            bond.owed = 1;
            bond.rift = None;
        }
        {
            let a = declined.edit(keeper);
            a.mood = -100;
            a.last_chat = 0;
            let bond = a.bonds.entry(neighbour).or_default();
            bond.trust = -40;
            bond.rift = None;
        }
        assert!(declined.can_offer_stacking(neighbour, keeper));
        declined.talk(neighbour, keeper);
        assert!(declined.store_stack().unwrap().helper.is_none());
        assert_eq!(declined.get(keeper).end, solo_end);
        assert!(declined.s.events.iter().any(|e| {
            e.actor == neighbour && e.kind == "declined" && e.detail.contains("finish alone")
        }));

        // Without a consignment there is nothing to begin, and nobody joins.
        let (mut none, _, keeper, neighbour) = consignment();
        none.s.orders.pop();
        none.edit(keeper).order = None;
        assert!(!none.begin_store_stack(keeper, store));
        none.start(keeper, Wait, store, 1);
        assert!(none.join_store_stack(neighbour, keeper, 20, 0).is_none());
        let freight = none
            .s
            .data
            .duties
            .iter()
            .position(|d| d.key == FREIGHT_DUTY)
            .unwrap();
        for minute in (none.s.clock.now..none.s.clock.now + 1440).step_by(10) {
            none.advance(minute);
            if none.store_stack().is_some() {
                continue;
            }
            for i in 0..none.s.data.people.len() {
                if none.active_resident(i).is_none() {
                    continue;
                }
                let a = none.get(i);
                assert!(
                    !(matches!(a.act, Work | Assist) && a.duty == Some(freight) && a.room == store),
                    "{} unloads freight that is not there",
                    none.s.data.people[i].name
                );
            }
        }
    }
}
