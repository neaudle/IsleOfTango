//! The Reach workshop's hand sledge goes out to the basalt and comes back.
//!
//! On a shift that will be spent at the far site, a workshop hand first walks
//! to the workshop and signs the hand sledge out of the tool cabinet
//! (`checkout_plan`, `arrive_for_checkout`). The sledge is then on loan to
//! them with a `FieldTrip` that names the site, so it stays in their hands
//! when they leave the room instead of being hung back up (`return_tools`).
//! At the cut it is the tool the harvest is done with, wearing one use per
//! shift and counting the kilograms it cut (`note_field_cut`). When the day
//! out is over the same hand walks it back, hangs it in the cabinet, and sets
//! down a hand load of the cut stone for the store (`check_in`). Both ends are
//! one `tool-checkout` event each, so a run traces one sledge from the
//! cabinet to the basalt and back, with its wear and the basalt it delivered.
use super::*;

/// The name the standing order signs its walks with.
pub(super) const CHECKOUT: &str = "tool checkout";
/// The workshop tool that is taken out to the cut.
const FIELD_TOOL: &str = "hand-sledge";

impl Sim {
    /// The workplace tool this resident has signed out for the far site.
    pub(super) fn checked_out(&self, i: Id) -> Option<u32> {
        self.carried_things(i).into_iter().find(|&t| {
            self.thing(t).is_some_and(|r| {
                matches!(r.owner, Owner::Workplace(_))
                    && r.loan.is_some_and(|l| l.to == i && l.trip.is_some())
            })
        })
    }

    /// Whether this tool is the kind that is signed out to the far site, and
    /// so only cuts there in the hands of whoever took it.
    pub(super) fn goes_to_the_field(&self, t: u32) -> bool {
        self.item_of(t).is_some_and(|x| x.key == FIELD_TOOL)
    }

    /// Whether a tool of this item is out at the far site on a checkout.
    pub(super) fn signed_out(&self, item: Id) -> bool {
        let world = &self.things.world;
        self.things.index.values().any(|&e| {
            world
                .get::<crate::things::Lent>(e)
                .is_some_and(|l| l.0.is_some_and(|l| l.trip.is_some()))
                && world
                    .get::<crate::things::Instance>(e)
                    .is_some_and(|x| x.0 == Some(item))
        })
    }

    /// The fit hand sledge hanging in a cabinet of this workplace.
    fn cabinet_sledge(&self, work: Id) -> Option<(Id, u32)> {
        self.cabinets(work).into_iter().find_map(|c| {
            self.things_at(Place::Stored(c))
                .into_iter()
                .find(|&t| {
                    !self.spoken_for(t)
                        && self.thing(t).is_some_and(|r| {
                            r.owner == Owner::Workplace(work)
                                && r.loan.is_none()
                                && r.refit.is_none()
                                && r.left > 0
                        })
                        && self
                            .item_of(t)
                            .is_some_and(|x| x.key == FIELD_TOOL && x.work_room == Some(work))
                })
                .map(|t| (c, t))
        })
    }

    /// The walk to the workshop to sign the sledge out before a day at the
    /// cut, or to bring it back once the day out is over.
    pub(super) fn checkout_plan(&self, i: Id) -> Option<Plan> {
        let p = &self.s.data.people[i];
        let a = self.get(i);
        let work = p.job;
        if p.machine.is_some() || a.workshop_task.is_some() {
            return None;
        }
        let out_today = self.on_shift(i) && self.field_day(i, None).is_some();
        if self.checked_out(i).is_some() {
            // Brought back in daylight, by someone not about to drop.
            let hour = self.s.clock.now % 1440 / 60;
            if out_today || a.hunger >= 300 || a.fatigue >= 900 || !(6..20).contains(&hour) {
                return None;
            }
        } else if !out_today
            || self.field_day(i, Some(work)).is_none()
            || self
                .cabinet_sledge(work)
                .is_none_or(|(_, t)| !self.can_hold(i, t))
        {
            return None;
        }
        if a.room != work && self.s.data.route_for(i, a.room, work).is_none() {
            return None;
        }
        Some(Plan {
            why: None,
            packed: None,
            act: Personal,
            to: work,
            peer: None,
            score: 0,
            errand: None,
            chore: None,
            visit: None,
        })
    }

    /// At the workshop on the checkout walk: sign the sledge out, or hang it
    /// back up.
    pub(super) fn arrive_for_checkout(&mut self, i: Id, plan: &Plan) -> bool {
        if plan.why.as_ref().is_none_or(|w| w.provider != CHECKOUT) {
            return false;
        }
        let work = self.s.data.people[i].job;
        let mut done = false;
        if plan.to == work && self.get(i).room == work {
            if let Some(t) = self.checked_out(i) {
                done = self.check_in(i, t);
            } else if let Some(field) = self.field_day(i, None) {
                done = self.check_out(i, field);
            }
        }
        // A walk that found nothing to do does not come straight round again.
        self.start(i, Wait, plan.to, if done { 1 } else { 30 });
        true
    }

