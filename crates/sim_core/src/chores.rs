//! Everyday physical activity as one mechanism.
//!
//! The island authors chores (`content/craft/chores/`): cooking, sweeping,
//! washing up, tidying, mending, oiling a tool, buying groceries, putting them
//! away, fetching back what was left lying, borrowing a pot from a neighbour
//! and taking it home, swapping a spare from the stores at a neighbour's door
//! (`chores/barter.rs`), and (only when a scenario assigns it) tending a
//! hydroponic grow bed (`greenhouse.rs`). Every one runs the same way:
//!
//! 1. **Offer.** `chore_offer` weighs what the home, the larder, the
//!    cupboard, the hands and the purse say needs doing, against the hour, the
//!    body and the walk. It only reads; the planner scores the offer beside
//!    everything else.
//! 2. **Begin.** At the place, `begin_chore` checks what the chore needs:
//!    equipment (a function, found in the hands, lying in the room, or in the
//!    cupboard) and stackable goods (taken from the larder and cupboard). A
//!    missing thing is written down in `Agent.lacks`, and the chore fails
//!    with the reason, so the next decision can buy it or borrow it.
//! 3. **Work.** The minutes run as a `Personal` act. A conversation can break
//!    them off; the work done so far is kept in `Agent.task` and the objects
//!    stay in the hands.
//! 4. **Settle.** The finished chore leaves its goods, its dirt and its wear,
//!    and the tools are put away or, by the resident's own tidiness, left
//!    lying. A task not taken up again within hours is given up and what it
//!    used is wasted.

use super::*;
use crate::plate::{BERRY_RYE_RECIPE, BerryRyeRecipe, Cooking};

mod barter;
mod lending;
mod pottering;
mod shopping;


/// Minutes after which an unfinished task is given up.
pub(crate) const STALE: u64 = 480;
/// Latest minute of the day a chore can end.
pub(crate) const CHORE_END: u64 = 1320;
/// Hunger above which nobody starts a chore away from a meal.
pub(crate) const CHORE_HUNGER: i32 = 330;
/// Dirt above which a floor is a nuisance.
pub(crate) const DIRTY: i32 = 60;

/// What the planner is offered.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChoreOffer {
    pub chore: Id,
    pub room: Id,
    pub peer: Option<Id>,
    pub score: i32,
}

impl Sim {
    // ---- finding things -------------------------------------------------

    /// The best object that can do a function, as the resident can reach it
    /// where they are: in their hands, lying in the room, or in their own
    /// cupboard when they are home.
    pub(super) fn find_equipment(&self, i: Id, function: &str) -> Option<u32> {
        let room = self.get(i).room;
        let mut candidates = self.carried_things(i);
        candidates.extend(
            self.things_at(Place::Room(room))
                .into_iter()
                .filter(|&t| self.may_use(i, t)),
        );
        if room == self.s.data.people[i].home
            && let Some(c) = self.cupboard(room)
        {
            candidates.extend(self.things_at(Place::Stored(c)));
        }
        candidates
            .into_iter()
            .filter(|&t| self.can_do(t, function))
            .max_by_key(|&t| (self.thing(t).map_or(0, |r| r.left), std::cmp::Reverse(t)))
    }

    /// Whether a lying object is the resident's to pick up: their own, their
    /// household's, or nobody's.
    fn may_use(&self, i: Id, serial: u32) -> bool {
        let Some(r) = self.thing(serial) else {
            return false;
        };
        match r.owner {
            Owner::Nobody => true,
            Owner::Person(j) => j == i || self.s.data.people[j].home == self.s.data.people[i].home,
            Owner::Household(room) => room == self.s.data.people[i].home,
            Owner::Workplace(_) => false,
        }
    }

    /// Whether the resident's household is the owner of a thing.
    fn is_ours(&self, i: Id, r: &ThingRecord) -> bool {
        let home = self.s.data.people[i].home;
        match r.owner {
            Owner::Person(j) => j == i || self.s.data.people[j].home == home,
            Owner::Household(room) => room == home,
            _ => false,
        }
    }

    /// Whether the household's stores hold what the chore consumes.
    pub(crate) fn can_supply(&self, home: Id, chore: &Chore) -> bool {
        chore
            .consumes
            .iter()
            .all(|c| self.stores_of(home, c.item_id) >= c.count)
    }

    /// Take stackable goods out of a home's larder and cupboard.
    pub(super) fn use_stores(&mut self, home: Id, item: Id, count: usize) -> bool {
        self.draw_stores(home, item, count).is_some()
    }

    pub(crate) fn draw_stores(&mut self, home: Id, item: Id, mut count: usize) -> Option<Vec<causes::Cause>> {
        if self.stores_of(home, item) < count {
            return None;
        }
        let mut sources = Vec::new();
        for c in [self.larder(home), self.cupboard(home)]
            .into_iter()
            .flatten()
        {
            let have = self.fresh_in(c, item).min(count);
            self.sync_lots(c, self.s.clock.now);
            self.s.container_inventory[c][item].count -= have;
            count -= have;
            sources.extend(self.sync_lots(c, self.s.clock.now));
        }
        Some(sources)
    }

