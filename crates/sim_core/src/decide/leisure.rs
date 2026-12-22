//! Free time: the hall or the hearth, a pastime, a table or field game, an
//! exercise break and the feast evening.

use super::*;

/// What the resident does for the pleasure of it: the hall, a pastime, a
/// weekend abroad, the feast, company in a gale.
pub(super) struct Leisure;
impl Provider for Leisure {
    fn name(&self) -> &'static str {
        "leisure"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let (i, a, p, now, hour, noise) = (cx.i, cx.a, cx.p, cx.now, cx.hour, cx.noise);
        let towns = &sim.s.data.index.towns;
        let town = &towns[cx.local];
        let gather = if sim.snowed_in(i) {
            p.home
        } else if sim.agents.len() >= VILLAGE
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
        if let Some((hobby, room, _, appeal)) = sim.leisure_offer(i) {
            // A pastime is worth the hour it takes and no more: it never
            // outranks a meal that is due or the night's sleep. A free day's
            // daytime pastime is held to what the earliest evening allows.
            let appeal = appeal
                .min(((1260i64.saturating_sub((now % 1440) as i64)) / 2).clamp(0, 120))
                .max(0) as i32;
            let capped = sim.s.data.hobby(hobby).key == "hiking" && sim.needle_peak_capped();
            if !capped {
                out.add(Need::Play, Personal, room, idle + appeal, None);
            } else if a.room != p.home && room != p.home {
                let plan = out.add(Need::Play, Personal, p.home, idle + appeal, None);
                plan.why.as_mut().unwrap().capped_outing = Some(room);
            }
            if capped || room != gather {
                hour_at(sim, cx, out, need(gather), gather, idle);
            }
        } else {
            hour_at(sim, cx, out, need(gather), gather, idle);
        }
        // A cupboard that needs attention can make the trip home worth
        // taking when the afternoon's only other plan is time at the hall.
        if gather != p.home
            && !cx.bedtime
            && sim.free_day()
            && now % 1440 >= crate::skills::FREE_PASTIME_UNTIL
            && let Some(chore) = sim.potter_choice(i)
            && sim.s.data.chores[chore.chore].kind == "straighten"
        {
            out.add(Need::Play, Personal, p.home, idle + chore.score / 2, None)
                .chore = Some(chore.chore);
        }
        // A covered gathering spot is an option when rain catches someone
        // walking through the market or already in the yard.
        if p.machine.is_none()
            && !cx.bedtime
            && sim.weather().precip
            && sim.construction_shelters(town.gather)
            && (a.room == town.gather || a.room == sim.s.data.rooms[town.gather].parent)
        {
            hour_at(sim, cx, out, Need::Company, town.gather, idle + 45);
        }
        // A gale blowing at dusk makes people want company.
        if sim.weather().wind_kmh >= 45
            && !sim.snowed_in(i)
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

pub(super) struct Swim;

impl Provider for Swim {
    fn name(&self) -> &'static str {
        swimming::OFFER
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some(room) = sim.swim_offer(cx.i) {
            out.add(Need::Play, Personal, room, 115 + cx.noise + cx.a.mood, None);
        }
    }
}

pub(super) struct ExerciseBreak;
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

pub(super) struct TableGame;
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

pub(super) struct TargetRange;
impl Provider for TargetRange {
    fn name(&self) -> &'static str {
        target_range::OFFER
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((room, appeal, travel)) = sim.range_offer(cx.i) {
            out.add_walked(
                Need::Play,
                Personal,
                room,
                45 + cx.noise + cx.a.mood + appeal,
                None,
                WALK,
                travel as i32,
            );
        }
    }
}

pub(super) struct FieldFootball;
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

/// A visitor from the mainland goes to see the places they came over for,
/// one at a time, in the daylight hours of their stay.
pub(super) struct Sightseeing;
impl Provider for Sightseeing {
    fn name(&self) -> &'static str {
        "sightseeing"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if !cx.p.is_tourist() || cx.bedtime || !(9..19).contains(&cx.hour) {
            return;
        }
        if let Some(sight) = sim.next_sight(cx.i) {
            out.add(Need::Play, Rest, sight, 240, None);
        }
    }
}

/// The feast evening pulls a free resident to where the town keeps the feast.
pub(super) struct Festival;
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
