//! A few Kettle Reach households share their own supper at the Hall yard.
use super::*;

const INVITE: Minute = 16 * 60 + 30;
const SUPPER: Minute = 18 * 60 + 10;
const LAST_ARRIVAL: Minute = 19 * 60;
const SHARE: usize = 2;
const COHORT: usize = 4;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Potlucks {
    tried_day: Option<Minute>,
    held_season: Option<Minute>,
    pub(super) gathering: Option<Gathering>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Gathering {
    day: Minute,
    venue: Id,
    organizer: Id,
    invitation: u64,
    served: Option<Minute>,
    closed: bool,
    guests: Vec<Guest>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Guest {
    resident: Id,
    offer: Option<Offer>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Offer {
    item: Id,
    portions: usize,
    arrival: Option<u64>,
}

impl Potlucks {
    pub(super) fn is_empty(&self) -> bool {
        self.tried_day.is_none() && self.gathering.is_none()
    }

    pub(super) fn validate(&self, data: &Content, now: Minute) -> Result<(), String> {
        if let Some(g) = &self.gathering
            && (g.day > now / 1440
                || !data
                    .rooms
                    .get(g.venue)
                    .is_some_and(|r| r.key == "reach-hall-yard")
                || g.guests.len() < 2
                || g.guests.len() > COHORT
                || g.guests.first().map(|x| x.resident) != Some(g.organizer)
                || g.guests.iter().enumerate().any(|(n, guest)| {
                    !data
                        .people
                        .get(guest.resident)
                        .is_some_and(|p| p.machine.is_none())
                        || g.guests[..n]
                            .iter()
                            .any(|other| other.resident == guest.resident)
                        || guest.offer.is_some_and(|o| {
                            o.portions > SHARE
                                || !data.items.get(o.item).is_some_and(|i| i.category == "meal")
                        })
                }))
        {
            return Err("invalid Hall yard potluck".into());
        }
        Ok(())
    }
}

impl Sim {
    /// Portions in the resident's potluck basket, outside their everyday stock.
    pub fn potluck_portions(&self, i: Id) -> usize {
        self.s
            .potluck
            .gathering
            .as_ref()
            .and_then(|g| g.guests.iter().find(|x| x.resident == i)?.offer)
            .map_or(0, |o| o.portions)
    }

    /// Places around the shared supper spot, in invitation order.
    pub fn potluck_place(&self, i: Id) -> Option<usize> {
        let g = self.s.potluck.gathering.as_ref()?;
        let a = self.get(i);
        if g.closed || a.room != g.venue || !matches!(a.act, Wait | Eat) {
            return None;
        }
        g.guests
            .iter()
            .position(|x| x.resident == i && x.offer.is_some_and(|o| o.arrival.is_some()))
    }

    pub(super) fn update_potluck(&mut self) {
        let now = self.s.clock.now;
        let day = now / 1440;
        let time = now % 1440;
        if let Some(g) = &self.s.potluck.gathering {
            if g.closed {
                if g.guests
                    .iter()
                    .all(|x| x.offer.is_none_or(|o| o.portions == 0))
                {
                    self.s.potluck.gathering = None;
                }
                return;
            }
            let (venue, organizer, invite, served) = (g.venue, g.organizer, g.invitation, g.served);
            if day != g.day || self.weather().precip || self.weather().wind_kmh >= 40 {
                self.close_potluck(if served.is_some() {
                    "ended supper early when the weather turned"
                } else {
                    "postponed supper at the Hall yard when the weather turned"
                });
            } else if served.is_some_and(|start| now >= start + 25) {
                self.close_potluck("cleared up after supper at the Hall yard");
            } else if served.is_none() && time >= LAST_ARRIVAL {
                self.close_potluck("called off supper when too few neighbors made it");
            } else if served.is_none() && time >= SUPPER {
                let at: Vec<_> = g
                    .guests
                    .iter()
                    .enumerate()
                    .filter_map(|(index, guest)| {
                        let resident = guest.resident;
                        let a = self.get(resident);
                        let arrival = guest.offer?.arrival?;
                        (a.room == venue && !(a.act == Travel && a.end > now))
                            .then_some((index, resident, arrival))
                    })
                    .collect();
                if at.len() >= 2 && at[0].1 == organizer {
                    self.share_potluck(&at, venue, organizer, invite);
                }
            }
            return;
        }

        // Try the first fortnight of the spring, summer and autumn seasons.
        // A postponement leaves the next evening available.
        let season = match day % 365 {
            90..=103 => 90,
            151..=164 => 151,
            243..=256 => 243,
            _ => return,
        } + day / 365 * 365;
        if !(INVITE..INVITE + 30).contains(&time)
            || self.s.potluck.tried_day == Some(day)
            || self.s.potluck.held_season == Some(season)
        {
            return;
        }
        self.s.potluck.tried_day = Some(day);

        let Some(venue) = self
            .s
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-hall-yard")
        else {
            return;
        };
        let counter = self.s.data.index.towns[self.s.data.district(venue)].backup;
        let shop = self.s.data.objects[counter].room;
        let mut neighbors: Vec<_> = (0..self.agents.len())
            .filter(|&i| {
                let p = &self.s.data.people[i];
                let a = self.get(i);
                p.machine.is_none()
                    && self.s.data.district(p.home) == self.s.data.district(venue)
                    && self.s.data.district(a.room) == self.s.data.district(venue)
                    && a.ill_until <= now
                    && a.hunger < 320
                    && a.fatigue < 850
                    && self
                        .walk_estimate(i, p.home, venue)
                        .is_some_and(|d| d <= 25)
                    && (self.meals_ready(p.home) > 1 || self.potluck_counter_stock(counter) > 0)
                    && self
                        .walk_estimate(
                            i,
                            a.room,
                            if self.meals_ready(p.home) > 1 {
                                p.home
                            } else {
                                shop
                            },
                        )
                        .is_some_and(|d| d <= 35)
            })
            .collect();
        let Some(&organizer) = neighbors
            .iter()
            .max_by_key(|&&i| self.s.data.people[i].social)
        else {
            return;
        };
        let home = self.s.data.people[organizer].home;
        neighbors.retain(|&i| self.s.data.people[i].home != home);
        neighbors.sort_by_key(|&i| {
            let bond = self.get(organizer).bonds.get(&i);
            std::cmp::Reverse(bond.map_or(0, |b| b.trust))
        });
        if neighbors.is_empty() {
            return;
        }
        let name = &self.s.data.people[organizer].name;
        let forecast = self.forecast(180);
        if forecast.precip_chance_pct >= 30
            || forecast.wind_peak_kmh >= 40
            || forecast.celsius_low < 8
        {
            let reason = if forecast.precip_chance_pct >= 30 {
                "rain was likely"
            } else if forecast.wind_peak_kmh >= 40 {
                "strong winds were expected"
            } else {
                "the evening looked too cold"
            };
            self.potluck_event(
                organizer,
                "postponed",
                None,
                venue,
                None,
                vec![],
                format!("{name} put off supper at the Hall yard because {reason}."),
            );
            return;
        }

        let mut guests = vec![Guest {
            resident: organizer,
            offer: None,
        }];
        for resident in neighbors {
            let home = self.s.data.people[resident].home;
            if guests
                .iter()
                .any(|guest| self.s.data.people[guest.resident].home == home)
            {
                continue;
            }
            guests.push(Guest {
                resident,
                offer: None,
            });
            if guests.len() == COHORT {
                break;
            }
        }
        let invitation = self.potluck_event(
            organizer,
            "invited",
            None,
            venue,
            None,
            vec![],
            format!(
                "{name} invited {} to bring supper to the Hall yard.",
                guests[1..]
                    .iter()
                    .map(|g| self.s.data.people[g.resident].name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
        self.s.potluck.gathering = Some(Gathering {
            day,
            venue,
            organizer,
            invitation,
            served: None,
            closed: false,
            guests,
        });
    }

    /// Called only when the resident is due for a new decision. The normal
    /// route and room reservations still govern each leg, including the walk home.
    pub(super) fn keep_potluck(&mut self, i: Id) -> bool {
        let g = self.s.potluck.gathering.as_ref().unwrap();
        let Some(index) = g.guests.iter().position(|g| g.resident == i) else {
            return false;
        };
        let (venue, organizer, invite) = (g.venue, g.organizer, g.invitation);
        let home = self.s.data.people[i].home;
        let here = self.get(i).room;
        let now = self.s.clock.now;
        let name = self.s.data.people[i].name.clone();
        let larder = self.larder(home).expect("every household has a larder");
        let offer = g.guests[index].offer;
        let served = g.served.is_some();
        let returning =
            g.closed || (g.served.is_some() && offer.is_none_or(|o| o.arrival.is_none()));
        if returning {
            let Some(o) = offer.filter(|o| o.portions > 0) else {
                return false;
            };
            if here != home {
                return self.potluck_walk(i, home);
            }
            // Return as much as the larder can hold. Keep any overflow in the
            // resident's basket, ready to put away at their next decision at home.
            let quantity = o
                .portions
                .min(self.s.data.containers[larder].capacity - self.container_load(larder));
            if quantity > 0 {
                self.s.container_inventory[larder][o.item].count += quantity;
                self.potluck_guest(index).offer.as_mut().unwrap().portions -= quantity;
                self.potluck_event(
                    i,
                    "leftovers",
                    None,
                    venue,
                    Some((o.item, quantity)),
                    vec![invite],
                    format!(
                        "{name} brought {quantity} leftover {} of {} home.",
                        if quantity == 1 { "portion" } else { "portions" },
                        self.s.data.items[o.item].name
                    ),
                );
            }
            return false;
        }

        if g.served.is_some() && here != venue {
            return false;
        }
        if offer.is_none() {
            let a = self.get(i);
            if a.ill_until > now || a.hunger >= 380 || a.fatigue >= 900 {
                return false;
            }
            let (item, portions, source) = if self.meals_ready(home) > 1 {
                if here != home {
                    return self.potluck_walk(i, home);
                }
                let item = self.larder_meal(home).unwrap();
                let portions = SHARE
                    .min(self.meals_ready(home) - 1)
                    .min(self.s.container_inventory[larder][item].count);
                self.s.container_inventory[larder][item].count -= portions;
                (item, portions, "their larder")
            } else {
                // The co-op's existing takeaway counter supplies prepared
                // portions when a household has no spare home cooking.
                let counter = self.s.data.index.towns[self.s.data.district(venue)].backup;
                let shop = self.s.data.objects[counter].room;
                let portions = SHARE.min(self.potluck_counter_stock(counter));
                if portions == 0 {
                    return false;
                }
                if here != shop {
                    return self.potluck_walk(i, shop);
                }
                let Some(item) = self.counter_dish(i, counter) else {
                    return false;
                };
                for _ in 0..portions {
                    self.take_serving(counter);
                }
                (item, portions, "the co-op counter")
            };
            self.potluck_guest(index).offer = Some(Offer {
                item,
                portions,
                arrival: None,
            });
            self.potluck_event(
                i,
                "volunteered",
                Some(organizer).filter(|&j| j != i),
                venue,
                Some((item, portions)),
                vec![invite],
                format!(
                    "{name} packed {portions} portions of {} from {source} for supper.",
                    self.s.data.items[item].name
                ),
            );
        }
        if here != venue {
            return self.potluck_walk(i, venue);
        }
        let o = self.potluck_guest(index).offer.unwrap();
        if o.arrival.is_none() {
            let event = self.potluck_event(
                i,
                "arrived",
                None,
                venue,
                Some((o.item, o.portions)),
                vec![invite],
                format!(
                    "{name} brought {} to the Hall yard.",
                    self.s.data.items[o.item].name
                ),
            );
            self.potluck_guest(index).offer.as_mut().unwrap().arrival = Some(event);
        }
        self.edit(i).plan = None;
        self.drop_ask(i);
        self.drop_order(i);
        self.start(i, if served { Eat } else { Wait }, here, 5);
        true
    }

    fn potluck_counter_stock(&self, counter: Id) -> usize {
        let room = self.s.data.objects[counter].room;
        let reserve = self.s.data.index.diners[self.s.data.district(room)] / 2;
        self.s.stock[counter].saturating_sub(reserve)
    }

    fn potluck_walk(&mut self, i: Id, to: Id) -> bool {
        let a = self.get(i);
        if self.walk_estimate(i, a.room, to).is_none() {
            return false;
        }
        self.run_plan(
            i,
            Plan {
                act: Wait,
                to,
                packed: None,
                peer: None,
                score: 0,
                errand: None,
                chore: None,
                visit: None,
                why: None,
            },
        );
        self.edit(i).plan = None;
        true
    }

    fn potluck_guest(&mut self, index: usize) -> &mut Guest {
        &mut self.s.potluck.gathering.as_mut().unwrap().guests[index]
    }

    fn close_potluck(&mut self, reason: &str) {
        let g = self.s.potluck.gathering.as_mut().unwrap();
        g.closed = true;
        let (organizer, venue, invite, served) = (g.organizer, g.venue, g.invitation, g.served);
        self.potluck_event(
            organizer,
            if served.is_some() {
                "cleared"
            } else {
                "postponed"
            },
            None,
            venue,
            None,
            vec![invite],
            format!("{} {reason}.", self.s.data.people[organizer].name),
        );
    }

    fn share_potluck(&mut self, at: &[(usize, Id, u64)], venue: Id, organizer: Id, invite: u64) {
        let now = self.s.clock.now;
        self.s.potluck.gathering.as_mut().unwrap().served = Some(now);
        let day = now / 1440;
        let season = [90, 151, 243]
            .into_iter()
            .rev()
            .find(|&start| start <= day % 365)
            .unwrap();
        self.s.potluck.held_season = Some(day / 365 * 365 + season);
        let meal = self.potluck_event(
            organizer,
            "served",
            None,
            venue,
            None,
            std::iter::once(invite)
                .chain(at.iter().map(|x| x.2))
                .collect(),
            format!(
                "{} served supper for {} neighbors at the Hall yard.",
                self.s.data.people[organizer].name,
                at.len()
            ),
        );
        // Pass each dish to the next neighbor. The second portion, when
        // offered, stays with the household that brought it.
        for (n, &(_, diner, _)) in at.iter().enumerate() {
            let (index, cook, _) = at[(n + 1) % at.len()];
            let offer = self.potluck_guest(index).offer.as_mut().unwrap();
            offer.portions -= 1;
            let item = offer.item;
            let food = &self.s.data.items[item];
            let relief = food.hunger;
            let detail = format!(
                "{} shared {} with {} over supper.",
                self.s.data.people[cook].name, food.name, self.s.data.people[diner].name
            );
            self.edit(diner).hunger = (self.get(diner).hunger - relief).max(0);
            self.s.stats.item_used += 1;
            let event = self.potluck_event(
                diner,
                "ate",
                Some(cook),
                venue,
                Some((item, 1)),
                vec![meal],
                detail,
            );
            self.remember(diner, event, "Shared supper at the Hall yard".into());
            self.bond_over(diner, cook, 1);
            self.edit(diner).bonds.get_mut(&cook).unwrap().cause = event;
            self.edit(cook).bonds.get_mut(&diner).unwrap().cause = event;
        }
    }

    fn potluck_event(
        &mut self,
        actor: Id,
        kind: &str,
        peer: Option<Id>,
        venue: Id,
        food: Option<(Id, usize)>,
        parents: Vec<u64>,
        detail: String,
    ) -> u64 {
        self.log(
            actor,
            "potluck",
            kind,
            peer,
            detail,
            Payload::Potluck {
                venue,
                item: food.map(|x| x.0),
                quantity: food.map_or(0, |x| x.1),
            },
            parents,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn potluck_shares_real_dishes_and_wet_forecast_leaves_them_home() {
        let mut probe = Sim::new(42, VILLAGE);
        let day = 90 * 1440;
        probe.s.clock.now = day + INVITE;
        let mut weather_seed = |wet: bool| {
            (0..1000)
                .find(|&seed| {
                    // The two cases are identical apart from their weather seed.
                    probe.s.seed = seed;
                    let forecast = probe.forecast(180);
                    if wet {
                        forecast.precip_chance_pct >= 60
                    } else {
                        forecast.precip_chance_pct < 30
                            && forecast.wind_peak_kmh < 40
                            && forecast.celsius_low >= 8
                            && probe.weather_at(day + SUPPER).wind_kmh < 40
                    }
                })
                .unwrap()
        };
        let clear = weather_seed(false);
        let wet = weather_seed(true);
        let (mut state, mut agents) = probe.snapshot();
        state.clock.now -= 1;
        let start = state.clock.now;
        let venue = crate::tests::room(&state.data, "reach-hall-yard");
        let mut homes = BTreeSet::new();
        let dishes = ["fish-porridge", "kelp-pottage", "berry-flatbread"]
            .map(|key| state.data.item_id(key).unwrap());
        for (i, a) in agents.iter_mut().enumerate() {
            let p = &state.data.people[i];
            a.start = start;
            a.end = day + 23 * 60;
            a.hunger = if p.machine.is_some() { 0 } else { 400 };
            if homes.len() < dishes.len()
                && p.machine.is_none()
                && state.data.district(p.home) == state.data.district(venue)
                && probe
                    .walk_estimate(i, p.home, venue)
                    .is_some_and(|d| d <= 20)
                && homes.insert(p.home)
            {
                a.room = p.home;
                a.target = p.home;
                a.act = Wake;
                a.hunger = 50;
                a.fatigue = 0;
                a.end = start + 1;
                let item = dishes[homes.len() - 1];
                state.container_inventory[probe.larder(p.home).unwrap()][item].count = 3;
            }
        }

        for seed in [clear, wet] {
            state.seed = seed;
            let mut sim = Sim::restore(state.clone(), agents.clone()).unwrap();
            let count = |sim: &Sim, item: Id| {
                sim.s
                    .container_inventory
                    .iter()
                    .map(|c| c[item].count)
                    .sum::<usize>()
                    + sim
                        .agents
                        .iter()
                        .map(|a| a.inventory[item].count)
                        .sum::<usize>()
            };
            assert_eq!(dishes.map(|item| count(&sim, item)), [3; 3]);
            sim.advance(day + 17 * 60 + 30);
            if seed == clear {
                assert_eq!(dishes.map(|item| count(&sim, item)), [1; 3]);
                assert_eq!(
                    (0..agents.len())
                        .map(|i| sim.potluck_portions(i))
                        .sum::<usize>(),
                    6
                );
                let (saved, residents) = sim.snapshot();
                sim = Sim::restore(saved, residents).unwrap();
            }
            sim.advance(day + 19 * 60 + 30);
            let events: Vec<_> = sim
                .s
                .events
                .iter()
                .filter(|e| e.system == "potluck")
                .collect();
            let quantity = |kind: &str, item: Id| {
                events
                    .iter()
                    .filter_map(|e| match e.payload {
                        Payload::Potluck {
                            item: Some(dish),
                            quantity,
                            ..
                        } if e.kind == kind && dish == item => Some(quantity),
                        _ => None,
                    })
                    .sum::<usize>()
            };
            if seed == clear {
                assert!(events.iter().any(|e| e.kind == "served" && e.room == venue));
                assert!(events.iter().any(|e| e.kind == "cleared"));
                for item in dishes {
                    assert_eq!(quantity("volunteered", item), 2);
                    assert_eq!(quantity("arrived", item), 2);
                    assert_eq!(quantity("ate", item), 1);
                    assert_eq!(quantity("leftovers", item), 1);
                    assert_eq!(count(&sim, item) + quantity("ate", item), 3);
                }
            } else {
                assert_eq!(events.len(), 1);
                assert_eq!(events[0].kind, "postponed");
                assert!(events[0].detail.contains("rain was likely"));
                assert_eq!(dishes.map(|item| count(&sim, item)), [3; 3]);
            }
            assert!((0..agents.len()).all(|i| sim.potluck_portions(i) == 0));
        }
    }
}