    /// Put stackable goods in the larder (food) or the cupboard (stores) of a
    /// home, as far as there is room. Returns the units that did not fit.
    pub(super) fn stow_stores(&mut self, home: Id, item: Id, count: usize) -> usize {
        let (left, placed) = self.place_stores(home, item, count);
        for (container, _) in placed {
            self.sync_lots(container, self.s.clock.now);
        }
        left
    }

    /// Place the goods and let the caller reconcile the new lots with their source.
    pub(super) fn place_stores(
        &mut self,
        home: Id,
        item: Id,
        count: usize,
    ) -> (usize, Vec<(Id, usize)>) {
        let cat = self.s.data.items[item].category.clone();
        let order = if cat == "supply" {
            [self.cupboard(home), self.larder(home)]
        } else {
            [self.larder(home), self.cupboard(home)]
        };
        let mut left = count;
        let mut placed = Vec::new();
        for c in order.into_iter().flatten() {
            self.sync_lots(c, self.s.clock.now);
            let before = left;
            while left > 0 && self.container_has_room(c) {
                self.s.container_inventory[c][item].count += 1;
                left -= 1;
            }
            if left < before {
                placed.push((c, before - left));
            }
        }
        (left, placed)
    }

    /// Household things worn below a share of what they were made with.
    pub(crate) fn worn_things(&self, i: Id, below_pct: i32) -> Vec<u32> {
        let home = self.s.data.people[i].home;
        let mut found = vec![];
        let mut places = vec![Place::Carried(i)];
        if let Some(c) = self.cupboard(home) {
            places.push(Place::Stored(c));
        }
        for place in places {
            for t in self.things_at(place) {
                let Some(r) = self.thing(t) else { continue };
                let Some(item) = self.item_of(t) else {
                    continue;
                };
                // A tool with no uses left is past the kit and the twine: it
                // waits for the workshop.
                if r.loan.is_none()
                    && self.is_ours(i, &r)
                    && r.left > 0
                    && r.left * 100 < item.uses as i32 * below_pct
                {
                    found.push(t);
                }
            }
        }
        found
    }

    /// Things the household owns that are lying about in a room, with the
    /// room: in the home, or where the resident themself last left them.
    pub(crate) fn strays(&self, i: Id) -> Vec<(u32, Id)> {
        let home = self.s.data.people[i].home;
        let mut found = vec![];
        let here = self.things.at(Place::Room(home));
        let elsewhere = self.things.last_handled_by(i).filter(|&t| {
            matches!(self.things.place(t), Some(Place::Room(room)) if room != home)
        });
        for t in here.chain(elsewhere) {
            let Some(r) = self.things.record(t) else { continue };
            let Place::Room(room) = r.place else { continue };
            let Some(item) = r.item.and_then(|id| self.s.data.items.get(id)) else {
                continue;
            };
            // Pieces on the home table are where the carver will look for them
            // at the next session, including the split prototype.
            if !self.is_ours(i, r)
                || item.category == "outerwear"
                || (room == home && crate::carving::PIECES.contains(&item.key.as_str()))
            {
                continue;
            }
            found.push((t, room));
        }
        found.sort_unstable();
        found
    }

    /// Stackable goods the resident is carrying that belong in the stores.
    pub(crate) fn carried_stores(&self, i: Id) -> Vec<(Id, usize)> {
        self.get(i)
            .inventory
            .iter()
            .enumerate()
            .filter(|(k, s)| {
                s.count > 0
                    && matches!(
                        self.s.data.items[*k].category.as_str(),
                        "grocery" | "supply"
                    )
            })
            .map(|(k, s)| (k, s.count))
            .collect()
    }

    pub(crate) fn carried_count(&self, i: Id, item: Id) -> usize {
        self.get(i).inventory[item].count
    }

    // ---- the offer ------------------------------------------------------

    /// Whether the needed functions are already in the hands.
    pub(crate) fn at_hand(&self, i: Id, needs: &[String]) -> bool {
        needs.iter().all(|f| {
            self.carried_things(i)
                .into_iter()
                .any(|t| self.can_do(t, f))
        })
    }

    pub(crate) fn berry_rye_preference(&self, i: Id) -> Option<i32> {
        match self.get(i).berry_rye_recipe {
            Some(BerryRyeRecipe::Known { .. }) => Some(90),
            Some(BerryRyeRecipe::Tried) => None,
            None => self
                .get(i)
                .chores
                .iter()
                .any(|(&k, &(done, _))| done > 0 && self.s.data.chores[k].kind == "cook")
                .then_some(75),
        }
    }

    // ---- beginning ------------------------------------------------------

