//! World-invariant audit: one place that says what a sound world looks like.
//!
//! `Sim::check` is the asserting form: it panics on the first violation.
//! `Sim::audit` walks the world and returns every broken invariant as data, so
//! a release build, `sim_doctor` and a test can each decide what to do with
//! it. The audit reads only; it never repairs.
//!
//! The invariants, by family:
//!
//! * `Reference`: every id held anywhere (room, resident, item, container,
//!   thing serial, chore, errand, order) names something that exists.
//! * `Placement`: every made thing has one serial, one record and one place;
//!   the ECS registry and its save form agree; nothing that exists one by one
//!   is also counted in a stack; containers and hands hold no more than fits.
//! * `Occupancy`: every resident is in exactly one room they may enter, the
//!   derived occupancy, reservation and seat tables match the residents, and
//!   every resident has exactly one pending wake-up in the clock.
//! * `Stock`: resource stocks, uses left, money and bodily needs stay inside
//!   their bounds.
//! * `Claim`: a seat, boat, tool, workshop job, postcard or order that is
//!   claimed is claimed by a live resident who agrees they hold it.
//! * `Resume`: saving, loading and continuing gives the same world as
//!   continuing (`Sim::audit_resume`).

use super::*;
use std::fmt;

/// The family of invariant a violation belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Invariant {
    Reference,
    Placement,
    Occupancy,
    Stock,
    Claim,
    Resume,
}

/// One broken invariant: which family, what it is about, and what was found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Violation {
    pub invariant: Invariant,
    /// The minute the audit ran.
    pub at: Minute,
    /// What the violation is about: `resident 12`, `thing 40`, `container 3`.
    pub subject: String,
    pub detail: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "[{:?}] day {} {:02}:{:02} {}: {}",
            self.invariant,
            self.at / 1440 + 1,
            self.at % 1440 / 60,
            self.at % 60,
            self.subject,
            self.detail
        )
    }
}

/// The most violations the kernel keeps from its own daily audits.
const KEPT: usize = 256;

struct Audit {
    at: Minute,
    found: Vec<Violation>,
}

impl Audit {
    fn fail(&mut self, invariant: Invariant, subject: impl fmt::Display, detail: String) {
        self.found.push(Violation {
            invariant,
            at: self.at,
            subject: subject.to_string(),
            detail,
        });
    }
    /// Records a violation unless `ok` holds.
    fn need(
        &mut self,
        ok: bool,
        invariant: Invariant,
        subject: impl fmt::Display,
        detail: impl FnOnce() -> String,
    ) {
        if !ok {
            self.fail(invariant, subject, detail());
        }
    }
}

use Invariant::*;

impl Sim {
    /// Every structural invariant the world breaks right now; empty when sound.
    /// Call it between `advance` calls: inside one, residents are mid-commit.
    pub fn audit(&self) -> Vec<Violation> {
        let mut a = Audit {
            at: self.s.clock.now,
            found: vec![],
        };
        // The tables every other check indexes must have the right shape
        // first; if they do not, nothing below can be trusted or even run.
        if !self.audit_shape(&mut a) {
            return a.found;
        }
        self.audit_things(&mut a);
        self.audit_stacks(&mut a);
        self.audit_residents(&mut a);
        self.audit_occupancy(&mut a);
        self.audit_stock(&mut a);
        self.audit_orders(&mut a);
        a.need(
            self.s.wastewater.valid(&self.s),
            Claim,
            "wash-house outflow",
            || "invalid wastewater load, deadline, part or fitter".into(),
        );
        a.found
    }

    /// Violations the kernel's own daily audits found (debug builds only),
    /// oldest first, bounded.
    pub fn violations(&self) -> &[Violation] {
        &self.violations
    }

    /// The daily audit `advance` runs in debug builds.
    pub(super) fn audit_day(&mut self) {
        let found = self.audit();
        let room = KEPT.saturating_sub(self.violations.len());
        self.violations.extend(found.into_iter().take(room));
    }

