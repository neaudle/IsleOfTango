//! Everyday physical activity as one mechanism.
//!
//! The island authors chores (`content/craft/chores/`): cooking, sweeping,
//! washing up, tidying, mending, oiling a tool, buying groceries, putting them
//! away, fetching back what was left lying, borrowing a pot from a neighbour
//! and taking it home. Every one runs the same way:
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

mod lending;
mod shopping;

/// Minutes after which an unfinished task is given up.
const STALE: u64 = 480;
/// Latest minute of the day a chore can end.
const CHORE_END: u64 = 1320;
/// Hunger above which nobody starts a chore away from a meal.
const CHORE_HUNGER: i32 = 330;
/// Dirt above which a floor is a nuisance.
const DIRTY: i32 = 60;

/// What the planner is offered.
#[derive(Clone, Copy, Debug)]
pub(super) struct ChoreOffer {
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
    fn can_supply(&self, home: Id, chore: &Chore) -> bool {
        chore
            .consumes
            .iter()
            .all(|c| self.stores_of(home, c.item_id) >= c.count)
    }

    /// Take stackable goods out of a home's larder and cupboard.
    fn use_stores(&mut self, home: Id, item: Id, mut count: usize) -> bool {
        if self.stores_of(home, item) < count {
            return false;
        }
        for c in [self.larder(home), self.cupboard(home)]
            .into_iter()
            .flatten()
        {
            let have = self.s.container_inventory[c][item].count.min(count);
            self.s.container_inventory[c][item].count -= have;
            count -= have;
        }
        true
    }

    /// Put stackable goods in the larder (food) or the cupboard (stores) of a
    /// home, as far as there is room. Returns the units that did not fit.
    fn stow_stores(&mut self, home: Id, item: Id, count: usize) -> usize {
        let cat = self.s.data.items[item].category.clone();
        let order = if cat == "supply" {
            [self.cupboard(home), self.larder(home)]
        } else {
            [self.larder(home), self.cupboard(home)]
        };
        let mut left = count;
        for c in order.into_iter().flatten() {
            while left > 0 && self.container_has_room(c) {
                self.s.container_inventory[c][item].count += 1;
                left -= 1;
            }
        }
        left
    }

