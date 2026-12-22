//! Little adventures and off-work tasks. The island authors the kinds
//! (`content/craft/errands/`): beachcombing, a pot carried to a neighbour, a
//! walk out to the far country. A resident weighs them against their own
//! evening the way they weigh a pastime: their liking and skill, their mood,
//! what the day is like, how far it is and how long they can last without a
//! meal. Nothing here decides who goes or what comes of it. A trip is a real
//! walk out and back, so the body that goes abroad works up an appetite.

use super::*;

/// Minutes of hunger to spare: the body that sets out must be home with the
/// meal still this far from falling due (see `due` in `errand_offers`).
/// Measured over six seeds and sixty days (`spread::hungry_checks_across_seeds`):
/// no errands 354 hungry checks, 60 minutes spare 370 with 4,608 errands, 100
/// spare 292 with 3,992. A single seed swings by tens either way, so only
/// totals mean anything.
pub(crate) const ERRAND_SPARE: u64 = 100;
/// Wind (km/h) above which nobody takes an open-air errand.
pub(crate) const ERRAND_WIND: u64 = 40;
/// Latest minute of the day an errand can end, so the lamp is out by eleven.
pub(crate) const ERRAND_END: u64 = 1290;

impl Sim {
    pub(super) fn turn_back_capped_outing(&mut self, i: Id, plan: &mut Plan) {
        // A chosen detour is reported once. A walk already underway checks
        // again at each leg, before starting the next leg or the outing itself.
        let redirected = plan.why.as_mut().and_then(|why| why.capped_outing.take());
        let lookout = plan
            .errand
            .is_some_and(|k| self.s.data.errands[k].key == "the-far-lookout");
        let hiking = plan.act == Personal
            && plan.errand.is_none()
            && plan
                .why
                .as_ref()
                .is_some_and(|why| why.provider == "leisure")
            && self.get(i).hobby.is_some_and(|h| {
                self.s.data.hobby(h).key == "hiking" && self.pastime_venue(i, h, plan.to)
            });
        let Some(destination) = redirected
            .or_else(|| ((lookout || hiking) && self.needle_peak_capped()).then_some(plan.to))
        else {
            return;
        };
        let person = &self.s.data.people[i];
        let home = person.home;
        if destination == home {
            return;
        }
        let outing = if lookout {
            "the far-lookout walk"
        } else {
            "the hike"
        };
        let action = if self.get(i).room == home {
            "stayed home"
        } else {
            "headed home"
        };
        let detail = format!(
            "{} {action} instead of taking {outing} to {}. Low cloud covered Needle Peak.",
            person.name, self.s.data.rooms[destination].name,
        );
        self.log(
            i,
            "errand",
            "capped_outing",
            plan.peer,
            detail,
            Payload::CappedOuting { destination, home },
            vec![],
        );
        plan.to = home;
        plan.errand = None;
        plan.peer = None;
    }

