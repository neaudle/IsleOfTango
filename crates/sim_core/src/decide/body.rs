//! The body's own options: sleep, a meal at the counter or at home, rest,
//! and a machine's servicing.

use super::*;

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
            // A stuck front door is not worth fighting for a meal between things.
            let home = (a.room != p.home
                && !sim.door_stuck(p.home)
                && !sim.front_room_lost(p.home)
                && sim.s.data.route_for(cx.i, a.room, p.home).is_some())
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

/// Rest at home for a strained, cold or tired body.
pub(super) struct Repose;
impl Provider for Repose {
    fn name(&self) -> &'static str {
        "rest"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let a = cx.a;
        // Out and about with a stuck front door, a rest at home waits.
        if a.room != cx.p.home && sim.door_stuck(cx.p.home) && a.fatigue < 600 {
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
        out.add(
            Need::Ease,
            Rest,
            cx.p.home,
            a.strain / 3 + a.cold + a.fatigue / 23,
            None,
        );
    }
}