    /// The far-site resource this workplace cuts.
    fn field_resource(&self, work: Id) -> Option<Id> {
        self.s
            .data
            .resources
            .iter()
            .position(|r| r.work == work && r.field.is_some())
    }

    fn check_out(&mut self, i: Id, field: Id) -> bool {
        let work = self.s.data.people[i].job;
        let Some(resource) = self.field_resource(work) else {
            return false;
        };
        let Some((cabinet, t)) = self.cabinet_sledge(work) else {
            return false;
        };
        if !self.take_thing(i, t, cabinet) {
            return false;
        }
        let now = self.s.clock.now;
        let uses = self.thing(t).map_or(0, |r| r.left);
        self.set_loan(
            t,
            Some(Loan {
                to: i,
                since: now,
                due: now + 1440,
                asked: 0,
                trip: Some(FieldTrip {
                    field,
                    uses_out: uses,
                    cut: 0,
                }),
            }),
        );
        let detail = format!(
            "{} signed the {} out of the {} for a day cutting {} at {} ({uses} uses left).",
            self.s.data.people[i].name,
            self.things.name(t),
            self.s.data.containers[cabinet].name,
            self.s.data.resources[resource].name,
            self.s.data.rooms[field].name,
        );
        self.log(
            i,
            "tool-checkout",
            "checkout",
            None,
            detail,
            Payload::ToolCheckout {
                thing: t,
                resource,
                field,
                uses_left: uses,
                cut: 0,
                carried: 0,
            },
            vec![],
        );
        true
    }

    /// A harvest shift done with a signed-out tool adds to what it has cut.
    pub(super) fn note_field_cut(&mut self, i: Id, t: u32, kg: usize) {
        if self.checked_out(i) != Some(t) {
            return;
        }
        let Some(mut loan) = self.thing(t).and_then(|r| r.loan) else {
            return;
        };
        if let Some(trip) = &mut loan.trip {
            trip.cut = trip.cut.saturating_add(kg as u32);
        }
        self.set_loan(t, Some(loan));
    }

    /// Hang the signed-out tool back in the cabinet, and set down a hand
    /// load of what it cut for the store.
    fn check_in(&mut self, i: Id, t: u32) -> bool {
        let work = self.s.data.people[i].job;
        let Some(r) = self.thing(t) else {
            return false;
        };
        let Some(trip) = r.loan.and_then(|l| l.trip) else {
            return false;
        };
        let Some(resource) = self.field_resource(work) else {
            return false;
        };
        let to = match self
            .cabinets(work)
            .into_iter()
            .find(|&c| self.container_room_for(c, r.item) > 0)
        {
            Some(c) => Place::Stored(c),
            // A full cabinet leaves it on the floor, still the room's tool.
            None => Place::Room(work),
        };
        self.set_place(t, to);
        self.set_loan(t, None);
        self.handle(t, i);
        self.s.stats.item_taken += 1;
        let carried = if trip.cut > 0 {
            let room = self.s.data.resources[resource]
                .storage_capacity
                .map_or(usize::MAX, |c| {
                    c.saturating_sub(self.s.resources[resource].stored)
                });
            let kg = self.s.resources[resource]
                .gathered
                .min(trip.cut as usize)
                .min(crate::production::HAND_KG)
                .min(room);
            self.s.resources[resource].gathered -= kg;
            self.s.resources[resource].stored += kg;
            self.s.stats.hauled += kg as u64;
            kg
        } else {
            0
        };
        let uses = r.left;
        let worn = trip.uses_out - uses;
        let name = self.things.name(t);
        let resource_name = self.s.data.resources[resource].name.clone();
        let place = match to {
            Place::Stored(c) => format!("back in the {}", self.s.data.containers[c].name),
            _ => format!(
                "down in the {} beside the full tool cabinet",
                self.s.data.rooms[work].name
            ),
        };
        let me = &self.s.data.people[i].name;
        let detail = if trip.cut > 0 {
            format!(
                "{me} put the {name} {place} after cutting {} kg of {resource_name} \
                 at {} and set down {carried} kg of it for the store ({worn} uses worn, {uses} left).",
                trip.cut, self.s.data.rooms[trip.field].name,
            )
        } else {
            format!("{me} put the {name} {place} unused ({uses} uses left).")
        };
        self.log(
            i,
            "tool-checkout",
            "return",
            None,
            detail,
            Payload::ToolCheckout {
                thing: t,
                resource,
                field: trip.field,
                uses_left: uses,
                cut: trip.cut,
                carried,
            },
            vec![],
        );
        true
    }
}
