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

mod housework;
mod outings;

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
/// "appetite": hunger settles whether to eat and the costs only where, so the best meal offered is lifted back to what the counter alone was worth.
const APPETITE: &str = "appetite";

/// What the family table adds to a meal at home.
const FAMILY: i32 = 8;

/// The cost of eating at a counter at this hour: a meal near work is the
/// habit of a workday midday, breakfast and supper are eaten at home.
fn eating_out(hour: u64, workday: bool) -> i32 {
    match hour {
        11..=13 if workday => 4,
        6..=8 | 17..=20 => 22,
        _ => 12,
    }
}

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
    &Copper,
    &WashWater(wash_house::water::FETCH),
    &WashWater(wash_house::water::DELIVER),
    &Leisure,
    &TableGame,
    &FieldFootball,
    &ExerciseBreak,
    &Festival,
    &Company,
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

/// Sleep and meals; a machine's servicing.
struct Body;
impl Provider for Body {
    fn name(&self) -> &'static str {
        "body"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let (a, p) = (cx.a, cx.p);
        if p.machine.is_some() {
            let score = if a.fatigue >= 1100 || a.strain > 500 {
                400
            } else {
                a.fatigue / 15
            };
            out.add(Need::Upkeep, Service, p.home, score, None);
            return;
        }
        let bedtime = cx.bedtime;
        out.add(
            Need::Sleep,
            Sleep,
            p.home,
            if bedtime { 350 } else { a.fatigue / 12 },
            None,
        );
        if let Some(item) = cx.packed {
            // Prefer a full portion, but don't buy a second meal just
            // because the one in hand is a little larger than needed.
            let due = a.hunger >= sim.s.data.items[item].hunger
                || (bedtime && a.hunger + sim.s.data.bodies[p.body].sleep as i32 / 3 + 25 > 430);
            out.add(
                Need::Food,
                Eat,
                a.room,
                a.hunger / 2 + if due { 270 } else { 0 },
                None,
            );
        } else if !cx.service_out {
            let counter = &sim.s.data.objects[cx.service];
            // Leave enough margin to finish breakfast after a full night's sleep.
            let body = &sim.s.data.bodies[p.body];
            let mut overnight = body.sleep / 3 + counter.minutes;
            if bedtime {
                overnight += sim.travel_minutes(cx.i, a.room, p.home)
                    + sim.travel_minutes(cx.i, p.home, counter.room);
            }
            let due = i64::from(a.hunger) + overnight as i64 > 430;
            let base = a.hunger / 2
                + if due {
                    if bedtime { 270 } else { 250 }
                } else {
                    0
                };
            // What the counter was worth while it was the only meal on offer.
            let alone = base - if a.room == counter.room { 0 } else { 6 };
            // Each meal pays its real walk, a third of the minutes.
            let walk = |to: Id| {
                if a.room == to {
                    0
                } else {
                    (sim.travel_minutes(cx.i, a.room, to) / 3).clamp(1, 240) as i32
                }
            };
            // Their own larder is theirs to know from anywhere: a meal waiting
            // at home is weighed beside the counter, where there is a way home.
            let home = (a.room != p.home && sim.s.data.route_for(cx.i, a.room, p.home).is_some())
                .then(|| sim.larder_meal_for(cx.i, p.home))
                .flatten()
                .map(|item| {
                    let family = sim.active_residents().any(|q| {
                        q.id != cx.i
                            && q.home == p.home
                            && q.machine.is_none()
                            && sim.get(q.id).room == p.home
                    });
                    (item, walk(p.home), if family { FAMILY } else { 0 })
                });
            let to_counter = walk(counter.room);
            let out_cost = eating_out(cx.hour, cx.workday);
            let at_counter = base - to_counter - out_cost;
            let best = home.map_or(at_counter, |(_, to_home, family)| {
                at_counter.max(base - to_home + family)
            });
            // The costs set the two meals against each other, never a meal
            // against the rest of the day: a meal that is due beats leisure,
            // work and sleep exactly as it did.
            let appetite = (alone - best).max(0);
            let o = out.add_walked(Need::Food, Eat, counter.room, base, None, WALK, to_counter);
            nudge(o, EATING_OUT, -out_cost);
            if let Some(why) = &mut o.why {
                why.counter_fallback = cx.counter_fallback;
            }
            nudge(o, APPETITE, appetite);
            if let Some((item, to_home, family)) = home {
                let o = out.add_walked(Need::Food, Eat, p.home, base, None, WALK_HOME, to_home);
                o.packed = Some(item);
                nudge(o, FAMILY_TABLE, family);
                nudge(o, APPETITE, appetite);
            }
        }
    }
}

/// The day's work, at the workplace or the far site.
struct Shift;
impl Provider for Shift {
    fn name(&self) -> &'static str {
        "work"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let (i, p) = (cx.i, cx.p);
        // Out of season, a shift open at the second trade comes first.
        if let Some(host) = sim.second_shift_open(i) {
            out.add(Need::Purpose, Work, host, cx.work, None);
            return;
        }
        // A day at the far site is only for someone who can last it: fed well
        // enough for the walk out, the shift and the walk back, and home
        // before dark. Otherwise the shift is at the workplace.
        let site = sim.field_day(i, None).unwrap_or(p.job);
        out.add(Need::Purpose, Work, site, cx.work, None);
    }
}

/// Carrying what work waits on: a material for the bench, a part for the station.
struct Haulage;
impl Provider for Haulage {
    fn name(&self) -> &'static str {
        "haulage"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let (i, a, p) = (cx.i, cx.a, cx.p);
        let on_shift = p.machine.is_none() && sim.on_shift(i);
        // A fetch is worth the work it unblocks and no more, so it is done on
        // the clock the work it frees is done on.
        if on_shift && let Some(asked) = sim.material_request(i) {
            out.add(Need::Purpose, Act::Fetch, asked.from, cx.work + 45, None);
        }
        // The walk costs meals like any far trip: only for one fed enough
        // to last out, over and back with the hour at the depot.
        if on_shift
            && let Some(run) = sim.order_offer(i)
            && a.hunger as u64
                + sim.travel_minutes(i, a.room, run.depot)
                + sim.travel_minutes(i, run.depot, run.station)
                + 60
                < 420
        {
            out.add(Need::Purpose, Act::Supply, run.depot, cx.work + 40, None);
        }
        // The same walk walked back, with the part in hand.
        if let Some(to) = sim.carry_home(i) {
            out.add(Need::Purpose, Act::Supply, to, cx.work + 40, None);
        }
    }
}

/// Rest at home for a strained, cold or tired body.
struct Repose;
impl Provider for Repose {
    fn name(&self) -> &'static str {
        "rest"
    }
    fn offer(&self, _: &Sim, cx: &Ctx, out: &mut Offers) {
        let a = cx.a;
        out.add(
            Need::Ease,
            Rest,
            cx.p.home,
            a.strain / 3 + a.cold + a.fatigue / 23,
            None,
        );
    }
}

/// A hot soak at the wash house instead of a chair at home, while the copper
/// is hot and a tub is free (`wash_house.rs`).
struct Bathhouse;
impl Provider for Bathhouse {
    fn name(&self) -> &'static str {
        wash_house::BATH
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if cx.bedtime {
            return;
        }
        if let Some((room, _)) = sim.bath_offer(cx.i) {
            out.add(Need::Ease, Rest, room, Sim::bath_worth(cx.a), None);
        }
    }
}

/// The hall keeper's afternoon walk to light the wash-house copper.
struct Copper;
impl Provider for Copper {
    fn name(&self) -> &'static str {
        wash_house::STOKE
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some(room) = sim.stoke_offer(cx.i) {
            out.add(Need::Purpose, Personal, room, cx.work.max(100) + 30, None);
        }
    }
}

/// The hall keeper fetches a reserve load, then walks it to the tank.
struct WashWater(&'static str);
impl Provider for WashWater {
    fn name(&self) -> &'static str {
        self.0
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((room, leg)) = sim.wash_water_offer(cx.i)
            && leg == self.0
        {
            out.add(Need::Purpose, Personal, room, cx.work.max(110) + 45, None);
        }
    }
}

