//! A corner made over for someone (`nook.rs`): a turn of work on it by
//! whoever is making it, the walk to go and look once told, and an hour
//! sitting out there afterwards.

use super::*;

pub(super) struct Corner;
impl Provider for Corner {
    fn name(&self) -> &'static str {
        crate::nook::WORK
    }

    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if cx.bedtime
            || !(8..20).contains(&cx.hour)
            || cx.p.machine.is_some()
            || cx.a.hunger >= 230
            || cx.a.fatigue >= 850
            || cx.a.ill_until > cx.now
            || cx.a.meetup.is_some()
            || cx.a.carrying.is_some()
            || sim.nooks().is_empty()
            || sim.on_shift(cx.i)
        {
            return;
        }
        for (room, what, walk, score) in sim.nook_offers(cx.i) {
            let need = if what == crate::nook::SIT { Need::Ease } else { Need::Purpose };
            let option =
                out.add_walked(need, Personal, room, score, None, "the walk out there", (walk / 4) as i32);
            // The three errands are told apart by name when the walk ends.
            if let Some(why) = &mut option.why {
                why.provider = what.into();
            }
        }
    }
}