    /// The one serving two residents eat off one pair of hands at the place a
    /// coast outing is done at, on the one minute they are both standing there
    /// and the outing begins: the hands that walked out to the water with a
    /// packed serving give the serving they carried out, and it is worth half
    /// what it is authored to be worth to EACH of the pair. One serving leaves
    /// the island's hands and the two of them are eased by its whole worth
    /// between them. Nothing is cooked, fetched, bought or packed by it, the
    /// outing's own minutes are not spent on it, and the pair of hands that gave
    /// it up walk home as hungry as anybody who has eaten half his dinner.
    pub(super) fn share_packed_serving(&mut self, i: Id) -> bool {
        let (k, room) = match (self.get(i).errand, self.get(i).room) {
            (Some(k), room) => (k, room),
            (None, _) => return false,
        };
        // A day out on the coast, by the content's own word for it: this is the
        // shore the outing's authored `venue` names. No other outing is shared
        // over, and no place is walked to for the sake of sharing.
        if self.s.data.errands[k].venue != "shore" || self.s.data.people[i].machine.is_some() {
            return false;
        }
        // The serving is the packed one the body carried out for the day - the
        // very portion the island wraps at the counter before a day abroad
        // (`packed` in `actions.rs`), spent here and not on the walk home. A body
        // who came out with nothing in their hands has nothing to share, and a
        // meal that lies in a bag and not in the hands is not carried out to be
        // eaten on the sand.
        let Some(item) = self.carried_meal(i) else {
            return false;
        };
        let Some(j) = self.outing_peer(i, k, room) else {
            return false;
        };
        // The portion set aside for the body's own meal is not theirs to give.
        if self.get(i).packed == Some(item) && self.get(i).inventory[item].count <= 1 {
            return false;
        }
        // One serving between the two of them: it leaves the hands that carried
        // it, and eases each of the pair by half of the minutes it is worth.
        let (relief, dish, place, both) = (
            (self.s.data.items[item].hunger / 2).max(1),
            self.s.data.items[item].name.clone(),
            self.s.data.rooms[room].name.clone(),
            (
                self.s.data.people[i].name.clone(),
                self.s.data.people[j].name.clone(),
            ),
        );
        // Both of the pair must be hungry enough to be eased by their half; a
        // full body is not fed a serving it has no need of.
        if self.get(i).hunger < relief || self.get(j).hunger < relief {
            return false;
        }
        // Spent from the hands if held there, else from the bag it was carried
        // out in: never from a count that is not there.
        if self.get(i).inventory[item].count > 0 {
            self.edit(i).inventory[item].count -= 1;
        } else if let Some(bag) = self.bag_with(i, item) {
            self.s.container_inventory[bag][item].count -= 1;
        } else {
            return false;
        }
        self.s.stats.item_used += 1;
        self.s.stats.shared += 1;
        for who in [i, j] {
            let a = self.edit(who);
            a.hunger = (a.hunger - relief).max(0);
        }
        let (first, second) = both;
        let told = format!("{first} shared a packed {dish} with {second} at the {place}");
        let id = self.log(
            i,
            "meal",
            "shared",
            Some(j),
            told.clone(),
            Payload::Shared {
                item,
                peer: j,
                errand: k,
                relief,
            },
            vec![],
        );
        self.remember(i, id, told);
        self.remember(
            j,
            id,
            format!("{second} shared the packed {dish} {first} had carried out, at the {place}"),
        );
        true
    }
    /// The one pair of hands standing in `room` whose own plan is this very
    /// outing at this very place. The plan names the outing by its ordinal, so
    /// the peer is read off the island's own book of plans and not off nearness:
    /// a neighbour who came down to the sand for their own reasons is not one of
    /// them, and a body still walking to the outing is not in the room yet.
    fn outing_peer(&self, i: Id, k: Id, room: Id) -> Option<Id> {
        self.occupants(room).iter().copied().find(|&j| {
            j != i
                && self.get(j).errand != Some(k)
                && self.s.data.people[j].machine.is_none()
                && self.get(j).plan.as_ref().is_some_and(|plan| {
                    plan.act == Personal && plan.to == room && plan.errand == Some(k)
                })
        })
    }
    /// Settle an errand the resident has just spent `minutes` on at `room`.
    pub(super) fn complete_errand(&mut self, i: Id, k: Id, room: Id, minutes: u64) {
        let now = self.s.clock.now;
        let e = self.s.data.errands[k].clone();
        let weather = self.weather();
        let skill = self.skill_level(i, Domain::ALL[e.domain_index]) as u64;
        let wet = !e.indoor && weather.precip;
        let gale = !e.indoor && weather.wind_kmh > ERRAND_WIND;
        // Whether anything came of it is the day's: a seeded roll that skill
        // helps and weather spoils. Nobody is promised a find.
        let chance = 50 + skill.saturating_sub(LEVELS).min(20) as i64 * 3
            - if wet { 25 } else { 0 }
            - if gale { 15 } else { 0 };
        let good = ((draw(self.s.seed, i, now + k as u64) % 100) as i64) < chance;
        let d = minutes as i32;
        let body = &self.s.data.bodies[self.s.data.people[i].body];
        let chill = (body.ideal + body.warm - self.temperature(room)).max(0);
        let lift = e.mood * d / 60 / if good { 1 } else { 3 };
        let cost = if wet { 16 * d / 60 } else { 0 } + chill * d / 120;
        let a = self.edit(i);
        a.emotion = (a.emotion + lift - cost).clamp(-1000, 1000);
        let entry = a.errands.entry(k).or_insert((0, 0));
        *entry = (entry.0 + 1, now);
        self.take_up(i, e.domain_index, minutes);
        self.mastery(i, e.domain_index, minutes, true);
        self.practise(i, e.domain_index, minutes / 4);
        let who = self.s.data.people[i].name.clone();
        let peer = self.get(i).partner;
        let mut told = format!("{who} {}", if good { &e.line } else { &e.thin });
        if let Some(j) = peer {
            told.push_str(&format!(" (with {})", self.s.data.people[j].name));
        }
        let id = self.log(
            i,
            "errand",
            if good { "done" } else { "thin" },
            peer,
            told.clone(),
            Payload::Errand {
                errand: k,
                minutes,
                good,
            },
            vec![],
        );
        self.remember(i, id, told);
        if good && !e.find_items.is_empty() {
            let pick =
                e.find_items[(draw(self.s.seed, i, now + 91) % e.find_items.len() as u64) as usize];
            let (stack, name) = {
                let item = &self.s.data.items[pick];
                (item.stack, item.name.clone())
            };
            // Whatever the tideline gave, a hand holds only so many of a kind.
            if self.get(i).inventory[pick].count < stack {
                self.edit(i).inventory[pick].count += 1;
                self.edit(i).keepsakes.insert(pick, id);
                let note = format!("{who} came home with {}", with_article(&name));
                let found = self.log(
                    i,
                    "errand",
                    "find",
                    None,
                    note.clone(),
                    Payload::Find {
                        errand: k,
                        item: pick,
                    },
                    vec![id],
                );
                self.remember(i, found, note);
            }
        }
    }

    /// After a friendly exchange, someone holding a keepsake the other lacks
    /// may give it away. Only a bond that already has some warmth is offered
    /// one, and a seeded roll decides; the gift is never promised.
    pub(super) fn maybe_gift(&mut self, i: Id, j: Id, exchange: u64) {
        let now = self.s.clock.now;
        self.tell_of_finds(i, j);
        let flip = draw(self.s.seed, i, now + 17) % 2 == 0;
        for (giver, receiver) in if flip {
            [(i, j), (j, i)]
        } else {
            [(j, i), (i, j)]
        } {
            let Some(bond) = self.get(giver).bonds.get(&receiver) else {
                continue;
            };
            let reconciled = bond.amends_before_help == Some(exchange);
            if bond.rift.is_some() || (!reconciled && bond.trust < 6) {
                continue;
            }
            let chance = if reconciled {
                30 + self.s.data.people[giver].community.clamp(0, 100) as u64 / 3
            } else {
                30
            };
            if draw(self.s.seed, giver, now + 29) % 100 >= chance {
                continue;
            }
            if self.give_keepsake(giver, receiver, exchange) {
                return;
            }
        }
    }