/// What the resident does for the pleasure of it: the hall, a pastime, a
/// weekend abroad, the feast, company in a gale.
struct Leisure;
impl Provider for Leisure {
    fn name(&self) -> &'static str {
        "leisure"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let (i, a, p, now, hour, noise) = (cx.i, cx.a, cx.p, cx.now, cx.hour, cx.noise);
        let towns = &sim.s.data.index.towns;
        let town = &towns[cx.local];
        let gather = if sim.agents.len() >= VILLAGE
            && p.machine.is_none()
            && cx.local == cx.home
            && !cx.workday
            && (9..16).contains(&hour)
            && a.hunger < 175
            // A handful of neighbours is a short list of company: the crew of a
            // station or a hamlet wants the weekend in the larger town more
            // than a village that has everyone it knows around it.
            && noise >= if sim.settlement_size(cx.local) < 12 { 30 } else { 39 }
        {
            // A settlement can also visit places that name it as their destination.
            let mut destinations = vec![town.visit];
            destinations.extend(towns.iter().enumerate().filter_map(|(id, other)| {
                (id != cx.local && other.visit == cx.local && id != town.visit).then_some(id)
            }));
            let choice = draw(sim.s.seed, i, now + 31) as usize % destinations.len();
            towns[destinations[choice]].gather
        } else if noise + p.social > 62 {
            town.gather
        } else {
            p.home
        };
        let idle = 45 + noise + a.mood;
        let need = |room: Id| {
            if room == p.home {
                Need::Play
            } else {
                Need::Company
            }
        };
        // The pastime first, so it keeps the hour when nothing else tips it;
        // the hall or the hearth stays on the table beside it, and a lonely
        // body may leave the hobby for the company.
        if let Some((_, room, _, appeal)) = sim.leisure_offer(i) {
            // A pastime is worth the hour it takes and no more: it never
            // outranks a meal that is due or the night's sleep. A free day's
            // daytime pastime is held to what the earliest evening allows.
            let appeal = appeal
                .min(((1260i64.saturating_sub((now % 1440) as i64)) / 2).clamp(0, 120))
                .max(0) as i32;
            out.add(Need::Play, Personal, room, idle + appeal, None);
            if room != gather {
                hour_at(sim, cx, out, need(gather), gather, idle);
            }
        } else {
            hour_at(sim, cx, out, need(gather), gather, idle);
        }
        // A gale blowing at dusk makes people want company.
        if sim.weather().wind_kmh >= 45
            && (17..21).contains(&hour)
            && cx.local == cx.home
            && p.machine.is_none()
            && a.hunger < 230
            && a.fatigue < 900
        {
            out.add(
                Need::Company,
                Personal,
                town.gather,
                60 + noise + p.social / 4,
                None,
            );
        }
    }
}

struct ExerciseBreak;
impl Provider for ExerciseBreak {
    fn name(&self) -> &'static str {
        exercise::OFFER
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if !cx.bedtime && sim.exercise_recovery(cx.i) {
            out.provider = exercise::RECOVERY;
            out.add(Need::Ease, Rest, cx.a.room, 175, None);
        } else if let Some((room, appeal)) = sim.exercise_offer(cx.i) {
            out.add(
                Need::Play,
                Personal,
                room,
                45 + cx.noise + cx.a.mood + appeal,
                None,
            );
        }
    }
}

struct TableGame;
impl Provider for TableGame {
    fn name(&self) -> &'static str {
        table_game::OFFER
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((room, appeal)) = sim.table_offer(cx.i) {
            out.add(
                Need::Play,
                Personal,
                room,
                45 + cx.noise + cx.a.mood + appeal,
                None,
            );
        }
    }
}

struct FieldFootball;
impl Provider for FieldFootball {
    fn name(&self) -> &'static str {
        field_game::OFFER
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((room, appeal, previous_result, travel)) = sim.field_offer(cx.i) {
            let plan = out.add_walked(
                Need::Play,
                Personal,
                room,
                55 + cx.noise + cx.a.mood + appeal,
                None,
                WALK,
                travel as i32,
            );
            if previous_result != 0 {
                plan.score += previous_result;
                if let Some(why) = &mut plan.why {
                    let reason = if previous_result > 0 {
                        "won at Hill path"
                    } else {
                        "lost at Hill path"
                    };
                    why.factors.push((reason.into(), previous_result));
                }
            }
        }
    }
}

/// An hour at the gathering room, or at home. At home the resident picks
/// something of the household to potter at (`chores/pottering.rs`), when
/// anything is worth it. It fills the hour the plain idle hour would have,
/// so it changes what the hour is, not whether it is chosen.
fn hour_at(sim: &Sim, cx: &Ctx, out: &mut Offers, need: Need, room: Id, score: i32) {
    let potter = (room == cx.p.home)
        .then(|| sim.potter_choice(cx.i))
        .flatten();
    let o = out.add(need, Personal, room, score, None);
    if let Some(pt) = potter {
        o.chore = Some(pt.chore);
        o.peer = pt.peer;
    }
}

/// The feast evening pulls a free resident to where the town keeps the feast.
struct Festival;
impl Provider for Festival {
    fn name(&self) -> &'static str {
        "festival"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let (a, p, day) = (cx.a, cx.p, cx.now / 1440);
        if sim.festival_on(day).is_none()
            || !(17..21).contains(&cx.hour)
            || a.hunger >= 250
            || a.fatigue >= 900
            || p.machine.is_some()
            || a.festival == day + 1
        {
            return;
        }
        // A called-off cookout moves the Reach's feast indoors.
        let room = sim.feast_venue(cx.local);
        out.add(
            Need::Company,
            Personal,
            room,
            90 + p.social / 3 + cx.noise,
            None,
        );
    }
}

/// People: a favor to return where it was done, someone at hand to talk to.
struct Company;
impl Provider for Company {
    fn name(&self) -> &'static str {
        "company"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let (i, a, p, now) = (cx.i, cx.a, cx.p, cx.now);
        // Return close to when the favor happened, using only the debtor's own
        // memory of the time and place. The creditor may be elsewhere.
        if a.hunger < 230
            && a.fatigue < 900
            && now >= a.last_chat + 115
            && let Some((j, room, _, walk)) = a
                .bonds
                .iter()
                .filter_map(|(&j, b)| {
                    let (room, when) = b.revisit?;
                    if sim.active_resident(j).is_none()
                        || now < when + 1440
                        || sim.s.data.district(room) != cx.local
                        || room == a.room
                    {
                        return None;
                    }
                    let walk = sim.travel_minutes(i, a.room, room);
                    let arrival = now + walk;
                    let gap = (arrival % 1440).abs_diff(when % 1440);
                    (gap.min(1440 - gap) <= 60).then_some((j, room, when, walk))
                })
                .min_by_key(|&(_, _, when, _)| when)
        {
            out.add(
                Need::Company,
                Personal,
                room,
                44 + p.community / 2 + p.duty / 4 + cx.noise / 2 - (walk / 5) as i32,
                Some(j),
            );
        }
        // Lonely enough, and with the evening or a free day to spend, a
        // resident calls on a friend at home: the friend they trust most who
        // lives in the settlement they are standing in. They know the door,
        // not whether anyone is behind it.
        let free = if cx.workday {
            (17..21).contains(&cx.hour)
        } else {
            (10..20).contains(&cx.hour)
        };
        if p.machine.is_none()
            && free
            && cx.needs.company >= 70
            && a.hunger < 230
            && a.fatigue < 850
            && let Some((j, door, trust)) = a
                .bonds
                .iter()
                .filter(|(_, b)| b.friends.is_some() && b.rift.is_none())
                .filter_map(|(&j, b)| {
                    let door = sim.active_resident(j)?.home;
                    (door != a.room
                        && door != p.home
                        && sim.s.data.district(door) == cx.local
                        && sim.s.data.route_for(i, a.room, door).is_some())
                    .then_some((j, door, b.trust))
                })
                .max_by_key(|&(j, _, trust)| (trust, std::cmp::Reverse(j)))
        {
            let o = out.add(Need::Company, Personal, door, 50 + cx.noise + a.mood, None);
            let warmth = (trust / 4).clamp(0, 20);
            o.score += warmth;
            if let Some(w) = &mut o.why {
                w.factors
                    .push((format!("calling on {}", sim.s.data.people[j].name), warmth));
            }
        }
        for (j, score) in talk_partners(sim, cx).into_iter().take(OFFERS) {
            out.add(Need::Company, Talk, a.room, score, Some(j));
        }
    }
}

/// Everyone at hand worth a word, the most wanted first. Friendship and
/// quarrels are not weighed here: that is the `Bonds` bias's whole job.
fn talk_partners(sim: &Sim, cx: &Ctx) -> Vec<(Id, i32)> {
    let (i, a, p, now) = (cx.i, cx.a, cx.p, cx.now);
    if now < a.last_chat + 115 {
        return Vec::new();
    }
    let peers = &sim.present[a.room];
    if peers.is_empty() {
        return Vec::new();
    }
    let offset = (draw(sim.s.seed, i, now + 1) as usize) % peers.len();
    let mut all: Vec<(Id, i32)> = peers
        .iter()
        .cycle()
        .skip(offset)
        .take(peers.len().min(8))
        .copied()
        .filter(|&j| i != j && sim.available(j))
        .map(|j| {
            let score = 48
                + p.social / 2
                + if a.trial.is_some_and(|t| t.source == j) {
                    22
                } else {
                    0
                }
                + p.community / 5
                + a.mood
                + a.bonds.get(&j).map_or(0, |b| b.trust / 2 + b.owed * 9)
                + (draw(sim.s.seed, j, now) % 40) as i32;
            (j, score)
        })
        .collect();
    // Later of equals first, as `max_by_key` always chose.
    all.reverse();
    all.sort_by_key(|x| std::cmp::Reverse(x.1));
    all
}

/// A small adventure or task, weighed beside the pastime.
struct Errands;
impl Provider for Errands {
    fn name(&self) -> &'static str {
        "errands"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        for (k, room, appeal) in sim.errand_offers(cx.i).into_iter().take(OFFERS) {
            out.add(
                Need::Play,
                Personal,
                room,
                45 + cx.noise + cx.a.mood + appeal,
                None,
            )
            .errand = Some(k);
        }
    }
}