    /// A plan for a chore has reached its room: check, gather, begin.
    pub(super) fn begin_chore(&mut self, i: Id, plan: Plan) {
        let k = plan.chore.expect("a chore plan");
        let chore = self.s.data.chores[k].clone();
        let here = self.get(i).room;
        let home = self.s.data.people[i].home;
        let now = self.s.clock.now;
        // The supply dropped on the way home: a pot already started stays
        // in the task for when the stove is live again.
        if chore.uses_stove() && !self.stove_live(here) {
            return self.fail_chore(i, k, "the stove has no power", None);
        }
        // Taking up what was broken off.
        if let Some(t) = self.get(i).task.clone()
            && t.chore == k
            && t.room == here
        {
            let left = chore.minutes.saturating_sub(t.done).max(1);
            self.log_chore(
                i,
                k,
                ChoreStage::Resumed,
                left,
                t.with,
                format!(
                    "{} took up {} again, {} minutes left",
                    self.s.data.people[i].name, chore.verb, left
                ),
            );
            return self.run_chore(i, k, here, left);
        }
        if chore.kind == crate::cords::BREAKER_KIND {
            self.set_aside_for_breaker(i, k);
        }
        if self.get(i).task.is_some() {
            return self.fail_chore(i, k, "another chore is unfinished", None);
        }
        let berry_rye = chore.key == BERRY_RYE_RECIPE;
        if berry_rye
            && (here != home || self.berry_rye_preference(i).is_none())
        {
            return self.fail_chore(i, k, "the kitchen or recipe was unavailable", None);
        }
        let trial = berry_rye && self.get(i).berry_rye_recipe.is_none();
        if chore.kind == crate::house_water::FETCH_KIND
            && let Some(why) = self.begin_fetch_water(i, here)
        {
            return self.fail_chore(i, k, &why, None);
        }
        if chore.kind == crate::snow::DIG_KIND
            && let Some(why) = self.begin_dig(here)
        {
            return self.fail_chore(i, k, &why, None);
        }
        if chore.kind == crate::cords::BENCH_KIND
            && let Some(why) = self.begin_bench(i)
        {
            return self.fail_chore(i, k, &why, None);
        }
        if chore.kind == crate::cords::CALL_KIND
            && let Some(why) = self.begin_call(i, plan.peer)
        {
            return self.fail_chore(i, k, &why, None);
        }
        // Wet washing waits for water in the butt; it is drawn below, once
        // the tools are in hand, so a missing basin does not waste it.
        if chore.water > 0 && self.house_water(home) < chore.water {
            return self.fail_chore(i, k, "there was no water in the house", None);
        }
        match chore.kind.as_str() {
            "borrow" => return self.visit_neighbour(i, k, plan.peer, true),
            "return" => return self.visit_neighbour(i, k, plan.peer, false),
            "swap" => return self.swap_at_door(i, k, plan.peer),
            "tend" if !self.tend_possible(i) => {
                return self.fail_chore(i, k, "the bed wanted nothing just now", None);
            }
            _ => {}
        }
        // The goods it uses up come from this household's own stores.
        let supper_delay = (chore.key == "cook-fish-ball-soup"
            && matches!(now % 1440 / 60, 13..=19))
        .then(|| self.sill_supper_delay(i))
        .flatten();
        if chore.kind != "shop" && chore.kind != "retrieve" {
            for c in &chore.consumes {
                if self.stores_of(home, c.item_id) < c.count {
                    let name = self.s.data.items[c.item_id].name.clone();
                    return self.fail_chore(
                        i,
                        k,
                        &format!("the stores are short of {name}"),
                        Some(Lack::Item(c.item_id)),
                    );
                }
            }
        }
        // A keepsake is shown to the housemate the resident came home for.
        let shown_to = if chore.kind == "keepsake" {
            match self.begin_keepsake(i, k, plan.peer) {
                Some(j) => Some(j),
                None => return,
            }
        } else {
            None
        };
        // The equipment it needs, one for each function.
        let mut tools = vec![];
        for f in &chore.needs {
            let Some(t) = self.find_equipment(i, f) else {
                return self.fail_chore(
                    i,
                    k,
                    &format!("nothing to {f} with"),
                    Some(Lack::Function(f.clone())),
                );
            };
            if tools.contains(&t) {
                continue;
            }
            match self.thing(t).unwrap().place {
                Place::Worn(_) => return self.fail_chore(i, k, "tool unavailable", None),
                Place::Carried(_) => {}
                Place::Room(_) => {
                    if !self.pick_up(i, t) {
                        return self.fail_chore(i, k, "hands full", None);
                    }
                }
                Place::Stored(c) => {
                    if !self.take_thing(i, t, c) {
                        return self.fail_chore(i, k, "hands full", None);
                    }
                }
            }
            tools.push(t);
        }
        let mut gifts = Vec::new();
        if !self.draw_house_water(home, chore.water) {
            return self.fail_chore(i, k, "there was no water in the house", None);
        }
        if chore.kind != "shop" && chore.kind != "retrieve" {
            for c in &chore.consumes {
                let sources = self
                    .draw_stores(home, c.item_id, c.count)
                    .expect("checked stock");
                if chore.kind == "cook" {
                    gifts.extend(sources);
                }
            }
        }
        if trial {
            self.edit(i).berry_rye_recipe = Some(BerryRyeRecipe::Tried);
        }
        let used = chore
            .consumes
            .iter()
            .map(|c| {
                format!(
                    "{} {}",
                    c.count,
                    self.s.data.items[c.item_id].name.to_lowercase()
                )
            })
            .collect::<Vec<_>>();
        let with = tools
            .iter()
            .map(|&t| self.things.name(t))
            .collect::<Vec<_>>();
        // Pottering fills the idle hour it was chosen for, as long as the
        // plain hour at home would have run.
        let mut minutes = if self.is_potter(k) {
            self.idle_hour_minutes(i, here).max(chore.minutes)
        } else {
            chore.minutes
        };
        let mut helper = shown_to;
        if chore.crew {
            helper = self.find_helper(i, here);
            if let Some(j) = helper {
                if berry_rye {
                    // Give the cook the full simmer and let them settle the pot
                    // while the helper is still at the stove.
                    self.join_chore(i, j, k, minutes + 1);
                } else {
                    minutes = (minutes * 6).div_ceil(10);
                    self.join_chore(i, j, k, minutes);
                }
            }
        }
        let detail = format!(
            "{} is {}{}{}{}",
            self.s.data.people[i].name,
            if trial {
                "trying berry preserve with the potato flour in place of smoked fish"
            } else {
                &chore.verb
            },
            // Pottering says what moved them to it.
            if self.is_potter(k) {
                self.potter_motive(i, k, shown_to)
            } else {
                String::new()
            },
            if with.is_empty() {
                String::new()
            } else {
                format!(" with {}", with.join(" and "))
            },
            if used.is_empty() {
                String::new()
            } else {
                format!(", using {}", used.join(", "))
            }
        );
        let detail = if chore.kind == crate::house_water::FETCH_KIND && here == home {
            format!(
                "{} is emptying the pail into the water butt",
                self.s.data.people[i].name
            )
        } else if chore.water > 0 {
            format!(
                "{detail}, with {} units from the water butt ({} left)",
                chore.water,
                self.house_water(home)
            )
        } else {
            detail
        };
        let cause = if gifts.is_empty() {
            self.log_chore(i, k, ChoreStage::Begun, minutes, helper, detail)
        } else {
            let mut guests: Vec<_> = gifts.iter().filter_map(|source| source.who).collect();
            guests.sort_unstable();
            guests.dedup();
            let names = guests
                .iter()
                .map(|&guest| self.s.data.people[guest].name.as_str())
                .collect::<Vec<_>>()
                .join(" and ");
            self.log_caused(
                i,
                "chore",
                "begin",
                helper,
                format!("{detail}, including ingredients brought by {names}."),
                Payload::Chore {
                    chore: k,
                    stage: ChoreStage::Begun,
                    minutes,
                    with: helper,
                },
                gifts,
            )
        };
        if let Some(delay) = supper_delay {
            let text = self
                .s
                .events
                .back()
                .expect("cooking just began")
                .detail
                .clone();
            self.log(
                i,
                "freight",
                "supper",
                helper,
                format!("{text}. The Market's salt shelf was empty after the missed load, so fish ball soup is taking the place of seaweed soup."),
                Payload::Chore {
                    chore: k,
                    stage: ChoreStage::Begun,
                    minutes,
                    with: helper,
                },
                vec![delay, cause],
            );
            self.s.missed_freight.as_mut().unwrap().supper = self.s.events.back().cloned();
        }
        self.edit(i).task = Some(Task {
            chore: k,
            room: here,
            done: 0,
            started: now,
            tools,
            with: helper,
            broken: 0,
            cause,
            for_whom: (chore.kind == "cook")
                .then(|| self.favorite_cooked_for(i, &chore))
                .flatten(),
        });
        self.run_chore(i, k, here, minutes.max(1));
    }

