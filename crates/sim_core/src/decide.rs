//! How a resident decides what to do next.
//!
//! One pipeline, read-only over the world so a batch can be evaluated in
//! parallel:
//!
//! 1. A [`Ctx`] is read off the resident: body, hour, needs, the intention held.
//! 2. Every [`Provider`] in [`PROVIDERS`] offers options, each tagged with the
//!    [`Need`] it serves and a [`Reason`] recording the provider's own worth.
//! 3. Every [`Bias`] in [`BIASES`] (temperament, bonds, memory, commitment)
//!    nudges those worths and names its nudge on the reason.
//! 4. Constraints (illness, the wind bulletin) have the last word.
//! 5. The best option is taken, unless the access rules give the resident no
//!    permitted route to it: then the next best is taken, and both reasons
//!    say so. The reason also says what it carried on or dropped.
//!
//! To teach residents something new, add a provider or a bias to the
//! registry. Nothing else scores options.

use super::*;

mod body;
mod company;
mod housework;
mod leanings;
mod leisure;
mod outings;
#[cfg(test)]
mod tests;
mod wash;
mod weather;
mod wildlife;
mod work;

use body::{Body, Repose};
use company::{Bonds, Company, NeighbourlyCall, Standing, VisitToMakeAmends};
use housework::Chores;
use leanings::{Agenda, Commitment, Lore, Memory, Temperament, Urgency, carries_on, is_step};
use leisure::{
    ExerciseBreak, Festival, FieldFootball, Leisure, Sightseeing, Swim, TableGame, TargetRange,
};
use outings::Errands;
use wash::{Bathhouse, Copper, WashWater};
use weather::{Foreboding, SnowAtHome, Stormwatch};
use wildlife::{MeadowHunt, Restraint, Wildwatch};
use work::{Haulage, Mending, Shift};

/// How many of the options weighed at a decision the resident keeps for the observer.
const WEIGHED: usize = 4;
/// An intention older than this is a habit of the morning, not a commitment.
const INTENT_MINUTES: Minute = 360;
/// A plan not taken up in this long is forgotten.
const AGENDA_MINUTES: Minute = 300;
/// How many options one provider may put forward of a kind.
const OFFERS: usize = 3;
/// How many of the best options a decision checks for a permitted route
/// before it settles for the next one unchecked.
const ROUTE_CHECKS: usize = 3;
/// "unroutable": the access rules give the resident no permitted route to
/// this place from where they stand, so the option was passed over.
const UNROUTABLE: &str = "unroutable";

/// "walk": the way to another room; flat for most options, a third of the real minutes for a meal.
const WALK: &str = "walk";
/// "walk home": a third of the real minutes from where they stand to their own larder.
const WALK_HOME: &str = "walk home";
/// "eating out": what a counter meal costs that a home meal does not; least at a workday midday, most at breakfast and supper.
const EATING_OUT: &str = "eating out";
/// "family table": a home meal is worth a little more when another of the household is in.
const FAMILY_TABLE: &str = "family table";
/// "dishes piled": a home meal is worth less with the household's unwashed dishes stacked on the table.
const DISHES_PILED: &str = "dishes piled";
/// "appetite": hunger settles whether to eat and the costs only where, so the best meal offered is lifted back to what the counter alone was worth.
const APPETITE: &str = "appetite";

/// What the family table adds to a meal at home.
const FAMILY: i32 = 8;

/// Hunger above which nobody cuts the evening short to beat the wind home.
const HOME_HUNGER: i32 = 120;

/// What a resident knows at the moment of deciding. Built once per decision
/// and shared by every provider and bias.
pub(crate) struct Ctx<'a> {
    pub i: Id,
    pub a: &'a Agent,
    pub p: &'a Person,
    pub now: Minute,
    pub hour: u64,
    pub workday: bool,
    pub noise: i32,
    pub local: Id,
    pub home: Id,
    /// The counter they would eat at, and whether they know it is out.
    pub service: Id,
    pub service_out: bool,
    pub counter_fallback: Option<CounterFallback>,
    pub avoid: bool,
    /// A meal in hand, or in the larder of the home they are in. A larder
    /// they are away from is weighed by `Body` beside the counter instead.
    pub packed: Option<Id>,
    pub bedtime: bool,
    /// What a shift is worth right now.
    pub work: i32,
    pub needs: Needs,
}

