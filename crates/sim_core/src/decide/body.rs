//! The body's own options: sleep, a meal at the counter or at home, rest,
//! and a machine's servicing.

use super::*;

const BEDTIME_SLEEP_SCORE: i32 = 350;
/// The least hunger at which a supper before bed is worth sitting down to:
/// about half of what a meal takes off.
const SUPPER_ROOM: i32 = 120;

/// The cost of eating at a counter at this hour: a meal near work is the
/// habit of a workday midday, breakfast and supper are eaten at home.
fn eating_out(hour: u64, workday: bool) -> i32 {
    match hour {
        11..=13 if workday => 4,
        6..=8 | 17..=20 => 22,
        _ => 12,
    }
}

/// Sleep and meals; a machine's servicing.
pub(super) struct Body;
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
        let bed = sim.storm_lodging_offer(cx.i);
        let sleep_room = bed.map_or_else(|| sim.home_sleep_room(cx.i), |bed| bed.room);
        let sleep = out.add(
            Need::Sleep,
            Sleep,
            sleep_room,
            if bedtime {
                BEDTIME_SLEEP_SCORE
            } else {
                a.fatigue / 12
            },
            None,
        );
        if let Some(bed) = bed
            && let Some(why) = &mut sleep.why
        {
            why.room_choice = Some(sim.storm_sleep_reason(bed));
        }
        if let Some(item) = cx.packed {
            // Prefer a full portion, but don't buy a second meal just
            // because the one in hand is a little larger than needed.
            let due_before_sleep =
                bedtime && a.hunger + sim.s.data.bodies[p.body].sleep as i32 / 3 + 25 > 430;
            let due = a.hunger >= sim.s.data.items[item].hunger || due_before_sleep;
            let score = a.hunger / 2 + if due { 270 } else { 0 };
            out.add(
                Need::Food,
                Eat,
                a.room,
                if due_before_sleep {
                    score.max(BEDTIME_SLEEP_SCORE + 1)
                } else {
                    score
                },
                None,
            );
        } else {
            let counter = &sim.s.data.objects[cx.service];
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
            // A stuck front door is not worth fighting for a meal between things.
            let home = (a.room != p.home
                && !sim.door_stuck(p.home)
                && !sim.front_room_lost(p.home)
                && sim.resident_route(cx.i, a.room, p.home, Some(Eat)).is_ok())
            .then(|| sim.larder_meal_for(cx.i, p.home))
            .flatten()
            .map(|item| {
                let family = sim.active_residents().any(|q| {
                    q.id != cx.i
                        && q.home == p.home
                        && q.machine.is_none()
                        && sim.get(q.id).room == p.home
                });
                (
                    item,
                    walk(p.home),
                    if family { FAMILY } else { 0 },
                    sim.dishes_piled(p.home),
                )
            });
            // A social supper is a local evening choice alongside the usual meal.
            if !bedtime
                && p.age >= 18
                && p.social >= 45
                && a.hunger >= 145
                && (17..21).contains(&cx.hour)
                && !sim.snowed_in(cx.i)
                && let Some(hall) = sim.s.data.objects.iter().find(|o| o.key == BEER_HALL)
                && p.job != hall.room
                && sim.s.data.district(hall.room) == cx.local
                && sim.meal_counter_availability(hall.room) == Availability::Available
                && sim
                    .resident_route(cx.i, a.room, hall.room, Some(Eat))
                    .is_ok()
            {
                let company = sim.present[hall.room]
                    .iter()
                    .any(|&j| sim.get(j).seat.is_some() && sim.friends(cx.i, j));
                // A friend already at supper can tip a night the resident would skip.
                if company || draw(sim.s.seed, cx.i, cx.now / 1440 + 741) % 100 < 35 {
                    out.add_walked(
                        Need::Company,
                        Eat,
                        hall.room,
                        a.hunger / 2 + 265 + p.social / 3 + if company { 25 } else { 0 },
                        None,
                        WALK,
                        walk(hall.room),
                    );
                }
            }
            if cx.service_out && home.is_none() {
                return;
            }

            // Leave enough margin to eat after a full night's sleep. If no
            // counter is on offer, use the time for the meal at home.
            let body = &sim.s.data.bodies[p.body];
            let (meal_room, meal_minutes) = if cx.service_out {
                (p.home, 25)
            } else {
                (counter.room, counter.minutes)
            };
            let mut overnight = body.sleep / 3 + meal_minutes;
            if bedtime {
                let sleep_door = bed
                    .filter(|bed| bed.host.is_some())
                    .map_or(sleep_room, |bed| sim.s.data.rooms[bed.room].parent);
                overnight += sim.travel_minutes(cx.i, a.room, sleep_door)
                    + sim.travel_minutes(cx.i, sleep_door, meal_room);
            }
            // Far from their own bed the walk alone can outlast the night's
            // margin. A supper is then due once, not again on a full stomach:
            // without this floor a tired visitor ate round the clock for days
            // and never set out for home.
            let due = i64::from(a.hunger) + overnight as i64 > 430
                && (!bedtime || a.hunger >= SUPPER_ROOM);
            let base = a.hunger / 2
                + if due {
                    if bedtime { 270 } else { 250 }
                } else {
                    0
                };
            let mut alone = base - if a.room == meal_room { 0 } else { 6 };
            if bedtime && due {
                // A long walk after waking can make supper due even when
                // present hunger alone would score below bedtime.
                alone = alone.max(BEDTIME_SLEEP_SCORE + 1);
            }
            let out_cost = eating_out(cx.hour, cx.workday);
            let to_counter = (!cx.service_out).then(|| walk(counter.room));
            let best = to_counter
                .map(|minutes| base - minutes - out_cost)
                .into_iter()
                .chain(home.map(|(_, to_home, family, piled)| base - to_home + family - piled))
                .max()
                .unwrap_or(alone);
            // The costs set the two meals against each other, never a meal
            // against the rest of the day: a meal that is due beats leisure,
            // work and sleep exactly as it did.
            let appetite = (alone - best).max(0);
            if let Some(minutes) = to_counter {
                let o = out.add_walked(Need::Food, Eat, counter.room, base, None, WALK, minutes);
                nudge(o, EATING_OUT, -out_cost);
                if let Some(why) = &mut o.why {
                    why.counter_fallback = cx.counter_fallback;
                }
                nudge(o, APPETITE, appetite);
            }
            if let Some((item, to_home, family, piled)) = home {
                let o = out.add_walked(Need::Food, Eat, p.home, base, None, WALK_HOME, to_home);
                o.packed = Some(item);
                nudge(o, FAMILY_TABLE, family);
                nudge(o, DISHES_PILED, -piled);
                nudge(o, APPETITE, appetite);
            }
        }
    }
}

