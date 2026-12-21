//! The day's work and what it waits on: the shift, hauling a material or a
//! part, and taking a broken tool to be mended.

use super::*;

/// The day's work, at the workplace or the far site.
pub(super) struct Shift;
impl Provider for Shift {
    fn name(&self) -> &'static str {
        "work"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let (i, p) = (cx.i, cx.p);
        // Out of season, a shift open at the second trade comes first.
        if let Some(host) = sim.second_shift_open(i) {
            out.add(Need::Purpose, Work, host, cx.work, None);
            return;
        }
        // A day at the far site is only for someone who can last it: fed well
        // enough for the walk out, the shift and the walk back, and home
        // before dark. Otherwise the shift is at the workplace.
        let site = sim.field_day(i, None).unwrap_or(p.job);
        out.add(Need::Purpose, Work, site, cx.work, None);
    }
}

/// Carrying what work waits on: a material for the bench, a part for the station.
pub(super) struct Haulage;
impl Provider for Haulage {
    fn name(&self) -> &'static str {
        "haulage"
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let (i, a, p) = (cx.i, cx.a, cx.p);
        let on_shift = p.machine.is_none() && sim.on_shift(i);
        // A fetch is worth the work it unblocks and no more, so it is done on
        // the clock the work it frees is done on.
        if on_shift && let Some(asked) = sim.material_request(i) {
            out.add(Need::Purpose, Act::Fetch, asked.from, cx.work + 45, None);
        }
        // The walk costs meals like any far trip: only for one fed enough
        // to last out, over and back with the hour at the depot.
        if on_shift
            && let Some(run) = sim.order_offer(i)
            && a.hunger as u64
                + sim.travel_minutes(i, a.room, run.depot)
                + sim.travel_minutes(i, run.depot, run.station)
                + 60
                < 420
        {
            out.add(Need::Purpose, Act::Supply, run.depot, cx.work + 40, None);
        }
        // The same walk walked back, with the part in hand.
        if let Some(to) = sim.carry_home(i) {
            out.add(Need::Purpose, Act::Supply, to, cx.work + 40, None);
        }
    }
}

/// A broken tool of their own: the word with the one resident they chose to
/// ask to repair it, or the walk to that resident's workshop, and later the
/// walk back to collect it (`workshop.rs`). Worth leaving an ordinary shift
/// for, never a meal that is due or the night's sleep.
pub(super) struct Mending;
impl Provider for Mending {
    fn name(&self) -> &'static str {
        crate::workshop::REPAIR
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        let a = cx.a;
        if cx.bedtime || a.hunger >= 300 || a.fatigue >= 900 {
            return;
        }
        if let Some((act, room, repairer)) = sim.repair_errand(cx.i) {
            out.add(Need::Purpose, act, room, 200, Some(repairer));
        }
    }
}