/// The options offered so far at one decision.
pub(crate) struct Offers<'a> {
    cx: &'a Ctx<'a>,
    provider: &'static str,
    pub options: Vec<Plan>,
}

impl Offers<'_> {
    /// Offer one option. The walk to another room costs a little, and says so.
    pub fn add(&mut self, need: Need, act: Act, to: Id, score: i32, peer: Option<Id>) -> &mut Plan {
        let walk = if self.cx.a.room == to { 0 } else { 6 };
        self.add_walked(need, act, to, score, peer, WALK, walk)
    }

    /// Offer one option whose walk has been measured by its provider, and
    /// is written on the reason under `name`.
    #[allow(clippy::too_many_arguments)]
    fn add_walked(
        &mut self,
        need: Need,
        act: Act,
        to: Id,
        score: i32,
        peer: Option<Id>,
        name: &str,
        walk: i32,
    ) -> &mut Plan {
        let cx = self.cx;
        let mut why = Reason {
            provider: self.provider.into(),
            need,
            urgency: cx.needs.of(need),
            base: score,
            ..Reason::default()
        };
        if walk != 0 {
            why.factors.push((name.into(), -walk));
        }
        self.options.push(Plan {
            packed: if act == Eat { cx.packed } else { None },
            errand: None,
            chore: None,
            visit: None,
            act,
            to,
            score: score - walk,
            peer,
            why: Some(why),
        });
        self.options.last_mut().unwrap()
    }
}

/// A source of things to do. Providers are stateless and read-only.
pub(crate) trait Provider: Sync {
    fn name(&self) -> &'static str;
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers);
}

/// Something that tilts worths without offering anything itself: who the
/// resident is, whom they are close to, what they remember, what they meant to do.
pub(crate) trait Bias: Sync {
    fn name(&self) -> &'static str;
    /// The nudge for one option, or 0.
    fn nudge(&self, sim: &Sim, cx: &Ctx, option: &Plan) -> i32;
}

/// Every provider, in the order their options are listed. Order breaks ties.
pub(crate) static PROVIDERS: &[&dyn Provider] = &[
    &Body,
    &Shift,
    &Haulage,
    &Repose,
    &Bathhouse,
    &housework::Laundry(wash_house::laundry::WASH),
    &housework::Laundry(wash_house::laundry::COLLECT),
    &Copper,
    &WashWater(wash_house::water::FETCH),
    &WashWater(wash_house::water::DELIVER),
    &Leisure,
    &Swim,
    &TableGame,
    &TargetRange,
    &FieldFootball,
    &ExerciseBreak,
    &Festival,
    &Sightseeing,
    &Company,
    &company::VisitorStory,
    &NeighbourlyCall,
    &company::Welcoming(crate::welcome::INVITE),
    &company::Welcoming(crate::welcome::FETCH),
    &company::Welcoming(crate::welcome::SUPPER),
    &company::Welcoming(crate::welcome::CHECK_IN),
    &company::Trend,
    &company::RomanceCompany,
    &VisitToMakeAmends,
    &Errands,
    &Chores,
    &Stormwatch,
    &Wildwatch,
    &MeadowHunt,
    &Mending,
];

/// Every bias, applied in order.
pub(crate) static BIASES: &[&dyn Bias] = &[
    &Urgency,
    &Temperament,
    &Bonds,
    &Standing,
    &Memory,
    &Commitment,
    &Agenda,
    &Lore,
    &Foreboding,
    &SnowAtHome,
    &Restraint,
];

fn need_of(o: &Plan) -> Need {
    o.why.as_ref().map_or(Need::Play, |w| w.need)
}

