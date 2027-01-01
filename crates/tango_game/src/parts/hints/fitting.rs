// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The same place the claw is aimed at, seen from above with the nose up.
use super::*;
use crate::overlay::DIM;
use tango_core::rover::parts::Slot;

#[derive(PartialEq)]
pub(super) struct Plan {
    pub(super) mount: Slot,
    pub(super) part: ItemKind,
    pub(super) on: Vec<(Slot, ItemKind)>,
}

/// What fitting this there does, in a line, with these on already.
pub(crate) fn effect(mount: Slot, part: ItemKind, on: &[(Slot, ItemKind)]) -> &'static str {
    Plan { mount, part, on: on.to_vec() }.effect()
}

impl Plan {
    pub(super) fn offered(play: &Play) -> Option<Self> {
        let mount = play.chomp.slot?;
        let part = play.game.items[play.game.arm.held?.item].kind;
        if !part.comes_off() || play.game.arm.chompy.task != tango_core::chompy::Task::Carry {
            return None;
        }
        let on = fitted(&play.game.items).map(|(_, s, k)| (s, k)).collect();
        Some(Self { mount, part, on })
    }

    pub(super) fn at(&self, slot: Slot) -> Option<ItemKind> {
        self.on.iter().find(|(s, _)| *s == slot).map(|(_, k)| *k)
    }

    fn after(&self, slot: Slot) -> Option<ItemKind> {
        if slot == self.mount { Some(self.part) } else { self.at(slot) }
    }

    fn exchange(&self) -> String {
        match self.at(self.mount) {
            Some(old) if old == self.part => "Same part here already".into(),
            Some(old) => format!("Chompy keeps the {}", old.name().to_lowercase()),
            None => "Empty mount".into(),
        }
    }

