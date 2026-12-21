//! Biases that come from the resident themselves: how pressing each need is,
//! their temperament, what they remember of a crossing or a place, and the
//! plan or intention they are already carrying.

use super::*;

/// The needs themselves: the longer one has gone unmet the more anything
/// that serves it is worth, and steeply so near the top. Food, sleep and
/// work keep their own clocks in their providers; this is what makes the
/// lonely seek company, the low seek play, and a dirty house get swept.
pub(super) struct Urgency;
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

/// Who the resident is: the sociable lean to company, the dutiful to work
/// and the home. Small, so it tips close calls and never overrules the body.
pub(super) struct Temperament;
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

/// What the resident remembers: turned back at the ferry by wind within the
/// day, they are slow to set out across the water again.
pub(super) struct Memory;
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

/// The island's memory of a place: residents drift toward where good things
/// happened and shy from where bad ones did. Necessities ignore it.
pub(super) struct Lore;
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

/// The small plan: the next step of the agenda is worth more than a fresh idea.
pub(super) struct Agenda;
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

pub(super) fn is_step(s: &Step, o: &Plan) -> bool {
    // A shift is a shift, at the bench or the far site.
    s.act == o.act && (s.to == o.to || o.act == Work)
}

/// What the resident already meant to do: carrying on is worth a little more
/// than starting something else, so a close rival does not pull them off it.
pub(super) struct Commitment;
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

pub(super) fn carries_on(g: &Intention, o: &Plan, now: Minute) -> bool {
    // Sleep and meals end when the body says so, not when the will does.
    now < g.since + INTENT_MINUTES
        && g.act == o.act
        && g.to == o.to
        && g.need == need_of(o)
        && !matches!(g.need, Need::Food | Need::Sleep | Need::Upkeep)
}