/// Move an option's worth and write the move on its reason.
fn nudge(o: &mut Plan, name: &str, d: i32) {
    if d == 0 {
        return;
    }
    o.score += d;
    if let Some(w) = &mut o.why {
        w.factors.push((name.into(), d));
    }
}

impl Sim {
    /// The talk partner the decision core rates highest, bonds included.
    #[cfg(test)]
    pub(super) fn contact(&self, i: Id) -> Option<(Id, i32)> {
        let cx = self.context(i);
        company::talk_partners(self, &cx)
            .into_iter()
            .map(|(j, s)| {
                let o = Plan {
                    packed: None,
                    errand: None,
                    chore: None,
                    visit: None,
                    act: Talk,
                    to: cx.a.room,
                    score: s,
                    peer: Some(j),
                    why: None,
                };
                (j, s + Bonds.nudge(self, &cx, &o))
            })
            .rev()
            .max_by_key(|x| x.1)
    }
    /// How pressing each of a resident's needs is right now.
    pub fn needs(&self, i: Id) -> Needs {
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let now = self.s.clock.now;
        let pct = |v: i32, full: i32| (v * 100 / full).clamp(0, 100);
        let on_shift = self.on_shift(i);
        Needs {
            food: pct(a.hunger, 430),
            sleep: pct(a.fatigue, 1030),
            ease: pct(a.strain / 3 + a.cold, 200),
            purpose: if on_shift {
                pct(60 + p.duty / 3, 100)
            } else {
                10
            },
            company: pct(
                (now.saturating_sub(a.last_chat) / 4).min(600) as i32 + p.social,
                300,
            ),
            play: pct(100 - a.mood, 200),
            order: {
                let up = self.upkeep(p.home);
                pct(up.dirt + up.dishes * 9, 150)
            },
        }
    }

    /// Why the resident is doing what they last chose, in one line.
    pub fn why(&self, i: Id) -> Option<String> {
        let plan = self.get(i).weighed.first()?;
        let mut reason = plan.why.as_ref()?.explain();
        if plan.act == Eat
            && let Some(item) = plan
                .packed
                .filter(|item| Some(*item) == self.favorite_meal(i))
        {
            reason.push_str(&format!(
                " · Favorite dish: {}",
                self.s.data.items[item].name
            ));
        }
        Some(reason)
    }

    /// The intention a taken plan leaves the resident holding.
    pub(super) fn intend(&mut self, i: Id, plan: &Plan) {
        let Some(why) = &plan.why else { return };
        let now = self.s.clock.now;
        let duty = self.s.data.people[i].duty;
        let follow_ups = self.follow_ups(i, plan);
        let a = self.edit(i);
        if why.interrupted.is_some() {
            a.interruptions += 1;
        }
        // The agenda: a step taken is struck off; anything but the body's
        // own business taken instead means the plan is dropped.
        if a.agenda.first().is_some_and(|s| is_step(s, plan)) {
            a.agenda.remove(0);
        } else if !matches!(why.need, Need::Food | Need::Sleep | Need::Ease) {
            a.agenda.clear();
        }
        if a.agenda.is_empty() {
            a.agenda = follow_ups;
            a.agenda_since = now;
        }
        a.intention = Some(match a.intention {
            Some(g) if why.committed => Intention {
                steps: g.steps + 1,
                ..g
            },
            _ => Intention {
                need: why.need,
                act: plan.act,
                to: plan.to,
                since: now,
                // The dutiful hold to a course harder.
                commitment: (8 + duty / 10).clamp(4, 20),
                steps: 0,
            },
        });
    }