    /// Household things worn below a share of what they were made with.
    fn worn_things(&self, i: Id, below_pct: i32) -> Vec<u32> {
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
                if r.loan.is_none()
                    && self.is_ours(i, &r)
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
    fn strays(&self, i: Id) -> Vec<(u32, Id)> {
        let home = self.s.data.people[i].home;
        let mut found = vec![];
        for t in self.things.serials() {
            let Some(r) = self.thing(t) else { continue };
            let Place::Room(room) = r.place else { continue };
            if r.item.is_none() || !self.is_ours(i, &r) {
                continue;
            }
            if room == home || r.handler == Some(i) {
                found.push((t, room));
            }
        }
        found
    }

    /// Stackable goods the resident is carrying that belong in the stores.
    fn carried_stores(&self, i: Id) -> Vec<(Id, usize)> {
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

    fn carried_count(&self, i: Id, item: Id) -> usize {
        self.get(i).inventory[item].count
    }

    // ---- the offer ------------------------------------------------------

    /// The chore this resident would most like to do now.
    #[cfg(test)]
    #[allow(dead_code)]
    pub(super) fn chore_offer(&self, i: Id) -> Option<ChoreOffer> {
        self.chore_offers(i).into_iter().next()
    }

    /// Every chore this resident could do now, the most wanted first. Empty
    /// when nothing needs doing or the day gives no room for it.
    pub(super) fn chore_offers(&self, i: Id) -> Vec<ChoreOffer> {
        self.chore_candidates(i).unwrap_or_default()
    }

    fn chore_candidates(&self, i: Id) -> Option<Vec<ChoreOffer>> {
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
            if now < t.started + STALE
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
        let (open, _) = self.workday(i);
        let free = if day % 7 >= 5 {
            minute >= 540
        } else {
            (minute >= 390 && minute + 60 < open)
                || self.leisure_hour(i).is_some_and(|h| minute >= h)
        };
        if !free || minute >= CHORE_END - 30 {
            return None;
        }
        let up = self.upkeep(home);
        let members = self.household(home).len().max(1);
        let ready = self.meals_ready(home);
        let at_home = a.room == home;
        let mut all: Vec<ChoreOffer> = vec![];
        for (k, c) in data.chores.iter().enumerate() {
            if minute < c.from || minute + c.minutes > c.until {
                continue;
            }
            if let Some(&(_, last)) = a.chores.get(&k)
                && now < last + c.minutes.max(30)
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
                "cook" => {
                    let wanted = (members * 2).saturating_sub(ready);
                    if wanted == 0
                        || up.dishes >= 12
                        || !self.can_supply(home, c)
                        || !has_gear(self)
                        || (!at_home && !self.at_hand(i, &c.needs))
                    {
                        continue;
                    }
                    // Close to a mealtime the kitchen is worth more.
                    let near_meal = matches!(minute / 60, 5..=7 | 16..=19);
                    (
                        home,
                        None,
                        wanted as i32 * 12 + if near_meal { 18 } else { 0 } + a.hunger / 12,
                    )
                }
                "sweep" => {
                    if up.dirt < 40 || !has_gear(self) || !self.can_supply(home, c) {
                        continue;
                    }
                    (home, None, up.dirt)
                }
                "wash" => {
                    if up.dishes < 3 || !has_gear(self) || !self.can_supply(home, c) {
                        continue;
                    }
                    (home, None, up.dishes * 9)
                }
                "tidy" => {
                    let lying = self.strays(i).iter().filter(|(_, r)| *r == home).count();
                    if lying == 0 || self.cupboard(home).is_none() {
                        continue;
                    }
                    (home, None, 30 + 12 * lying as i32)
                }
                "store" => {
                    if !at_home || self.carried_stores(i).is_empty() {
                        continue;
                    }
                    (home, None, 120)
                }
                "mend" => {
                    if self.worn_things(i, 50).is_empty()
                        || !has_gear(self)
                        || !self.can_supply(home, c)
                    {
                        continue;
                    }
                    (home, None, 35)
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
                    let list = self.shopping_list(i);
                    let Some(first) = list.first() else { continue };
                    let price = self.price_of(first);
                    if a.money < price || (list.len() < 2 && a.lacks.is_none()) {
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
                    (room, None, 25 + 10 * list.len().min(5) as i32)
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
            if need <= 0 || data.route_for(i, a.room, room).is_none() {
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

    /// Whether the needed functions are already in the hands.
    fn at_hand(&self, i: Id, needs: &[String]) -> bool {
        needs.iter().all(|f| {
            self.carried_things(i)
                .into_iter()
                .any(|t| self.can_do(t, f))
        })
    }

    // ---- beginning ------------------------------------------------------

    /// A plan for a chore has reached its room: check, gather, begin.
    pub(super) fn begin_chore(&mut self, i: Id, plan: Plan) {
        let k = plan.chore.expect("a chore plan");
        let chore = self.s.data.chores[k].clone();
        let here = self.get(i).room;
        let home = self.s.data.people[i].home;
        let now = self.s.clock.now;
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
            self.edit(i).chore_run = Some(k);
            return self.start(i, Personal, here, left);
        }
        if self.get(i).task.is_some() {
            return self.fail_chore(i, k, "another chore is unfinished", None);
        }
        match chore.kind.as_str() {
            "borrow" => return self.visit_neighbour(i, k, plan.peer, true),
            "return" => return self.visit_neighbour(i, k, plan.peer, false),
            _ => {}
        }
        // The goods it uses up come from this household's own stores.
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
        if chore.kind != "shop" && chore.kind != "retrieve" {
            for c in &chore.consumes {
                assert!(self.use_stores(home, c.item_id, c.count));
            }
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
        let mut minutes = chore.minutes;
        let mut helper = None;
        if chore.crew {
            helper = self.find_helper(i, here);
            if let Some(j) = helper {
                minutes = (minutes * 6).div_ceil(10);
                self.join_chore(i, j, k, minutes);
            }
        }
        let detail = format!(
            "{} is {}{}{}",
            self.s.data.people[i].name,
            chore.verb,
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
        let cause = self.log_chore(i, k, ChoreStage::Begun, minutes, helper, detail);
        self.edit(i).task = Some(Task {
            chore: k,
            room: here,
            done: 0,
            started: now,
            tools,
            with: helper,
            broken: 0,
            cause,
        });
        self.edit(i).chore_run = Some(k);
        self.start(i, Personal, here, minutes.max(1));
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
            vec![],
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
        let c = &self.s.data.chores[k];
        let note = format!(
            "{} broke off {} after {done} of {} minutes",
            self.s.data.people[i].name, c.verb, c.minutes
        );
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
    fn complete_chore(&mut self, i: Id, k: Id) {
        let now = self.s.clock.now;
        let chore = self.s.data.chores[k].clone();
        let task = self.edit(i).task.take().expect("a task to finish");
        let here = self.get(i).room;
        let home = self.s.data.people[i].home;
        let who = self.s.data.people[i].name.clone();
        let mut result = chore.line.clone();
        match chore.kind.as_str() {
            "cook" => {
                let mut spilled = 0;
                for c in &chore.produces {
                    spilled += self.stow_stores(home, c.item_id, c.count);
                }
                self.s.stats.home_meals +=
                    chore.produces.iter().map(|c| c.count as u64).sum::<u64>();
                if spilled > 0 {
                    result = format!(
                        "{result}; the larder was full and {spilled} portions went to the pigs"
                    );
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
            "mend" => result = self.mend_worn(i, &chore, &task),
            "maintain" => result = self.maintain_worn(i, &chore, &task),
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
        if chore.dirt != 0 || chore.dishes != 0 {
            self.soil(home, chore.dirt, chore.dishes);
        }
        // Wear on what it used, and where it goes afterwards.
        for &t in &task.tools {
            if self.thing(t).is_none() {
                continue;
            }
            let _ = self.wear_tool(i, t, chore.wear);
            if self.thing(t).is_none() {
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
        let told = match with {
            Some(j) => format!("{who} and {} {result}", self.s.data.people[j].name),
            None => format!("{who} {result}"),
        };
        let id = self.log_chore(i, k, ChoreStage::Done, task.done, with, told);
        let _ = id;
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
    fn mend_worn(&mut self, i: Id, chore: &Chore, _task: &Task) -> String {
        let mut worn = self.worn_things(i, 50);
        worn.sort_by_key(|&t| (self.thing(t).map_or(0, |r| r.left), t));
        // The mending kit is not mended with itself.
        let Some(&t) = worn
            .iter()
            .find(|&&t| !self.can_do(t, "mend") || worn.len() == 1)
        else {
            return "found nothing worth mending".into();
        };
        let item = self.thing_item(t).unwrap();
        let gain = (self.s.data.items[item].uses as i32 * 4 / 10).max(1);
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
        let _ = chore;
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
        if to != home {
            return;
        }
        if matches!(act, Sleep | Rest) && self.upkeep(home).dirt >= DIRTY {
            let a = self.edit(i);
            a.emotion = (a.emotion - 12).max(-1000);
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
        let mut dirt = minutes / 60;
        if arrived {
            dirt += if wet { 3 } else { 1 };
        }
        let dishes = i32::from(act == Eat);
        self.soil(home, dirt, dishes);
    }
}

/// What a household would buy: a stackable good, or whatever can do a job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Wanted {
    Item(Id),
    Function(String),
}

#[cfg(test)]
mod acceptance;