    /// Saves, loads and continues a copy for `minutes` while this world
    /// continues too, then compares them. This world is advanced by `minutes`.
    pub fn audit_resume(&mut self, minutes: Minute) -> Vec<Violation> {
        let at = self.s.clock.now;
        let fail = |detail: String| {
            vec![Violation {
                invariant: Resume,
                at,
                subject: "world".into(),
                detail,
            }]
        };
        let (state, agents) = self.snapshot();
        let mut copy = match Sim::restore(state, agents) {
            Ok(copy) => copy,
            Err(e) => return fail(format!("the world's own save was rejected: {e}")),
        };
        copy.parallel = self.parallel;
        copy.skip_unroutable = self.skip_unroutable;
        let end = at + minutes;
        self.advance(end);
        copy.advance(end);
        let (s, c) = (&self.s, &copy.s);
        let mut differs = vec![];
        let mut cmp = |name: &str, same: bool| {
            if !same {
                differs.push(name.to_string())
            }
        };
        cmp(
            "clock",
            s.clock.now == c.clock.now && s.clock.queue == c.clock.queue,
        );
        cmp("resources", s.resources == c.resources);
        cmp("Reach power and fuel stock", s.power == c.power);
        cmp("road vehicles", s.road_rides == c.road_rides);
        cmp(
            "container inventory",
            s.container_inventory == c.container_inventory,
        );
        cmp("object stock", s.stock == c.stock);
        cmp("Reach aged servings", s.reach_aged == c.reach_aged);
        cmp("larder lots", s.larder_lots == c.larder_lots);
        cmp(
            "things",
            s.things == c.things && s.thing_next == c.thing_next,
        );
        cmp("upkeep", s.upkeep == c.upkeep);
        cmp("orders", s.orders == c.orders);
        cmp(
            "freight vehicles",
            s.freight_trips == c.freight_trips
                && s.truck_wear == c.truck_wear
                && s.road_recovery == c.road_recovery,
        );
        cmp(
            "stats",
            format!("{:?}", s.stats) == format!("{:?}", c.stats),
        );
        cmp(
            "events",
            s.events.len() == c.events.len()
                && format!("{:?}", s.events.back()) == format!("{:?}", c.events.back()),
        );
        cmp(
            "occupancy",
            self.present == copy.present && self.reserved == copy.reserved,
        );
        for (i, (x, y)) in self.agents.iter().zip(&copy.agents).enumerate() {
            if format!("{x:?}") != format!("{y:?}") {
                differs.push(format!("resident {i}"));
                if differs.len() > 12 {
                    break;
                }
            }
        }
        if differs.is_empty() {
            vec![]
        } else {
            fail(format!(
                "after {minutes} minutes a restored copy differs in: {}",
                differs.join(", ")
            ))
        }
    }

    fn audit_shape(&self, a: &mut Audit) -> bool {
        let d = &self.s.data;
        let before = a.found.len();
        let mut shape = |name: &str, got: usize, want: usize| {
            a.need(got == want, Reference, name, || {
                format!("has {got} rows where content has {want}")
            })
        };
        shape("residents", self.agents.len(), d.people.len());
        shape("resource stocks", self.s.resources.len(), d.resources.len());
        shape(
            "harvest statistics",
            self.s.stats.harvested.len(),
            d.resources.len(),
        );
        shape("object stock", self.s.stock.len(), d.objects.len());
        shape(
            "container inventory",
            self.s.container_inventory.len(),
            d.containers.len(),
        );
        shape("occupancy", self.present.len(), d.rooms.len());
        shape("reservations", self.reserved.len(), d.rooms.len());
        shape(
            "ferry reservations",
            self.ferry_reserved.len(),
            d.rooms.len(),
        );
        shape("seats", self.seats.len(), d.objects.len());
        for (c, stock) in self.s.container_inventory.iter().enumerate() {
            shape(&format!("container {c}"), stock.len(), d.items.len());
        }
        for (i, agent) in self.agents.iter().enumerate() {
            shape(
                &format!("resident {i} pockets"),
                agent.inventory.len(),
                d.items.len(),
            );
        }
        for (i, agent) in self.agents.iter().enumerate() {
            a.need(
                agent.room < d.rooms.len() && agent.target < d.rooms.len(),
                Reference,
                format!("resident {i}"),
                || {
                    format!(
                        "is in room {} bound for {}, of {}",
                        agent.room,
                        agent.target,
                        d.rooms.len()
                    )
                },
            );
        }
        a.found.len() == before
    }