/// An everyday chore: the floor, the dishes, the larder, a pot to borrow.
struct Chores;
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

/// The needs themselves: the longer one has gone unmet the more anything
/// that serves it is worth, and steeply so near the top. Food, sleep and
/// work keep their own clocks in their providers; this is what makes the
/// lonely seek company, the low seek play, and a dirty house get swept.
struct Urgency;
impl Bias for Urgency {
    fn name(&self) -> &'static str {
        "urgency"
    }
    fn nudge(&self, _: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        if cx.p.machine.is_some() {
            return 0;
        }
        match need_of(o) {
            n @ (Need::Company | Need::Play | Need::Order | Need::Ease) => {
                let u = cx.needs.of(n);
                u * u / 700
            }
            _ => 0,
        }
    }
}

/// Looking in on a neighbour: with hard weather forecast, or a cold snap on,
/// an able resident may call at the door of someone old, young or ill nearby.
struct Stormwatch;
impl Provider for Stormwatch {
    fn name(&self) -> &'static str {
        "stormwatch"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if cx.p.machine.is_some() || !(8..20).contains(&cx.hour) || sim.vulnerable(cx.i) {
            return;
        }
        let seed = sim.s.seed;
        let sp = storms::spell_ahead(seed, cx.now, 1440).or_else(|| {
            storms::spell_at(seed, cx.now).filter(|s| s.kind == storms::SpellKind::ColdSnap)
        });
        let Some(sp) = sp else { return };
        let day = cx.now / 1440;
        // Not everyone turns out, and each has one neighbour in mind for the day.
        if draw(seed, 8920 + cx.i, day) % 3 != 0 {
            return;
        }
        let ward = sim
            .active_residents()
            .filter(|q| {
                q.id != cx.i
                    && q.machine.is_none()
                    && q.home != cx.home
                    && sim.vulnerable(q.id)
                    && sim.s.data.district(q.home) == cx.local
                    && sim.get(q.id).room == q.home
            })
            .map(|q| q.id)
            .min_by_key(|&j| draw(seed, 8921 + cx.i * 131 + j, day));
        if let Some(j) = ward {
            // Their home is private to their household, so the call is made
            // at the doorstep, as a neighbour knocking to borrow a pot does.
            // Aiming at the home itself left every caller with no permitted
            // route; the old aim is kept only for the test that measures that.
            let home = sim.s.data.people[j].home;
            let door = if sim.skip_unroutable {
                sim.s.data.rooms[home].parent
            } else {
                home
            };
            if cx.a.room != door
                && (!sim.skip_unroutable || sim.s.data.route_for(cx.i, cx.a.room, door).is_some())
            {
                out.add(
                    Need::Company,
                    Personal,
                    door,
                    48 + cx.noise + 8 * sp.severity,
                    None,
                );
            }
        }
    }
}

/// A daylight outing to a habitat with a group currently in view.
struct Wildwatch;
impl Provider for Wildwatch {
    fn name(&self) -> &'static str {
        ecology::WILDWATCH
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if cx.p.machine.is_some()
            || cx.a.wildwatch_day == Some(cx.now / 1440)
            || !(9..16).contains(&cx.hour)
            || sim.vulnerable(cx.i)
            || (draw(sim.s.seed, 9350 + cx.i, cx.now / 1440) % 5 != 0 && cx.needs.play < 65)
            || storms::spell_at(sim.s.seed, cx.now).is_some()
        {
            return;
        }
        let data = &sim.s.data;
        for &site in sim.wildlife_habitats() {
            let room = site.room;
            if room == cx.a.room
                || data.district(room) != cx.local
                || !matches!(
                    sim.wildlife_visibility(site),
                    ecology::Visibility::Visible(_)
                )
            {
                continue;
            }
            let Some(path) = data.route_for(cx.i, cx.a.room, room) else {
                continue;
            };
            if site.fauna == ecology::Fauna::Shoals {
                let harbor = data.rooms[room].parent;
                if !sim.boat_free_at(harbor)
                    || sim.rough_water(room, sim.ready_boat_for(harbor, true))
                {
                    continue;
                }
            }
            let recent = sim
                .s
                .ecology
                .notable
                .is_some_and(|(k, day)| k == site.fauna as u8 && cx.now / 1440 <= day + 1);
            let walk = 4 * path.len() as i32;
            out.add_walked(
                Need::Play,
                Personal,
                room,
                67 + cx.noise + 18 * i32::from(recent),
                None,
                WALK,
                walk,
            );
        }
    }
}

struct MeadowHunt;
impl Provider for MeadowHunt {
    fn name(&self) -> &'static str {
        ecology::hunting::HUNT
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((room, walk)) = sim.hunt_offer(cx.i) {
            out.add_walked(
                Need::Purpose,
                Personal,
                room,
                132,
                None,
                WALK,
                walk as i32 / 3,
            );
        }
    }
}

/// A broken tool of their own: the word with the one resident they chose to
/// ask to repair it, or the walk to that resident's workshop, and later the
/// walk back to collect it (`workshop.rs`). Worth leaving an ordinary shift
/// for, never a meal that is due or the night's sleep.
struct Mending;
impl Provider for Mending {
    fn name(&self) -> &'static str {
        crate::workshop::REPAIR
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let a = cx.a;
        if cx.bedtime || a.hunger >= 300 || a.fatigue >= 900 {
            return;
        }
        if let Some((act, room, repairer)) = sim.repair_errand(cx.i) {
            out.add(Need::Purpose, act, room, 200, Some(repairer));
        }
    }
}

/// Hard weather on the way or overhead. With a spell forecast, the errands
/// that stock the larder and a word with the neighbours are worth more; once
/// it breaks, nobody goes out of doors or over the water who need not, and
/// home and company are where to be.
struct Foreboding;
impl Bias for Foreboding {
    fn name(&self) -> &'static str {
        "weather"
    }
    fn nudge(&self, sim: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        if cx.p.machine.is_some() {
            return 0;
        }
        let seed = sim.s.seed;
        if let Some(sp) = storms::spell_at(seed, cx.now) {
            let cold = sp.kind == storms::SpellKind::ColdSnap;
            let out = sim.s.data.rooms[o.to].outdoor;
            let mut d = 0;
            if out {
                d -= if cold { 8 } else { 14 } * sp.severity;
            }
            if !cold && sim.s.data.district(o.to) != cx.local {
                d -= 10 * sp.severity;
            }
            if o.to == cx.home && matches!(o.act, Rest | Sleep | Eat) {
                d += 4 * sp.severity;
            }
            if !out && matches!(o.act, Talk | Assist) {
                d += 3 * sp.severity;
            }
            return d;
        }
        if let Some(sp) = storms::spell_ahead(seed, cx.now, 1440) {
            if o.errand.is_some() {
                return 5 * sp.severity;
            }
            if matches!(o.act, Talk | Assist) && o.peer.is_some() {
                return 3 * sp.severity;
            }
            if sim.s.data.district(o.to) != cx.local && !matches!(o.act, Work) {
                return -4 * sp.severity;
            }
        }
        0
    }
}

/// The small plan: the next step of the agenda is worth more than a fresh idea.
struct Agenda;
impl Bias for Agenda {
    fn name(&self) -> &'static str {
        "plan"
    }
    fn nudge(&self, _: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        match cx.a.agenda.first() {
            Some(s) if cx.now < cx.a.agenda_since + AGENDA_MINUTES && is_step(s, o) => 15,
            _ => 0,
        }
    }
}

fn is_step(s: &Step, o: &Plan) -> bool {
    // A shift is a shift, at the bench or the far site.
    s.act == o.act && (s.to == o.to || o.act == Work)
}

/// Who the resident is: the sociable lean to company, the dutiful to work
/// and the home. Small, so it tips close calls and never overrules the body.
struct Temperament;
impl Bias for Temperament {
    fn name(&self) -> &'static str {
        "temperament"
    }
    fn nudge(&self, _: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        if cx.p.machine.is_some() {
            return 0;
        }
        let lean = |trait_: i32| ((trait_ - 50) / 8).clamp(-6, 6);
        match need_of(o) {
            Need::Company => lean(cx.p.social),
            Need::Purpose => lean(cx.p.duty),
            Need::Order => lean(cx.p.community),
            _ => 0,
        }
    }
}

/// Whom the option is with: a friend is worth going to, an open quarrel is not.
struct Bonds;
impl Bias for Bonds {
    fn name(&self) -> &'static str {
        "bond"
    }
    fn nudge(&self, sim: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        let Some((j, b)) = o.peer.and_then(|j| Some((j, cx.a.bonds.get(&j)?))) else {
            return 0;
        };
        let talk = o.act == Talk;
        // A friend is sought out for a word as well as for a visit.
        let fond = if talk && b.friends.is_some() { 14 } else { 0 };
        // Returning a favor is how a quarrel gets mended; only idle talk shies
        // from it, until the one choosing is ready to make it up.
        if b.rift.is_some() && talk {
            let repair = if sim.ready(cx.i, j) {
                // Once ready, a resident who values community makes room for
                // the apology when the other person is there to hear it.
                45 + (cx.p.community - 55).max(0) * 3
            } else {
                -90
            };
            fond - 8 + repair
        } else if b.friends.is_some() {
            fond + 6
        } else {
            (b.trust / 20).clamp(-4, 4)
        }
    }
}

