//! Lending between households: who has a spare thing, the knock at the
//! door to borrow it or bring it back, and the owner asking after a loan
//! that ran late. Split from `chores.rs`; the chore mechanism calls in.

use super::*;

impl Sim {
    /// A neighbour the resident knows who has a spare thing that does the
    /// job: their name and the doorstep to knock at. A friend's kitchen is
    /// known from having been in it, so this reads the truth only for
    /// someone the resident has a bond with.
    pub(crate) fn lender_for(&self, i: Id, wanted: &Wanted) -> Option<(Id, Id)> {
        let Wanted::Function(f) = wanted else {
            return None;
        };
        let a = self.get(i);
        let mine = self.s.data.people[i].home;
        let local = self.s.data.district(mine);
        a.bonds
            .iter()
            .filter(|(j, b)| {
                let j = **j;
                let home = self.s.data.people[j].home;
                b.trust >= 3
                    && home != mine
                    && self.s.data.district(home) == local
                    && self.s.data.people[j].machine.is_none()
            })
            .filter_map(|(&j, b)| {
                let home = self.s.data.people[j].home;
                let c = self.cupboard(home)?;
                let has = self.things_at(Place::Stored(c)).into_iter().any(|t| {
                    self.can_do(t, f)
                        && self
                            .thing(t)
                            .is_some_and(|r| r.owner == Owner::Household(home) && r.loan.is_none())
                });
                let doorstep = self.s.data.rooms[home].parent;
                (has && self.s.data.route_for(i, a.room, doorstep).is_some())
                    .then_some((b.trust, j, doorstep))
            })
            .max_by_key(|&(trust, j, _)| (trust, std::cmp::Reverse(j)))
            .map(|(_, j, doorstep)| (j, doorstep))
    }

    /// A borrowed thing the resident is holding: the thing, the household
    /// member to take it to, the doorstep, and whether it is late.
    pub(crate) fn loan_to_return(&self, i: Id) -> Option<(u32, Id, Id, bool)> {
        let now = self.s.clock.now;
        self.carried_things(i).into_iter().find_map(|t| {
            let r = self.thing(t)?;
            let loan = r.loan.filter(|l| l.to == i)?;
            let owner_home = match r.owner {
                Owner::Household(room) => room,
                Owner::Person(j) => self.s.data.people[j].home,
                _ => return None,
            };
            let member = self.household(owner_home).into_iter().next()?;
            let doorstep = self.s.data.rooms[owner_home].parent;
            // Only once it has been used, or it is nearly due.
            (now + 1440 >= loan.due || loan.since + 120 <= now).then_some((
                t,
                member,
                doorstep,
                now > loan.due,
            ))
        })
    }