    /// Every thing: one serial, one record, one real place, real owner.
    fn audit_things(&self, a: &mut Audit) {
        let d = &self.s.data;
        let n = self.agents.len();
        let records = self.things.records();
        a.need(
            records.len() == self.things.index.len(),
            Placement,
            "thing registry",
            || {
                format!(
                    "{} serials index {} readable records",
                    self.things.index.len(),
                    records.len(),
                )
            },
        );
        a.need(
            self.s.things == records && self.s.thing_next == self.things.next,
            Placement,
            "thing registry",
            || "the save form is out of step with the live registry".into(),
        );
        let mut load = vec![0usize; d.containers.len()];
        let mut hands = vec![0usize; n];
        for r in &records {
            let who = format!("thing {} ({})", r.serial, r.name);
            a.need(r.serial < self.things.next, Placement, &who, || {
                format!("serial is not below the next serial {}", self.things.next)
            });
            a.need(r.kind < d.thing_kinds.len(), Reference, &who, || {
                format!("kind {} does not exist", r.kind)
            });
            match r.place {
                Place::Room(room) => a.need(room < d.rooms.len(), Reference, &who, || {
                    format!("lies in room {room}, which does not exist")
                }),
                Place::Worn(i) => a.need(
                    i < n && r.owner == Owner::Person(i),
                    Reference,
                    &who,
                    || format!("is worn by resident {i} without valid ownership"),
                ),
                Place::Carried(i) => {
                    a.need(i < n, Reference, &who, || {
                        format!("is carried by resident {i}, who does not exist")
                    });
                    if i < n && r.item.is_some() {
                        hands[i] += 1;
                    }
                }
                Place::Stored(c) => {
                    a.need(c < d.containers.len(), Reference, &who, || {
                        format!("is stored in container {c}, which does not exist")
                    });
                    if c < d.containers.len() {
                        load[c] += 1;
                    }
                }
            }
            if let Some(item) = r.item {
                if item >= d.items.len() || !d.items[item].is_individual() {
                    a.fail(
                        Reference,
                        &who,
                        format!("item {item} is not an individual item"),
                    );
                } else {
                    // A spent tool can be kept for a personal repair or
                    // held as the workpiece of the workshop's commission.
                    let kept = r.left == 0
                        && (matches!(r.owner, Owner::Person(_))
                            || matches!(
                                r.refit,
                                Some(SledgeRefit::Loose | SledgeRefit::Prepared { .. })
                            ));
                    a.need(
                        (r.left > 0 || kept) && r.left <= d.items[item].uses as i32,
                        Stock,
                        &who,
                        || format!("has {} uses left of {}", r.left, d.items[item].uses),
                    );
                }
            }
            let owner_ok = match r.owner {
                Owner::Person(i) => i < n,
                Owner::Household(room) | Owner::Workplace(room) => room < d.rooms.len(),
                Owner::Nobody => true,
            };
            a.need(owner_ok, Reference, &who, || {
                format!("owner {:?} does not exist", r.owner)
            });
            for (name, id) in [
                ("user", r.user),
                ("handler", r.handler),
                ("borrower", r.loan.map(|l| l.to)),
            ] {
                a.need(id.is_none_or(|i| i < n), Reference, &who, || {
                    format!("{name} {id:?} does not exist")
                });
            }
            if let Some(loan) = r.loan {
                a.need(loan.since <= self.s.clock.now, Claim, &who, || {
                    format!("is on a loan that begins in the future ({})", loan.since)
                });
                a.need(r.owner != Owner::Person(loan.to), Claim, &who, || {
                    format!("is on loan to its own owner, resident {}", loan.to)
                });
            }
            for &(fault, since) in &r.defects {
                a.need(
                    d.thing_kinds
                        .get(r.kind)
                        .is_some_and(|k| fault < k.faults.len())
                        && since <= self.s.clock.now,
                    Reference,
                    &who,
                    || format!("carries fault {fault} since {since}, which cannot be"),
                );
            }
            // A thing in use is in use by somebody who agrees they are in it.
            if let Some(i) = r.user.filter(|&i| i < n) {
                a.need(self.agents[i].boat == Some(r.serial), Claim, &who, || {
                    format!(
                        "names resident {i} as its user, who is in {:?}",
                        self.agents[i].boat
                    )
                });
            }
        }
        for (c, things) in load.iter().enumerate() {
            let units: usize = self.s.container_inventory[c].iter().map(|s| s.count).sum();
            a.need(
                things + units <= d.containers[c].capacity,
                Placement,
                format!("container {c} ({})", d.containers[c].key),
                || {
                    format!(
                        "holds {things} things and {units} units over its capacity {}",
                        d.containers[c].capacity
                    )
                },
            );
        }
        for (i, held) in hands.iter().enumerate() {
            a.need(
                *held <= HANDS + WORK_KIT + 1,
                Placement,
                format!("resident {i}"),
                || format!("holds {held} objects"),
            );
        }
    }