    /// What a choice commits the resident to afterwards: the plan it opens.
    fn follow_ups(&self, i: Id, plan: &Plan) -> Vec<Step> {
        let d = &self.s.data;
        let p = &d.people[i];
        if p.machine.is_some() {
            return vec![];
        }
        let on_shift = self.on_shift(i);
        let work = Step {
            need: Need::Purpose,
            act: Work,
            to: self.workplace(i),
        };
        let home = Step {
            need: Need::Ease,
            act: Rest,
            to: p.home,
        };
        match plan.act {
            // The material is for the bench, the part for the station.
            Act::Fetch | Act::Supply => vec![work],
            // A meal in working hours is a break, not the end of the day.
            Eat if on_shift => vec![work],
            // A day abroad ends at home.
            Personal if d.district(plan.to) != d.district(p.home) => vec![home],
            _ => vec![],
        }
    }

    fn context(&self, i: Id) -> Ctx<'_> {
        let a = self.get(i);
        let p = &self.s.data.people[i];
        let now = self.s.clock.now;
        let hour = now % 1440 / 60;
        let workday = !self.free_day();
        let noise = (draw(self.s.seed, i, now) % 45) as i32;
        let local = self.s.data.district(a.room);
        let town = &self.s.data.index.towns[local];
        let home = self.s.data.district(p.home);
        let avoid = a.belief.as_ref().is_some_and(|b| {
            b.district == local && b.day == now / 1440 && b.closed && b.confidence >= 40
        });
        let primary = &self.s.data.objects[town.primary];
        let bakery_blocked = (primary.key == "bay-main")
            .then(|| self.counter_stock_or_staff(town.primary))
            .flatten();
        let bakery_available = bakery_blocked.is_none();
        let wants_bakery = primary.key == "bay-main"
            && self.favorite_meal(i).is_some_and(|item| {
                primary.resolved_meals.contains(&item)
                    && !self.s.data.objects[town.backup]
                        .resolved_meals
                        .contains(&item)
            });
        let preferred = if !bakery_available || (!wants_bakery && (avoid || noise < 12)) {
            town.backup
        } else {
            town.primary
        };
        let other = |k: Id| {
            if k == town.primary {
                town.backup
            } else {
                town.primary
            }
        };
        // They can see a thin counter in front of them, not the exact
        // supplies at two distant establishments.
        let mut fallback = if let Some(reason) = bakery_blocked {
            Some(if reason == ServiceReason::NoStock {
                CounterFallback::SoldOut(town.primary)
            } else {
                CounterFallback::Shut(town.primary)
            })
        } else {
            avoid.then_some(CounterFallback::BelievedClosed(town.primary))
        };
        let service = if self.s.data.index.counters[a.room] == Some(preferred)
            && (preferred != town.primary || !wants_bakery)
            && self.s.stock[preferred] <= self.s.data.index.diners[local] / 2
        {
            fallback = Some(CounterFallback::RunningLow(preferred));
            other(preferred)
        } else {
            preferred
        };
        let waiting = |k: Id| a.retry_meal.get(&k).is_some_and(|&until| now < until);
        let service = if waiting(service) {
            fallback = Some(CounterFallback::RecentlyUnavailable(service));
            if bakery_available {
                other(service)
            } else {
                town.backup
            }
        } else if !bakery_available {
            town.backup
        } else {
            service
        };
        // Once a meal is overdue, take a visibly open seat here before
        // walking to another counter or waiting out an old failed visit.
        let immediate_meal = self.s.data.index.counters[a.room].filter(|&k| {
            a.hunger > 430
                && (k == town.primary || k == town.backup)
                && self.meal_counter_availability(a.room) == Availability::Available
                && self.counter_queue(a.room).1 == 0
        });
        let service = immediate_meal.unwrap_or(service);
        // A meal in hand, or else one in the larder of the home they are in.
        let packed = self.carried_meal(i).or_else(|| {
            (a.room == p.home && p.machine.is_none())
                .then(|| self.larder_meal_for(i, p.home))
                .flatten()
        });
        let machine_turn = p.machine.is_some() && (hour + i as u64) % 8 < 4;
        // Savings do not weigh on a shift: money buys nothing yet that would
        // make a day off worth more than the work.
        let shift = if machine_turn || self.on_shift(i) {
            90 + p.duty / 3
        } else {
            -30
        };
        // An open second-trade shift is a batch ready to make, as at a
        // resident's own bench.
        let work = shift
            + if self.second_shift_open(i).is_some() {
                45
            } else {
                self.work_supply_adjustment_for(i, p.job)
            };
        Ctx {
            i,
            a,
            p,
            now,
            hour,
            workday,
            noise,
            local,
            home,
            service,
            service_out: immediate_meal.is_none() && waiting(service),
            counter_fallback: fallback.filter(|reason| {
                let skipped = match reason {
                    CounterFallback::BelievedClosed(k)
                    | CounterFallback::RunningLow(k)
                    | CounterFallback::RecentlyUnavailable(k)
                    | CounterFallback::SoldOut(k)
                    | CounterFallback::Shut(k) => *k,
                };
                immediate_meal.is_none() && skipped != service
            }),
            avoid,
            packed,
            bedtime: a.fatigue > 1030 || !(6..22).contains(&hour) && a.fatigue > 650,
            work,
            needs: self.needs(i),
        }
    }

    /// The plan taken, the score trace, the few options that came closest,
    /// best first, and what the bulletin talked the resident out of, if it
    /// changed the pick: the observer's account of why.
    pub(super) fn choose(&self, i: Id) -> (Plan, String, Vec<Plan>, Option<GaveWay>) {
        self.choose_with_bulletin_comparison(i, &mut None)
    }

    pub(super) fn choose_with_bulletin_comparison(
        &self,
        i: Id,
        changed_trip: &mut Option<Id>,
    ) -> (Plan, String, Vec<Plan>, Option<GaveWay>) {
        self.choose_with_company(i, None, changed_trip)
    }

    fn choose_with_company(
        &self,
        i: Id,
        company: Option<(Id, &[(Id, Id)])>,
        changed_trip: &mut Option<Id>,
    ) -> (Plan, String, Vec<Plan>, Option<GaveWay>) {
        // Standing orders are not weighed: a workshop job in hand and a step
        // already queued are carried out, and say so.
        let standing = |provider: &str, mut plan: Plan| {
            let base = plan.score;
            plan.why.get_or_insert_with(|| Reason {
                provider: provider.into(),
                need: Need::Purpose,
                base,
                committed: true,
                ..Reason::default()
            });
            (plan, String::new(), vec![], None)
        };
        if let Some(plan) = self.hunt_return(i) {
            return standing(ecology::hunting::RETURN, plan);
        }
        if let Some(plan) = self.workshop_plan(i) {
            return standing("workshop", plan);
        }
        // Older saves can carry a room-advice walk whose meeting was
        // rechecked and declined before ordinary decisions resumed.
        if let Some(plan) = self.get(i).plan.clone()
            && plan.act != Wait
            // A walk already under way finishes its current leg before reconsidering.
            && !(plan.errand.is_some() && self.postpone_snow_errand(i, plan.to))
            && (plan.act != MendBoat || self.harbor_repair_offer(i).is_some())
        {
            return standing("queued", plan);
        }
        if let Some(plan) = self.cart_freight_plan(i) {
            return standing("cart freight", plan);
        }
        if let Some(plan) = self.cart_plan(i) {
            return standing(crate::cart_assembly::ASSEMBLY, plan);
        }
        if let Some(plan) = self.refit_plan(i) {
            return standing(crate::workshop::REFIT, plan);
        }
        if let Some(plan) = self.construction_plan(i) {
            return standing(crate::construction::BUILD, plan);
        }
        if let Some(plan) = self.checkout_plan(i) {
            return standing(crate::tool_checkout::CHECKOUT, plan);
        }
        if let Some(plan) = self.weather_exchange_plan(i) {
            return standing("weather exchange", plan);
        }
        if let Some(plan) = self.morning_wash_plan(i) {
            return standing(crate::home_rooms::MORNING_WASH, plan);
        }
        let cx = self.context(i);
        let (a, p, now) = (cx.a, cx.p, cx.now);
        let mut out = Offers {
            cx: &cx,
            provider: "",
            options: vec![],
        };
        for provider in PROVIDERS {
            // A visitor's day has no shifts, chores or errands for a household.
            if p.is_tourist() && !tourists::PROVIDERS.contains(&provider.name()) {
                continue;
            }
            out.provider = provider.name();
            provider.offer(self, &cx, &mut out);
        }
        out.provider = "friend visit";
        if !p.is_tourist() {
            self.offer_visit(&cx, &mut out);
        }
        if let Some((peer, room, walk)) = self.harbor_story_partner(i) {
            out.provider = "harbor account";
            // A friend may leave before the sailor gets another chance to tell them.
            out.add_walked(
                Need::Company,
                Talk,
                room,
                130 + cx.p.social / 4,
                Some(peer),
                "walk to tell a friend",
                (walk / 4) as i32,
            );
        }
        if let Some((room, finder)) = self.lost_thanks_offer(i) {
            out.provider = crate::lost_found::THANK_FINDER;
            out.add(
                Need::Company,
                Personal,
                room,
                118 + p.community / 3,
                Some(finder),
            );
        }
        if let Some((act, to, score, peer)) = self.lost_find_offer(i) {
            out.provider = "lost and found";
            out.add(Need::Purpose, act, to, score, peer);
        }
        if let Some((act, to, score, peer)) = self.inquiry_offer(i) {
            out.provider = crate::inquiry::INQUIRY;
            out.add(Need::Purpose, act, to, score, peer);
        }
        if let Some(account) = self.harbor_repair_offer(i) {
            out.provider = "harbor account";
            out.add(
                Need::Purpose,
                MendBoat,
                account.harbor,
                128 + cx.p.community / 5,
                None,
            );
        }
        let mut options = out.options;
        if let Some((peer, trips)) = company {
            for option in &mut options {
                if option
                    .errand
                    .is_some_and(|k| trips.contains(&(k, option.to)))
                {
                    option.peer = Some(peer);
                }
            }
        }
        for bias in BIASES {
            for o in options.iter_mut() {
                let d = bias.nudge(self, &cx, o);
                nudge(o, bias.name(), d);
            }
        }
        let best_of = |options: &[Plan]| {
            options
                .iter()
                .enumerate()
                .max_by_key(|&(k, o)| (o.score, std::cmp::Reverse(k)))
                .map(|(k, _)| k)
                .unwrap()
        };
        let unheeded = best_of(&options);
        // Constraints have the last word, and sign what they changed.
        let before: Vec<i32> = options.iter().map(|o| o.score).collect();
        self.heed_illness(i, &mut options);
        for (o, &was) in options.iter_mut().zip(&before) {
            if let Some(w) = &mut o.why
                && o.score != was
            {
                let reason = if a.ill_until > now {
                    "illness"
                } else {
                    "run down"
                };
                w.factors.push((reason.into(), o.score - was));
            }
        }
        let before: Vec<i32> = options.iter().map(|o| o.score).collect();
        let earlier_choice = a
            .corrected_wind_slip
            .filter(|_| a.heard == self.bulletin_issued())
            .map(|slip| {
                let mut earlier = options.clone();
                let warning = self.weigh_ferry_wind(i, &mut earlier, slip);
                let best = best_of(&earlier);
                let choice = self.pass_over_unroutable(i, &mut earlier, best);
                // Keep the comparison when either forecast affected ferry scores.
                (earlier.swap_remove(choice), warning.is_some())
            });
        let outlook = self.heed_bulletin(i, &mut options);
        for (o, &was) in options.iter_mut().zip(&before) {
            if let Some(w) = &mut o.why
                && o.score != was
            {
                w.factors.push(("bulletin".into(), o.score - was));
            }
        }
        let heeded = best_of(&options);
        let chosen = self.pass_over_unroutable(i, &mut options, heeded);
        if let Some(g) = a.intention.filter(|g| now < g.since + INTENT_MINUTES) {
            let carried = carries_on(&g, &options[chosen], now);
            if let Some(w) = &mut options[chosen].why {
                w.committed = carried;
                // Finishing a meal or a night is not an interruption.
                if !carried && !matches!(g.need, Need::Food | Need::Sleep | Need::Upkeep) {
                    w.interrupted = Some(g.need);
                }
            }
        }
        let best = options[chosen].clone();
        if let Some((earlier, warned)) = earlier_choice
            && (warned || outlook.is_some())
            && earlier.to != best.to
        {
            *changed_trip = Some(earlier.to);
        }
        let mut trace = format!(
            "hunger {} fatigue {} strain {} duty {} mood {} noise {} avoid cafe {} local counter {:?} | {:?}",
            a.hunger,
            a.fatigue,
            a.strain,
            p.duty,
            a.mood,
            cx.noise,
            cx.avoid,
            self.s.data.index.counters[a.room].map(|k| self.s.stock[k]),
            options
        );
        for (&k, &until) in &a.retry_meal {
            if until > now
                && let Some(service) = self.s.data.objects.get(k)
            {
                trace.push_str(&format!(
                    " | {} unavailable, retry after minute {until}",
                    self.s.data.rooms[service.room].name
                ));
            }
        }
        // The bulletin's own doing only: a pick it changed, before any place
        // without a permitted route was passed over.
        let gave_way = outlook
            .filter(|_| heeded != unheeded)
            .map(|(wind_kmh, limit)| GaveWay {
                act: options[unheeded].act,
                to: options[unheeded].to,
                wind_kmh,
                limit,
            });
        let mut weighed = options.clone();
        weighed.sort_by_key(|o| std::cmp::Reverse(o.score));
        let mut seen = vec![];
        weighed.retain(|o| {
            let key = (o.act, o.to, o.peer, o.errand, o.chore, o.visit);
            let fresh = !seen.contains(&key);
            seen.push(key);
            fresh
        });
        weighed.truncate(WEIGHED);
        (best, trace, weighed, gave_way)
    }

    /// The option to take, starting from `best`: a place the access rules give
    /// the resident no permitted route to is no choice at all, so it is passed
    /// over for the next best, and so on. Only the top `ROUTE_CHECKS` are
    /// looked at, which keeps the cost near one path search per decision. A
    /// passed-over option sinks below every other and says why
    /// (`UNROUTABLE`); the option taken instead names what it was taken over,
    /// so `Sim::why` can tell the story.
    fn pass_over_unroutable(&self, i: Id, options: &mut [Plan], best: usize) -> usize {
        if !self.skip_unroutable {
            return best;
        }
        let here = self.get(i).room;
        let best_of = |options: &[Plan]| {
            options
                .iter()
                .enumerate()
                .max_by_key(|&(k, o)| (o.score, std::cmp::Reverse(k)))
                .map_or(best, |(k, _)| k)
        };
        let mut floor = options.iter().map(|o| o.score).min().unwrap_or(0);
        let mut chosen = best;
        let mut passed = vec![];
        for _ in 0..ROUTE_CHECKS {
            let o = &options[chosen];
            let shift_closed = o.act == Work && self.gangway_blocks_shift(i, o.to);
            if passed.contains(&chosen)
                || !shift_closed
                    && (o.to == here
                        || self
                            .decision_route(i, here, o)
                            .is_ok_and(|path| !self.ferry_blocks_route(here, &path)))
            {
                break;
            }
            passed.push(chosen);
            floor -= 1;
            let d = floor - o.score;
            nudge(&mut options[chosen], UNROUTABLE, d);
            chosen = best_of(&*options);
        }
        if passed.is_empty() || passed.contains(&chosen) {
            return chosen;
        }
        let d = &self.s.data;
        let note = passed
            .iter()
            .map(|&k| {
                let act = format!("{:?}", options[k].act).to_lowercase();
                format!("{act} at {}", d.rooms[options[k].to].name)
            })
            .collect::<Vec<_>>()
            .join(", ");
        let first_passed = options[passed[0]].to;
        let route_barrier = self
            .decision_route(i, here, &options[passed[0]])
            .err()
            .filter(|blocked| matches!(blocked, Blocked::Steps { .. }));
        if let Some(w) = &mut options[chosen].why {
            w.passed_over_route = Some(first_passed);
            w.route_barrier = route_barrier;
            w.factors
                .push((format!("{UNROUTABLE}: passed over {note}"), 0));
        }
        chosen
    }

    /// Where the bulletin changes the ferry's worth to this resident: a
    /// crossing the bulletin expects the wind to suspend is not worth setting
    /// out for, and a resident on the far shore with a gale expected within
    /// five hours wants to be home before it. Returns the forecast wind and
    /// the ferry's limit when it applied.
    fn heed_bulletin(&self, i: Id, options: &mut [Plan]) -> Option<(u64, u64)> {
        self.weigh_ferry_wind(i, options, self.get(i).wind_slip)
    }

    fn weigh_ferry_wind(&self, i: Id, options: &mut [Plan], slip: i16) -> Option<(u64, u64)> {
        let a = self.get(i);
        if self.ignores_bulletin(i) {
            return None;
        }
        let heard = a.heard >= self.bulletin_issued();
        let home = self.s.data.people[i].home;
        let now = self.s.clock.now;
        let local = self.s.data.district(a.room);
        let posted = self.kittiwake_outlook_current();
        if !heard && (!posted || self.s.data.settlements[local].key != "kittiwake") {
            return None;
        }
        let mut used = None;
        for o in options.iter_mut() {
            // A meal that is due is never worth less for the wind. Measured over
            // a month, beating the gale home on a hungry stomach left 73 unmet
            // meals against 6 when only the well fed hurry.
            if o.act == Eat {
                continue;
            }
            // Going home to rest, or to bed after dark, is never worth less for
            // the wind, and the well fed hurry to it.
            let home_bound = self.s.data.household_room(o.to) == home
                && self.s.data.district(home) != local
                && (o.act == Rest || o.act == Sleep && !(6..18).contains(&(now % 1440 / 60)));
            if home_bound && a.hunger >= HOME_HUNGER {
                continue;
            }
            let homeward = home_bound;
            if self.s.data.district(o.to) == local && !homeward {
                continue;
            }
            let Some((depart, limit, from)) = self.ferry_leg(i, a.room, o.to) else {
                continue;
            };
            let from_kittiwake = self.s.data.rooms[from].key == "kitt-ferry";
            let has_outlook = if from_kittiwake { posted } else { heard };
            if !has_outlook {
                continue;
            }
            let wind = |t| {
                if from_kittiwake {
                    self.wind_outlook(t)
                } else {
                    (self.wind_outlook(t) as i64 + i64::from(slip)).max(0) as u64
                }
            };
            let until = if homeward { now + 300 } else { depart };
            if let Some(t) = Self::first_wind_over(depart, until, limit, wind) {
                o.score += if homeward { 60 } else { -70 };
                used = Some((wind(t), limit));
            }
        }
        used
    }

    /// How many residents call this settlement home.
    fn settlement_size(&self, town: Id) -> usize {
        let d = &self.s.data;
        self.active_residents()
            .filter(|p| p.machine.is_none() && d.district(p.home) == town)
            .count()
    }

    /// The minute the resident would board the ferry on the way to `to`, and
    /// the wind that ferry will not sail in, and the boarding room.
    fn ferry_leg(&self, i: Id, from: Id, to: Id) -> Option<(Minute, u64, Id)> {
        let (mut at, mut t) = (from, self.s.clock.now);
        for next in self.resident_route(i, from, to, None).ok()? {
            if let Some(ferry) = self.s.data.ferry_between(at, next) {
                return Some((t, self.s.data.ferry_max_wind(ferry), at));
            }
            t += self.paced_minutes(i, self.leg_minutes(at, next));
            at = next;
        }
        None
    }
}