    /// Knock at a neighbour's door to borrow, or to bring back, a thing.
    pub(super) fn visit_neighbour(&mut self, i: Id, k: Id, peer: Option<Id>, borrowing: bool) {
        let here = self.get(i).room;
        let me = self.s.data.people[i].name.clone();
        let Some(j) = peer else {
            return self.fail_chore(i, k, "nobody to ask", None);
        };
        let their_home = self.s.data.people[j].home;
        if self.s.data.rooms[their_home].parent != here {
            return self.fail_chore(i, k, "not at the right door", None);
        }
        // Someone of the household has to be in to answer. The friend the
        // resident came to see comes to the door when they are home; a
        // housemate who barely knows the borrower would refuse a loan the
        // friend would make, so they answer only when the friend is out.
        let home_now = |m: Id| self.get(m).room == their_home;
        let answer = Some(j).filter(|&m| home_now(m)).or_else(|| {
            self.household(their_home)
                .into_iter()
                .find(|&m| home_now(m))
        });
        let Some(m) = answer else {
            let note = format!(
                "{me} knocked at {} and nobody was in",
                self.s.data.rooms[their_home].name
            );
            self.log_chore(i, k, ChoreStage::Failed, 0, Some(j), note);
            let now = self.s.clock.now;
            let entry = self.edit(i).chores.entry(k).or_insert((0, 0));
            entry.1 = now;
            return self.start(i, Wait, here, 15);
        };
        let now = self.s.clock.now;
        if borrowing {
            let Some((Lack::Function(f), _)) = self.get(i).lacks.clone() else {
                return self.fail_chore(i, k, "nothing to ask for", None);
            };
            let lender = self.cupboard(their_home).and_then(|c| {
                self.things_at(Place::Stored(c)).into_iter().find(|&t| {
                    !self.spoken_for(t)
                        && self.can_do(t, &f)
                        && self.thing(t).is_some_and(|r| {
                            r.owner == Owner::Household(their_home) && r.loan.is_none()
                        })
                })
            });
            let Some(t) = lender else {
                let note = format!(
                    "{me} asked {} for something to {f} with, but they had nothing to spare",
                    self.s.data.people[m].name
                );
                self.log_chore(i, k, ChoreStage::Failed, 0, Some(m), note);
                self.edit(i).lacks = Some((Lack::Function(f), now));
                let entry = self.edit(i).chores.entry(k).or_insert((0, 0));
                entry.1 = now;
                return self.start(i, Wait, here, 15);
            };
            // Whether they say yes is the bond and the lender's own heart.
            let trust = self.get(m).bonds.get(&i).map_or(0, |b| b.trust);
            let kind = self.s.data.people[m].community as u64;
            let yes = trust >= 3
                && draw(self.s.seed, m, now ^ 0xb0) % 100 < 35 + kind + trust.max(0) as u64 * 2;
            if !yes || !self.can_hold(i, t) {
                let note = format!(
                    "{me} asked {} for {} and was told no",
                    self.s.data.people[m].name,
                    self.things.name(t)
                );
                let id = self.log_chore(i, k, ChoreStage::Failed, 0, Some(m), note.clone());
                self.remember(i, id, note);
                self.edit(i).lacks = Some((Lack::Function(f), now));
                let entry = self.edit(i).chores.entry(k).or_insert((0, 0));
                entry.1 = now;
                return self.start(i, Wait, here, 15);
            }
            // Out to the doorstep and across: the thing changes hands. A
            // good friend with two of a kind gives the spare away.
            let c = self.stored_in(t).unwrap();
            let kind = self.thing(t).map(|r| r.item);
            let spare = self
                .things_at(Place::Stored(c))
                .into_iter()
                .filter(|&u| self.thing(u).map(|r| r.item) == kind)
                .count()
                > 1;
            if !self.transfer_thing(t, Place::Stored(c), Place::Carried(i), i) {
                return self.fail_chore(i, k, "the tool could not be taken", None);
            }
            if spare && trust >= 6 {
                let my_home = self.s.data.people[i].home;
                self.set_owner(t, Owner::Household(my_home));
                self.edit(i).lacks = None;
                let note = format!(
                    "{} had two {} and gave one to {}",
                    self.s.data.people[m].name,
                    self.things.name(t),
                    me
                );
                let r = self.thing(t).unwrap();
                let id = self.log(
                    m,
                    "objects",
                    "give",
                    Some(i),
                    note.clone(),
                    Payload::Object {
                        thing: t,
                        item: r.item,
                        from: Place::Stored(c),
                        to: Place::Carried(i),
                        owner: r.owner,
                        act: ObjectAct::Gave,
                    },
                    vec![],
                );
                self.remember(i, id, note.clone());
                self.remember(m, id, note);
                self.bond_over(i, m, 3);
                return self.start(i, Wait, here, 5);
            }
            self.set_loan(
                t,
                Some(Loan {
                    to: i,
                    since: now,
                    due: now + 2 * 1440,
                    asked: 0,
                    trip: None,
                }),
            );
            self.s.stats.lent += 1;
            self.edit(i).lacks = None;
            let note = format!(
                "{} lent {} to {} for a couple of days",
                self.s.data.people[m].name,
                self.things.name(t),
                me
            );
            let r = self.thing(t).unwrap();
            let id = self.log(
                m,
                "objects",
                "lend",
                Some(i),
                note.clone(),
                Payload::Object {
                    thing: t,
                    item: r.item,
                    from: Place::Stored(c),
                    to: Place::Carried(i),
                    owner: r.owner,
                    act: ObjectAct::Lent,
                },
                vec![],
            );
            self.remember(i, id, note.clone());
            self.remember(m, id, note);
            self.bond_over(i, m, 2);
        } else {
            let Some((t, ..)) = self.loan_to_return(i) else {
                return self.fail_chore(i, k, "nothing to return", None);
            };
            let r = self.thing(t).unwrap();
            let c = self
                .cupboard(their_home)
                .filter(|&c| self.container_has_room(c));
            let name = self.things.name(t);
            let late = now > r.loan.map_or(now, |l| l.due);
            match c {
                Some(c) if self.return_thing_to(t, i, Place::Stored(c), m) => {
                    self.s.stats.returned += 1;
                    let note = if late {
                        format!(
                            "{me} brought back {name}, late, and {} took it",
                            self.s.data.people[m].name
                        )
                    } else {
                        format!(
                            "{me} brought back {name} and {} took it in",
                            self.s.data.people[m].name
                        )
                    };
                    let id = self.log(
                        i,
                        "objects",
                        "return",
                        Some(m),
                        note.clone(),
                        Payload::Object {
                            thing: t,
                            item: r.item,
                            from: Place::Carried(i),
                            to: Place::Stored(c),
                            owner: r.owner,
                            act: ObjectAct::Returned,
                        },
                        vec![],
                    );
                    self.remember(i, id, note.clone());
                    self.remember(m, id, note);
                    self.bond_over(i, m, if late { 0 } else { 2 });
                }
                _ => {
                    return self.fail_chore(
                        i,
                        k,
                        "the tool could not be returned to their cupboard",
                        None,
                    );
                }
            }
        }
        let entry = self.edit(i).chores.entry(k).or_insert((0, 0));
        *entry = (entry.0 + 1, now);
        self.s.stats.chores_done += 1;
        self.start(i, Talk, here, 6);
        self.edit(i).partner = Some(j);
    }

