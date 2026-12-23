//! The Chores provider's scoring: which everyday chore is worth doing now.

use super::*;
use crate::chores::*;

/// Extra need for the cook chore when the larder is empty near a mealtime
/// (halved with a single portion left). The shared formula halves it again.
const EMPTY_LARDER_BOOST: i32 = 200;

impl Sim {
    /// Every chore this resident could do now, the most wanted first. Empty
    /// when nothing needs doing or the day gives no room for it.
    pub(crate) fn chore_offers(&self, i: Id) -> Vec<ChoreOffer> {
        self.chore_scores(i).unwrap_or_default()
    }

    fn chore_scores(&self, i: Id) -> Option<Vec<ChoreOffer>> {
        let data = &self.s.data;
        let p = &data.people[i];
        if p.machine.is_some() || data.chores.is_empty() {
            return None;
        }
        let a = self.get(i);
        let now = self.s.clock.now;
        let (day, minute) = (now / 1440, now % 1440);
        if a.fatigue > 850 || a.hunger > CHORE_HUNGER {
            return None;
        }
        let home = p.home;
        let local = data.district(a.room);
        // A broken-off chore is taken up again while it is fresh.
        if let Some(t) = &a.task {
            let chore = &data.chores[t.chore];
            let kind = chore.kind.as_str();
            if (kind != "clear-gutter" || self.can_clear_gutter(i, t.room))
                && (!chore.uses_stove() || self.stove_live(t.room))
                && (kind != "tend" || self.bed_work_at(i, t.room).is_some())
                && (!crate::building_care::is_care(kind) || self.care_wanted(i, kind))
                && now < t.started + STALE
                && minute < CHORE_END
                && data.route_for(i, a.room, t.room).is_some()
            {
                let walk = self.travel_minutes(i, a.room, t.room);
                if a.hunger as u64 + walk + data.chores[t.chore].minutes + 60 < 430 {
                    return Some(vec![ChoreOffer {
                        chore: t.chore,
                        room: t.room,
                        peer: None,
                        score: 140 - walk as i32,
                    }]);
                }
            }
            return None;
        }
        // The day the island leaves to the resident: weekday mornings before
        // the shift, evenings after it, and free days from nine.
        let (open, shift) = self.workday(i);
        let free_day = self.free_day();
        let free = if free_day {
            minute >= 540
        } else {
            (minute >= 390 && minute + 60 < open)
                || self.leisure_hour(i).is_some_and(|h| minute >= h)
        };
        // A short shift can finish hours before the village's leisure time.
        // Use that gap for the market trip while the counter is still open.
        let after_shift = !free_day && minute >= open + shift && !self.on_shift(i);
        let early_salt_trip = !free && after_shift && self.alder_salt_needed(i).is_some();
        // A short purse makes a swap a restocking errand. Use the gap
        // after work while there is someone at the door to trade with.
        let early_swap = if !free && after_shift {
            self.swap_for(i).filter(|swap| {
                swap.cash_tight
                    && self
                        .swap_host(i, data.people[swap.neighbour].home)
                        .is_some()
            })
        } else {
            None
        };
        let carrying_salt_home = (free || after_shift)
            && self.sill_pottage(i).is_some()
            && data
                .item_id("coarse-salt")
                .is_some_and(|salt| self.carried_count(i, salt) > 0);
        if (!free && !early_salt_trip && !carrying_salt_home && early_swap.is_none())
            || minute >= CHORE_END - 30
        {
            return None;
        }
        let up = self.upkeep(home);
        let members = self.household(home).len().max(1);
        let ready = self.meals_ready(home);
        let at_home = a.room == home;
        let favorite = self.favorite_meal(i);
        let mut all: Vec<ChoreOffer> = vec![];
        for (k, c) in data.chores.iter().enumerate() {
            if !(free
                || c.kind == "shop" && early_salt_trip
                || c.kind == "store" && carrying_salt_home
                || c.kind == "swap" && early_swap.is_some())
            {
                continue;
            }
            if c.assigned_only || minute < c.from || minute + c.minutes > c.until {
                continue;
            }
            // A pail just filled is carried home at once.
            let carrying_water = c.kind == crate::house_water::FETCH_KIND && up.pail == Some(i);
            if let Some(&(_, last)) = a.chores.get(&k)
                && now < last + c.minutes.max(30)
                && !carrying_water
            {
                continue;
            }
            if let Some((Lack::Function(f), since)) = &a.lacks
                && now < since + 45
                && c.needs.contains(f)
            {
                continue;
            }
            let has_gear = |sim: &Sim| c.needs.iter().all(|f| sim.find_equipment(i, f).is_some());
            let (room, peer, need): (Id, Option<Id>, i32) = match c.kind.as_str() {
                "tend" => {
                    let Some((bed, act)) = self.bed_work_at(i, home) else {
                        continue;
                    };
                    let bed = &self.s.beds[bed];
                    let interested = p.likes == "gardening";
                    if bed.name == crate::greenhouse::WINDOWSILL_SALAD_BED {
                        if !at_home || !interested {
                            continue;
                        }
                    } else if i != bed.keeper && !interested {
                        continue;
                    }
                    let need = match act {
                        crate::greenhouse::BedAct::Harvest => 280,
                        crate::greenhouse::BedAct::Sow | crate::greenhouse::BedAct::Feed => 230,
                        crate::greenhouse::BedAct::Clear => 120,
                    };
                    (home, None, need)
                }
                "cook" => {
                    let local_recipe = if c.key == crate::plate::BERRY_RYE_RECIPE {
                        let Some(preference) = self.berry_rye_preference(i) else {
                            continue;
                        };
                        preference
                    } else {
                        0
                    };
                    let substitute = c.key == "cook-fish-porridge"
                        && matches!(minute / 60, 13..=19)
                        && self.sill_supper_delay(i).is_some();
                    let wanted = (members * 2).saturating_sub(ready);
                    // Nobody cooks under a dripping roof or on a Reach stove
                    // the feeder cannot supply; the counter feeds them.
                    if wanted == 0
                        || self.stove_dripping(home)
                        || (c.uses_stove() && !self.stove_live(home))
                        || up.dishes >= 12
                        || !self.can_supply(home, c)
                        || (!substitute
                            && (!has_gear(self) || (!at_home && !self.at_hand(i, &c.needs))))
                    {
                        continue;
                    }
                    // Close to a mealtime the kitchen is worth more.
                    let near_meal = matches!(minute / 60, 5..=7 | 16..=19);
                    // EMPTY LARDER BOOST: in the hour before breakfast (05:00-07:59)
                    // or supper (16:00-19:59) a bare or nearly bare larder makes
                    // cooking the thing to do, so a home meal is there to compete
                    // with the cafe. It stays below a due meal and the shift.
                    let boost = match (near_meal, ready) {
                        (true, 0) => EMPTY_LARDER_BOOST,
                        (true, 1) => EMPTY_LARDER_BOOST / 2,
                        _ => 0,
                    };
                    let preferred =
                        self.sill_pottage(i).is_some_and(|pot| pot.key == c.key) || substitute;
                    let preference = if c.key == "toss-a-green-salad" {
                        // Use the fresh cut while it can still make supper.
                        140
                    } else if substitute {
                        140
                    } else if favorite
                        .is_some_and(|dish| c.produces.iter().any(|p| p.item_id == dish))
                    {
                        65
                    } else if preferred {
                        40
                    } else if self.favorite_cooked_for(i, c).is_some() {
                        // A housemate's favourite weighs less than the cook's
                        // own and less than the pot the household keeps to
                        // (Alder Sill's kelp pottage, which sends them to the
                        // Market for salt); the pot records whose it was.
                        35
                    } else {
                        0
                    };
                    (
                        home,
                        None,
                        wanted as i32 * 12
                            + if near_meal { 18 } else { 0 }
                            + a.hunger / 12
                            + boost
                            + preference.max(local_recipe),
                    )
                }
                "clear-gutter" => {
                    if !self.can_clear_gutter(i, home) {
                        continue;
                    }
                    (home, None, if up.gutter.damp_entry() { 310 } else { 210 })
                }
                "ease-door"
                | "tar-roof"
                | "patch-roof"
                | "reroof"
                | "shore-storm-house"
                | "fetch-storm-timber"
                | "reframe-storm-house" => {
                    let Some(site) = self.care_site(&c.kind) else {
                        continue;
                    };
                    // Short of oil or twine, the household's shopping list
                    // already names it; the work waits for the purchase.
                    if !self.care_wanted(i, &c.kind) || !self.can_supply(home, c) {
                        continue;
                    }
                    (site, None, self.care_need(&c.kind))
                }
                "sweep" => {
                    if up.dirt < 40 || !has_gear(self) || !self.can_supply(home, c) {
                        continue;
                    }
                    (home, None, up.dirt)
                }
                "wash" => {
                    // Nobody washes with water the house does not have: a
                    // short butt sends someone to the water point first.
                    if up.dishes < 3
                        || !has_gear(self)
                        || !self.can_supply(home, c)
                        || self.house_water(home) < c.water
                    {
                        continue;
                    }
                    (home, None, up.dishes * 9)
                }
                crate::house_water::FETCH_KIND => {
                    let Some((room, need)) = self.water_offer(i) else {
                        continue;
                    };
                    (room, None, need)
                }
                "discard" => {
                    // Food gone off in the larder is cleared before it is
                    // forgotten; the more of it, the sooner.
                    let spoiled = self.larder_freshness(home).spoiled;
                    if spoiled == 0 {
                        continue;
                    }
                    (home, None, 70 + 15 * spoiled.min(6) as i32)
                }
                "tidy" => {
                    let lying = self.strays(i).iter().filter(|(_, r)| *r == home).count();
                    if lying == 0 || self.cupboard(home).is_none() {
                        continue;
                    }
                    (home, None, 30 + 12 * lying as i32)
                }
                "store" => {
                    if (!at_home && !carrying_salt_home) || self.carried_stores(i).is_empty() {
                        continue;
                    }
                    (home, None, if carrying_salt_home { 280 } else { 120 })
                }
                "mend" => {
                    let garment = self.garment_to_mend(i).is_some();
                    if (!garment && self.worn_things(i, 50).is_empty())
                        || !has_gear(self)
                        || !self.can_supply(home, c)
                    {
                        continue;
                    }
                    (home, None, if garment { 105 } else { 35 })
                }
                "maintain" => {
                    if self.worn_things(i, 70).is_empty()
                        || !has_gear(self)
                        || !self.can_supply(home, c)
                    {
                        continue;
                    }
                    (home, None, 25)
                }
                "retrieve" => {
                    let Some(&(_, room)) = self
                        .strays(i)
                        .iter()
                        .find(|(_, r)| *r != home && data.district(*r) == local)
                    else {
                        continue;
                    };
                    (room, None, 55)
                }
                "shop" => {
                    let Some(&room) = c.venue_room.get(local) else {
                        continue;
                    };
                    if let Some(market) = self.alder_salt_shop(i, room, c.minutes) {
                        let walk = self.travel_minutes(i, a.room, market);
                        let back = self.travel_minutes(i, market, home);
                        if a.hunger as u64 + walk + c.minutes + back + 90 <= 430 {
                            all.push(ChoreOffer {
                                chore: k,
                                room: market,
                                peer: None,
                                score: 120 - walk as i32 / 4,
                            });
                            continue;
                        }
                    }
                    if self.retail_open(room) == Some(false) {
                        continue;
                    }
                    if data.rooms[room].key == "bay-market"
                        && self.sill_pottage(i).is_some()
                        && let Some(salt) = self.alder_salt_needed(i)
                        && self.specialty_shop_open(room) == Some(true)
                        && self.market_can_buy(i, room, &[Wanted::Item(salt)])
                        && self.personal_item_count(i) < self.carried_capacity(i).max(4)
                    {
                        let walk = self.travel_minutes(i, a.room, room);
                        (room, None, 190 - walk as i32 / 2)
                    } else if free {
                        let list = self.shopping_list(i);
                        let Some(first) = list.iter().find(|wanted| {
                            !matches!(wanted, Wanted::Garment(_))
                                || self.market_can_buy(i, room, std::slice::from_ref(*wanted))
                        }) else {
                            continue;
                        };
                        if matches!(
                            data.rooms[room].key.as_str(),
                            "bay-market"
                                | "alder-pantry"
                                | "reach-co-op-shop"
                                | supply::ISLAND_STORE
                        ) && !self.market_has_wanted(room, &list)
                        {
                            continue;
                        }
                        let affordable = if data.rooms[room].key == "bay-market" {
                            self.market_can_buy(i, room, &list)
                        } else {
                            a.money >= self.price_of(first)
                        };
                        // Parts for a repair the household or crew is wanted
                        // for are worth a trip on their own.
                        let replacement = list.iter().any(|wanted| {
                            matches!(wanted, Wanted::Garment(_))
                                && self.market_can_buy(i, room, std::slice::from_ref(wanted))
                        });
                        let repair_parts = !self.care_shortfall(i).is_empty();
                        // A kitchen with nothing it can cook (staples used up
                        // or gone off) is worth a trip for one good.
                        let restock = self.kitchen_short(home)
                            && list.iter().any(|w| {
                                matches!(w, Wanted::Item(k) if data.items[*k].category == "grocery")
                            });
                        if !affordable
                            || (list.len() < 2
                                && a.lacks.is_none()
                                && !repair_parts
                                && !restock
                                && !replacement)
                        {
                            continue;
                        }
                        // A resident with a neighbour who has it to lend would
                        // rather ask than pay, some of the time.
                        if matches!(first, Wanted::Function(_))
                            && self.lender_for(i, first).is_some()
                            && draw(self.s.seed, i, day * 5 + 1) % 100 < 50 + p.community as u64 / 2
                        {
                            continue;
                        }
                        (
                            room,
                            None,
                            25 + 10 * list.len().min(5) as i32
                                + if repair_parts { 150 } else { 0 }
                                + if replacement { 70 } else { 0 }
                                + if restock { 90 } else { 0 },
                        )
                    } else {
                        continue;
                    }
                }
                "borrow" => {
                    let Some((Lack::Function(f), _)) = &a.lacks else {
                        continue;
                    };
                    if !self.loans_held(i).is_empty() {
                        continue;
                    }
                    let Some((j, doorstep)) = self.lender_for(i, &Wanted::Function(f.clone()))
                    else {
                        continue;
                    };
                    (doorstep, Some(j), 62)
                }
                "swap" => {
                    // Short of cash, a swap is the only way the kitchen gets
                    // what it lacks, so it weighs like a restocking trip the
                    // purse can't make (at 90 it never beat the evening's
                    // other plans in a seed-42 run). With cash in hand it
                    // only clears a surplus, worth less than a shop trip.
                    let Some(swap) = early_swap.or_else(|| self.swap_for(i)) else {
                        continue;
                    };
                    (
                        swap.doorstep,
                        Some(swap.neighbour),
                        if swap.cash_tight { 150 } else { 30 },
                    )
                }
                "return" => {
                    let Some((t, j, doorstep, overdue)) = self.loan_to_return(i) else {
                        continue;
                    };
                    let _ = t;
                    // A forgetful neighbour takes longer to bring it back.
                    let forgetful = (100 - p.duty).max(0) / 3;
                    (doorstep, Some(j), if overdue { 80 } else { 40 } - forgetful)
                }
                _ => continue,
            };
            // Nothing gets done in a front room with the sky for a roof.
            if need <= 0
                || data.route_for(i, a.room, room).is_none()
                || (room == home && self.front_room_lost(home))
            {
                continue;
            }
            let walk = if a.room == room {
                0
            } else {
                self.travel_minutes(i, a.room, room)
            };
            let back = self.travel_minutes(i, room, home);
            if a.hunger as u64 + walk + c.minutes + back + 90 > 430
                || minute + walk + c.minutes > CHORE_END
                || (data.district(room) != local && matches!(c.kind.as_str(), "shop"))
            {
                continue;
            }
            let noise = (draw(self.s.seed, i, day * 31 + k as u64) % 9) as i32;
            let score = 30 + need / 2 + p.duty / 6 - walk as i32 / 4 + noise;
            all.push(ChoreOffer {
                chore: k,
                room,
                peer,
                score,
            });
        }
        // Stable: the earlier chore wins a tie, as it always has.
        all.sort_by_key(|o| std::cmp::Reverse(o.score));
        Some(all)
    }
}

/// An everyday chore: the floor, the dishes, the larder, a pot to borrow.
pub(super) struct Chores;
impl Provider for Chores {
    fn name(&self) -> &'static str {
        "chores"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        for o in sim.chore_offers(cx.i).into_iter().take(OFFERS) {
            out.add(Need::Order, Personal, o.room, o.score, o.peer)
                .chore = Some(o.chore);
        }
    }
}

/// A resident uses the wash house during the time left by their shift.
pub(super) struct Laundry(pub(super) &'static str);

impl Provider for Laundry {
    fn name(&self) -> &'static str {
        self.0
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if !cx.bedtime
            && cx.p.machine.is_none()
            && let Some((room, score)) = sim.laundry_offer(cx.i, self.0)
        {
            out.add(Need::Order, Personal, room, score, None);
        }
    }
}