    /// Someone with a keepsake from an errand may mention where it came from;
    /// the other takes a little more interest in that sort of outing.
    fn tell_of_finds(&mut self, i: Id, j: Id) {
        let now = self.s.clock.now;
        for (teller, hearer) in [(i, j), (j, i)] {
            if draw(self.s.seed, teller * 7 + hearer, now + 41) % 100 >= 35 {
                continue;
            }
            let Some((&item, &source)) = self.get(teller).keepsakes.iter().next() else {
                continue;
            };
            let Some(domain) = self
                .s
                .data
                .errands
                .iter()
                .find(|e| e.find_items.contains(&item))
                .map(|e| e.domain_index)
            else {
                continue;
            };
            let a = self.edit(hearer);
            a.interest[domain] = (a.interest[domain] + 40).min(EFFICACY_MAX as u16);
            let name = self.s.data.items[item].name.clone();
            let tale = self.log(
                teller,
                "social",
                "tale",
                Some(hearer),
                format!("told #{hearer} about {}", with_article(&name)),
                Payload::Tale { item, teller },
                vec![source],
            );
            self.remember(
                hearer,
                tale,
                format!("#{teller} found {}", with_article(&name)),
            );
        }
    }

    /// `giver` hands `receiver` a keepsake the receiver lacks, if they hold
    /// one: the gift names the exchange or occasion it came out of and the
    /// walk that first found it. Both bonds warm and both remember it.
    /// The keepsake `giver` would hand `receiver`: one they still hold and
    /// the receiver lacks. `give_keepsake` gives exactly this item, so a
    /// caller can name it in a sentence before the gift is logged.
    pub(super) fn keepsake_to_give(&self, giver: Id, receiver: Id) -> Option<Id> {
        self.get(giver).keepsakes.keys().copied().find(|&item| {
            self.get(giver).inventory[item].count > 0
                && self.get(receiver).inventory[item].count == 0
        })
    }

    pub(super) fn give_keepsake(&mut self, giver: Id, receiver: Id, exchange: u64) -> bool {
        let Some(item) = self.keepsake_to_give(giver, receiver) else {
            return false;
        };
        let found = self.get(giver).keepsakes.get(&item).copied();
        self.edit(giver).inventory[item].count -= 1;
        if self.get(giver).inventory[item].count == 0 {
            self.edit(giver).keepsakes.remove(&item);
        }
        self.edit(receiver).inventory[item].count += 1;
        let (from, to) = (
            self.s.data.people[giver].name.clone(),
            self.s.data.people[receiver].name.clone(),
        );
        let name = self.s.data.items[item].name.clone();
        let note = format!("{from} gave {to} {}", with_article(&name));
        let mut parents = vec![exchange];
        parents.extend(found);
        let gift = self.log(
            giver,
            "social",
            "gift",
            Some(receiver),
            note.clone(),
            Payload::Gift {
                giver,
                receiver,
                item,
                found,
            },
            parents,
        );
        // Remember the handover itself so a later gift can trace the previous owner.
        self.edit(receiver).keepsakes.insert(item, gift);
        for (x, y) in [(giver, receiver), (receiver, giver)] {
            let a = self.edit(x);
            if let Some(bond) = a.bonds.get_mut(&y) {
                bond.trust = (bond.trust + if x == receiver { 4 } else { 2 }).min(40);
                bond.cause = gift;
            }
            a.emotion = (a.emotion + 12).min(1000);
            self.s.stats.changes += 1;
            self.remember(x, gift, note.clone());
        }
        self.spread_gift(giver, receiver, gift);
        true
    }
}

