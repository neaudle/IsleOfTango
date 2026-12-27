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
        let visiting = sim.agents.len() >= VILLAGE
            && p.machine.is_none()
            && cx.local == cx.home
            && !cx.workday
            && (9..16).contains(&hour)
            && a.hunger < 175
            // A handful of neighbours is a short list of company: the crew of a
            // station or a hamlet wants the weekend in the larger town more
            // than a village that has everyone it knows around it.
            && noise >= if sim.settlement_size(cx.local) < 12 { 30 } else { 39 };
        if visiting
            && sim.springs_open(i)
            && a.cold > 0
            && sim.weather().celsius + 3 < sim.s.data.bodies[p.body].ideal
            && let Some(room) = sim
                .s
                .data
                .rooms
                .iter()
                .position(|r| r.key == crate::thermal::SPRINGS_ROOM)
            && room_for_company(sim, i, room)
            && let Some(walk) = sim.walk_estimate(i, a.room, room)
            && walk <= 45
        {
            let plan = out.add_walked(
                Need::Play,
                Rest,
                room,
                110 + noise + a.mood,
                None,
                WALK,
                walk as i32,
            );
            plan.why.as_mut().unwrap().room_choice = Some(crate::thermal::SPRINGS_SOAK.into());
        }
        let gather = if sim.snowed_in(i) {
            p.home
        } else if visiting {
            // A settlement can also visit places that name it as their destination.
            let mut destinations = vec![town.visit];
            destinations.extend(towns.iter().enumerate().filter_map(|(id, other)| {
                (id != cx.local && other.visit == cx.local && id != town.visit).then_some(id)
            }));
            destinations.retain(|&id| room_for_company(sim, i, towns[id].gather));
            if destinations.is_empty() {
                local_hour(sim, cx)
            } else {
                let choice = draw(sim.s.seed, i, now + 31) as usize % destinations.len();
                towns[destinations[choice]].gather
            }
        } else {
            local_hour(sim, cx)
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
        // A gale blowing at dusk makes people want company.
        if sim.weather().wind_kmh >= 45
            && !sim.snowed_in(i)
            && (17..21).contains(&hour)
            && cx.local == cx.home
            && p.machine.is_none()
            && a.hunger < 230
            && a.fatigue < 900
        {
            let score = 60 + noise + p.social / 4;
            if sim.s.data.rooms[town.gather].key == ISLAND_HALL {
                if room_for_company(sim, i, town.gather) {
                    out.provider = "hall gathering in a gale";
                    hour_at(sim, cx, out, Need::Company, town.gather, score);
                    out.provider = self.name();
                }
            } else {
                out.add(Need::Company, Personal, town.gather, score, None);
            }
        }
    }
}

/// An hour with a rod on the shore (`angling.rs`).
pub(super) struct Angle;

impl Provider for Angle {
    fn name(&self) -> &'static str {
        angling::OFFER
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((room, appeal)) = sim.angle_offer(cx.i) {
            out.add(Need::Play, Personal, room, 100 + cx.noise + cx.a.mood + appeal, None);
        }
    }
}

/// Fish in the creel go up to the kitchen before they go off.
pub(super) struct Creel;