    /// The chore's minutes begin now, in place of whatever was running: a
    /// chore already under way is broken off first, never the new one.
    fn run_chore(&mut self, i: Id, k: Id, here: Id, minutes: u64) {
        let now = self.s.clock.now;
        if self.get(i).chore_run.is_some() && self.get(i).end > now {
            self.break_off(i);
        }
        let old_end = self.get(i).end;
        self.s.clock.queue.remove(&(old_end, i));
        let a = self.edit(i);
        a.end = a.end.min(now);
        a.chore_run = Some(k);
        self.start(i, Personal, here, minutes);
    }

    fn log_chore(
        &mut self,
        i: Id,
        k: Id,
        stage: ChoreStage,
        minutes: u64,
        with: Option<Id>,
        detail: String,
    ) -> u64 {
        let kind = match stage {
            ChoreStage::Begun => "begin",
            ChoreStage::Resumed => "resume",
            ChoreStage::Broken => "broken",
            ChoreStage::Done => "done",
            ChoreStage::Abandoned => "abandoned",
            ChoreStage::Failed => "failed",
        };
        let parents = vec![];
        self.log(
            i,
            "chore",
            kind,
            with,
            detail,
            Payload::Chore {
                chore: k,
                stage,
                minutes,
                with,
            },
            parents,
        )
    }

    /// A chore could not be done: say why, remember what was missing, wait.
    fn fail_chore(&mut self, i: Id, k: Id, why: &str, lack: Option<Lack>) {
        let now = self.s.clock.now;
        if let Some(lack) = lack {
            self.edit(i).lacks = Some((lack, now));
        }
        let note = format!(
            "{} could not {}: {why}",
            self.s.data.people[i].name,
            self.s.data.chores[k].name.to_lowercase()
        );
        self.log_chore(i, k, ChoreStage::Failed, 0, None, note);
        self.s.stats.failed += 1;
        let entry = self.edit(i).chores.entry(k).or_insert((0, 0));
        entry.1 = now;
        self.start(i, Wait, self.get(i).room, 10);
    }

