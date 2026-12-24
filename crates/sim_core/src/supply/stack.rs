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