    /// Stackable goods: nothing individual is counted in a stack, and a
    /// pocket holds no more than one stack of a kind.
    fn audit_stacks(&self, a: &mut Audit) {
        let d = &self.s.data;
        for (c, stock) in self.s.container_inventory.iter().enumerate() {
            let def = &d.containers[c];
            let who = format!("container {c} ({})", def.key);
            for (k, slot) in stock.iter().enumerate() {
                a.need(
                    slot.count == 0 || !d.items[k].is_individual(),
                    Placement,
                    &who,
                    || {
                        format!(
                            "counts {} of {}, which exists one by one",
                            slot.count, d.items[k].key
                        )
                    },
                );
            }
            a.need(
                def.owner.is_none_or(|i| i < self.agents.len())
                    && def.room.is_none_or(|r| r < d.rooms.len()),
                Reference,
                &who,
                || {
                    format!(
                        "owner {:?} or room {:?} does not exist",
                        def.owner, def.room
                    )
                },
            );
        }
        for (i, agent) in self.agents.iter().enumerate() {
            for (k, slot) in agent.inventory.iter().enumerate() {
                let item = &d.items[k];
                a.need(
                    if item.is_individual() {
                        slot.count == 0
                    } else {
                        slot.count <= item.stack
                    },
                    Placement,
                    format!("resident {i}"),
                    || {
                        format!(
                            "carries {} of {} (stack {})",
                            slot.count, item.key, item.stack
                        )
                    },
                );
            }
        }
    }