/// What the resident privately makes of others: respect draws them to
/// company, and a feud keeps them from the other and from any room they are in.
struct Standing;
impl Bias for Standing {
    fn name(&self) -> &'static str {
        "standing"
    }
    fn nudge(&self, sim: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        let mut d = 0;
        if let Some(b) = o.peer.and_then(|j| cx.a.bonds.get(&j)) {
            d += (b.respect / 8).clamp(-5, 5);
            if b.feud.is_some() {
                d -= 40;
            }
        }
        if o.to != cx.a.room
            && cx
                .a
                .bonds
                .iter()
                .any(|(k, b)| b.feud.is_some() && Some(*k) != o.peer && sim.get(*k).room == o.to)
        {
            d -= 12;
        }
        d
    }
}

/// What the resident remembers: turned back at the ferry by wind within the
/// day, they are slow to set out across the water again.
struct Memory;
impl Bias for Memory {
    fn name(&self) -> &'static str {
        "memory"
    }
    fn nudge(&self, sim: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        let Some((_, when)) = cx.a.turned_back else {
            return 0;
        };
        if cx.now >= when + 1440
            || matches!(o.act, Eat | Sleep | Rest)
            || sim.s.data.district(o.to) == cx.local
            || sim.ferry_leg(cx.i, cx.a.room, o.to).is_none()
        {
            return 0;
        }
        -15
    }
}

/// What the resident already meant to do: carrying on is worth a little more
/// than starting something else, so a close rival does not pull them off it.
/// The island's memory of a place: residents drift toward where good things
/// happened and shy from where bad ones did. Necessities ignore it.
struct Lore;
impl Bias for Lore {
    fn name(&self) -> &'static str {
        "history"
    }
    fn nudge(&self, sim: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        if cx.p.machine.is_some() || matches!(o.act, Eat | Sleep | Rest) {
            return 0;
        }
        let standing = sim.s.history.standing(o.to, cx.now);
        // What befell this resident here themselves weighs as much as the island's talk.
        let own = sim.s.history.feeling(cx.i, o.to);
        let pull = (standing / 4).clamp(-6, 6) + (own / 5).clamp(-5, 5);
        // Duty goes where it must; only free time is swayed in full.
        match need_of(o) {
            Need::Company | Need::Play | Need::Ease => pull,
            _ => pull / 3,
        }
    }
}

struct Commitment;
impl Bias for Commitment {
    fn name(&self) -> &'static str {
        "commitment"
    }
    fn nudge(&self, _: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        match cx.a.intention {
            Some(g) if carries_on(&g, o, cx.now) => g.commitment,
            _ => 0,
        }
    }
}

fn carries_on(g: &Intention, o: &Plan, now: Minute) -> bool {
    // Sleep and meals end when the body says so, not when the will does.
    now < g.since + INTENT_MINUTES
        && g.act == o.act
        && g.to == o.to
        && g.need == need_of(o)
        && !matches!(g.need, Need::Food | Need::Sleep | Need::Upkeep)
}

