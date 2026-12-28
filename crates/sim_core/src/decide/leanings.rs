//! Biases that come from the resident themselves: how pressing each need is,
//! their temperament, and what they remember of a crossing.

use super::*;

/// The needs themselves: the longer one has gone unmet the more anything
/// that serves it is worth, and steeply so near the top. Food, sleep and
/// work keep their own clocks in their providers; this is what makes the
/// lonely seek company, the low seek play, and a dirty house get swept.
pub(super) struct Urgency;
impl Bias for Urgency {
    fn nudge(&self, _: &Sim, cx: &Ctx, o: &Plan) -> i32 {
        if cx.p.machine.is_some() {
            return 0;
        }
        let u = match need_of(o) {
            Need::Company => cx.needs.company,
            Need::Play => cx.needs.play,
            Need::Order => cx.needs.order,
            Need::Ease => cx.needs.ease,
            _ => return 0,
        };
        u * u / 700
    }
}

/// Who the resident is: the sociable lean to company, the dutiful to work
/// and the home. Small, so it tips close calls and never overrules the body.
pub(super) struct Temperament;
impl Bias for Temperament {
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

/// What the resident remembers: turned back at the ferry by wind within the
/// day, they are slow to set out across the water again.
pub(super) struct Memory;
impl Bias for Memory {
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
