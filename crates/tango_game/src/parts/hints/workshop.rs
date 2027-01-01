// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A paused fitting bench. Every row refers to actual parts lying here.
use super::*;
use crate::overlay::DIM;
use crate::pad::Btn;
use tango_core::game::Game;
use tango_core::rover::parts::Slot;

#[derive(Clone, PartialEq)]
struct Choice {
    name: String,
    kind: ItemKind,
    order: Vec<(Slot, Option<usize>)>,
}

#[derive(Clone, PartialEq)]
pub struct Workshop {
    choices: Vec<Choice>,
    row: usize,
    message: String,
}

impl Workshop {
    pub fn open(game: &Game) -> Self {
        let mut choices = Vec::new();
        let on = |slot| fitted(&game.items).find(|(_, s, _)| *s == slot).map(|(_, _, k)| k);
        let label = |slot: Slot| match slot {
            Slot::Wheel(2 | 3) if game.rover.spec.links > 0 => slot.name().replace("rear-", "middle "),
            _ => slot.name().replace('-', " "),
        };
        let loose: Vec<_> = game.workshop_parts().collect();
        for (n, &i) in loose.iter().enumerate() {
            let kind = game.items[i].kind;
            if loose[..n].iter().any(|&j| game.items[j].kind == kind) {
                continue;
            }
            let mut slots: Vec<_> = game.slots_for(i).filter(|&s| on(s) != Some(kind)).collect();
            slots.sort_by_key(|&s| on(s).is_some());
            let matching = loose.iter().copied().filter(|&j| game.items[j].kind == kind);
            let set: Vec<_> = slots.iter().copied().zip(matching.map(Some)).collect();
            if set.len() > 1 {
                choices.push(Choice { name: format!("Fit {} x {}", set.len(), kind.name()), kind, order: set });
            }
            for slot in slots {
                let name = if kind.has_a_choice() { format!("{}   {}", kind.name(), label(slot)) } else { format!("Fit {}", kind.name()) };
                choices.push(Choice { name, kind, order: vec![(slot, Some(i))] });
            }
        }
        // Offer the extension before its wheels, and sets before singles.
        choices.sort_by_key(|c| (c.kind != ItemKind::LadderFrame, std::cmp::Reverse(c.order.len())));
        for (i, _) in game.could_strip() {
            let it = &game.items[i];
            let slot = it.fitted.unwrap();
            let name = format!("Remove {}   {}", it.kind.name(), label(slot));
            choices.push(Choice { name, kind: it.kind, order: vec![(slot, None)] });
        }
        Self { choices, row: 0, message: "Parts you take off stay beside the rover.".into() }
    }

    pub fn turn(&mut self, back: bool) {
        let count = self.choices.len().max(1);
        self.row = (self.row + if back { count - 1 } else { 1 }) % count;
        self.message.clear();
    }

    pub fn apply(&mut self, game: &mut Game) {
        let Some(choice) = self.choices.get(self.row) else { return };
        let remove = choice.order[0].1.is_none();
        if game.workshop_change(&choice.order) {
            let verb = if remove { "Laid beside you" } else { "Fitted" };
            let message = format!("{verb}   {} x {}", choice.order.len(), choice.kind.name());
            *self = Self::open(game);
            self.message = message;
        } else if choice.kind == ItemKind::LadderFrame && remove {
            self.message = "Unload the bed and remove the last wheels first.".into();
        } else {
            self.message = "Need clear ground beside the rover.".into();
        }
    }

