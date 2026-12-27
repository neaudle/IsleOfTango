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
            person.name, self.s.data.rooms[destination].spoken(),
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
            self.s.data.rooms[room].spoken(),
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
        let told = format!("{first} shared a packed {dish} with {second} at {place}");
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
            format!("{second} shared the packed {dish} {first} had carried out, at {place}"),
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
        // What the hour gathered went out with the pail, if the tide had it.
        let good = ((draw(self.s.seed, i, now + k as u64) % 100) as i64) < chance && !self.tide_took(i);
        if good && e.venue == "shore" && !e.storm {
            self.find_washed_up(i, room);
        }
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
                self.edit(i).keepsake_from.remove(&pick);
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
            let how = if self.get(teller).keepsake_from.contains_key(&item) {
                "was given"
            } else {
                "found"
            };
            self.remember(
                hearer,
                tale,
                format!("#{teller} {how} {}", with_article(&name)),
            );
        }
    }

    /// `giver` hands `receiver` a keepsake the receiver lacks, if they hold
    /// one: the gift names the exchange or occasion it came out of and the
    /// walk that first found it. Both bonds warm and both remember it.
    /// The keepsake `giver` would hand `receiver`: one they still hold and
    /// the receiver lacks. `give_keepsake` gives exactly this item, so a
    /// caller can name it in a sentence before the gift is logged. A
    /// keepsake is never handed straight back to the one who gave it.
    pub(super) fn keepsake_to_give(&self, giver: Id, receiver: Id) -> Option<Id> {
        let a = self.get(giver);
        a.keepsakes.keys().copied().find(|&item| {
            a.inventory[item].count > 0
                && self.get(receiver).inventory[item].count == 0
                && a.keepsake_from.get(&item) != Some(&receiver)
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
            self.edit(giver).keepsake_from.remove(&item);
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
        self.edit(receiver).keepsake_from.insert(item, giver);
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
mod keepsake_tests {
    use super::*;

    /// A keepsake goes on to someone new, never straight back to whoever
    /// just gave it.
    #[test]
    fn a_keepsake_is_not_handed_straight_back() {
        let mut sim = Sim::new(42, VILLAGE);
        let item = sim
            .s
            .data
            .errands
            .iter()
            .find_map(|e| e.find_items.first().copied())
            .unwrap();
        let (a, b, c) = (0, 1, 2);
        for i in [a, b, c] {
            sim.edit(i).inventory[item].count = 0;
            sim.edit(i).keepsakes.clear();
        }
        sim.edit(a).inventory[item].count = 1;
        sim.edit(a).keepsakes.insert(item, 0);
        assert_eq!(sim.keepsake_to_give(a, b), Some(item));
        assert!(sim.give_keepsake(a, b, 0));
        assert_eq!(sim.get(b).keepsake_from.get(&item), Some(&a));
        assert_eq!(sim.keepsake_to_give(b, a), None, "not back to the giver");
        assert_eq!(sim.keepsake_to_give(b, c), Some(item), "on to someone new");
        assert!(sim.give_keepsake(b, c, 0));
        assert!(sim.get(b).keepsake_from.is_empty());
        assert_eq!(sim.keepsake_to_give(c, a), Some(item));
    }
}