impl Sim {
    /// The talk partner the decision core rates highest, bonds included.
    #[cfg(test)]
    pub(super) fn contact(&self, i: Id) -> Option<(Id, i32)> {
        let cx = self.context(i);
        talk_partners(self, &cx)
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
            service_out: waiting(service),
            counter_fallback: fallback.filter(|reason| {
                let skipped = match reason {
                    CounterFallback::BelievedClosed(k)
                    | CounterFallback::RunningLow(k)
                    | CounterFallback::RecentlyUnavailable(k)
                    | CounterFallback::SoldOut(k)
                    | CounterFallback::Shut(k) => *k,
                };
                skipped != service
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
        self.choose_with_company(i, None)
    }

    fn choose_with_company(
        &self,
        i: Id,
        company: Option<(Id, &[(Id, Id)])>,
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
        let cx = self.context(i);
        let (a, p, now) = (cx.a, cx.p, cx.now);
        let mut out = Offers {
            cx: &cx,
            provider: "",
            options: vec![],
        };
        for provider in PROVIDERS {
            out.provider = provider.name();
            provider.offer(self, &cx, &mut out);
        }
        out.provider = "friend visit";
        self.offer_visit(&cx, &mut out);
        if let Some(peer) = self.harbor_story_partner(i) {
            out.provider = "harbor account";
            out.add(
                Need::Company,
                Talk,
                a.room,
                105 + cx.p.social / 4,
                Some(peer),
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
                            .s
                            .data
                            .route_for(i, here, o.to)
                            .is_some_and(|path| !self.gangway_blocks_route(here, &path)))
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
        if let Some(w) = &mut options[chosen].why {
            w.passed_over_route = Some(first_passed);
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
            let home_bound = o.to == home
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
                    self.believed_wind(i, t)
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
        for next in self.s.data.route_for(i, from, to)? {
            if let Some(ferry) = self.s.data.ferry_between(at, next) {
                return Some((t, self.s.data.ferry_max_wind(ferry), at));
            }
            t += self.paced_minutes(i, self.leg_minutes(at, next));
            at = next;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_window_follows_hours() {
        let mut sim = Sim::new(42, VILLAGE);
        let resident = |name: &str| {
            sim.s
                .data
                .people
                .iter()
                .position(|p| p.name == name)
                .unwrap()
        };
        let keeper = resident("Ned Crane");
        let plain = resident("Bo Vale");
        let baker = resident("Hal Rice");
        assert_eq!(sim.s.data.people[plain].hours, [0; 3]);

        sim.s.clock.now = 2 * 60;
        assert!(sim.context(keeper).work > 0);
        assert_eq!(sim.workday(plain), (480, 480));
        assert!(!sim.on_shift(plain));
        sim.s.clock.now = 269;
        assert!(!sim.on_shift(baker));
        sim.s.clock.now = 270;
        assert!(sim.on_shift(baker));

        sim.s.clock.now = 10 * 60;
        assert!(sim.context(keeper).work <= 0);
        assert!(sim.context(plain).work > 0);
        sim.s.clock.now = 16 * 60;
        assert!(!sim.on_shift(plain));
        for day in [5, 6] {
            sim.s.clock.now = day * 1440 + 10 * 60;
            assert!(!sim.context(plain).workday);
            assert!(!sim.on_shift(plain));
            assert_eq!(sim.workday(plain), (540, 180));
        }
    }

    /// A resident due for bed, standing in the town's gathering room, whose
    /// home has just been closed to them: bed at home is the best option and
    /// has no permitted route. The decision takes the next best option it can
    /// reach, sinks the closed home below everything, and says so.
    #[test]
    fn an_unroutable_best_option_gives_way_to_the_next_best_reachable_one() {
        let mut sim = Sim::new(42, VILLAGE);
        // Ten at night: past the hours a pastime may outbid bed.
        sim.advance(22 * 60);
        let home = sim.s.data.people[0].home;
        let gather = sim.s.data.index.towns[sim.s.data.district(home)].gather;
        assert_ne!(home, gather);
        crate::tests::relocate(&mut sim, 0, gather);
        {
            let a = sim.edit(0);
            a.plan = None;
            a.workshop_task = None;
            a.hunger = 0;
            a.fatigue = 1100;
        }
        sim.s.data.rooms[home].restricted = Some(true);
        assert!(sim.s.data.route_for(0, gather, home).is_none());
        // Without the check, the closed home is the pick: the failure this fixes.
        sim.skip_unroutable = false;
        let blind = sim.choose(0).0;
        assert_eq!(blind.to, home, "bed at home is the best-scoring option");
        sim.skip_unroutable = true;
        let (plan, _, weighed, _) = sim.choose(0);
        assert_ne!(plan.to, home);
        assert!(plan.to == gather || sim.s.data.route_for(0, gather, plan.to).is_some());
        // It is the best of what is left: first among the options weighed.
        assert_eq!((weighed[0].act, weighed[0].to), (plan.act, plan.to));
        let why = plan.why.as_ref().unwrap().explain();
        let name = &sim.s.data.rooms[home].name;
        assert!(
            why.contains("unroutable: passed over") && why.contains(name.as_str()),
            "{why}"
        );
        // Sim::why reads the taken option back with the skip named.
        sim.edit(0).weighed = weighed;
        assert!(sim.why(0).unwrap().contains("unroutable"));
        // The passed-over option keeps its own account of why it lost, and
        // sinks below the option taken instead.
        let option = |act, to, score| Plan {
            why: Some(Reason::default()),
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act,
            to,
            peer: None,
            score,
        };
        let mut options = [option(Sleep, home, 300), option(Personal, gather, 50)];
        assert_eq!(sim.pass_over_unroutable(0, &mut options, 0), 1);
        assert!(options[0].score < options[1].score);
        let lost = options[0].why.as_ref().unwrap();
        assert!(
            lost.factors.iter().any(|f| f.0 == UNROUTABLE && f.1 < 0),
            "{lost:?}"
        );
        assert!(
            options[1]
                .why
                .as_ref()
                .unwrap()
                .explain()
                .contains("passed over sleep at")
        );
    }

    /// Diagnosis of "no permitted route", the island's most common failure:
    /// the seed-42 village for two days, each failure traced back to the
    /// decision that sent the resident (the `utility/choose` event logged at
    /// the same minute) and keyed by provider, act, destination and the
    /// destination's entry rule; a failure with no decision that minute came
    /// from a standing order (a workshop job or a queued step).
    ///
    /// What the code shows: the `stormwatch` provider, on the day before a
    /// storm or during a cold snap, sends a third of the able residents to
    /// look in on an old, young or ill neighbour by walking to that
    /// neighbour's home. Homes are private to their household
    /// (`Entry::Household`), so that walk never had a permitted route, and
    /// the resident retried it after each failure pause for as long as it
    /// stayed their best option. Stormwatch now aims at the doorstep (the
    /// home's parent room), as lending does. Any other provider that offers
    /// a place the resident cannot reach is passed over by `choose`.
    ///
    /// The run prints its breakdown (`-- --nocapture`) for both runs. The
    /// counts were not recorded here: this change was written without being
    /// able to run the suite, so the assertion compares the two runs, not
    /// fixed numbers.
    #[test]
    fn unroutable_failures_on_seed_42_fall_by_nine_tenths() {
        use std::collections::BTreeMap;
        let run = |skip: bool| {
            let mut sim = Sim::new(42, VILLAGE);
            sim.skip_unroutable = skip;
            let mut seen = 0;
            let mut last: Vec<Option<(Minute, Plan)>> = vec![None; sim.agents.len()];
            let mut causes: BTreeMap<String, usize> = BTreeMap::new();
            let mut failures = 0;
            for step in 1..=2 * 48 {
                sim.advance(step * 30);
                let d = &sim.s.data;
                let fresh: Vec<_> = sim.s.events.iter().filter(|e| e.id > seen).collect();
                if let Some(e) = fresh.first() {
                    assert_eq!(e.id, seen + 1, "events fell out of the log unread");
                }
                for e in fresh {
                    match (e.system.as_str(), e.kind.as_str(), &e.payload) {
                        ("utility", "choose", Payload::Decision(plan)) => {
                            last[e.actor] = Some((e.time, plan.clone()));
                        }
                        ("activity", "failed", _) if e.detail == "no permitted route" => {
                            failures += 1;
                            let from = if d.can_enter(e.actor, e.room) {
                                ""
                            } else {
                                ", from a room they may not enter"
                            };
                            let key = match &last[e.actor] {
                                Some((t, plan)) if *t == e.time => format!(
                                    "{} {:?} -> {} ({:?}){from}",
                                    plan.why.as_ref().map_or("?", |w| w.provider.as_str()),
                                    plan.act,
                                    d.rooms[plan.to].key,
                                    d.rooms[plan.to].rule()
                                ),
                                _ => format!("standing order{from}"),
                            };
                            *causes.entry(key).or_default() += 1;
                        }
                        _ => {}
                    }
                }
                seen = sim.s.stats.events;
            }
            (failures, causes)
        };
        let (before, without) = run(false);
        let (after, with) = run(true);
        println!("without the fallback: {before} 'no permitted route' failures");
        for (k, n) in &without {
            println!("  {n:5}  {k}");
        }
        println!("with the fallback: {after}");
        for (k, n) in &with {
            println!("  {n:5}  {k}");
        }
        assert!(
            before > 0,
            "the diagnosis found nothing to fix: {without:?}"
        );
        assert!(
            after * 10 <= before,
            "{before} failures fell only to {after}; left: {with:?}"
        );
    }
    #[test]
    fn every_option_explains_itself_and_an_intention_is_carried_on_or_dropped() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.advance(9 * 60);
        // Someone weighing the shift afresh: a resident already walking a
        // queued step towards it carries a standing order, not a choice.
        let i = (0..sim.agents.len())
            .find(|&i| sim.get(i).plan.is_none() && sim.choose(i).0.act == Work)
            .expect("someone works at nine");
        let (plan, _, weighed, _) = sim.choose(i);
        let why = plan.why.clone().unwrap();
        assert_eq!((why.provider.as_str(), why.need), ("work", Need::Purpose));
        assert!(weighed.iter().all(|o| o.why.is_some()));
        assert!(why.explain().starts_with("purpose"), "{}", why.explain());
        // Held as an intention, the same shift is carried on and worth more.
        sim.edit(i).intention = None;
        let bare = sim.choose(i).0.score;
        sim.intend(i, &plan);
        let held = sim.get(i).intention.unwrap();
        let again = sim.choose(i).0;
        let w = again.why.unwrap();
        assert!(w.committed && w.interrupted.is_none());
        assert_eq!(again.score, bare + held.commitment);
        // Hunger overrules it, and the reason says what was dropped.
        sim.edit(i).hunger = 420;
        let meal = sim.choose(i).0;
        assert_eq!(meal.act, Eat);
        assert_eq!(meal.why.unwrap().interrupted, Some(Need::Purpose));
    }
    #[test]
    fn kittiwake_weather_shift_changes_the_walk_to_the_ferry() {
        let mut staffed = Sim::new(42, VILLAGE);
        let mut closed = Sim::new(42, VILLAGE);
        let d = &staffed.s.data;
        let hut = crate::tests::room(d, "kitt-weather-hut");
        let landing = crate::tests::room(d, "kitt-landing");
        let ferry = crate::tests::room(d, "kitt-ferry");
        let bay = crate::tests::room(d, "bay-isle-pier");
        let observer = d.people.iter().find(|p| p.job == hut).unwrap().id;
        let passenger = d
            .people
            .iter()
            .find(|p| {
                p.machine.is_none()
                    && p.job != hut
                    && d.district(p.home) == d.district(landing)
                    && !staffed.ignores_bulletin(p.id)
            })
            .unwrap()
            .id;
        let plan = |act, to, score| Plan {
            act,
            to,
            score,
            why: None,
            packed: None,
            peer: None,
            errand: None,
            chore: None,
            visit: None,
        };

        crate::tests::relocate(&mut staffed, observer, hut);
        staffed.run_plan(observer, plan(Work, hut, 0));
        let report_time = staffed.get(observer).end;
        staffed.advance(report_time - 1);
        assert!(!staffed.kittiwake_outlook_current());
        staffed.advance(report_time);
        closed.advance(report_time);
        assert!(staffed.kittiwake_outlook_current());
        assert!(!closed.kittiwake_outlook_current());
        assert!(staffed.s.events.iter().any(|e| e.actor == observer
            && e.room == hut
            && e.time == report_time
            && matches!(e.payload, Payload::FerryOutlookPosted)));

        for sim in [&mut staffed, &mut closed] {
            sim.s.data.climate.wind_min = 90;
            sim.s.data.climate.wind_max = 90;
            sim.s.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 0;
            crate::tests::relocate(sim, passenger, landing);
            let mut options = [plan(Personal, bay, 50), plan(Rest, landing, 10)];
            sim.heed_bulletin(passenger, &mut options);
            let chosen = options.into_iter().max_by_key(|p| p.score).unwrap();
            sim.run_plan(passenger, chosen);
        }
        assert_eq!(staffed.get(passenger).act, Rest);
        assert_eq!(staffed.get(passenger).room, landing);
        assert_eq!(closed.get(passenger).act, Travel);
        assert_eq!(closed.get(passenger).target, ferry);
    }

    #[test]
    fn a_forecast_gale_keeps_a_resident_ashore_and_sends_a_visitor_home() {
        let mut sim = Sim::new(42, VILLAGE);
        let ferry = crate::tests::room(&sim.s.data, "bay-ferry");
        sim.s.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 0;
        let home = sim.s.data.people[0].home;
        let local = sim.s.data.district(home);
        let away = sim
            .s
            .data
            .index
            .towns
            .iter()
            .position(|t| sim.s.data.district(t.gather) != local)
            .map(|k| sim.s.data.index.towns[k].gather)
            .unwrap();
        crate::tests::relocate(&mut sim, 0, away);
        {
            let a = sim.edit(0);
            a.hunger = 0;
            a.fatigue = 700;
            a.mood = 200;
        }
        // The bulletin cannot promise calm against a ferry that sails in no wind.
        let option = |act, to| Plan {
            why: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act,
            to,
            peer: None,
            score: 0,
        };
        let mut options = [option(Rest, home), option(Personal, away)];
        let (wind, limit) = sim.heed_bulletin(0, &mut options).unwrap();
        assert!(wind > limit);
        assert_eq!(
            options[0].score, 60,
            "the one at the far shore hurries home"
        );
        // A resident ashore at home does not cross for pleasure.
        let mut ashore = Sim::new(42, VILLAGE);
        ashore.s.data.rooms[ferry]
            .ferry
            .as_mut()
            .unwrap()
            .max_wind_kmh = 0;
        let mut options = [option(Personal, away), option(Rest, home)];
        assert!(ashore.heed_bulletin(0, &mut options).is_some());
        assert_eq!(options[0].score, -70);
        assert_eq!(options[1].score, 0);
        // A hungry visitor is not sent home by the same bulletin.
        sim.edit(0).hunger = 400;
        let mut options = [option(Rest, home)];
        assert!(sim.heed_bulletin(0, &mut options).is_none());
        // Where the ferry sails in any wind the bulletin changes nothing.
        let mut calm = Sim::new(42, VILLAGE);
        crate::tests::relocate(&mut calm, 0, away);
        calm.edit(0).hunger = 0;
        assert!(calm.choose(0).3.is_none());
    }
    #[test]
    fn favorite_meal_changes_the_real_portion_and_falls_back_if_it_is_gone() {
        fn stocked() -> (Sim, Id, Id, Id, Id) {
            let mut sim = Sim::new(42, VILLAGE);
            let ada = sim
                .s
                .data
                .people
                .iter()
                .position(|p| p.name == "Ada Cho")
                .unwrap();
            let home = sim.s.data.people[ada].home;
            let larder = sim.larder(home).unwrap();
            let favorite = sim.s.data.item_id("berry-flatbread").unwrap();
            let other = sim.s.data.item_id("fish-porridge").unwrap();
            assert!(sim.s.data.items[other].hunger > sim.s.data.items[favorite].hunger);
            sim.s.container_inventory[larder][favorite].count = 1;
            sim.s.container_inventory[larder][other].count = 1;
            crate::tests::relocate(&mut sim, ada, home);
            sim.edit(ada).hunger = 430;
            (sim, ada, larder, favorite, other)
        }

        let (mut sim, ada, larder, favorite, other) = stocked();
        let plan = sim.choose(ada).0;
        assert_eq!((plan.act, plan.packed), (Eat, Some(favorite)));
        sim.run_plan(ada, plan);
        assert_eq!(sim.s.container_inventory[larder][favorite].count, 0);
        sim.advance(sim.get(ada).end);
        assert!(sim.state().events.iter().any(|e| e.actor == ada
            && matches!(e.payload, Payload::Item { item, quantity: 1, used: true, .. } if item == favorite)
            && e.detail.contains("favorite")));

        let (mut control, ada, _, favorite, other_control) = stocked();
        control.s.data.people[ada].favorite_meal = None;
        assert_eq!(control.choose(ada).0.packed, Some(other_control));

        let (mut depleted, ada, larder, _, _) = stocked();
        let plan = depleted.choose(ada).0;
        depleted.s.container_inventory[larder][favorite].count = 0;
        assert_eq!(depleted.choose(ada).0.packed, Some(other));
        // The last favorite was eaten while Ada was still heading to the table.
        depleted.run_plan(ada, plan);
        assert_eq!(depleted.s.container_inventory[larder][favorite].count, 0);
        assert_eq!(depleted.s.container_inventory[larder][other].count, 0);
        depleted.advance(depleted.get(ada).end);
        assert!(depleted.state().events.iter().any(|e| e.actor == ada
            && matches!(e.payload, Payload::Item { item, quantity: 1, used: true, .. } if item == other)
            && !e.detail.contains("favorite")));
    }

    #[test]
    fn packed_food_does_not_pull_a_hungry_visitor_across_the_ferry() {
        let mut sim = Sim::new(42, VILLAGE);
        let data = &sim.s.data;
        let local = data.index.towns[data.district(data.people[0].home)].visit;
        let room = data.index.towns[local].gather;
        let meal = data
            .items
            .iter()
            .position(|m| m.category == "meal")
            .unwrap();
        crate::tests::relocate(&mut sim, 0, room);
        let a = sim.edit(0);
        a.inventory[meal].count = 1;
        a.hunger = 390;
        let plan = sim.choose(0).0;
        assert_eq!(plan.act, Eat);
        assert_eq!(plan.to, room);
        assert_eq!(plan.packed, Some(meal));
        sim.run_plan(0, plan);
        let end = sim.get(0).end;
        sim.advance(end);
        assert_eq!(sim.get(0).inventory[meal].count, 0);
        assert!(
            sim.state()
                .events
                .iter()
                .any(|e| e.actor == 0 && e.room == room && e.kind == "use")
        );
    }
    #[test]
    fn a_portion_in_hand_is_the_only_meal_its_carrier_is_offered() {
        // A portion in hand cancels the counter offer. Offering the counter
        // beside it was measured on this tree: the seed-42 month went from 6
        // unmet hunger checks to 14 and the year from 247 checks and 98 episodes
        // to 391 and 160, with 1,783 more ferry departures suspended by wind,
        // while the portion was still spent mid-morning at hunger 238 against a
        // line of 430 and every check landed on a day with no portion wrapped
        // yet. See docs/investigations/hunger-counter-2026-12-17.md.
        let mut sim = Sim::new(42, VILLAGE);
        let (meal, relief, overnight) = {
            let data = &sim.s.data;
            let meal = data
                .items
                .iter()
                .enumerate()
                .filter(|(_, m)| m.category == "meal")
                .max_by_key(|(_, m)| m.hunger)
                .unwrap()
                .0;
            let body = &data.bodies[data.people[0].body];
            let town = &data.index.towns[data.district(data.people[0].home)];
            (
                meal,
                data.items[meal].hunger,
                (body.sleep / 3 + data.objects[town.primary].minutes) as i64,
            )
        };
        // An evening that already owes a breakfast: the full portion in hand is
        // a minute short of being due, while a counter meal across the night is.
        let hunger = (0..relief)
            .rev()
            .find(|&h| i64::from(h) + overnight > 430)
            .expect("an evening that owes a breakfast");
        let room = sim.get(0).room;
        {
            let a = sim.edit(0);
            a.inventory.fill(ItemStack::default());
            a.inventory[meal].count = 1;
            (a.hunger, a.fatigue, a.strain, a.cold, a.mood) = (hunger, 0, 0, 0, 0);
        }
        let (plan, trace, _, _) = sim.choose(0);
        assert_eq!(
            (plan.act, plan.packed, plan.to),
            (Eat, Some(meal), room),
            "{trace}"
        );
        assert_eq!(
            trace.matches("act: Eat").count(),
            1,
            "a portion in hand leaves the counter off the offer: {trace}"
        );
        // Empty the same hands and the breakfast the evening owes is offered.
        sim.edit(0).inventory.fill(ItemStack::default());
        let (plan, trace, _, _) = sim.choose(0);
        assert_eq!((plan.act, plan.packed), (Eat, None), "{trace}");
        assert_ne!(plan.to, room, "{trace}");
        assert_eq!(trace.matches("act: Eat").count(), 1, "{trace}");
    }
    #[test]
    fn lunch_from_an_owned_bag_uses_no_service_even_at_an_empty_counter() {
        let (mut s, mut people) = Sim::initial_state(42, VILLAGE);
        let counter = s.data.index.towns[0].primary;
        let room = s.data.objects[counter].room;
        s.stock[counter] = 0;
        let bag = s
            .data
            .containers
            .iter()
            .position(|c| c.owner == Some(0))
            .unwrap();
        let meal = s
            .data
            .items
            .iter()
            .position(|m| m.key == "pantry-bread")
            .unwrap();
        let relief = s.data.items[meal].hunger;
        s.container_inventory[bag][meal].count = 1;
        people[0].room = room;
        people[0].target = room;
        people[0].hunger = 390;
        let mut sim = Sim::restore(s, people).unwrap();
        let plan = sim.choose(0).0;
        assert_eq!(plan.packed, Some(meal));
        assert!(sim.reason(0, &plan).is_empty());
        sim.run_plan(0, plan);
        assert_eq!(sim.container_item_count(bag, meal), Some(0));
        assert_eq!(sim.get(0).seat, None);
        let (s, people) = sim.snapshot();
        let mut sim = Sim::restore(s, people).unwrap();
        assert_eq!(sim.occupied_seats()[counter], 0);
        sim.advance(25);
        assert_eq!(sim.get(0).inventory[meal].count, 0);
        assert_eq!(sim.get(0).hunger, 390 + 25 - relief);
        assert_eq!(sim.state().stock[counter], 0);
        assert!(sim.state().events.iter().any(|e| e.actor == 0
            && matches!(
                e.payload,
                Payload::Activity {
                    act: Eat,
                    object: None,
                    ..
                }
            )));
        sim.check();
    }
    #[test]
    fn distant_stock_does_not_change_a_private_meal_decision() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.edit(0).hunger = 390;
        let first = sim.choose(0).0;
        let counter = sim.s.data.counter(first.to);
        sim.s.stock[counter] = 0;
        assert_eq!(sim.choose(0).0.to, first.to);
        crate::tests::relocate(&mut sim, 0, first.to);
        assert_ne!(sim.choose(0).0.to, first.to);
    }
    /// Every room the resident may stand in away from home, with the minutes
    /// home and the minutes to the farther of the two counters of its town.
    fn home_meal_rooms(sim: &Sim, i: Id) -> Vec<(Id, Minute, Minute)> {
        let d = &sim.s.data;
        let home = d.people[i].home;
        (0..d.rooms.len())
            .filter(|&r| {
                r != home
                    && d.can_enter(i, r)
                    && !matches!(d.rooms[r].portal, Portal::Sea)
                    && d.route_for(i, r, home).is_some()
            })
            .filter_map(|r| {
                let town = &d.index.towns[d.district(r)];
                let mut counter = 0;
                for k in [town.primary, town.backup] {
                    d.route_for(i, r, d.objects[k].room)?;
                    counter = counter.max(sim.travel_minutes(i, r, d.objects[k].room));
                }
                Some((r, sim.travel_minutes(i, r, home), counter))
            })
            .collect()
    }

    /// The room nearest the resident's home, a short walk from the door.
    fn home_meal_near(sim: &Sim, i: Id) -> Id {
        home_meal_rooms(sim, i)
            .into_iter()
            .filter(|&(_, home, _)| home <= 30)
            .min_by_key(|&(r, home, _)| (home, r))
            .expect("a room a short walk from home")
            .0
    }

    /// A room far from home with both counters much nearer: the resident's own
    /// workplace where it lies that far out, else the room that is farthest.
    fn home_meal_far(sim: &Sim, i: Id) -> Id {
        let rooms = home_meal_rooms(sim, i);
        let job = sim.s.data.people[i].job;
        let far = |x: &&(Id, Minute, Minute)| x.1 >= x.2 + 90;
        rooms
            .iter()
            .find(|x| x.0 == job && far(x))
            .or_else(|| {
                rooms
                    .iter()
                    .filter(far)
                    .max_by_key(|x| (x.1 - x.2, std::cmp::Reverse(x.0)))
            })
            .expect("a room far from home with a counter near")
            .0
    }

    /// Seed 42 with the first resident who keeps a larder stood in the room
    /// `pick` finds for them: hungry enough that a meal is due, otherwise at
    /// ease, empty-handed, and with one cooked dish in the larder if `stocked`.
    fn home_meal_scene(stocked: bool, pick: fn(&Sim, Id) -> Id) -> (Sim, Id, Id) {
        let scout = Sim::new(42, VILLAGE);
        let i = (0..scout.agents.len())
            .find(|&i| {
                let p = &scout.s.data.people[i];
                p.machine.is_none() && scout.larder(p.home).is_some()
            })
            .expect("a resident who keeps a larder");
        let room = pick(&scout, i);
        let (mut s, mut people) = Sim::initial_state(42, VILLAGE);
        let larder = s.data.index.larders[s.data.people[i].home].unwrap();
        let meal = s
            .data
            .items
            .iter()
            .position(|m| m.category == "meal")
            .unwrap();
        s.container_inventory[larder][meal].count = usize::from(stocked);
        let a = &mut people[i];
        a.room = room;
        a.target = room;
        a.inventory.fill(ItemStack::default());
        (a.hunger, a.fatigue, a.strain, a.cold, a.mood) = (390, 0, 0, 0, 0);
        (Sim::restore(s, people).unwrap(), i, meal)
    }

    /// What a named factor moved an option by, or 0 where it is not listed.
    fn home_meal_factor(o: &Plan, name: &str) -> i32 {
        let why = o.why.as_ref().unwrap();
        why.factors
            .iter()
            .filter(|f| f.0 == name)
            .map(|f| f.1)
            .sum()
    }

    #[test]
    fn home_meal_close_to_home_beats_the_cafe_at_supper() {
        let (mut sim, i, meal) = home_meal_scene(true, home_meal_near);
        sim.s.clock.now = 18 * 60 + 30;
        let home = sim.s.data.people[i].home;
        let (plan, trace, weighed, _) = sim.choose(i);
        assert_eq!(
            (plan.act, plan.to, plan.packed),
            (Eat, home, Some(meal)),
            "{trace}"
        );
        assert!(home_meal_factor(&plan, WALK_HOME) < 0, "{trace}");
        // The counter was weighed beside it, and lost by eating out at supper.
        let counter = weighed
            .iter()
            .find(|o| o.act == Eat && o.packed.is_none())
            .unwrap_or_else(|| panic!("the counter is still offered: {trace}"));
        assert!(sim.s.data.index.counters[counter.to].is_some(), "{trace}");
        assert_eq!(home_meal_factor(counter, EATING_OUT), -22, "{trace}");
        assert_eq!(trace.matches("act: Eat").count(), 2, "{trace}");
        // Someone of the household at the table is worth a little more.
        let family = sim.s.data.people.iter().any(|q| {
            q.id != i && q.home == home && q.machine.is_none() && sim.get(q.id).room == home
        });
        assert_eq!(
            home_meal_factor(&plan, FAMILY_TABLE),
            if family { FAMILY } else { 0 },
            "{trace}"
        );
        // Named on the reason a reader is shown.
        let told = plan.why.as_ref().unwrap().explain();
        assert!(told.contains(WALK_HOME), "{told}");
    }

    #[test]
    fn home_meal_workday_lunch_near_work_goes_to_the_counter() {
        let (mut sim, i, meal) = home_meal_scene(true, home_meal_far);
        sim.s.clock.now = 12 * 60 + 30;
        assert!(sim.s.clock.now / 1440 % 7 < 5, "a workday");
        let home = sim.s.data.people[i].home;
        let (plan, trace, weighed, _) = sim.choose(i);
        assert_eq!((plan.act, plan.packed), (Eat, None), "{trace}");
        assert_ne!(plan.to, home, "{trace}");
        assert!(sim.s.data.index.counters[plan.to].is_some(), "{trace}");
        // A meal near work at midday is the habit: eating out costs least.
        assert_eq!(home_meal_factor(&plan, EATING_OUT), -4, "{trace}");
        // The larder was weighed too, and lost by the long walk to it.
        let larder = weighed
            .iter()
            .find(|o| o.act == Eat && o.to == home)
            .unwrap_or_else(|| panic!("the home meal is offered: {trace}"));
        assert_eq!(larder.packed, Some(meal), "{trace}");
        assert!(
            home_meal_factor(larder, WALK_HOME) < home_meal_factor(&plan, WALK) - 4,
            "{trace}"
        );
    }

    #[test]
    fn home_meal_empty_larder_still_offers_the_counter() {
        let (mut sim, i, _) = home_meal_scene(false, home_meal_near);
        sim.s.clock.now = 18 * 60 + 30;
        let (plan, trace, _, _) = sim.choose(i);
        assert_eq!((plan.act, plan.packed), (Eat, None), "{trace}");
        assert!(sim.s.data.index.counters[plan.to].is_some(), "{trace}");
        assert_eq!(trace.matches("act: Eat").count(), 1, "{trace}");
        // With nothing at home to weigh it against, the counter is worth what
        // it always was: its costs are named, and appetite carries them.
        assert_eq!(home_meal_factor(&plan, EATING_OUT), -22, "{trace}");
        let flat = if sim.get(i).room == plan.to { 0 } else { -6 };
        assert_eq!(
            [WALK, EATING_OUT, APPETITE]
                .iter()
                .map(|name| home_meal_factor(&plan, name))
                .sum::<i32>(),
            flat,
            "{trace}"
        );
        // A meal that is due still beats everything else on offer.
        assert!(plan.why.as_ref().unwrap().base >= 390 / 2 + 250, "{trace}");
    }

    /// A resident at home on a workday at `hour`, the larder empty, the
    /// groceries for every cook chore in the cupboard, the house clean.
    fn home_meal_cook_scene(hour: u64, hunger: i32) -> (Sim, Id) {
        let (mut sim, i, _) = home_meal_scene(false, |sim, i| sim.s.data.people[i].home);
        let home = sim.s.data.people[i].home;
        let cupboard = sim.cupboard(home).expect("a cupboard for the groceries");
        let wanted: Vec<(Id, usize)> = sim
            .s
            .data
            .chores
            .iter()
            .filter(|c| c.kind == "cook")
            .flat_map(|c| c.consumes.iter().map(|x| (x.item_id, x.count)))
            .collect();
        for (item, count) in wanted {
            let slot = &mut sim.s.container_inventory[cupboard][item];
            slot.count = slot.count.max(count + 2);
        }
        sim.s.upkeep.remove(&home);
        sim.s.clock.now = hour * 60;
        sim.edit(i).hunger = hunger;
        (sim, i)
    }

    #[test]
    fn home_meal_cook_before_supper_with_empty_larder() {
        let (sim, i) = home_meal_cook_scene(17, 200);
        assert!(sim.s.clock.now / 1440 % 7 < 5, "a workday");
        let home = sim.s.data.people[i].home;
        assert_eq!(sim.meals_ready(home), 0);
        let (plan, trace, _, _) = sim.choose(i);
        let k = plan
            .chore
            .unwrap_or_else(|| panic!("a chore was chosen: {trace}"));
        assert_eq!(sim.s.data.chores[k].kind, "cook", "{trace}");
        assert_eq!(plan.to, home, "{trace}");
    }

    #[test]
    fn home_meal_cook_does_not_beat_a_due_meal() {
        let (sim, i) = home_meal_cook_scene(17, 420);
        let (plan, trace, _, _) = sim.choose(i);
        assert_eq!(plan.act, Eat, "{trace}");
        assert!(plan.chore.is_none(), "{trace}");
    }

    #[test]
    fn home_meal_walked_home_is_taken_from_the_larder() {
        let (mut sim, i, meal) = home_meal_scene(true, home_meal_near);
        let home = sim.s.data.people[i].home;
        let larder = sim.larder(home).unwrap();
        let (plan, trace, _, _) = sim.choose(i);
        assert_eq!(
            (plan.act, plan.to, plan.packed),
            (Eat, home, Some(meal)),
            "{trace}"
        );
        sim.run_plan(i, plan);
        // The walk home, leg by leg, then the meal itself.
        for _ in 0..40 {
            if sim.get(i).hunger < 390 {
                break;
            }
            let end = sim.get(i).end;
            sim.advance(end);
        }
        assert_eq!(sim.get(i).room, home);
        assert_eq!(sim.container_item_count(larder, meal), Some(0));
        assert_eq!(sim.get(i).inventory[meal].count, 0);
        assert!(sim.get(i).hunger < 390, "the meal was eaten at home");
    }

    #[test]
    fn a_counter_meal_can_win_against_sleep_to_cover_a_long_morning_walk() {
        // Recreate a choice the year-scale experiment produced at the Reach counter.
        let mut sim = Sim::new(42, VILLAGE);
        let resident = 65;
        let room = sim
            .s
            .data
            .objects
            .iter()
            .find(|counter| counter.key == "reach-main")
            .unwrap()
            .room;
        sim.s.clock.now = 4363;
        crate::tests::relocate(&mut sim, resident, room);
        let agent = sim.edit(resident);
        agent.inventory.fill(ItemStack::default());
        agent.fatigue = 1039;
        agent.hunger = 165;
        let (plan, trace, _, _) = sim.choose(resident);
        assert_eq!(
            (plan.act, plan.to, plan.packed),
            (Eat, room, None),
            "{trace}"
        );

        sim.edit(resident).hunger = 0;
        assert_eq!(sim.choose(resident).0.act, Sleep);
    }

    #[test]
    fn missed_counters_are_private_and_expire() {
        let mut sim = Sim::new(42, VILLAGE);
        let town = &sim.s.data.index.towns[0];
        let (main, backup) = (town.primary, town.backup);
        let now = sim.s.clock.now;
        sim.edit(0).hunger = 900;
        sim.edit(0).inventory.fill(ItemStack::default());
        for k in [main, backup] {
            sim.edit(0).retry_meal.insert(k, now + 100);
        }
        assert_ne!(sim.choose(0).0.act, Eat);
        assert!(sim.get(1).retry_meal.is_empty());
        sim.s.clock.now += 100;
        assert_eq!(sim.choose(0).0.act, Eat);
    }
    #[test]
    fn meal_and_work_plans_respond_to_local_supply() {
        let mut sim = Sim::new(42, VILLAGE);
        let town = &sim.s.data.index.towns[0];
        let primary = town.primary;
        let backup = town.backup;
        let sim_room = sim.s.data.objects[primary].room;
        crate::tests::relocate(&mut sim, 0, sim_room);
        sim.s.stock[primary] = 0;
        sim.s.stock[backup] = 1;
        sim.edit(0).hunger = 430;
        let (meal, _, _, _) = sim.choose(0);
        assert_eq!(meal.act, Eat);
        assert_eq!(meal.to, sim.s.data.objects[backup].room);
        sim.s.stock[primary] = 20;
        sim.s.stock[backup] = 100;
        let (meal, _, _, _) = sim.choose(0);
        assert_eq!(meal.act, Eat);
        assert_eq!(meal.to, sim.s.data.objects[backup].room);

        let fish = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.name == "groundfish")
            .unwrap();
        let work = sim.s.data.resources[fish].work;
        sim.s.data.people[0].job = work;
        sim.s.data.resolve().unwrap();
        sim.s.clock.now = 600;
        sim.s.stock[primary] = 0;
        {
            let agent = sim.edit(0);
            agent.hunger = 0;
            agent.fatigue = 0;
            agent.strain = 0;
            agent.cold = 0;
            agent.mood = 0;
        }
        assert_eq!(sim.choose(0).0.act, Work);
        sim.s.resources[fish].source = sim.s.data.resources[fish].limit / 4;
        assert_ne!(sim.choose(0).0.act, Work);

        let water = sim
            .s
            .data
            .resources
            .iter()
            .position(|r| r.name == "spring water")
            .unwrap();
        let water_work = sim.s.data.resources[water].work;
        sim.s.data.people[0].job = water_work;
        sim.s.data.resolve().unwrap();
        sim.s.resources[water].stored = sim.s.data.resources[water].storage_capacity.unwrap();
        assert_ne!(sim.choose(0).0.act, Work);
    }

    /// Put resident 0 on the job that harvests `key` and weigh a shift there
    /// with the `Restraint` bias alone.
    fn scarcity_work_nudge(sim: &mut Sim, key: &str) -> i32 {
        let job = sim
            .s
            .data
            .resources
            .iter()
            .find(|r| r.key == key)
            .unwrap()
            .work;
        sim.s.data.people[0].job = job;
        sim.s.data.resolve().unwrap();
        let cx = sim.context(0);
        assert!(cx.p.machine.is_none());
        let shift = Plan {
            why: None,
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act: Work,
            to: job,
            peer: None,
            score: 0,
        };
        Restraint.nudge(&*sim, &cx, &shift)
    }

    fn scarcity_talk_nudge(sim: &Sim) -> i32 {
        let cx = sim.context(0);
        let why = Reason {
            need: Need::Company,
            ..Reason::default()
        };
        let talk = Plan {
            why: Some(why),
            packed: None,
            errand: None,
            chore: None,
            visit: None,
            act: Talk,
            to: cx.a.room,
            peer: Some(1),
            score: 0,
        };
        Restraint.nudge(sim, &cx, &talk)
    }

    #[test]
    fn scarcity_of_fish_does_not_penalise_gardening() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.s.ecology.counts = [400, 80, 50, 700]; // shoals all but gone, shellfish fine
        for crop in ["wild-berries", "sea-beet"] {
            let nudge = scarcity_work_nudge(&mut sim, crop);
            assert_eq!(nudge, 0, "{crop} is not harvested from the shoals");
        }
        // Shore gathering lives on the shellfish, which are doing well.
        assert_eq!(scarcity_work_nudge(&mut sim, "shellfish"), 0);
        // The thin shoals are still worth talking about.
        assert!(scarcity_talk_nudge(&sim) > 0);
    }

    #[test]
    fn scarcity_of_fish_penalises_fishing_until_the_shoals_recover() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.s.ecology.counts = [400, 80, 50, 700];
        let scarce = scarcity_work_nudge(&mut sim, "groundfish");
        assert!(
            scarce < 0,
            "fishing on thin shoals should be worth less, got {scarce}"
        );
        assert!(scarcity_talk_nudge(&sim) > 0);

        sim.s.ecology.counts[2] = 700; // the shoals are back
        assert_eq!(scarcity_work_nudge(&mut sim, "groundfish"), 0);
        assert_eq!(scarcity_talk_nudge(&sim), 0);
    }

    #[test]
    fn seasonal_abundance_leaves_fishing_unpenalised_on_a_fresh_winter_day() {
        let mut sim = Sim::new(42, VILLAGE);
        assert_eq!(sim.ecology_doy(), 0, "day 0 is deep winter");
        sim.ecology_day(0); // first day seeds each stock at 3/4 of its season's capacity
        assert_eq!(scarcity_work_nudge(&mut sim, "groundfish"), 0);
        assert_eq!(scarcity_work_nudge(&mut sim, "shellfish"), 0);
    }

    #[test]
    fn scarcity_of_shellfish_penalises_shore_gathering_not_fishing() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.s.ecology.counts = [400, 80, 700, 50];
        assert!(scarcity_work_nudge(&mut sim, "shellfish") < 0);
        assert_eq!(scarcity_work_nudge(&mut sim, "groundfish"), 0);
    }
}
/// Hunger above which nobody cuts the evening short to beat the wind home.
const HOME_HUNGER: i32 = 120;

