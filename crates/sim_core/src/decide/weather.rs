//! Hard weather: looking in on a vulnerable neighbour before or during a
//! spell, and the bias that keeps people home once it breaks.

use super::*;

/// Looking in on a neighbour: with hard weather forecast, or a cold snap on,
/// an able resident may call at the door of someone old, young or ill nearby.
pub(super) struct Stormwatch;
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

/// Hard weather on the way or overhead. With a spell forecast, the errands
/// that stock the larder and a word with the neighbours are worth more; once
/// it breaks, nobody goes out of doors or over the water who need not, and
/// home and company are where to be.
pub(super) struct Foreboding;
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
            if sim.s.data.household_room(o.to) == cx.home && matches!(o.act, Rest | Sleep | Eat) {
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

pub(super) const SNOW_AT_HOME: &str = "snow falling outside";

pub(super) struct SnowAtHome;
impl Bias for SnowAtHome {
    fn name(&self) -> &'static str {
        SNOW_AT_HOME
    }

    fn nudge(&self, sim: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        // Errands out of doors are already postponed in snow. A pastime
        // errand at home keeps someone who is already indoors there, but it
        // is no reason to trudge home through the snow, for example instead
        // of thanking a finder nearby.
        if o.to != cx.p.home
            || (o.errand.is_some() && cx.a.room != cx.p.home)
            || !matches!(o.act, Personal | Talk | Eat)
            || !sim.snowed_in(cx.i)
        {
            return 0;
        }
        match o.act {
            Personal => 18,
            Talk => 8 + cx.p.social / 4,
            Eat => 12,
            _ => 0,
        }
    }
}