    pub(super) fn effect(&self) -> &'static str {
        use ItemKind::*;
        use Slot::*;
        let opposite = match self.mount {
            HighLeft => self.at(HighRight),
            HighRight => self.at(HighLeft),
            WingLeft => self.at(WingRight),
            WingRight => self.at(WingLeft),
            Wheel(i) => self.at(Wheel(i ^ 1)),
            Left => self.at(Right),
            Right => self.at(Left),
            _ => None,
        };
        let wings = [WingLeft, WingRight].iter().all(|&s| self.after(s) == Some(GullWing));
        let both = |k| self.after(Left) == Some(k) && self.after(Right) == Some(k);
        let raised = [HighLeft, HighRight].iter().all(|&s| self.after(s) == Some(PulseJet));
        match self.part {
            Float | PulseJet if both(Float) && raised => "Twin water racer! Steer under power. Watch the heat.",
            PulseJet if raised => "High jets leave both sides free for floats or legs.",
            PulseJet if matches!(self.mount, HighLeft | HighRight) => "Above the spray. Fit its mate to push straight.",
            Float | PulseJet | GullWing if wings && both(Float) && self.after(Tail) == Some(PulseJet) =>
                "Floatplane! Hold wings and forward on open water.",
            Float | GullWing if wings && both(Float) => "Add a tail jet to take off from water.",
            PulseJet | GullWing if wings && both(PulseJet) => "Twin jets! Drive with wings out to climb.",
            _ if matches!(self.mount, Twin(_)) => "Wider stance. Spreads heavy loads over sand, snow and mud.",
            PaddleWheel if !both(Float) => "Fit side floats so the scoops clear the water.",
            PaddleWheel if opposite != Some(PaddleWheel) => "One pulls in circles. Fit its mate on the other side.",
            PaddleWheel => "On water, release the pedal and steer to spin in place!",
            BushWheel => "Sinks less in sand, mud and snow. Less grip on pavement.",
            RoadWheel => "Good grip on hard roads. Sinks deeper in soft ground.",
            SwivelWheel => {
                // A fixed wheel behind the last swivel moves the pivot aft.
                let back = [self.at(Wheel(4)), self.at(Wheel(5))];
                if matches!(self.mount, Wheel(2 | 3)) && back.iter().any(Option::is_some) {
                    if back.contains(&Some(SwivelWheel)) {
                        "Near the turning centre. Little steering here."
                    } else {
                        "Turns with the nose at low speed. Try the last axle too."
                    }
                } else {
                    "Tighter turns at low speed. Watch the tail swing out!"
                }
            }
            Float if self.mount == Tail => "Lifts the tail in water. Takes the trailer's place.",
            Float if opposite == Some(Float) => "Stay level. Try the crossing to the Button from the Nab.",
            Float => "Lifts this side in water. Balance it with another float.",
            PulseJet | GullWing if wings && self.after(Tail) == Some(PulseJet) =>
                "Wings out? Drive forward to fire, coast to glide.",
            PulseJet if self.mount == Tail => "Steers with you. Takes the trailer's place.",
            PulseJet if opposite == Some(PulseJet) => "Matched jets push straight ahead. Mind the exhaust!",
            PulseJet => "One side jet spins you round. Try the tail to steer.",
            GullWing if opposite == Some(GullWing) => "Brake to flare. Fit floats or jets below the wings.",
            GullWing => "Lifts one side. Fit both wings to glide.",
            SpringLeg if self.mount == Tail && self.at(Left) == Some(SpringLeg) && self.at(Right) == Some(SpringLeg) => "Three legs! Squash them tight for a front flip.",
            SpringLeg if self.mount == Tail => "Kicks the tail up over the nose. Takes the trailer's place.",
            SpringLeg if opposite == Some(SpringLeg) => "A pair leaps level. Squash them, then let go at the edge!",
            SpringLeg => "One side leg rolls you over. A pair leaps level.",
            LadderFrame => "Extra bed, two hubs and high mounts for twin jets.",
            Flatbed => "Carries cargo between low rails. Take bends gently.",
            RallyMotor => "Strong pull and high top speed. Brake early.",
            Clockwork => "Back up to wind the spring, then floor it!",
            StockMotor => "Steady pull and a modest top speed.",
            _ => "",
        }
    }

    pub(super) fn lines(&self) -> [String; 2] {
        [self.exchange(), self.effect().into()]
    }

    pub(super) fn diagram(&self, sheet: &mut Sheet) {
        Self::picture(sheet, |s| self.after(s), |s| self.mount == s);
    }

    pub(super) fn picture(sheet: &mut Sheet, at: impl Fn(Slot) -> Option<ItemKind>, marked: impl Fn(Slot) -> bool) {
        use Slot::*;
        let long = at(Frame).is_some();
        let y = if long { 6 } else { 12 };
        let bottom = y + if long { 30 } else { 18 };
        let ink = |s| if marked(s) { AMBER } else if at(s).is_some() { PAPER } else { DIM };
        // Rails, lamps and Chompy's eyes.
        sheet.fill(19..33, y..bottom, DIM);
        sheet.fill(20..32, y + 1..bottom - 1, DARK);
        sheet.fill(20..23, y..y + 2, PAPER);
        sheet.fill(29..32, y..y + 2, PAPER);
        sheet.fill(23..29, y - 2..y + 4, PAPER);
        for x in [24, 27] {
            sheet.fill(x..x + 1, y - 1..y + 1, DARK);
        }
        for (s, start, end) in [(Bed, y + 5, y + 11), (Frame, y + 18, bottom - 1), (Motor, bottom - 6, bottom - 2)] {
            if at(s).is_some() {
                sheet.fill(21..31, start..end, ink(s));
                for row in (start + 1..end).step_by(2) {
                    sheet.fill(22..30, row..row + 1, DARK);
                }
            }
        }
        for i in 0..if long { 6 } else { 4 } {
            let s = Wheel(i);
            let x = if i % 2 == 0 { 15 } else { 37 };
            let top = y + i as usize / 2 * 11;
            let part = at(s);
            let w = if part == Some(ItemKind::BushWheel) { 3 } else { 2 };
            let axle = if i % 2 == 0 { x - 2..19 } else { 33..x + 2 };
            sheet.fill(axle, top + 3..top + 5, DIM);
            if at(Twin(i)).is_some() {
                let u = if i == 2 { x-2*w-1 } else { x+2*w+1 };
                sheet.fill(u-w..u+w, top+1..top+7, ink(Twin(i)));
            }
            if part.is_some() {
                sheet.fill(x - w..x + w, top + 1..top + 7, ink(s));
                sheet.fill(x - w + 1..x + w - 1, top..top + 8, ink(s));
                if part == Some(ItemKind::BushWheel) {
                    for row in [top + 1, top + 6] {
                        sheet.fill(x - 2..x + 2, row..row + 1, DARK);
                    }
                }
                if part == Some(ItemKind::PaddleWheel) {
                    for row in [top + 1, top + 3, top + 5] {
                        sheet.fill(x - 3..x + 3, row..row + 1, ink(s));
                    }
                }
                if part == Some(ItemKind::SwivelWheel) {
                    sheet.fill(x - 1..x + 1, top + 3..top + 5, DARK);
                }
            }
        }
        for (s, x) in [(HighLeft, 6), (HighRight, 42)] {
            if at(s).is_some() {
                sheet.fill(x..x+4, bottom-10..bottom+4, ink(s));
                sheet.fill(x+1..x+3, bottom-9..bottom+2, DARK);
            }
        }
        for (s, x) in [(WingLeft, 0), (WingRight, 47)] {
            if at(s).is_some() {
                sheet.fill(x..x+5, y+5..y+13, ink(s));
                sheet.fill(x+1..x+4, y+6..y+7, DARK);
            }
        }
        for (s, x) in [(Left, 6), (Right, 42)] {
            if at(s) == Some(ItemKind::SpringLeg) {
                // End on, from above.
                sheet.fill(x..x + 4, y + 6..y + 12, ink(s));
                sheet.fill(x - 1..x + 5, y + 7..y + 11, ink(s));
                sheet.fill(x + 1..x + 3, y + 8..y + 10, DARK);
            } else if at(s).is_some() {
                sheet.fill(x..x + 4, y + 1..y + 17, ink(s));
                let line = if at(s) == Some(ItemKind::PulseJet) { 15 } else { 5 };
                sheet.fill(x + 1..x + 3, y + 2..y + line, DARK);
            }
        }
        if at(Tail).is_some() {
            let w = if at(Tail) == Some(ItemKind::Float) { 10 } else { 3 };
            sheet.fill(26 - w..26 + w, bottom + 1..bottom + 5, ink(Tail));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ItemKind::*;
    use Slot::*;

    #[test]
    fn fitting_plan_accounts_for_the_last_axle_and_the_opposite_mount() {
        let mut plan = Plan { mount: Wheel(2), part: SwivelWheel, on: tango_core::rover::STOCK.to_vec() };
        assert!(plan.exchange().contains("road wheel"));
        assert!(plan.effect().contains("tail swing"));
        plan.on.push((Frame, LadderFrame));
        plan.on.push((Wheel(4), RoadWheel));
        assert!(plan.effect().contains("with the nose"));
        let actions = [Hint { key: "CLICK".into(), does: "fit the swivel wheel, middle left".into() }, Hint { key: "SPACE".into(), does: "next mount".into() }];
        let sheet = draw(&actions, Some(&plan));
        assert!(sheet.wide < ROOM.x as usize);
        assert_eq!(sheet.dots[19 * sheet.wide + 15], AMBER);
        plan.mount = Right;
        plan.part = PulseJet;
        assert!(plan.effect().contains("spins"));
        plan.on.push((Left, PulseJet));
        assert!(plan.effect().contains("straight"));
        plan.part = SpringLeg;
        assert!(plan.effect().contains("rolls you over"));
        plan.on.retain(|(slot, _)| *slot != Left);
        plan.on.extend([(Left, SpringLeg), (Right, SpringLeg)]);
        assert!(plan.effect().contains("leaps level"));
        plan.mount = Tail;
        assert!(plan.effect().contains("flip"));
    }
}