    /// A household member in the room who will lend a hand.
    fn find_helper(&self, i: Id, room: Id) -> Option<Id> {
        let now = self.s.clock.now;
        self.household(self.s.data.people[i].home)
            .into_iter()
            .filter(|&j| j != i && self.get(j).room == room)
            .find(|&j| {
                let b = self.get(i).bonds.get(&j).map_or(0, |b| b.trust);
                self.available(j)
                    && self.get(j).task.is_none()
                    && self.get(j).hunger < 300
                    && b >= 0
                    && draw(self.s.seed, j, now) % 100
                        < 45 + self.s.data.people[j].community as u64 / 2
            })
    }

    /// A household member breaks off what they were doing to help.
    fn join_chore(&mut self, i: Id, j: Id, k: Id, minutes: u64) {
        let until = self.get(j).end;
        self.s.clock.queue.remove(&(until, j));
        self.s.stats.interrupted += 1;
        self.edit(j).partner = None;
        let room = self.get(i).room;
        self.start(j, Assist, room, minutes.max(1));
        self.edit(j).partner = Some(i);
        self.practise(j, self.s.data.chores[k].domain_index, minutes / 2);
        for (x, y) in [(i, j), (j, i)] {
            if let Some(b) = self.edit(x).bonds.get_mut(&y) {
                b.trust = (b.trust + 1).min(40);
                b.familiar += 1;
            }
        }
        let note = format!(
            "{} and {} are {} together",
            self.s.data.people[i].name, self.s.data.people[j].name, self.s.data.chores[k].verb
        );
        let id = self.log_chore(j, k, ChoreStage::Begun, minutes, Some(i), note.clone());
        self.remember(j, id, note);
    }

    // ---- breaking off, finishing, giving up ------------------------------

    /// The minutes running for a chore are cut short (a conversation takes
    /// the resident): what was done is kept, the objects stay in the hands.
    pub(super) fn break_off(&mut self, i: Id) {
        self.break_off_because(i, None);
    }

    /// As `break_off`, naming what cut the chore short in its record.
    pub(super) fn break_off_because(&mut self, i: Id, reason: Option<&str>) {
        let now = self.s.clock.now;
        let a = self.edit(i);
        let Some(k) = a.chore_run.take() else {
            return;
        };
        let elapsed = now.saturating_sub(a.start);
        let mut with = None;
        let mut done = 0;
        if let Some(t) = a.task.as_mut() {
            t.done += elapsed;
            t.broken += 1;
            done = t.done;
            with = t.with;
        }
        self.s.stats.chores_broken += 1;
        // Pottering is a pastime: broken off, it is simply let go. Nothing
        // was moved yet, and there is nothing left to take up.
        let potter = self.is_potter(k);
        if potter {
            self.edit(i).task = None;
        }
        let c = &self.s.data.chores[k];
        let note = if potter {
            format!(
                "{} broke off {} after {done} minutes and let it go",
                self.s.data.people[i].name, c.verb
            )
        } else {
            format!(
                "{} broke off {} after {done} of {} minutes",
                self.s.data.people[i].name, c.verb, c.minutes
            )
        };
        let note = match reason {
            Some(reason) => format!("{note}: {reason}"),
            None => note,
        };
        self.log_chore(i, k, ChoreStage::Broken, done, with, note);
    }

    /// The minutes of a chore have run to the end.
    pub(super) fn progress_chore(&mut self, i: Id, k: Id, minutes: u64) {
        let Some(t) = self.edit(i).task.as_mut() else {
            return;
        };
        t.done += minutes;
        let (done, broken) = (t.done, t.broken);
        let _ = broken;
        if done
            >= self.s.data.chores[k]
                .minutes
                .saturating_sub(self.s.data.chores[k].minutes / 3)
            || done >= self.s.data.chores[k].minutes
        {
            self.complete_chore(i, k);
        }
    }

