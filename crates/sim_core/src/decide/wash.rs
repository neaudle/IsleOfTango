//! The wash house (`wash_house.rs`): a hot soak, lighting the copper, and
//! carrying water to the tank.

use super::*;

/// A hot soak at the wash house instead of a chair at home, while the copper
/// is hot and a tub is free (`wash_house.rs`).
pub(super) struct Bathhouse;
impl Provider for Bathhouse {
    fn name(&self) -> &'static str {
        wash_house::BATH
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if cx.bedtime {
            return;
        }
        if let Some((room, _)) = sim.bath_offer(cx.i) {
            out.add(Need::Ease, Rest, room, Sim::bath_worth(cx.a), None);
        }
    }
}

/// The hall keeper's afternoon walk to light the wash-house copper.
pub(super) struct Copper;
impl Provider for Copper {
    fn name(&self) -> &'static str {
        wash_house::STOKE
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some(room) = sim.stoke_offer(cx.i) {
            out.add(Need::Purpose, Personal, room, cx.work.max(100) + 30, None);
        }
    }
}

/// The hall keeper fetches a reserve load, then walks it to the tank.
pub(super) struct WashWater(pub(super) &'static str);
impl Provider for WashWater {
    fn name(&self) -> &'static str {
        self.0
    }
    fn offer(&self, sim: &Sim, cx: &Ctx, out: &mut Offers) {
        if let Some((room, leg)) = sim.wash_water_offer(cx.i)
            && leg == self.0
        {
            out.add(Need::Purpose, Personal, room, cx.work.max(110) + 45, None);
        }
    }
}
