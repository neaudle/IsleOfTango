use super::*;
impl Sim {
    pub(super) fn closed(&self, local: usize) -> bool {
        self.s.stock[self.s.data.index.towns[local].primary] == 0
            || draw(self.s.seed, 901 + local, self.s.clock.now / 1440) % 5 == 0
    }
    /// The hands working this settlement's own workshop on this very minute:
    /// the first pair of hands posted to a workshop the depot keeps supplied who
    /// stand in that workshop on a shift. A settlement with no workshop has no
    /// hands to keep anything open, and hands that have gone home keep nothing
    /// open.
    fn workshop_hands(&self, local: usize) -> Option<Id> {
        self.shop_runs()
            .into_iter()
            .map(|run| run.station)
            .filter(|&room| self.s.data.district(room) == local)
            .find_map(|room| {
                (0..self.s.data.people.len()).find(|&j| {
                    let p = &self.s.data.people[j];
                    p.machine.is_none()
                        && p.job == room
                        && self.get(j).room == room
                        && self.get(j).act == Act::Work
                })
            })
    }
    /// The counter that stands shut for the day is kept open by the hands working
    /// the settlement's own workshop on this very minute, and kept open for ONE
    /// late visitor: the one body this counter turned away earlier today, walking
    /// back to it after the deferral the island gave them has run out. The hours
    /// the counter keeps are its own - this asks no shift to stay, opens nothing
    /// on a schedule and keeps the door for nobody else: the extension is spent
    /// on the minute the one visitor is let in, and it is spent only while those
    /// hands stand at their own bench. Returns whether this body is that visitor;
    /// the visit then goes ahead as any visit at an open counter does.
    pub(super) fn kept_open(&mut self, i: Id, k: Id) -> bool {
        let now = self.s.clock.now;
        let day = now / 1440;
        // One late visitor a day at one counter, and the extension is spent by
        // the first body walked in while the workshop is worked.
        if self
            .s
            .kept_open
            .iter()
            .any(|r| r.counter == k && r.day == day)
        {
            return false;
        }
        // Late by the island's own record: this body was turned away at this
        // counter, the deferral it was given has run out, and it ran out today.
        let late = self
            .get(i)
            .retry_meal
            .get(&k)
            .is_some_and(|&until| until <= now && now - until < now % 1440);
        if !late {
            return false;
        }
        // And the door is only held for as long as the workshop is worked.
        let local = self.s.data.district(self.s.data.objects[k].room);
        let Some(worker) = self.workshop_hands(local) else {
            return false;
        };
        let (keeper, shop) = (
            self.s.data.people[worker].name.clone(),
            self.s.data.rooms[self.s.data.people[worker].job]
                .name
                .clone(),
        );
        let name = self.s.data.rooms[self.s.data.objects[k].room].name.clone();
        self.s.kept_open.push(Kept {
            counter: k,
            worker,
            visitor: i,
            day,
        });
        self.s.stats.kept_open += 1;
        let evidence = self.log(
            i,
            "service",
            "kept",
            Some(worker),
            format!("found the {name} open, kept by {keeper} working the {shop}"),
            Payload::Kept { counter: k, worker },
            vec![],
        );
        self.remember(i, evidence, format!("The {name} is open, kept by {keeper}"));
        // What the visitor learns standing at the door is kept the way a look at
        // the sign is kept: this counter is open today, by their own eyes.
        self.edit(i).belief = Some(Belief {
            district: local,
            day,
            closed: false,
            source: i,
            confidence: 100,
            evidence,
            time: now,
        });
        true
    }
    pub(super) fn remember(&mut self, i: Id, e: u64, note: String) {
        let a = self.edit(i);
        a.memories.push_back((e, note));
        if a.memories.len() > 32 {
            a.memories.pop_front();
        }
        a.observations.push_back(e);
        if a.observations.len() > 12 {
            a.observations.pop_front();
        }
    }
    pub(super) fn observe(&mut self, i: Id) {
        let local = self.s.data.district(self.get(i).room);
        assert!(self.s.data.primary(self.get(i).room));
        let time = self.s.clock.now;
        let closed = self.closed(local);
        let note = format!("Cafe closed = {closed}");
        let evidence = self.log(
            i,
            "perception",
            "read sign",
            None,
            note.clone(),
            Payload::Service {
                closed,
                confidence: 100,
            },
            vec![],
        );
        self.edit(i).belief = Some(Belief {
            district: local,
            day: time / 1440,
            closed,
            source: i,
            confidence: 100,
            evidence,
            time,
        });
        self.remember(i, evidence, note)
    }
    pub(super) fn reason(&mut self, i: Id, p: &Plan) -> Vec<u64> {
        if p.act != Eat
            || p.packed.is_some()
            || self.s.data.index.counters[p.to].is_none()
            || self.s.data.primary(p.to)
        {
            return vec![];
        }
        let now = self.s.clock.now;
        if let Some(b) = self.get(i).belief.clone()
            && b.district == self.s.data.district(p.to)
            && b.closed
            && b.day == now / 1440
            && b.confidence >= 40
            && draw(self.s.seed, i, now) % 45 >= 12
        {
            if b.source != i {
                self.s.stats.reroutes += 1;
                if self.s.stats.example.is_none() {
                    let original = self
                        .s
                        .events
                        .iter()
                        .find(|e| e.id == b.evidence)
                        .map(|e| e.parents.first());
                    self.s.stats.example = Some(format!(
                        "minute {now}: {} chose store instead of cafe after {} reported closure (report #{}, prior evidence {:?}, decision #{})",
                        self.s.data.people[i].name,
                        self.s.data.people[b.source].name,
                        b.evidence,
                        original.flatten().copied().unwrap_or_default(),
                        self.s.stats.events + 1
                    ));
                }
            }
            return vec![b.evidence];
        }
        vec![]
    }
    /// Exchange at most one current, local account per accepted conversation.
    pub(super) fn share_service(&mut self, i: Id, j: Id, room: Id, event: u64) {
        let now = self.s.clock.now;
        for (x, y) in [(i, j), (j, i)] {
            if let Some(b) = self.get(x).belief.clone()
                && b.day == now / 1440
                && b.district == self.s.data.district(room)
            {
                let confidence = (b.confidence - 15 + self.get(y).bonds[&x].trust / 2).clamp(0, 95);
                let note = format!("Cafe closed = {} confidence {confidence}", b.closed);
                if let Some(existing) = self.get(y).belief.clone()
                    && existing.district == b.district
                    && existing.day == b.day
                    && existing.closed != b.closed
                {
                    let evidence = self.log(
                        x,
                        "social",
                        "share",
                        Some(y),
                        format!(
                            "Competing account: {note}; prior account closed = {}",
                            existing.closed
                        ),
                        Payload::Service {
                            closed: b.closed,
                            confidence,
                        },
                        vec![b.evidence, event, existing.evidence],
                    );
                    self.edit(y).cause = evidence;
                    self.remember(
                        y,
                        evidence,
                        format!(
                            "Competing account: {note}; prior account closed = {}",
                            existing.closed
                        ),
                    );
                    self.s.stats.transfers += 1;
                    break;
                }
                if self.get(y).belief.as_ref().is_some_and(|k| k.day >= b.day) {
                    continue;
                }
                let evidence = self.log(
                    x,
                    "social",
                    "share",
                    Some(y),
                    note.clone(),
                    Payload::Service {
                        closed: b.closed,
                        confidence,
                    },
                    vec![b.evidence, event],
                );
                self.edit(y).belief = Some(Belief {
                    source: x,
                    confidence,
                    time: now,
                    evidence,
                    ..b
                });
                self.edit(y).cause = evidence;
                self.remember(y, evidence, note);
                self.s.stats.transfers += 1;
                break;
            }
        }
    }
}