    /// Settle a finished chore: goods, dirt, wear, tools, event, memory.
    pub(crate) fn complete_chore(&mut self, i: Id, k: Id) {
        let now = self.s.clock.now;
        let chore = self.s.data.chores[k].clone();
        let task = self.edit(i).task.take().expect("a task to finish");
        let here = self.get(i).room;
        let home = self.s.data.people[i].home;
        let who = self.s.data.people[i].name.clone();
        let mut result = chore.line.clone();
        let mut made_meal = false;
        let (cooking, unattended) = if chore.uses_stove() {
            Self::cooking_result(&task, now)
        } else {
            (Cooking::Even, 0)
        };
        match chore.kind.as_str() {
            "cook" => {
                if chore.key == BERRY_RYE_RECIPE {
                    made_meal = self.settle_berry_rye(i, &task, cooking, &mut result);
                } else {
                    made_meal = true;
                }
                let mut spilled = 0;
                if made_meal {
                    for c in &chore.produces {
                        spilled += self.stow_stores(home, c.item_id, c.count);
                    }
                    self.s.stats.home_meals +=
                        chore.produces.iter().map(|c| c.count as u64).sum::<u64>();
                }
                if spilled > 0 {
                    result = format!(
                        "{result}; the larder was full and {spilled} portions went to the pigs"
                    );
                }
                if made_meal {
                    let made: Vec<(Id, usize)> =
                        chore.produces.iter().map(|c| (c.item_id, c.count)).collect();
                    if let Some(tail) = self.stew_after_outage(i, &made) {
                        result = format!("{result}{tail}");
                    }
                }
                // How it came off the stove and whom it was for go in the
                // pot's own event, so the Log tells it before anyone eats.
                match cooking {
                    crate::plate::Cooking::Even => {}
                    crate::plate::Cooking::Browned => {
                        result = format!(
                            "{result}; it browned while it sat {unattended} minutes on the stove"
                        )
                    }
                    crate::plate::Cooking::Scorched => {
                        result = format!(
                            "{result}; it burnt on while it sat {unattended} minutes on the stove"
                        )
                    }
                }
                if let Some(j) = task.for_whom {
                    result = format!("{result}, {}'s favourite", self.s.data.people[j].name);
                }
            }
            "store" => {
                let mut put = 0;
                for (item, count) in self.carried_stores(i) {
                    self.edit(i).inventory[item].count -= count;
                    let spilled = self.stow_stores(home, item, count);
                    self.edit(i).inventory[item].count += spilled;
                    put += count - spilled;
                    self.s.stats.item_taken += (count - spilled) as u64;
                }
                result = format!("{result}: {put} things away");
            }
            "tidy" => {
                let mut put = 0;
                for (t, room) in self.strays(i) {
                    if room != here || put >= 4 {
                        continue;
                    }
                    if let Some(c) = self.cupboard(home)
                        && self.container_has_room(c)
                        && self.pick_up(i, t)
                        && self.put_thing(i, t, c)
                    {
                        put += 1;
                    }
                }
                result = format!("{result}: {put} things back in the cupboard");
            }
            "shop" => result = self.shop(i, &chore),
            crate::house_water::FETCH_KIND => result = self.settle_fetch_water(i, here),
            crate::snow::DIG_KIND => result = self.settle_dig(i, here),
            crate::snow::FIGURE_KIND => result = self.settle_figure(i),
            crate::ice::SLIDE_KIND => result = self.settle_slide(i, here),
            crate::picnic::KIND => result = self.settle_picnic(i, here),
            crate::cords::BENCH_KIND => result = self.settle_bench(i),
            crate::cords::CALL_KIND => result = self.settle_call(i, task.with),
            crate::cords::BREAKER_KIND => result = self.settle_breaker(i),
            "discard" => result = self.discard_spoiled(i),
            "tend" => result = self.tend_bed(i),
            "mend" => result = self.mend_worn(i),
            "maintain" => result = self.maintain_worn(i, &chore, &task),
            "straighten" => result = self.settle_straighten(i),
            "keepsake" => result = self.settle_keepsake(i, task.with),
            "retrieve" => {
                let mut got = vec![];
                for (t, room) in self.strays(i) {
                    if room == here && self.pick_up(i, t) {
                        got.push(self.things.name(t));
                    }
                }
                result = if got.is_empty() {
                    format!("went back for it and it was gone")
                } else {
                    format!("{}: {}", chore.line, got.join(", "))
                };
            }
            _ => {}
        }
        if chore.key == "wash-linen" {
            self.launder_household(home);
        }
        if chore.dirt != 0 || chore.dishes != 0 {
            let before = self.upkeep(home);
            self.soil(home, chore.dirt, chore.dishes);
            let after = self.upkeep(home);
            if after.dirt < before.dirt || after.dishes < before.dishes {
                self.s.upkeep.entry(home).or_default().cleaned = Some((i, now));
            }
        }
        // Wear on what it used, and where it goes afterwards.
        for &t in &task.tools {
            if self.thing(t).is_none() {
                continue;
            }
            let left = self.wear_tool(i, t, chore.wear);
            // Gone, or broken and kept in the hands to be repaired.
            if self.thing(t).is_none() || left == 0 {
                self.edit(i).lacks = None;
                continue;
            }
            self.put_away(i, t);
        }
        self.practise(i, chore.domain_index, task.done);
        self.edit(i).emotion =
            (self.get(i).emotion + chore.mood * task.done as i32 / 60).clamp(-1000, 1000);
        let entry = self.edit(i).chores.entry(k).or_insert((0, 0));
        *entry = (entry.0 + 1, now);
        self.s.stats.chores_done += 1;
        self.s.stats.completed += 0;
        let with = task.with;
        let told = match with.filter(|_| chore.kind != "keepsake") {
            Some(j) => format!("{who} and {} {result}", self.s.data.people[j].name),
            None => format!("{who} {result}"),
        };
        let supper = self.s.missed_freight.as_ref().and_then(|miss| {
            let begun = miss.supper.as_ref()?;
            begun.parents.contains(&task.cause).then_some(begun.id)
        });
        let done = self.log_chore(i, k, ChoreStage::Done, task.done, with, told.clone());
        if made_meal {
            let items: Vec<Id> = chore.produces.iter().map(|c| c.item_id).collect();
            self.mark_batch(
                home,
                &items,
                crate::plate::Batch {
                    cook: i,
                    helper: with,
                    chore: k,
                    cooked: done,
                    started: task.started,
                    cooking,
                    unattended,
                    favorite_of: task.for_whom,
                },
            );
        }
        if let Some(begun) = supper {
            self.log(
                i,
                "freight",
                "supper cooked",
                with,
                format!(
                    "{told}. Supper changed because the missed load left the Market without salt."
                ),
                Payload::Chore {
                    chore: k,
                    stage: ChoreStage::Done,
                    minutes: task.done,
                    with,
                },
                vec![begun, done],
            );
            self.s.missed_freight.as_mut().unwrap().supper = self.s.events.back().cloned();
        }
    }