    /// Trust moves between two residents who did each other a service.
    pub(crate) fn bond_over(&mut self, i: Id, j: Id, trust: i32) {
        for (x, y) in [(i, j), (j, i)] {
            let b = self.edit(x).bonds.entry(y).or_default();
            b.trust = (b.trust + trust).clamp(-40, 40);
            b.familiar += 1;
        }
    }

    /// Once a day: loans that ran past their date. The owner asks, the bond
    /// pays for it, and a thing kept long enough is, in the owner's eyes,
    /// as good as given.
    pub(crate) fn chase_loans(&mut self) {
        let now = self.s.clock.now;
        for t in self.things.serials() {
            let Some(r) = self.thing(t) else { continue };
            let Some(loan) = r.loan else { continue };
            if now <= loan.due {
                continue;
            }
            let (Owner::Household(_) | Owner::Person(_)) = r.owner else {
                continue;
            };
            let owner_home = match r.owner {
                Owner::Household(room) => room,
                Owner::Person(j) => self.s.data.people[j].home,
                _ => continue,
            };
            let Some(&asker) = self.household(owner_home).first() else {
                continue;
            };
            let late_days = (now - loan.due) / 1440;
            if late_days == 0 || late_days > 6 {
                continue;
            }
            self.s.stats.overdue += 1;
            self.set_loan(
                t,
                Some(Loan {
                    asked: loan.asked.saturating_add(1),
                    ..loan
                }),
            );
            let note = format!(
                "{} is still waiting for {} back from {} ({} days late)",
                self.s.data.people[asker].name,
                self.things.name(t),
                self.s.data.people[loan.to].name,
                late_days
            );
            let id = self.log(
                asker,
                "objects",
                "overdue",
                Some(loan.to),
                note.clone(),
                Payload::Object {
                    thing: t,
                    item: r.item,
                    from: r.place,
                    to: r.place,
                    owner: r.owner,
                    act: ObjectAct::Overdue,
                },
                vec![],
            );
            self.remember(asker, id, note);
            if let Some(b) = self.edit(asker).bonds.get_mut(&loan.to) {
                b.trust = (b.trust - 1).max(-40);
                b.cause = id;
            }
        }
    }
}