/// Rest at home for a strained, cold or tired body.
pub(super) struct Repose;
impl Provider for Repose {
    fn name(&self) -> &'static str {
        "rest"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let a = cx.a;
        // Out and about with a stuck front door, a rest at home waits.
        if sim.s.data.household_room(a.room) != cx.p.home
            && sim.door_stuck(cx.p.home)
            && a.fatigue < 600
        {
            return;
        }
        // With the front-room roof gone, the household sits out its at-home
        // hours at the town's gathering room until the crew has been.
        if sim.front_room_lost(cx.p.home)
            && !cx.bedtime
            && let Some(refuge) = sim.storm_refuge(cx.p.home)
        {
            out.add(
                Need::Ease,
                Rest,
                refuge,
                a.strain / 3 + a.cold + a.fatigue / 23,
                None,
            );
            return;
        }
        // Which room at home: the bathroom, a bedroom or the hall, by what
        // the body wants, the company in the hall and who holds each room.
        let mut pick = sim.home_rest_room(cx.i);
        if !cx.bedtime {
            if let Some((room, why)) = sim.comfort_rest(cx.i, pick.room) {
                pick.room = room;
                pick.why = Some(why.into());
            } else if let Some(room) = sim.warmer_rest_room(cx.i, pick.room) {
                pick.room = room;
                pick.why = Some(crate::thermal::WARMING_UP.into());
            }
        }
        // A wash is an alternative to resting when already at home. An
        // unavailable bathroom must not displace a meal, shift or other plan.
        let wash = !cx.bedtime && sim.s.data.household_room(a.room) == cx.p.home;
        let wash = wash
            .then(|| sim.hygiene_plan(cx.i))
            .flatten()
            .filter(|plan| {
                sim.wash_route_open(cx.i, plan.to)
                    && sim.room_holders(cx.i, plan.to).is_empty()
                    && sim.s.data.room_use(plan.to) == crate::home_rooms::RoomUse::Bathroom
            });
        if let Some(plan) = wash {
            let option = out.add(
                Need::Ease,
                Rest,
                plan.to,
                a.strain / 3 + a.cold + a.fatigue / 23,
                None,
            );
            if let (Some(why), Some(wash_why)) = (&mut option.why, plan.why) {
                why.provider = wash_why.provider;
                why.room_choice = wash_why.room_choice;
            }
            return;
        }
        let o = out.add(
            Need::Ease,
            Rest,
            pick.room,
            a.strain / 3 + a.cold + a.fatigue / 23,
            None,
        );
        if let Some(why) = &mut o.why {
            why.room_choice = pick.why;
        }
    }
}