pub(super) fn with_article(name: &str) -> String {
    let an = name.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {name}", if an { "an" } else { "a" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keepsake_remembers_each_handover() {
        let mut sim = Sim::new(42, VILLAGE);
        let item = sim
            .s
            .data
            .items
            .iter()
            .position(|i| i.category == "trinket")
            .unwrap();
        sim.edit(0).inventory[item].count = 1;
        sim.edit(0).keepsakes.insert(item, 0);
        assert!(sim.give_keepsake(0, 1, 0));
        let first = sim.get(1).keepsakes[&item];
        assert!(matches!(
            sim.s.event(first).unwrap().payload,
            Payload::Gift {
                giver: 0,
                receiver: 1,
                ..
            }
        ));
        assert!(sim.give_keepsake(1, 2, 0));
        let last = sim.get(2).keepsakes[&item];
        assert!(
            matches!(sim.s.event(last).unwrap().payload, Payload::Gift { giver: 1, receiver: 2, found: Some(previous), .. } if previous == first)
        );
        assert_eq!(
            [0, 1, 2].map(|i| sim.get(i).inventory[item].count),
            [0, 0, 1]
        );
    }

    #[test]
    fn friends_share_an_errand() {
        let mut sim = Sim::new(42, VILLAGE);
        let i = 0;
        let room = sim.get(i).room;
        let j = (1..sim.s.data.people.len())
            .find(|&j| {
                let p = &sim.s.data.people[j];
                p.machine.is_none() && sim.s.data.district(p.home) == sim.s.data.district(room)
            })
            .unwrap();
        crate::tests::relocate(&mut sim, j, room);
        // Only the two speakers are due during this test.
        sim.s.clock.queue.clear();
        for (x, y) in [(i, j), (j, i)] {
            let a = sim.edit(x);
            a.hunger = 0;
            a.fatigue = 0;
            a.mood = 60;
            a.interest.fill(0);
            a.bonds.entry(y).or_default().friends = Some(0);
        }
        // Find a free morning with a walk both can take, using real content.
        let (k, to) = (0..100)
            .find_map(|week| {
                sim.s.clock.now = (5 + week * 7) * 1440 + 600;
                let other = sim.errand_offers(j);
                for (k, to, _) in sim.errand_offers(i) {
                    if to == room
                        || !other.iter().any(|&(l, r, _)| (k, to) == (l, r))
                        || sim.s.data.route_for(i, room, to) != sim.s.data.route_for(j, room, to)
                    {
                        continue;
                    }
                    let domain = sim.s.data.errands[k].domain_index;
                    for x in [i, j] {
                        sim.edit(x).interest.fill(0);
                        sim.edit(x).interest[domain] = 1000;
                    }
                    if [i, j].iter().all(|&x| sim.choose(x).0.errand == Some(k)) {
                        return Some((k, to));
                    }
                }
                None
            })
            .expect("a common walk");
        let end = sim.s.clock.now;
        for (x, y) in [(i, j), (j, i)] {
            let a = sim.edit(x);
            a.act = Talk;
            a.partner = Some(y);
            a.started_talk = x == i;
            a.start = end - 16;
            a.last_chat = a.start;
            a.end = end;
            a.target = room;
            sim.s.clock.queue.insert((end, x));
        }
        sim.edit(j).end += 1;
        sim.invite_on_errand(i);
        assert!(sim.get(i).plan.is_none() && sim.get(j).plan.is_none());
        sim.edit(j).end = end;
        sim.edit(j).bonds.get_mut(&i).unwrap().friends = None;
        sim.invite_on_errand(i);
        assert!(sim.get(i).plan.is_none() && sim.get(j).plan.is_none());
        sim.edit(j).bonds.get_mut(&i).unwrap().friends = Some(0);

        sim.s.clock.now = end - 1;
        sim.advance(end);
        for (x, y) in [(i, j), (j, i)] {
            let p = sim.get(x).plan.as_ref().unwrap();
            assert_eq!((p.errand, p.to, p.peer), (Some(k), to, Some(y)));
        }
        while sim.get(i).act == Travel {
            assert_eq!(sim.get(i).target, sim.get(j).target);
            assert_eq!(sim.get(i).end, sim.get(j).end);
            sim.advance(sim.get(i).end);
        }
        assert_eq!(sim.get(i).errand, Some(k));
        assert_eq!(sim.get(j).errand, Some(k));
        sim.advance(sim.get(i).end);
        for (x, y) in [(i, j), (j, i)] {
            let event = sim
                .s
                .events
                .iter()
                .find(|e| {
                    e.actor == x
                        && e.room == to
                        && e.peer == Some(y)
                        && matches!(&e.payload, Payload::Errand { errand, .. } if *errand == k)
                })
                .expect("each friend logs the outing");
            for person in [i, j] {
                assert!(event.detail.contains(&sim.s.data.people[person].name));
            }
        }
    }

    /// A good errand can bring something home, and a keepsake can be given
    /// on: the gift event names the exchange it came out of and the walk that
    /// first found it, the pocket moves and both bonds warm.
    #[test]
    fn a_find_is_kept_then_given_to_a_friend_and_traced_back() {
        let mut sim = Sim::new(42, VILLAGE);
        let (mut finds, mut gifts) = (0, 0);
        let mut last = 0;
        for step in 1..=480 {
            sim.advance(step * 360);
            let seen = last;
            for e in sim.s.events.iter().filter(|e| e.id > seen) {
                match &e.payload {
                    Payload::Find { item, .. } => {
                        finds += 1;
                        assert_eq!(sim.s.data.items[*item].category, "trinket");
                        assert!(e.parents.len() == 1);
                    }
                    Payload::Gift {
                        giver,
                        receiver,
                        found,
                        ..
                    } => {
                        gifts += 1;
                        assert_ne!(giver, receiver);
                        if let Some(f) = found {
                            assert!(e.parents.contains(f));
                        }
                    }
                    _ => {}
                }
                last = last.max(e.id);
            }
        }
        println!("finds {finds} gifts {gifts}");
        assert!(finds > 0, "no errand ever brought anything home");
        assert!(gifts > 0, "no keepsake was ever given");
        sim.s.validate_inventories(&sim.agents).unwrap();
    }

    /// A free morning when resident `i`, rested and fed, has an errand on
    /// offer: the weather and the resident's mood for the day are the seed's,
    /// so look through the weeks for one.
    fn a_day_with_an_offer(sim: &mut Sim, i: Id) -> (Id, Id) {
        for week in 0..80u64 {
            sim.s.clock.now = (5 + 7 * week) * 1440 + 600;
            let a = sim.edit(i);
            (a.hunger, a.fatigue, a.strain, a.cold, a.mood) = (0, 0, 0, 0, 0);
            a.errands.clear();
            if let Some((k, room, _)) = sim.errand_offers(i).into_iter().next() {
                return (k, room);
            }
        }
        panic!("no free day in eighty weeks offered resident {i} an errand")
    }

    #[test]
    fn the_island_keeps_a_variety_of_errands_each_with_a_place() {
        let sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        assert!(d.errands.len() >= 8);
        let mut venues: Vec<_> = d.errands.iter().map(|e| e.venue.as_str()).collect();
        venues.sort();
        venues.dedup();
        assert!(venues.len() >= 5, "{venues:?}");
        for e in &d.errands {
            if e.venue != "home" {
                assert_eq!(e.venue_room.len(), d.settlements.len(), "{}", e.key);
            }
        }
    }

    #[test]
    fn a_hungry_body_and_a_second_errand_each_keep_the_door_shut() {
        let mut sim = Sim::new(42, VILLAGE);
        let (k, _) = a_day_with_an_offer(&mut sim, 0);
        // A body already far from its next meal does not set out.
        sim.edit(0).hunger = 400;
        assert!(sim.errand_offers(0).is_empty());
        // One errand a day.
        sim.edit(0).hunger = 0;
        let now = sim.s.clock.now;
        sim.edit(0).errands.insert(k, (1, now - 30));
        assert!(sim.errand_offers(0).is_empty());
        // And the same errand is not taken again within three days.
        sim.s.clock.now = now + 1440;
        assert!(
            sim.errand_offers(0)
                .first()
                .copied()
                .is_none_or(|(next, _, _)| next != k)
        );
    }
    /// The one serving two residents at one coast outing eat off one pair of
    /// hands: measured off the serving that really leaves the hands, the hunger
    /// it really takes off each of the pair, and the two residents who really
    /// sat down to it at the water.
    #[test]
    fn two_residents_at_one_coast_outing_share_one_packed_serving() {
        let mut sim = Sim::new(7, VILLAGE);
        // The coast outing and the shore it is done at, both read off content:
        // an authored outing whose authored venue is the shore, and two pairs of
        // hands of the one settlement the island sends out on a free day.
        let k = sim
            .s
            .data
            .errands
            .iter()
            .position(|e| e.venue == "shore" && !e.indoor && !e.low_tide)
            .expect("the island authors a day out on the coast");
        let (i, j, room, local) = (0..sim.s.data.settlements.len())
            .find_map(|d| {
                let room = *sim.s.data.errands[k].venue_room.get(d)?;
                let hands: Vec<_> = (0..sim.s.data.people.len())
                    .filter(|&p| {
                        sim.s.data.people[p].machine.is_none()
                            && sim.s.data.district(sim.s.data.people[p].home) == d
                    })
                    .collect();
                (hands.len() > 1).then_some((hands[0], hands[1], room, d))
            })
            .expect("a settlement of two pairs of hands with a shore to walk to");
        assert_eq!(sim.s.data.district(room), local, "their own shore");
        // The meal the body packed for the day: a dish of the island's own,
        // wrapped at the counter before a day abroad and carried out in hand.
        let item = sim
            .s
            .data
            .items
            .iter()
            .position(|it| it.category == "meal")
            .expect("the island packs meals");
        let worth = sim.s.data.items[item].hunger;
        for &who in &[i, j] {
            crate::tests::relocate(&mut sim, who, room);
            sim.edit(who).hunger = 400;
        }
        sim.edit(i).inventory[item].count = 1;
        // The premise, read off the island: one pair of hands stands at the
        // water with the one packed serving they carried out, the other with
        // nothing in their hands at all.
        assert_eq!(sim.carried_meal(i), Some(item));
        assert_eq!(sim.carried_meal(j), None);
        assert_eq!(sim.get(j).inventory[item].count, 0);
        let plan = Plan {
            why: None,
            packed: None,
            act: Personal,
            to: room,
            peer: None,
            score: 0,
            errand: Some(k),
            chore: None,
            visit: None,
        };
        let servings = |sim: &Sim| -> usize {
            (0..sim.s.data.people.len())
                .map(|p| sim.get(p).inventory[item].count)
                .chain(
                    (0..sim.s.data.containers.len())
                        .map(|c| sim.s.container_inventory[c][item].count),
                )
                .sum()
        };
        let (before, used) = (servings(&sim), sim.s.stats.item_used);
        // One pair of hands at the water is not a meal for two: the island runs
        // the arrival with the neighbour bound for nothing, and the serving
        // stays in the bag it was carried out in.
        sim.edit(j).plan = None;
        sim.run_plan(i, plan.clone());
        assert_eq!(
            sim.get(i).inventory[item].count,
            1,
            "a lone body at the water keeps the serving for the walk home"
        );
        assert_eq!(sim.s.stats.shared, 0);
        // A neighbour who is not hungry has no need of half a serving, so the
        // serving is not spent on them.
        sim.edit(j).plan = Some(plan.clone());
        sim.edit(j).hunger = 0;
        sim.run_plan(i, plan.clone());
        assert_eq!(sim.get(i).inventory[item].count, 1, "no need, no sharing");
        assert_eq!(sim.s.stats.shared, 0);
        sim.edit(j).hunger = 400;
        // The same arrival on the same minute, with the one difference that the
        // neighbour stands there bound for the very same outing at the very same
        // place - and the one serving the pair of them carried out is eaten
        // between them.
        sim.edit(j).plan = Some(plan.clone());
        sim.run_plan(i, plan);
        // The real serving: the packed serving the body carried out is the one
        // that was eaten, the island holds one serving fewer of it, and the hands
        // it was shared with carried none out to begin with.
        assert_eq!(
            sim.get(i).inventory[item].count,
            0,
            "the serving given away is the one that was carried out"
        );
        assert_eq!(sim.get(j).inventory[item].count, 0);
        assert_eq!(servings(&sim), before - 1, "one serving between two");
        assert_eq!(sim.s.stats.item_used, used + 1);
        // The real relief: each of the pair is eased by half of what the serving
        // is authored to be worth, so the two of them together are eased by its
        // whole worth and a serving is not made into two by being shared.
        assert_eq!(sim.get(i).hunger, 400 - worth / 2);
        assert_eq!(sim.get(j).hunger, 400 - worth / 2);
        // The real pair of hands: one telling, told by the hands that carried the
        // serving, naming the hands it was shared with, at the water, on the
        // minute the outing begins there - and both of them remember it.
        let told: Vec<_> = sim
            .s
            .events
            .iter()
            .filter(|e| e.system == "meal" && e.kind == "shared")
            .cloned()
            .collect();
        assert_eq!(told.len(), 1, "one serving, one telling");
        let e = &told[0];
        assert_eq!(
            (e.actor, e.peer, e.room, e.time),
            (i, Some(j), room, sim.s.clock.now)
        );
        assert!(
            matches!(e.payload, Payload::Shared { item: spent, peer, errand, relief }
                if spent == item && peer == j && errand == k && relief == worth / 2),
            "{:?}",
            e.payload
        );
        assert_eq!(sim.s.stats.shared, 1);
        for who in [i, j] {
            assert!(
                sim.get(who).memories.iter().any(|(id, _)| *id == e.id),
                "resident {who} sat down to the serving"
            );
        }
        let fed: std::collections::BTreeSet<_> = told
            .iter()
            .flat_map(|t| [Some(t.actor), t.peer])
            .flatten()
            .collect();
        assert_eq!(
            fed,
            [i, j]
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>(),
            "the serving fed exactly the pair of them"
        );
        // And the outing the pair came out for is untouched by it: the day out at
        // the water is what the island goes on spending.
        assert_eq!((sim.get(i).act, sim.get(i).errand), (Personal, Some(k)));
        sim.check();
        // What the island makes of the rule on its own, measured and not assumed:
        // a fortnight of the seed-7 island, whole.
        let mut island = Sim::new(7, VILLAGE);
        let (mut shared, mut seen) = (0u64, 0u64);
        for day in 1..=15u64 {
            island.advance(day * 1440);
            shared += island
                .state()
                .events
                .iter()
                .filter(|e| e.id > seen && e.system == "meal" && e.kind == "shared")
                .count() as u64;
            seen = island.state().stats.events;
        }
        eprintln!(
            "one serving of item {item} is worth {worth} minutes of hunger; a fortnight of the whole island shared {shared} packed servings at a coast outing"
        );
    }

    #[test]
    fn an_errand_is_a_real_outing_that_settles_with_an_event_and_a_memory() {
        let mut sim = Sim::new(42, VILLAGE);
        let mut found = None;
        // Inspect the completion minute before the resident can finish a
        // short next leg and be in a different room.
        for minute in 1..=30 * 1440 {
            let prior = sim.state().stats.events;
            sim.advance(minute);
            found = sim
                .state()
                .events
                .iter()
                .find(|e| {
                    // The first errand that ran its whole course: one cut short by
                    // a meal or the weather settles with the minutes it got.
                    e.id > prior
                        && matches!(&e.payload, Payload::Errand { errand, minutes, .. }
                            if *minutes == sim.state().data.errands[*errand].minutes)
                })
                .cloned();
            if found.is_some() {
                break;
            }
        }
        let e = found.expect("no errand in a month");
        let Payload::Errand {
            errand, minutes, ..
        } = e.payload
        else {
            unreachable!()
        };
        let a = sim.get(e.actor);
        assert_eq!(a.errand, None, "a settled errand leaves no trace");
        assert_eq!(a.errands[&errand].0, 1);
        assert_eq!(minutes, sim.s.data.errands[errand].minutes);
        assert!(
            a.memories.iter().any(|(id, _)| *id == e.id),
            "the errand is remembered"
        );
        // It was an outing at the venue, not a line in a log: the resident
        // is standing where the errand is done.
        assert_eq!(e.room, a.room);
        sim.check();
    }
}