/// Thin seas and bare rocks. When one wild stock gives back well under a
/// good year's catch, the work that harvests that stock (fishing when the
/// shoals are low, shore gathering when the shellfish are) is worth less, and
/// a word with the neighbours about it is worth more. Gardens, berries and
/// every other job carry on as usual.
struct Restraint;

/// How short one stock (a `SPECIES` index) runs: 0 at 70% of a good year or
/// better, rising by one per 5% below that.
fn scarcity_lack(sim: &Sim, species: usize) -> i32 {
    let pct = sim.s.ecology.stock_abundance(species, sim.ecology_doy()) as i32;
    if pct >= 70 { 0 } else { (70 - pct) / 5 + 1 }
}

impl Bias for Restraint {
    fn name(&self) -> &'static str {
        "scarcity"
    }
    fn nudge(&self, sim: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        if cx.p.machine.is_some() {
            return 0;
        }
        if matches!(o.act, Work) {
            // The shift harvests whatever the resident's workplace gathers,
            // at the workplace or out at its far site.
            let species = sim
                .s
                .data
                .resources
                .iter()
                .find(|r| r.work == cx.p.job)
                .and_then(|r| ecology::stock_of(&r.key));
            return species.map_or(0, |s| -2 * scarcity_lack(sim, s));
        }
        if matches!(o.act, Talk) && need_of(o) == Need::Company {
            return ecology::SEAFOOD
                .iter()
                .map(|&(_, s)| scarcity_lack(sim, s))
                .max()
                .unwrap_or(0);
        }
        0
    }
}