/// The Bay on a morning its own counter stands shut: the one body that counter
/// turned away earlier that morning, walking back to it while the forge two
/// streets up is worked, and the ONE late visitor those hands are let in past a
/// door the island shut for the day. The proof is of the visit: a seat, a
/// serving off the shelf, the counter's own meal, and a telling naming the hands
/// that held the door - for that one body and for no second one, and for nobody
/// at all on the same morning with the forge left alone.
#[test]
fn the_workshop_hands_keep_the_counter_open_for_one_late_visitor() {
    /// The Bay on a morning its own counter stands shut, with the forge worked
    /// by `worked` (nobody, for the morning the forge is left alone). Nothing is
    /// walked anywhere for the fixture: the hands are stood where the morning
    /// needs them, on the island's own day that shuts this counter.
    fn the_morning_the_counter_shuts(worked: bool) -> (Sim, Id, Id, Id, Id, Id, Id) {
        /// The minute of that morning: the day the island's own draw shuts the
        /// Bay's counter, at the morning hour a late body is walked back to it.
        const AT: u64 = 1440 + 8 * 60 + 20;
        let mut sim = Sim::new(42, VILLAGE);
        let bay = sim
            .s
            .data
            .settlements
            .iter()
            .position(|t| t.key == "bay")
            .unwrap();
        let counter = sim.s.data.index.towns[bay].primary;
        let hall = sim.s.data.objects[counter].room;
        let forge = crate::tests::room(&sim.s.data, "bay-forge");
        let worker = (0..sim.s.data.people.len())
            .find(|&j| sim.s.data.people[j].job == forge)
            .expect("the forge is posted to");
        let visitor = (0..sim.s.data.people.len())
            .find(|&j| {
                j != worker
                    && sim.s.data.people[j].machine.is_none()
                    && sim.s.data.district(sim.s.data.people[j].home) == bay
            })
            .expect("the Bay has bodies of its own");
        sim.s.clock.now = AT;
        // Stand a body in a room for the rest of the morning, off the clock's
        // own queue and on the fixture's.
        let stand = |sim: &mut Sim, i: Id, room: Id, act: Act| {
            crate::tests::relocate(sim, i, room);
            let sitting = sim.get(i).end;
            sim.s.clock.queue.remove(&(sitting, i));
            let a = sim.edit(i);
            a.act = act;
            a.start = AT;
            a.end = AT + 400;
            sim.s.clock.queue.insert((AT + 400, i));
        };
        // The one body this counter turned away this morning, back at its door
        // after the deferral the island gave it has run out: the late visitor.
        sim.edit(visitor).retry_meal.insert(counter, AT - 40);
        stand(&mut sim, visitor, hall, Rest);
        // And the hands at the forge: worked, or gone about their own morning.
        if worked {
            stand(&mut sim, worker, forge, Act::Work);
        } else {
            let home = sim.s.data.people[worker].home;
            stand(&mut sim, worker, home, Rest);
        }
        (sim, bay, counter, hall, forge, worker, visitor)
    }

    let (mut sim, bay, counter, hall, forge, worker, visitor) = the_morning_the_counter_shuts(true);
    let now = sim.s.clock.now;
    let (stock, seats) = (sim.s.stock[counter], sim.seats[counter]);
    let meal = sim.s.data.objects[counter].minutes;
    // The premise, read off the content and the island's own day: this is the
    // morning the Bay's own counter stands shut, it stands shut with its day's
    // servings on the shelf, the forge is posted to and worked, and the visitor
    // is a body this very counter turned away and sent home.
    assert!(sim.closed(bay), "the island shuts this counter today");
    assert!(
        stock > 0,
        "and it is the day that shuts it, not a bare shelf"
    );
    assert_eq!(
        (
            sim.s.data.rooms[forge].town.as_str(),
            sim.s.data.district(forge)
        ),
        ("bay", bay),
        "the forge stands in the same settlement as the counter"
    );
    assert_eq!(
        sim.s.data.people[worker].job, forge,
        "the forge is posted to"
    );
    assert_eq!(
        (sim.get(worker).room, sim.get(worker).act),
        (forge, Act::Work),
        "and those hands stand at the forge on a shift"
    );
    assert_eq!(
        sim.get(visitor).room,
        hall,
        "the visitor stands at the door"
    );
    assert_eq!(
        sim.get(visitor).retry_meal[&counter],
        now - 40,
        "and was sent away from this counter 40 minutes ago"
    );
    assert_eq!(sim.s.stats.kept_open, 0, "nothing has been kept open yet");
    assert!(sim.s.kept_open.is_empty(), "and nothing told of it");
    // The visit: the late body walks in on the counter that is shut for the day.
    sim.run_plan(
        visitor,
        Plan {
            packed: None,
            errand: None,
            act: Act::Eat,
            to: hall,
            peer: None,
            score: 1,
        },
    );
    // The visit succeeds, on this counter's own terms: a seat, a serving off its
    // shelf, and the meal the counter itself serves.
    assert_eq!(sim.get(visitor).act, Act::Eat, "the visitor is served");
    assert!(sim.get(visitor).seat.is_some(), "with a seat of their own");
    assert_eq!(
        sim.get(visitor).end - now,
        meal,
        "for the counter's own meal"
    );
    assert_eq!(
        sim.s.stock[counter],
        stock - 1,
        "one serving off the day's shelf"
    );
    assert_eq!(sim.seats[counter], seats + 1, "at one table of the room");
    // Who held the door open, and for how many: one named pair of hands at the
    // forge, and one late visitor.
    assert_eq!(sim.s.stats.kept_open, 1, "the extension is counted once");
    assert_eq!(
        sim.s.kept_open,
        vec![Kept {
            counter,
            worker,
            visitor,
            day: now / 1440
        }],
        "the island keeps what was kept open, by whom, for whom and on what day"
    );
    let told: Vec<_> = sim
        .s
        .events
        .iter()
        .filter(|e| e.system == "service" && e.kind == "kept")
        .cloned()
        .collect();
    assert_eq!(told.len(), 1, "one extension, told once: {told:?}");
    let Payload::Kept {
        counter: kept,
        worker: by,
    } = told[0].payload.clone()
    else {
        panic!(
            "the extension is told as its own typed event: {:?}",
            told[0]
        );
    };
    assert_eq!(
        (kept, by),
        (counter, worker),
        "the telling names that counter and those hands"
    );
    assert_eq!(
        (told[0].actor, told[0].peer, told[0].room, told[0].time),
        (visitor, Some(worker), hall, now),
        "told by the visitor, of the hands at the forge, at the counter, that minute"
    );
    println!("visitor {visitor} ate at m{now}: {}", told[0].detail);
    // What the visitor learns standing at a door they were turned away from is
    // kept the way a look at the sign is kept: this counter is open today.
    let belief = sim
        .get(visitor)
        .belief
        .clone()
        .expect("the visitor read the counter with their own eyes");
    assert_eq!(
        (
            belief.district,
            belief.day,
            belief.closed,
            belief.source,
            belief.confidence
        ),
        (bay, now / 1440, false, visitor, 100),
        "and they carry it as their own account of their own settlement"
    );
    // One late visitor, and no more: the same door, the same morning, a second
    // body this same counter turned away and sent home.
    let second = (0..sim.s.data.people.len())
        .find(|&j| {
            j != worker
                && j != visitor
                && sim.s.data.people[j].machine.is_none()
                && sim.s.data.district(sim.s.data.people[j].home) == bay
        })
        .expect("a second late body in the Bay");
    crate::tests::relocate(&mut sim, second, hall);
    let sitting = sim.get(second).end;
    sim.s.clock.queue.remove(&(sitting, second));
    let late = sim.edit(second);
    late.act = Rest;
    late.start = now;
    late.end = now + 400;
    late.retry_meal.insert(counter, now - 30);
    sim.s.clock.queue.insert((now + 400, second));
    let failed = sim.s.stats.failed;
    sim.run_plan(
        second,
        Plan {
            packed: None,
            errand: None,
            act: Act::Eat,
            to: hall,
            peer: None,
            score: 1,
        },
    );
    assert_eq!(
        sim.get(second).act,
        Act::Wait,
        "the second late visitor is turned away at the same door"
    );
    assert_eq!(sim.s.stats.failed, failed + 1, "and is told why");
    assert!(
        sim.s
            .events
            .iter()
            .any(|e| e.actor == second && e.detail == "counter closed"),
        "the island tells them the counter is shut, as it tells anyone else"
    );
    assert!(
        sim.get(second).belief.as_ref().is_some_and(|b| b.closed),
        "and they read the sign as shut for the day"
    );
    assert_eq!(
        sim.s.stock[counter],
        stock - 1,
        "and no second serving is sold"
    );
    assert_eq!(
        sim.s.stats.kept_open, 1,
        "the extension was spent on one body"
    );
    assert_eq!(sim.s.kept_open.len(), 1, "and one line of it is kept");
    // The meal is a meal: the visitor who was let in eats, and is the less hungry
    // for having come.
    let (hunger, end) = (sim.get(visitor).hunger, sim.get(visitor).end);
    sim.advance(end + 1);
    sim.check();
    assert!(
        sim.get(visitor).hunger < hunger,
        "the late visitor was fed: {} to {}",
        hunger,
        sim.get(visitor).hunger
    );
    assert_eq!(
        sim.seats[counter], seats,
        "the seat is given up with the meal"
    );
    assert!(
        sim.s.events.iter().any(|e| e.actor == visitor
            && e.system == "items"
            && e.kind == "ate"
            && e.room == hall),
        "and the meal is told at the counter it was eaten at"
    );
    // And it is the hands at the forge that hold the door, not the hour, not the
    // day: the same visitor, the same shut counter, the same minute, the forge
    // left alone.
    let (mut idle, bay, counter, hall, _forge, _hands, visitor) =
        the_morning_the_counter_shuts(false);
    let stock = idle.s.stock[counter];
    assert_eq!(
        idle.workshop_hands(bay),
        None,
        "nobody stands at the forge this morning"
    );
    idle.run_plan(
        visitor,
        Plan {
            packed: None,
            errand: None,
            act: Act::Eat,
            to: hall,
            peer: None,
            score: 1,
        },
    );
    assert_eq!(
        idle.get(visitor).act,
        Act::Wait,
        "with the forge empty the same door is shut on the same body at the same minute"
    );
    assert_eq!(idle.s.stock[counter], stock, "and nothing is sold at it");
    assert_eq!(
        idle.s.stats.kept_open, 0,
        "nothing is counted and nothing told"
    );
    assert!(idle.s.kept_open.is_empty());
    assert!(
        idle.s
            .events
            .iter()
            .all(|e| e.system != "service" || e.kind != "kept")
    );
    assert!(
        idle.get(visitor).belief.as_ref().is_some_and(|b| b.closed),
        "and the visitor reads the sign the way the island writes it: shut for the day"
    );
    // How often the island reaches this on its own, with nothing set up for
    // it: the same rule, a second seed, a fortnight. Measured and recorded
    // here, not promised anywhere.
    let mut island = Sim::new(7, VILLAGE);
    island.advance(14 * 1440);
    println!(
        "  a second seed, a fortnight: {} counters kept open for one late visitor",
        island.s.stats.kept_open
    );
}