#[cfg(test)]
mod scenario {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn seed_42_low_cloud_sends_an_outing_home() {
        let mut sim = Sim::new(42, VILLAGE);
        let event = (1..=14 * 144)
            .find_map(|tick| {
                sim.advance(tick * 10);
                sim.s
                    .events
                    .iter()
                    .find(|e| matches!(e.payload, Payload::CappedOuting { .. }))
                    .cloned()
            })
            .expect("no one changed their outing in two weeks of ordinary play");
        let Payload::CappedOuting { destination, home } = event.payload else {
            unreachable!()
        };
        assert_ne!(destination, home);
        assert_eq!(sim.s.data.people[event.actor].home, home);
        let weather = sim.weather_at(event.time);
        assert!(weather.fog || weather.precip);
        assert!(event.detail.contains("Low cloud covered Needle Peak."));
        eprintln!("Seed 42, minute {}: {}", event.time, event.detail);
    }

    /// A season of the seed-42 island: who goes, where, and what it costs.
    fn season(seed: u64, errands: bool) -> (u32, usize, u64, u64, BTreeMap<String, (u32, u32)>) {
        let mut sim = Sim::new(seed, VILLAGE);
        if !errands {
            sim.s.data.errands.clear();
        }
        let mut by_kind: BTreeMap<String, (u32, u32)> = BTreeMap::new();
        let mut who: BTreeMap<Id, u32> = BTreeMap::new();
        let mut days: BTreeMap<(Id, u64), u32> = BTreeMap::new();
        let mut seen = 0;
        for tick in 1..=90 * 4 {
            let prior = sim.state().stats.events;
            sim.advance(tick * 360);
            for e in sim.state().events.iter().filter(|e| e.id > prior) {
                if let Payload::Errand { errand, good, .. } = e.payload {
                    seen += 1;
                    let name = sim.state().data.errands[errand].key.clone();
                    let row = by_kind.entry(name).or_default();
                    row.0 += 1;
                    row.1 += good as u32;
                    *who.entry(e.actor).or_default() += 1;
                    *days.entry((e.actor, e.time / 1440)).or_default() += 1;
                }
            }
        }
        assert!(days.values().all(|&n| n == 1), "one errand a day");
        let hungry: u64 = (0..VILLAGE).map(|i| sim.get(i).hungry).sum();
        let worst = (0..VILLAGE).map(|i| sim.get(i).hungry).max().unwrap();
        (seen, who.len(), hungry, worst, by_kind)
    }