    fn settle_berry_rye(
        &mut self,
        i: Id,
        task: &Task,
        cooking: Cooking,
        result: &mut String,
    ) -> bool {
        let now = self.s.clock.now;
        let trial = self.get(i).berry_rye_recipe == Some(BerryRyeRecipe::Tried);
        if trial && (cooking == Cooking::Scorched || draw(self.s.seed, i, task.started) % 5 == 0) {
            *result = if cooking == Cooking::Scorched {
                "lost the trial batch of berry kissel".into()
            } else {
                "discarded the trial batch of berry kissel because it turned out gluey".into()
            };
            return false;
        }
        if trial {
            self.edit(i).berry_rye_recipe = Some(BerryRyeRecipe::Known {
                origin: i,
                teacher: None,
            });
            *result = "made berry kissel by using preserve instead of smoked fish and kept the recipe".into();
        } else if let Some(BerryRyeRecipe::Known { origin, .. }) = self.get(i).berry_rye_recipe
            && cooking == Cooking::Even
            && task.broken == 0
            && let Some(j) = task.with
            && !matches!(
                self.get(j).berry_rye_recipe,
                Some(BerryRyeRecipe::Known { .. })
            )
            && self.get(j).act == Assist
            && self.get(j).partner == Some(i)
            && self.get(j).room == task.room
            && self.get(j).start == task.started
            && self.get(j).end > now
        {
            self.edit(j).berry_rye_recipe = Some(BerryRyeRecipe::Known {
                origin,
                teacher: Some(i),
            });
            result.push_str(&format!(
                ". {} learned the recipe from {}",
                self.name(j),
                self.name(i)
            ));
        }
        true
    }

    /// A tool is put back in the cupboard, by the resident's own tidiness, or
    /// left lying where they were. A borrowed one stays in the hands for the
    /// walk home.
    fn put_away(&mut self, i: Id, t: u32) {
        let Some(r) = self.thing(t) else { return };
        if r.loan.is_some() {
            return;
        }
        let home = self.s.data.people[i].home;
        let here = self.get(i).room;
        let tidy = draw(self.s.seed, i, self.s.clock.now + t as u64) % 100
            < 40 + self.s.data.people[i].duty as u64;
        if tidy
            && here == home
            && let Some(c) = self.cupboard(home)
            && self.put_thing(i, t, c)
        {
            return;
        }
        if here == home || !tidy {
            self.set_down(i, t);
        }
    }

    /// Give up an unfinished chore: its goods are wasted and its tools put
    /// down where the resident is.
    pub(super) fn abandon_stale_task(&mut self, i: Id) {
        let now = self.s.clock.now;
        let Some(t) = self.get(i).task.clone() else {
            return;
        };
        if now < t.started + STALE {
            return;
        }
        self.edit(i).task = None;
        self.edit(i).chore_run = None;
        self.s.stats.chores_abandoned += 1;
        for &tool in &t.tools {
            if self.thing(tool).is_some() && self.thing(tool).unwrap().place == Place::Carried(i) {
                self.put_away(i, tool);
                if self.thing(tool).unwrap().place == Place::Carried(i) {
                    self.set_down(i, tool);
                }
            }
        }
        let c = &self.s.data.chores[t.chore];
        let home = self.s.data.people[i].home;
        let note = format!(
            "{} gave up on {} after {} of {} minutes and left it half done",
            self.s.data.people[i].name, c.verb, t.done, c.minutes
        );
        let dirt = c.dirt.max(0) + 4;
        self.soil(home, dirt, c.dishes.max(0));
        let id = self.log_chore(
            i,
            t.chore,
            ChoreStage::Abandoned,
            t.done,
            t.with,
            note.clone(),
        );
        self.remember(i, id, note);
    }

    // ---- the settling of particular kinds -------------------------------

    /// A minor repair: the most worn household object is put right with the
    /// kit and the twine.
    fn mend_worn(&mut self, i: Id) -> String {
        let mut worn = self.worn_things(i, 50);
        worn.sort_by_key(|&t| (self.thing(t).map_or(0, |r| r.left), t));
        // The mending kit is not mended with itself.
        let garment = self.garment_to_mend(i);
        let Some(t) = garment.or_else(|| {
            worn.iter()
                .copied()
                .find(|&t| !self.can_do(t, "mend") || worn.len() == 1)
        }) else {
            return "found nothing worth mending".into();
        };
        let item = self.thing_item(t).unwrap();
        let uses = self.s.data.items[item].uses as i32;
        let gain = if garment.is_some() {
            self.things.mark_garment_mended(t);
            (uses * 2 / 3).max(1)
        } else {
            (uses * 4 / 10).max(1)
        };
        let name = self.things.name(t);
        let left = self.mend_thing(t, gain);
        self.s.stats.mended += 1;
        let note = format!(
            "{} mended {name}: {left} uses left",
            self.s.data.people[i].name
        );
        let place = self.thing(t).unwrap().place;
        self.log(
            i,
            "objects",
            "mend",
            None,
            note,
            Payload::Object {
                thing: t,
                item: Some(item),
                from: place,
                to: place,
                owner: self.thing(t).unwrap().owner,
                act: ObjectAct::Mended,
            },
            vec![],
        );
        format!("mended {name}")
    }