#[test]
fn conflicting_service_accounts_are_remembered_without_overwrite() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.s.clock.now = 200;
    let room = sim.s.data.people[0].home;
    sim.edit(0).room = room;
    sim.edit(1).room = room;
    for i in [0, 1] {
        let old_end = sim.get(i).end;
        sim.s.clock.queue.remove(&(old_end, i));
        let agent = sim.edit(i);
        agent.act = Rest;
        agent.start = 100;
        agent.end = 300;
        agent.last_chat = 0;
        sim.s.clock.queue.insert((300, i));
    }
    sim.edit(0).belief = Some(Belief {
        district: sim.s.data.district(room),
        day: 0,
        closed: false,
        source: 0,
        confidence: 100,
        evidence: 1,
        time: 100,
    });
    sim.edit(1).belief = Some(Belief {
        district: sim.s.data.district(room),
        day: 0,
        closed: true,
        source: 1,
        confidence: 100,
        evidence: 2,
        time: 100,
    });
    sim.edit(0).bonds.get_mut(&1).unwrap().trust = 100;
    sim.edit(0).bonds.get_mut(&1).unwrap().owed = 1;
    sim.edit(1).bonds.get_mut(&0).unwrap().trust = 100;

    sim.talk(0, 1);

    let belief = sim.get(1).belief.clone().unwrap();
    assert!(belief.closed);
    assert_eq!(belief.source, 1);
    assert!(
        sim.get(1)
            .memories
            .iter()
            .any(|(_, note)| note.contains("Competing account"))
    );
    assert_eq!(sim.s.stats.help_outcomes, 1);
}

#[test]
fn isolation_and_direction() {
    let mut s = Sim::new(42, 15);
    assert_ne!(s.get(0).bonds[&1].trust, s.get(1).bonds[&0].trust);
    for t in 360..1440 {
        s.advance(t);
        if (0..15).any(|i| s.get(i).belief.is_some()) {
            assert!((0..15).any(|i| s.get(i).belief.is_none()));
            return;
        }
    }
    panic!("nobody observed")
}