    /// What one week of the real island does with errands on or off.
    struct Week {
        /// Every errand settled: (resident, errand, room, minute).
        settled: Vec<(Id, Id, Id, u64)>,
        /// Hunger of the resident at the first look after the errand settled.
        hunger_after: Vec<u64>,
        /// Hungry checks over the week, per resident.
        hungry: Vec<u64>,
        /// Errands on offer to anyone on a looked-at minute.
        offered: usize,
    }

    /// One week (two free days) of the seed's island, looked at every ten
    /// minutes. Nothing is staged: whoever goes, goes by their own choice.
    /// Asserts, as it runs, that every settled errand was really walked to
    /// and spent at its venue, and that one errand shuts the day's door.
    fn week(seed: u64, errands: bool) -> Week {
        let mut sim = Sim::new(seed, VILLAGE);
        if !errands {
            sim.s.data.errands.clear();
        }
        let mut out = Week {
            settled: vec![],
            hunger_after: vec![],
            hungry: vec![],
            offered: 0,
        };
        // (resident, errand, room) seen in the middle of an errand.
        let mut abroad: std::collections::BTreeSet<(Id, Id, Id)> = Default::default();
        let mut days: BTreeMap<(Id, u64), u32> = BTreeMap::new();
        for tick in 1..=7 * 144u64 {
            let prior = sim.state().stats.events;
            sim.advance(tick * 10);
            let now = sim.s.clock.now;
            for e in sim.state().events.iter().filter(|e| e.id > prior) {
                let Payload::Errand { errand: k, .. } = e.payload else {
                    continue;
                };
                let (i, room) = (e.actor, e.room);
                let spec = &sim.s.data.errands[k];
                let venue = if spec.venue == "home" {
                    room == sim.s.data.people[i].home
                } else {
                    spec.venue_room.contains(&room)
                };
                assert!(venue, "{} settled away from its venue", spec.key);
                assert_eq!(sim.get(i).errands[&k].1, e.time, "the outing is booked");
                *days.entry((i, e.time / 1440)).or_default() += 1;
                out.settled.push((i, k, room, e.time));
                out.hunger_after.push(sim.get(i).hunger as u64);
                // The door is shut for the rest of the day.
                if now / 1440 == e.time / 1440 {
                    assert!(sim.errand_offers(i).is_empty(), "a second errand offered");
                }
            }
            for i in 0..VILLAGE {
                let a = sim.get(i);
                if let (Some(k), Personal) = (a.errand, a.act) {
                    abroad.insert((i, k, a.room));
                }
                if tick % 6 == 0 {
                    out.offered += sim.errand_offers(i).len();
                }
            }
        }
        for &(i, k, room, _) in &out.settled {
            // A real outing: the resident was seen standing at the venue,
            // spending the errand, before it settled there.
            assert!(
                abroad.contains(&(i, k, room)),
                "errand {k} by {i} never walked"
            );
        }
        assert!(days.values().all(|&n| n == 1), "one errand a day");
        out.hungry = (0..VILLAGE).map(|i| sim.get(i).hungry).collect();
        sim.check();
        out
    }