    /// Oil and whet the most worn tool of the household.
    fn maintain_worn(&mut self, i: Id, chore: &Chore, task: &Task) -> String {
        let mut worn: Vec<u32> = self
            .worn_things(i, 70)
            .into_iter()
            .filter(|t| !task.tools.contains(t))
            .collect();
        worn.sort_by_key(|&t| (self.thing(t).map_or(0, |r| r.left), t));
        let Some(&t) = worn.first() else {
            return "found nothing needing care".into();
        };
        let item = self.thing_item(t).unwrap();
        let gain = (self.s.data.items[item].uses as i32 / 5).max(1);
        let name = self.things.name(t);
        let left = self.mend_thing(t, gain);
        let place = self.thing(t).unwrap().place;
        let note = format!(
            "{} oiled and whetted {name}: {left} uses left",
            self.s.data.people[i].name
        );
        self.log(
            i,
            "objects",
            "mend",
            None,
            note,
            Payload::Object {
                thing: t,
                item: Some(item),
                from: place,
                to: place,
                owner: self.thing(t).unwrap().owner,
                act: ObjectAct::Mended,
            },
            vec![],
        );
        let _ = chore;
        format!("looked after {name}")
    }

    /// What a stay at home does to the home and to the household: a shared
    /// meal bonds, a dirty floor grates on the sleeper.
    pub(super) fn settle_home(&mut self, i: Id, act: Act, to: Id, _from: Id) {
        let home = self.s.data.people[i].home;
        // A rest in a bedroom or bathroom is still a stay at home.
        if matches!(act, Sleep | Rest)
            && self.s.data.household_room(to) == home
            && self.upkeep(home).dirt >= DIRTY
        {
            let a = self.edit(i);
            a.emotion = (a.emotion - 12).max(-1000);
        }
        if to != home {
            return;
        }
        if act == Eat {
            let now = self.s.clock.now;
            for j in self.household(home) {
                if j != i
                    && self.get(j).act == Eat
                    && self.get(j).room == home
                    && self.get(j).seat.is_none()
                    && self.get(j).end.abs_diff(now) <= 25
                {
                    self.bond_over(i, j, 1);
                    let note = format!(
                        "{} and {} ate together at home",
                        self.s.data.people[i].name, self.s.data.people[j].name
                    );
                    self.log(
                        i,
                        "household",
                        "shared-meal",
                        Some(j),
                        note,
                        Payload::Failure,
                        vec![],
                    );
                    break;
                }
            }
        }
    }

    /// Dirt and dishes from a body at home for some minutes.
    pub(super) fn track_in(&mut self, i: Id, act: Act, minutes: i32, arrived: bool) {
        let home = self.s.data.people[i].home;
        if self.get(i).room != home {
            return;
        }
        let wet = self.weather().precip;
        // Time on the road is not occupancy. Sleeping leaves the floor alone.
        let mut dirt = if matches!(act, Travel | Sleep) {
            0
        } else {
            minutes / 60
        };
        if arrived {
            dirt += if wet { 3 } else { 1 };
        }
        let dishes = i32::from(act == Eat);
        self.soil(home, dirt, dishes);
        self.pour_pail_on_the_way_in(i, act);
    }
}

/// What a household would buy: a stackable good, or whatever can do a job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Wanted {
    Item(Id),
    Function(String),
    Garment(Id),
}

#[test]
fn strays_follow_the_last_handler_away_from_home() {
    let mut sim = Sim::new(42, VILLAGE);
    let home = sim.s.data.people[0].home;
    let away = sim.s.data.people.iter().find(|p| p.home != home).unwrap().home;
    let mut tool = sim.things.records().into_iter().find(|r| {
        r.item.is_some_and(|id| {
            let item = &sim.s.data.items[id];
            item.category != "outerwear" && !crate::carving::PIECES.contains(&item.key.as_str())
        })
    }).unwrap();
    tool.owner = Owner::Household(home);
    tool.place = Place::Room(away);
    tool.handler = Some(0);
    let t = sim.things.add(tool);
    let locations = |s: &Sim| s.strays(0).into_iter()
        .filter_map(|(serial, room)| (serial == t).then_some(room)).collect::<Vec<_>>();
    assert_eq!(locations(&sim), [away]);
    sim.things.move_to(t, Place::Room(home));
    assert_eq!(locations(&sim), [home]);
    sim.things.set_handler(t, Some(1));
    assert_eq!(locations(&sim), [home]);
    sim.things.move_to(t, Place::Room(away));
    assert!(locations(&sim).is_empty());
    sim.things.set_handler(t, Some(0));
    sim.sync_things();
    sim.things = Sim::things_from(&sim.s);
    assert_eq!(locations(&sim), [away]);
    sim.things.move_to(t, Place::Carried(0));
    assert!(locations(&sim).is_empty());
    sim.things.remove(t);
    assert!(!sim.things.last_handled_by(0).any(|id| id == t));
}