    pub(super) fn draw(&self, play: &Play) -> Sheet {
        let mut sheet = Sheet::new(428, 194);
        sheet.write("WORKSHOP", 12, 9, 2, AMBER);
        let keys = if play.by_pad {
            let family = play.menu.family;
            format!("Up Down   {} apply   {} leave", Btn::A.name(family), Btn::B.name(family))
        } else {
            "Up Down   Enter or click to apply   Esc leave".into()
        };
        write(&mut sheet, &keys, 12, 177, PAPER);
        write(&mut sheet, &self.message, 12, 160, AMBER);
        let Some(choice) = self.choices.get(self.row) else {
            write(&mut sheet, "Bring parts close to the rover to fit them here.", 12, 66, PAPER);
            return sheet;
        };
        let mount = choice.order[0].0;
        let on = fitted(&play.game.items).map(|(_, s, k)| (s, k)).collect();
        let plan = Plan { mount, on, part: choice.kind };
        let remove = choice.order[0].1.is_none();
        let changed = |slot| choice.order.iter().any(|&(s, _)| s == slot);
        let mut proposed: Vec<_> = plan.on.iter().copied().filter(|&(s, _)| !changed(s)).collect();
        if !remove {
            proposed.extend(choice.order.iter().map(|&(s, _)| (s, choice.kind)));
        }
        for (left, title, parts) in [(0, "NOW", &plan.on), (100, "PREVIEW", &proposed)] {
            let mut icon = Sheet::new(52, 47);
            let at = |slot| parts.iter().find(|(s, _)| *s == slot).map(|(_, k)| *k);
            Plan::picture(&mut icon, at, |s| changed(s) && (remove == (left == 0)));
            for (k, &ink) in icon.dots.iter().enumerate() {
                if [AMBER, PAPER, DIM, DARK].contains(&ink) {
                    let (x, y) = (left + k % 52 * 2, 37 + k / 52 * 2);
                    sheet.fill(x..x+2, y..y+2, ink);
                }
            }
            let spec = tango_core::rover::RoverSpec::fitted(parts.iter().copied());
            let weight = format!("{:.1} kg", spec.mass);
            write(&mut sheet, title, left + 52 - width(title)/2, 30, if left == 0 { PAPER } else { AMBER });
            write(&mut sheet, &weight, left + 52 - width(&weight)/2, 129, DIM);
        }
        let start = self.row.saturating_sub(2).min(self.choices.len().saturating_sub(5));
        for (row, entry) in self.choices.iter().enumerate().skip(start).take(5) {
            let y = 34 + (row - start) * 16;
            let selected = row == self.row;
            if selected {
                sheet.fill(206..417, y-3..y+11, AMBER);
            }
            write(&mut sheet, &entry.name, 211, y, if selected { DARK } else { PAPER });
        }
        let count = format!("{} of {}", self.row + 1, self.choices.len());
        write(&mut sheet, &count, 416 - width(&count), 13, DIM);
        let old: Vec<_> = choice.order.iter().filter_map(|(s,_)| plan.at(*s)).collect();
        let effect = if remove {
            match mount {
                Slot::Motor => "Chompy will have to pull you along.",
                Slot::Bed if plan.at(Slot::Frame).is_some() => "Only the bed on the rear frame remains.",
                Slot::Bed => "Leaves the frame bare. No room for cargo.",
                Slot::Wheel(_) => "This corner will ride on its hub.",
                Slot::Frame => "Unload first and take off both last wheels.",
                _ => "Leaves this mount free.",
            }
        } else if choice.order.len() == 2 && changed(Slot::Left) && changed(Slot::Right) {
            if choice.kind == ItemKind::PulseJet { "Matched jets push straight ahead. Mind the exhaust!" }
            else { "A float on each side keeps you level in water." }
        } else { plan.effect() };
        let exchange = match old.first() {
            _ if remove => "Remove the part in amber".into(),
            None => "Goes on empty mounts".into(),
            Some(k) if old.iter().all(|o| o == k) => format!("Replaces {} x {}", old.len(), k.name()),
            _ => format!("Replaces {} parts", old.len()),
        };
        write(&mut sheet, &exchange, 211, 119, DIM);
        write(&mut sheet, effect, 12, 146, PAPER);
        sheet
    }
}