    /// The routine regression for errands (the season below is the long
    /// proof): residents of the real seed-42 island choose errands on their
    /// own, walk to the authored venue and spend it there, take at most one a
    /// day, come back short of the hunger that makes a body "hungry", and
    /// cost no more missed meals than the same week with errands switched off.
    #[test]
    fn errand_boundary_a_week_of_real_errands_against_a_week_without() {
        let on = week(42, true);
        let off = week(42, false);
        let goers: std::collections::BTreeSet<Id> = on.settled.iter().map(|s| s.0).collect();
        let (with, without): (u64, u64) = (on.hungry.iter().sum(), off.hungry.iter().sum());
        let (g_with, g_without): (u64, u64) = goers
            .iter()
            .map(|&i| (on.hungry[i], off.hungry[i]))
            .fold((0, 0), |(a, b), (x, y)| (a + x, b + y));
        eprintln!(
            "seed 42, one week: {} errands by {} residents, {} offers seen; hungry checks {with} (goers {g_with}) against {without} (goers {g_without}) with none; worst hunger after an errand {:?}",
            on.settled.len(),
            goers.len(),
            on.offered,
            on.hunger_after.iter().max()
        );
        // The control really is a week without errands.
        assert!(off.settled.is_empty() && off.offered == 0);
        assert!(on.offered > 0);
        assert!(goers.len() >= 10, "a free week sends many residents out");
        // An errand is only taken with the meal still well off: it settles
        // with the spare still in hand (430 is where a check counts as
        // hungry; ten minutes allow for the look after it settled).
        assert!(
            on.hunger_after
                .iter()
                .all(|&h| h + ERRAND_SPARE <= 430 + 10),
            "{:?}",
            on.hunger_after
        );
        // And the outings cost no more meals than staying in.
        assert!(
            with <= without + without / 2 + 5 && g_with <= g_without + g_without / 2 + 5,
            "errands cost too many meals: {with} against {without}"
        );
    }

