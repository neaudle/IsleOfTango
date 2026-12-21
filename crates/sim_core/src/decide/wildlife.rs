//! The island's wild stocks: a daylight outing to watch wildlife, a meadow
//! hunt, and the restraint that thin seas put on harvesting work.

use super::*;

/// A daylight outing to a habitat with a group currently in view.
pub(super) struct Wildwatch;
impl Provider for Wildwatch {
    fn name(&self) -> &'static str {
        ecology::WILDWATCH
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let tip =
            cx.a.wildlife_tip
                .filter(|tip| cx.now.saturating_sub(tip.seen) <= 180);
        let ordinary_interest =
            draw(sim.s.seed, 9350 + cx.i, cx.now / 1440) % 5 == 0 || cx.needs.play >= 65;
        if cx.p.machine.is_some()
            || cx.a.wildwatch_day == Some(cx.now / 1440)
            || !(9..16).contains(&cx.hour)
            || sim.vulnerable(cx.i)
            || (!ordinary_interest && tip.is_none())
            || storms::spell_at(sim.s.seed, cx.now).is_some()
        {
            return;
        }
        let data = &sim.s.data;
        for &site in sim.wildlife_habitats() {
            let room = site.room;
            let lead = tip.filter(|tip| tip.room == room);
            if !ordinary_interest && lead.is_none() {
                continue;
            }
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
            let option = out.add_walked(
                Need::Play,
                Personal,
                room,
                67 + cx.noise + 18 * i32::from(recent),
                None,
                WALK,
                walk,
            );
            if let Some(lead) = lead {
                let boost = 26;
                option.score += boost;
                if let Some(reason) = &mut option.why {
                    reason.factors.push((
                        format!(
                            "{}{}",
                            ecology::SIGHTING_TIP,
                            data.people[lead.witness].name
                        ),
                        boost,
                    ));
                }
            }
        }
    }
}

pub(super) struct MeadowHunt;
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

/// Thin seas and bare rocks. When one wild stock gives back well under a
/// good year's catch, the work that harvests that stock (fishing when the
/// shoals are low, shore gathering when the shellfish are) is worth less, and
/// a word with the neighbours about it is worth more. Gardens, berries and
/// every other job carry on as usual.
pub(super) struct Restraint;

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
