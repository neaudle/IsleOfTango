//! The body's own options: sleep, a meal at the counter or at home, rest,
//! and a machine's servicing.

use super::*;

const BEDTIME_SLEEP_SCORE: i32 = 350;
/// The least hunger at which a supper before bed is worth sitting down to:
/// about half of what a meal takes off.
const SUPPER_ROOM: i32 = 120;
/// The least hunger at which a meal that is not yet due is worth sitting
/// down to at all: about a plate's worth. Below it an idle body used to eat
/// again an hour or two after the last meal and waste most of the plate.
const ROOM_FOR_A_PLATE: i32 = 200;

/// The least hunger at which the island's mealtimes call a body to table:
/// about four hours since a full plate.
const MEALTIME_ROOM: i32 = 140;

/// Breakfast, the midday meal and supper: the hours the island keeps. Each
/// resident has their own habit of up to an hour and a quarter after the
/// hour opens (over a month on seed 42 a 45-minute spread left 8,009 failed
/// actions from the rush at the counters, this spread 6,830), so a town does not reach the counter in the same minute.
/// Outside these hours hunger alone still sends a body to eat.
fn mealtime(sim: &Sim, cx: &Ctx) -> bool {
    let minute = cx.now % 1440;
    let habit = draw(sim.s.seed, cx.i, 5077) % 76;
    [(360, 570), (675, 840), (1035, 1200)]
        .iter()
        .any(|&(open, close)| (open + habit..close).contains(&minute))
        && cx.a.hunger >= MEALTIME_ROOM
}

/// Hunger worked up over a night's sleep and the minutes awake around it.
fn overnight(sleep: u64, awake: u64) -> u64 {
    (crate::actions::appetite(0, sleep, true) + crate::actions::appetite(0, awake, false)) as u64
}

/// The cost of eating at a counter at this hour: a meal near work is the
/// habit of a workday midday, breakfast and supper are eaten at home.
fn eating_out(hour: u64, workday: bool) -> i32 {
    match hour {
        11..=13 if workday => 4,
        6..=8 | 17..=20 => 22,
        _ => 12,
    }
}

/// The longest walk, scored as a third of its minutes, someone takes to
/// eat a packed meal at a hall-yard table.
const YARD_LUNCH_WALK: i32 = 5;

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
        let sleep_room = sim.home_sleep_room(cx.i);
        out.add(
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
        if let Some(item) = cx.packed {
            // Prefer a full portion, but don't buy a second meal just
            // because the one in hand is a little larger than needed.
            let due_before_sleep =
                bedtime && a.hunger + overnight(sim.s.data.bodies[p.body].sleep, 25) as i32 > 430;
            let due = a.hunger >= sim.s.data.items[item].hunger
                || due_before_sleep
                || (!bedtime && mealtime(sim, cx));
            // A meal in hand keeps until there is room for it.
            if !due && a.hunger < ROOM_FOR_A_PLATE {
                return;
            }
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
            // A pail is better opened at a table in company than standing
            // where the hunger caught them: by day, someone out of the house
            // and a short walk from the hall yard carries it to a bench.
            let yard = sim.s.data.index.towns[cx.local].gather;
            if due
                && !bedtime
                && a.room != p.home
                && a.room != yard
                // Someone with a plan to keep eats where they are.
                && a.meetup.is_none()
                && sim.s.data.rooms[yard].key == crate::HALL_YARD
                && !sim.snowed_in(cx.i)
                && super::leisure::room_for_company(sim, cx.i, yard)
                && sim.resident_route(cx.i, a.room, yard, Some(Eat)).is_ok()
            {
                let walk = (sim.travel_minutes(cx.i, a.room, yard) / 3).max(1) as i32;
                if walk <= YARD_LUNCH_WALK {
                    out.add_walked(Need::Food, Eat, yard, score + 6 + p.social / 8, None, WALK, walk);
                }
            }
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
            let home = (a.room != p.home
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
            // By day a meal falls due with a wide margin, which is what
            // spaces the day's three meals. At bedtime the margin is the
            // night's real appetite, so a fair supper is not eaten twice.
            let overnight = if bedtime {
                let sleep_door = sleep_room;
                overnight(
                    body.sleep,
                    meal_minutes
                        + sim.travel_minutes(cx.i, a.room, sleep_door)
                        + sim.travel_minutes(cx.i, sleep_door, meal_room),
                )
            } else {
                body.sleep / 3 + meal_minutes
            };
            // Far from their own bed the walk alone can outlast the night's
            // margin. A supper is then due once, not again on a full stomach:
            // without this floor a tired visitor ate round the clock for days
            // and never set out for home.
            let due = (i64::from(a.hunger) + overnight as i64 > 430
                && (!bedtime || a.hunger >= SUPPER_ROOM))
                || (!bedtime && mealtime(sim, cx));
            if !due && a.hunger < ROOM_FOR_A_PLATE {
                return;
            }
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

#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn a_packed_lunch_is_carried_to_a_bench_in_the_hall_yard() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let yard = sim.s.data.rooms.iter().position(|r| r.key == HALL_YARD).unwrap();
        let mut diners = std::collections::BTreeSet::<Id>::new();
        for minute in (5..=3 * 1440).step_by(5) {
            sim.advance(minute);
            let hour = minute / 60 % 24;
            diners.extend(
                sim.present[yard]
                    .iter()
                    .copied()
                    .filter(|&i| sim.get(i).act == Act::Eat && (10..16).contains(&hour)),
            );
        }
        // Not the whole town: only those out of the house and close by.
        let town = sim.active_residents().count();
        assert!(diners.len() >= 3, "{} ate lunch in the yard", diners.len());
        assert!(diners.len() < town / 2, "{} of {town} ate in the yard", diners.len());
    }
}