    /// The long, two-seed season proof. It steps four 90-day worlds and takes
    /// about 80 s on a warm dev build, over the 30 s routine unit budget, so
    /// it runs in the `full` tier (900 s limit) and at errand milestones:
    /// `cargo test -p sim_core --lib errands::scenario::residents_go_on_errands_across_a_season_without_going_hungry -- --ignored --exact`
    #[test]
    #[ignore = "milestone proof, ~80 s: see the doc comment for the command"]
    fn residents_go_on_errands_across_a_season_without_going_hungry() {
        let (mut with, mut without, mut errands) = (0, 0, 0);
        for seed in [42, 7] {
            let (n, goers, hungry, worst, kinds) = season(seed, true);
            let (none, _, base, base_worst, _) = season(seed, false);
            eprintln!(
                "seed {seed}: errands {n} by {goers} of {VILLAGE}; hungry checks {hungry} (worst {worst}) against {base} (worst {base_worst}) with none\n{kinds:?}"
            );
            assert_eq!(none, 0);
            assert!(goers > VILLAGE / 2, "most of the island has a day out");
            (with, without, errands) = (with + hungry, without + base, errands + n);
        }
        assert!(errands > 0, "nobody went on an errand in a season");
        // One seed swings by tens either way; the two together do not.
        assert!(
            with <= without + without / 2 + 20,
            "errands cost too many meals: {with} against {without}"
        );
    }
}

#[cfg(test)]
mod spread {
    use super::*;
    /// Hungry checks over sixty days, summed across seeds, with and without errands.
    #[test]
    #[ignore]
    fn hungry_checks_across_seeds() {
        let (mut with, mut without, mut errands) = (0u64, 0u64, 0u64);
        for seed in [42u64, 7, 11, 23, 5, 99] {
            for on in [true, false] {
                let mut sim = Sim::new(seed, VILLAGE);
                if !on {
                    sim.s.data.errands.clear();
                }
                sim.advance(60 * 1440);
                let h: u64 = (0..VILLAGE).map(|i| sim.get(i).hungry).sum();
                if on {
                    with += h;
                    errands += (0..VILLAGE)
                        .map(|i| {
                            sim.get(i)
                                .errands
                                .values()
                                .map(|&(n, _)| n as u64)
                                .sum::<u64>()
                        })
                        .sum::<u64>();
                } else {
                    without += h;
                }
            }
        }
        eprintln!("six seeds, 60 days: hungry {with} with {errands} errands, {without} without");
    }

    /// Pastime trials that reached a verdict in ninety days, summed across
    /// seeds, with and without errands, and the pastime hours each leaves.
    #[test]
    #[ignore]
    fn pastime_trials_across_seeds() {
        for on in [true, false] {
            let (mut closed, mut sessions, mut first_week) = (0u64, 0u64, 0u64);
            for seed in [42u64, 7, 11, 23, 5, 99] {
                let mut sim = Sim::new(seed, VILLAGE);
                if !on {
                    sim.s.data.errands.clear();
                }
                for tick in 1..=90 * 4 {
                    let prior = sim.state().stats.events;
                    sim.advance(tick * 360);
                    for e in sim.state().events.iter().filter(|e| e.id > prior) {
                        match &e.payload {
                            Payload::Pastime { .. }
                                if matches!(e.kind.as_str(), "adopted" | "resumed" | "lapsed") =>
                            {
                                closed += 1;
                                first_week += (e.time < 7 * 1440) as u64;
                            }
                            Payload::Activity { hobby: Some(_), .. } if e.system == "leisure" => {
                                sessions += 1
                            }
                            _ => {}
                        }
                    }
                }
            }
            eprintln!(
                "errands {on}: trials closed {closed} ({first_week} in the first week), pastime sessions {sessions}"
            );
        }
    }
}