impl Provider for Creel {
    fn name(&self) -> &'static str {
        angling::CREEL
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some(room) = sim.creel_goal(cx.i) {
            out.add(Need::Purpose, Personal, room, 235, None);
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

pub(super) struct DiceCups;
impl Provider for DiceCups {
    fn name(&self) -> &'static str {
        cups::OFFER
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((room, appeal)) = sim.cups_offer(cx.i) {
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

pub(super) struct TugOfWar;
impl Provider for TugOfWar {
    fn name(&self) -> &'static str {
        tug::OFFER
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((room, appeal, travel)) = sim.tug_offer(cx.i) {
            out.add_walked(
                Need::Play,
                Personal,
                room,
                50 + cx.noise + cx.a.mood + appeal,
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
        if let Some((room, child, walk)) = sim.watch_pupil(cx.i) {
            out.add_walked(Need::Company, Personal, room, 190 + cx.noise, Some(child), WALK, walk as i32);
            return;
        }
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

/// The rope by the Hall yard (`ring.rs`).
pub(super) struct Rope;
impl Provider for Rope {
    fn name(&self) -> &'static str {
        ring::OFFER
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((room, appeal, travel)) = sim.ring_offer(cx.i) {
            out.add_walked(
                Need::Play,
                Personal,
                room,
                50 + cx.noise + cx.a.mood + appeal,
                None,
                WALK,
                travel as i32,
            );
        }
    }
}

fn local_hour(sim: &Sim, cx: &Ctx) -> Id {
    let gather = sim.s.data.index.towns[cx.local].gather;
    if cx.noise + cx.p.social > 62 && room_for_company(sim, cx.i, gather) {
        gather
    } else {
        cx.p.home
    }
}

/// Leave room for a small gathering during an unplanned hour. People
/// already there can stay, and a queued Personal trip counts before arrival.
/// Meals, games and weather gatherings have their own reason to draw a crowd.
pub(super) fn room_for_company(sim: &Sim, i: Id, room: Id) -> bool {
    if sim.s.data.rooms[room].key == ISLAND_HALL {
        return sim.free_hall_chair(i, room).is_some();
    }
    let yard = sim.s.data.rooms[room].key == crate::HALL_YARD;
    let resident = sim.get(i);
    if resident.room == room && (!yard || crate::hall_yard_downtime(resident.act)) {
        return true;
    }
    let (capacity, occupied) = company_places(sim, room);
    occupied < capacity
        && (0..sim.agents.len())
            .filter(|&j| {
                let other = sim.get(j);
                other.room != room
                    && other.act == Travel
                    && other.plan.as_ref().is_some_and(|plan| {
                        plan.to == room
                            && (plan.act == Personal
                                || (sim.s.data.rooms[room].key == crate::thermal::SPRINGS_ROOM
                                    && plan.act == Rest))
                    })
            })
            .take(capacity - occupied)
            .count()
            < capacity - occupied
}

/// How many people an unplanned hour can share this room with, and how many
/// already fill those places. The hall yard has its standing tables; any
/// other gathering room keeps to a small group. In the yard only people
/// passing their own time take a place: someone working there does not.
fn company_places(sim: &Sim, room: Id) -> (usize, usize) {
    if sim.s.data.rooms[room].key == crate::HALL_YARD {
        let occupied = sim.present[room]
            .iter()
            .filter(|&&j| crate::hall_yard_downtime(sim.get(j).act))
            .count();
        (crate::HALL_YARD_PLACES, occupied)
    } else {
        (4, sim.present[room].len())
    }
}

/// An hour at the gathering room, or at home. At home the resident picks
/// something of the household to potter at (`chores/pottering.rs`), when
/// anything is worth it. It fills the hour the plain idle hour would have,
/// so it changes what the hour is, not whether it is chosen.
fn hour_at(sim: &Sim, cx: &Ctx, out: &mut Offers, need: Need, room: Id, score: i32) {
    let (room, need) = if sim.s.data.rooms[room].key == ISLAND_HALL {
        if sim.free_hall_chair(cx.i, room).is_some() {
            let here = sim.temperature(cx.a.room);
            let hall = sim.temperature(room);
            let ideal = sim.s.data.bodies[cx.p.body].ideal;
            let purpose = if here < ideal && (hall - ideal).abs() < ideal - here {
                HALL_WARMTH
            } else {
                HALL_BREAK
            };
            out.add(need, Rest, room, score, None)
                .why
                .as_mut()
                .unwrap()
                .room_choice = Some(purpose.into());
            return;
        }
        (cx.p.home, Need::Play)
    } else if sim.s.data.rooms[room].key == crate::HALL_YARD {
        if room_for_company(sim, cx.i, room) {
            (room, if cx.p.social < 50 { Need::Play } else { need })
        } else {
            (cx.p.home, Need::Play)
        }
    } else {
        (room, need)
    };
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
pub(super) struct Festival;
impl Provider for Festival {
    fn name(&self) -> &'static str {
        "festival"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let (a, p, day) = (cx.a, cx.p, cx.now / 1440);
        let Some(which) = sim.festival_on(day) else {
            return;
        };
        let hours = community::festival_hours(which);
        if !(hours.start..hours.end - 1).contains(&cx.hour)
            || a.hunger >= 250
            || a.fatigue >= 900
            || p.machine.is_some()
        {
            return;
        }
        let Some(room) = sim.festival_venue(which, cx.local) else {
            return;
        };
        if which == community::LANTERN_NIGHT {
            let willing = if a.festival == day + 1 {
                a.room == room
                    && a.lantern_guest.is_some_and(|guest| {
                        sim.get(guest).festival != day + 1
                            && sim.keepsake_to_give(cx.i, guest).is_some()
                    })
            } else {
                sim.lantern_host(cx.i, room).is_some() || sim.lantern_guest(cx.i, room).is_some()
            };
            if !willing || sim.postpone_snow_errand(cx.i, room) {
                return;
            }
        } else if a.festival == day + 1 {
            return;
        }
        out.add(
            Need::Company,
            Personal,
            room,
            90 + p.social / 3 + cx.noise,
            None,
        );
    }
}

/// A figure rolled out of lying snow by one's own door (`snow.rs`).
pub(super) struct SnowPlay;
impl Provider for SnowPlay {
    fn name(&self) -> &'static str {
        crate::snow::PLAY
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((chore, score)) = sim.figure_offer(cx.i) {
            out.add(Need::Play, Personal, cx.p.home, score, None)
                .chore = Some(chore);
        }
    }
}

/// A run at the slide somebody stamped out on the lane (`ice.rs`).
pub(super) struct IceSlide;
impl Provider for IceSlide {
    fn name(&self) -> &'static str {
        crate::ice::OFFER
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((chore, room, score)) = sim.slide_offer(cx.i) {
            out.add(Need::Play, Personal, room, score, None)
                .chore = Some(chore);
        }
    }
}

/// A blanket out on the strand or the meadow, or a walk out to one (`picnic.rs`).
pub(super) struct Picnic;
impl Provider for Picnic {
    fn name(&self) -> &'static str {
        crate::picnic::OFFER
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((chore, room, score)) = sim.picnic_offer(cx.i) {
            out.add(Need::Play, Personal, room, score, None)
                .chore = Some(chore);
        }
    }
}

/// Somebody of the house goes and throws its breaker back (`cords.rs`).
pub(super) struct BreakerReset;
impl Provider for BreakerReset {
    fn name(&self) -> &'static str {
        crate::cords::RESET
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((chore, score)) = sim.reset_offer(cx.i) {
            out.add(Need::Order, Personal, cx.p.home, score, None)
                .chore = Some(chore);
        }
    }
}

/// A walk over to a friend at their yard bench, with the kettle (`cords.rs`).
pub(super) struct BenchCall;
impl Provider for BenchCall {
    fn name(&self) -> &'static str {
        crate::cords::CALL
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if cx.bedtime {
            return;
        }
        if let Some((chore, friend, door, score)) = sim.call_offer(cx.i) {
            out.add(Need::Play, Personal, door, score, Some(friend))
                .chore = Some(chore);
        }
    }
}

/// The school yard at the noon break and after the last lesson (`school.rs`).
pub(super) struct SchoolYard;
impl Provider for SchoolYard {
    fn name(&self) -> &'static str {
        crate::school::OFFER
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((yard, score)) = sim.school_yard_offer(cx.i) {
            out.add(Need::Play, Personal, yard, score, None);
        }
    }
}