    /// What each resident holds a reference to, and what they claim.
    fn audit_residents(&self, a: &mut Audit) {
        let d = &self.s.data;
        let n = self.agents.len();
        let now = self.s.clock.now;
        let rooms = d.rooms.len();
        for (i, agent) in self.agents.iter().enumerate() {
            let who = format!("resident {i} ({})", d.people[i].name);
            let mut refer = |ok: bool, what: &str| {
                a.need(ok, Reference, &who, || format!("{what} does not exist"))
            };
            refer(agent.partner.is_none_or(|j| j < n), "partner");
            refer(
                agent.bonds.keys().all(|&j| j < n && j != i),
                "a bonded resident",
            );
            refer(
                agent.plan.as_ref().is_none_or(|p| {
                    p.to < rooms
                        && p.peer.is_none_or(|j| j < n)
                        && p.errand.is_none_or(|k| k < d.errands.len())
                        && p.chore.is_none_or(|k| k < d.chores.len())
                        && p.packed.is_none_or(|k| k < d.items.len())
                }),
                "something the plan names",
            );
            refer(
                agent.errand.is_none_or(|k| k < d.errands.len()),
                "the errand under way",
            );
            refer(
                agent.errands.keys().all(|&k| k < d.errands.len()),
                "an errand done",
            );
            refer(
                agent.chore_run.is_none_or(|k| k < d.chores.len()),
                "the chore under way",
            );
            refer(
                agent.chores.keys().all(|&k| k < d.chores.len()),
                "a chore done",
            );
            refer(
                agent.keepsakes.keys().all(|&k| k < d.items.len()),
                "a keepsake item",
            );
            refer(
                agent.retry_meal.keys().all(|&k| k < d.objects.len()),
                "a remembered counter",
            );
            refer(
                agent.request.is_none_or(|r| r.teacher < n),
                "the teacher asked",
            );
            refer(
                agent
                    .repair_ask
                    .as_ref()
                    .is_none_or(|k| k.repairer < n && k.item < d.items.len()),
                "the repairer asked or the kind of tool",
            );
            refer(
                agent.repair_job.is_none_or(|k| k.asker < n),
                "the resident a repair was promised to",
            );
            refer(
                agent
                    .belief
                    .as_ref()
                    .is_none_or(|b| b.district < d.settlements.len() && b.source < n),
                "the believed district or its source",
            );
            refer(
                agent.tidings.iter().all(|t| {
                    t.who < n && t.other < n && t.from < n && t.blame.is_none_or(|b| b < n)
                }),
                "somebody a tiding names",
            );
            refer(
                agent
                    .intention
                    .is_none_or(|held| held.to < rooms && held.since <= now),
                "the room the held intention is bound for",
            );
            refer(
                agent.packed.is_none_or(|k| k < d.items.len()),
                "the packed meal",
            );
            refer(
                agent.carried.is_none_or(|c| {
                    c.resource < d.resources.len() && c.from < rooms && c.to < rooms
                }),
                "something the carried load names",
            );
            refer(
                agent.order.is_none_or(|o| {
                    o.part < d.items.len()
                        && o.cabinet < d.containers.len()
                        && o.shelf < d.containers.len()
                        && o.from < rooms
                        && o.to < rooms
                }),
                "something the carried part names",
            );
            if let Some(task) = &agent.task {
                refer(
                    task.chore < d.chores.len()
                        && task.room < rooms
                        && task.with.is_none_or(|j| j < n && j != i),
                    "the chore, room or partner of the task begun",
                );
                for &tool in &task.tools {
                    a.need(self.things.index.contains_key(&tool), Claim, &who, || {
                        format!("has thing {tool} taken up for a chore, which no longer exists")
                    });
                }
            }
            a.need(
                agent
                    .tidings
                    .iter()
                    .all(|t| t.who != t.other && t.confidence > 0),
                Claim,
                &who,
                || "holds a tiding about one resident alone, or one with no confidence".into(),
            );
            for (&j, bond) in &agent.bonds {
                if let Some(r) = bond.rift {
                    a.need(
                        (r.blame == i || r.blame == j) && r.mediator.is_none_or(|m| m < n),
                        Claim,
                        &who,
                        || {
                            format!(
                                "holds a rift with {j} that blames {} via {:?}",
                                r.blame, r.mediator
                            )
                        },
                    );
                }
            }
            if let Some(job) = agent.workshop_task {
                let place = self.things.record(job.thing).map(|r| r.place);
                a.need(place == Some(Place::Carried(i)), Claim, &who, || {
                    format!("is mending thing {}, which is at {place:?}", job.thing)
                });
                a.need(job.cabinet < d.containers.len(), Reference, &who, || {
                    format!("workshop cabinet {} does not exist", job.cabinet)
                });
            }
            if let Some(boat) = agent.boat {
                let user = self.things.record(boat).map(|r| r.user);
                a.need(user == Some(Some(i)), Claim, &who, || {
                    format!("is out in boat {boat}, whose user is {user:?}")
                });
            }
            if let Some(card) = agent.postcard {
                let place = self.things.record(card.thing).map(|r| r.place);
                a.need(place == Some(Place::Carried(i)), Claim, &who, || {
                    format!("carries postcard {}, which is at {place:?}", card.thing)
                });
                a.need(
                    card.sender < n && card.recipient < n && card.destination < rooms,
                    Reference,
                    &who,
                    || "the postcard's sender, recipient or destination does not exist".into(),
                );
            }
            if let Some(k) = agent.packed.filter(|&k| k < d.items.len()) {
                a.need(
                    agent.act == Eat && agent.seat.is_none() && agent.inventory[k].count > 0,
                    Claim,
                    &who,
                    || format!("is eating packed item {k} they do not hold, or is not eating"),
                );
            }
            if let Some(c) = agent.carried {
                a.need(
                    c.kg > 0
                        && c.kg <= crate::production::HAND_KG
                        && (c.lifted == Minute::MAX || c.lifted <= now),
                    Stock,
                    &who,
                    || format!("carries an impossible load: {c:?}"),
                );
            }
            a.need(
                agent.hunger >= 0 && agent.fatigue >= 0 && agent.strain >= 0,
                Stock,
                &who,
                || {
                    format!(
                        "hunger {}, fatigue {}, strain {}",
                        agent.hunger, agent.fatigue, agent.strain
                    )
                },
            );
            a.need(
                agent.memories.len() <= 32 && agent.tidings.len() <= 10,
                Stock,
                &who,
                || {
                    format!(
                        "holds {} memories and {} tidings",
                        agent.memories.len(),
                        agent.tidings.len()
                    )
                },
            );
            a.need(agent.money < 1 << 40, Stock, &who, || {
                format!("holds {} in money", agent.money)
            });
        }
    }

    /// Residents are each in one reachable room, and the derived tables agree.
    fn audit_occupancy(&self, a: &mut Audit) {
        let d = &self.s.data;
        let now = self.s.clock.now;
        let mut reserved = vec![0; d.rooms.len()];
        let mut ferries = vec![0; d.rooms.len()];
        let mut seats = vec![0; d.objects.len()];
        let mut counter_queues = vec![0; d.objects.len()];
        let mut taken = BTreeSet::new();
        let mut bedrolls = BTreeSet::new();
        for (i, agent) in self.agents.iter().enumerate() {
            let who = format!("resident {i} ({})", d.people[i].name);
            let p = &d.people[i];
            let listed = self.present.iter().filter(|room| room.contains(&i)).count();
            if !p.is_active() {
                a.need(listed == 0, Occupancy, &who, || {
                    "inactive resident is present in a room".into()
                });
                a.need(agent.counter_wait.is_none(), Claim, &who, || {
                    "inactive resident is waiting at a counter".into()
                });
                continue;
            }
            a.need(
                listed == 1 && self.present[agent.room].contains(&i),
                Occupancy,
                &who,
                || format!("is listed in {listed} rooms, and is in room {}", agent.room),
            );
            a.need(
                d.lodging_location_ok(i, agent, self.s.inn_sleep_room(i)),
                Occupancy,
                &who,
                || {
                    format!(
                        "is in {} bound for {}, and may not enter both",
                        d.rooms[agent.room].name, d.rooms[agent.target].name
                    )
                },
            );
            a.need(
                agent.start <= now
                    && agent.end > now
                    && self.s.clock.queue.contains(&(agent.end, i)),
                Occupancy,
                &who,
                || {
                    format!(
                        "{:?} runs {}..{} at {now} with no matching wake-up",
                        agent.act, agent.start, agent.end
                    )
                },
            );
            if let Some(bed) = agent.storm_lodging {
                a.need(bedrolls.insert((bed.room, bed.slot)), Claim, &who, || {
                    format!("shares storm bedroll {} in room {}", bed.slot, bed.room)
                });
            }
            match agent.act {
                Travel => {
                    reserved[agent.target] += 1;
                    if let Some(ferry) = d.ferry_between(agent.room, agent.target) {
                        ferries[ferry] += 1;
                    }
                    a.need(
                        d.travel_step(agent.room, agent.target, agent.crossing),
                        Occupancy,
                        &who,
                        || {
                            format!(
                                "travels from room {} to {}, which are not adjacent or joined by its open-ground line",
                                agent.room, agent.target
                            )
                        },
                    );
                }
                Work => a.need(
                    agent.room == p.job
                        || d.field_workplace(agent.room, p.job)
                        || self.sea_work_mooring(p.job) == Some(agent.room)
                        || self.second_shift_host(i) == Some(agent.room),
                    Occupancy,
                    &who,
                    || {
                        format!(
                            "works in {}, which is not their workplace",
                            d.rooms[agent.room].name
                        )
                    },
                ),
                _ => {}
            }
            match agent.seat {
                Some(slot) if agent.act == Eat && d.index.counters[agent.room].is_some() => {
                    let k = d.counter(agent.room);
                    seats[k] += 1;
                    a.need(
                        slot < d.objects[k].slots && taken.insert((k, slot)),
                        Claim,
                        &who,
                        || {
                            format!(
                                "sits at seat {slot} of {}, which is taken or does not exist",
                                d.objects[k].name
                            )
                        },
                    );
                }
                Some(slot) => a.fail(
                    Claim,
                    &who,
                    format!(
                        "holds seat {slot} while {:?} away from a counter",
                        agent.act
                    ),
                ),
                None => {}
            }
            if let Some(wait) = &agent.counter_wait {
                let counter = d.index.counters[agent.room];
                a.need(
                    counter.is_some_and(|k| d.objects[k].slots > 0) && wait.valid(agent, now),
                    Claim,
                    &who,
                    || "has an expired or invalid place in a counter line".into(),
                );
                if let Some(k) = counter {
                    counter_queues[k] += 1;
                }
            }
            if p.machine.is_some() {
                a.need(
                    agent.hunger == 0 && !matches!(agent.act, Eat | Sleep),
                    Occupancy,
                    &who,
                    || {
                        format!(
                            "is a machine that is {:?} with hunger {}",
                            agent.act, agent.hunger
                        )
                    },
                );
            }
        }
        let active = self.active_residents().count();
        a.need(
            self.s.clock.queue.len() == active,
            Occupancy,
            "clock",
            || {
                format!(
                    "{} wake-ups for {} residents",
                    self.s.clock.queue.len(),
                    active
                )
            },
        );
        a.need(reserved == self.reserved, Occupancy, "reservations", || {
            "the room reservation table does not match the residents travelling".into()
        });
        a.need(
            ferries == self.ferry_reserved,
            Occupancy,
            "ferry reservations",
            || "the ferry reservation table does not match the residents crossing".into(),
        );
        a.need(seats == self.seats, Claim, "seats", || {
            "the seat table does not match the residents eating".into()
        });
        for (j, room) in d.rooms.iter().enumerate() {
            a.need(
                self.present[j].len() + self.reserved[j] <= room.capacity,
                Occupancy,
                format!("room {j} ({})", room.name),
                || {
                    format!(
                        "holds {} with {} inbound over capacity {}",
                        self.present[j].len(),
                        self.reserved[j],
                        room.capacity
                    )
                },
            );
            if ferries[j] > 0 {
                a.need(
                    ferries[j] <= d.ferry_capacity(j),
                    Occupancy,
                    format!("ferry {j} ({})", room.name),
                    || {
                        format!(
                            "carries {} over capacity {}",
                            ferries[j],
                            d.ferry_capacity(j)
                        )
                    },
                );
            }
        }
        for (j, o) in d.objects.iter().enumerate() {
            a.need(
                counter_queues[j] <= COUNTER_QUEUE_PLACES,
                Claim,
                format!("counter {j} ({})", o.name),
                || format!("has {} residents in line", counter_queues[j]),
            );
            a.need(
                self.seats[j] <= o.slots,
                Claim,
                format!("counter {j} ({})", o.name),
                || format!("{} seats taken of {}", self.seats[j], o.slots),
            );
        }
    }

    fn audit_stock(&self, a: &mut Audit) {
        let d = &self.s.data;
        for (j, r) in d.resources.iter().enumerate() {
            let stock = self.s.resources[j];
            a.need(
                stock.source <= r.limit && r.storage_capacity.is_none_or(|cap| stock.stored <= cap),
                Stock,
                format!("resource {j}"),
                || {
                    format!(
                        "{stock:?} against limit {} and storage {:?}",
                        r.limit, r.storage_capacity
                    )
                },
            );
        }
        for (room, up) in &self.s.upkeep {
            a.need(
                *room < d.rooms.len(),
                Reference,
                format!("upkeep of room {room}"),
                || "the room does not exist".into(),
            );
            // The butt never holds more than it can, nor less than nothing,
            // and a pail on its way home has a carrier of that household.
            a.need(
                (0..=crate::BUTT_FULL).contains(&up.water_drawn)
                    && up
                        .pail
                        .is_none_or(|i| i < d.people.len() && d.people[i].home == *room),
                Reference,
                format!("water of room {room}"),
                || format!("{} drawn, pail {:?}", up.water_drawn, up.pail),
            );
        }
    }

    /// The order book: real parts and rooms, and a carrier who agrees.
    fn audit_orders(&self, a: &mut Audit) {
        let d = &self.s.data;
        let n = self.agents.len();
        let now = self.s.clock.now;
        let mut spoken = BTreeSet::new();
        for (k, o) in self.s.orders.iter().enumerate() {
            let who = format!("order {k}");
            a.need(
                o.part < d.items.len()
                    && o.depot < d.rooms.len()
                    && o.station < d.rooms.len()
                    && o.carrier.is_none_or(|i| i < n),
                Reference,
                &who,
                || format!("names a part, room or carrier that does not exist: {o:?}"),
            );
            a.need(
                o.asked <= now && o.filled.is_none_or(|t| t >= o.asked && t <= now),
                Claim,
                &who,
                || {
                    format!(
                        "asked at {} and filled at {:?}, at {now}",
                        o.asked, o.filled
                    )
                },
            );
            a.need(
                o.batch == 0
                    || (d
                        .items
                        .get(o.part)
                        .is_some_and(|item| !item.is_individual())
                        && (o.reserved.is_none() || o.parcel.is_some())),
                Placement,
                &who,
                || {
                    format!(
                        "carries {} counted units of a part that is one thing",
                        o.batch
                    )
                },
            );
            a.need(o.batch == 0 || o.filled.is_none(), Claim, &who, || {
                format!("is filled but still holds {} units", o.batch)
            });
            if let Some(thing) = o.reserved {
                a.need(self.things.index.contains_key(&thing), Claim, &who, || {
                    format!("has thing {thing} set aside, which no longer exists")
                });
                a.need(spoken.insert(thing), Placement, &who, || {
                    format!("has thing {thing} set aside, which another order also holds")
                });
            }
            if let (Some(i), None) = (o.carrier.filter(|&i| i < n), o.filled) {
                let trip = self.agents[i].order;
                a.need(
                    o.parcel.is_some()
                        || trip.is_some_and(|t| t.part == o.part && t.to == o.station),
                    Claim,
                    &who,
                    || format!("names resident {i} as carrier, who is carrying {trip:?}"),
                );
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn lines(found: &[Violation]) -> String {
        found
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// A week of the island, audited every day, breaks no invariant, and a
    /// restored copy continues exactly as the original does.
    #[test]
    pub(crate) fn a_week_of_the_island_breaks_no_invariant() {
        let mut sim = Sim::new(42, VILLAGE);
        let found = sim.audit();
        assert!(found.is_empty(), "at the start:\n{}", lines(&found));
        for day in 1..=7 {
            sim.advance(day * 1440);
            let found = sim.audit();
            assert!(found.is_empty(), "day {day}:\n{}", lines(&found));
        }
        assert!(sim.violations().is_empty(), "{}", lines(sim.violations()));
        let found = sim.audit_resume(720);
        assert!(found.is_empty(), "{}", lines(&found));
    }

    #[test]
    fn three_seeds_cross_the_first_midnight_without_breaking_invariants() {
        audit_seed_days(1);
    }

    /// Audit the same three seeds across repeated daily transitions.
    /// See docs/BUILD.md for the bounded exact command.
    #[test]
    #[ignore = "milestone proof: audits three fortnights; see docs/BUILD.md"]
    fn three_seeds_for_a_fortnight_break_no_invariant() {
        audit_seed_days(14);
    }

    fn audit_seed_days(days: u64) {
        let mut report = vec![];
        for seed in [1u64, 42, 1337] {
            let mut sim = Sim::new(seed, VILLAGE);
            let mut audits = vec![sim.audit()];
            for day in 1..=days {
                sim.advance(day * 1440);
                audits.push(sim.audit());
            }
            for v in audits.iter().flatten().chain(sim.violations()) {
                report.push(format!(
                    "seed {seed}: invariant {:?} violated at tick {}: {v}",
                    v.invariant, v.at
                ));
            }
        }
        assert!(
            report.is_empty(),
            "{} invariant violation(s):\n{}",
            report.len(),
            report.join("\n")
        );
    }

    /// A broken world is reported as data, by family, and not by a panic.
    #[test]
    fn a_broken_world_is_reported_not_panicked() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.advance(600);
        let serial = sim.things.serials()[0];
        sim.set_place(serial, Place::Stored(usize::MAX));
        sim.sync_things();
        sim.edit(3).partner = Some(usize::MAX);
        let found = sim.audit();
        let has = |family, subject: &str| {
            found
                .iter()
                .any(|v| v.invariant == family && v.subject.starts_with(subject))
        };
        assert!(has(Reference, "thing "), "{}", lines(&found));
        assert!(has(Reference, "resident 3 "), "{}", lines(&found));
    }
}
