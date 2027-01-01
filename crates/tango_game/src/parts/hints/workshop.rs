// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A paused fitting bench. One row per assembly, with a choice of mounting points.
use super::*;
use crate::overlay::DIM;
use crate::pad::Btn;
use tango_core::game::{Exchange, Game};
use tango_core::rover::parts::Slot;

struct Choice {
    name: String,
    kind: ItemKind,
    order: Vec<(Slot, Option<usize>)>,
}

pub struct Workshop {
    pub(super) revision: usize,
    history: Vec<(Exchange, usize, usize)>,
    choices: Vec<Vec<Choice>>,
    mount: usize,
    row: usize,
    message: String,
}

impl Workshop {
    pub fn open(game: &Game) -> Self {
        Self {
            revision: 0, history: Vec::new(), choices: Self::choices(game), row: 0, mount: 0,
            message: "Removed parts go into storage at all workshops.".into(),
        }
    }

    fn choices(game: &Game) -> Vec<Vec<Choice>> {
        let mut choices = Vec::new();
        let fitted: Vec<_> = fitted(&game.items).collect();
        let on = |slot| fitted.iter().find(|(_, s, _)| *s == slot).map(|(_, _, k)| *k);
        let label = |slot: Slot| match slot {
            Slot::Wheel(2 | 3) if game.rover.spec.links > 0 => slot.name().replace("rear-", "middle "),
            _ => slot.name().replace('-', " "),
        };
        let loose: Vec<_> = game.workshop_parts().collect();
        let frame = loose.iter().copied().find(|&j| game.items[j].kind == ItemKind::LadderFrame && on(Slot::Frame).is_none());
        for (n, &i) in loose.iter().enumerate() {
            let kind = game.items[i].kind;
            if loose[..n].iter().any(|&j| game.items[j].kind == kind) {
                continue;
            }
            let mut slots: Vec<_> = game.slots_for(i).filter(|&s| on(s) != Some(kind)).collect();
            slots.sort_by_key(|&s| on(s).is_some());
            let matching = loose.iter().copied().filter(|&j| game.items[j].kind == kind);
            // Offer each complete rear assembly the available hardware can make.
            if kind.is_wheel() && let (Some(frame), Some(other)) = (frame, matching.clone().nth(1)) {
                choices.push(Choice {
                    name: format!("Frame with 2 {}S", kind.name()),
                    kind: ItemKind::LadderFrame,
                    order: vec![(Slot::Frame, Some(frame)), (Slot::Wheel(4), Some(i)), (Slot::Wheel(5), Some(other))],
                });
            }
            let set: Vec<_> = slots.iter().copied().zip(matching.map(Some)).collect();
            if set.len() > 1 {
                choices.push(Choice { name: format!("Fit {} x {}", set.len(), kind.name()), kind, order: set });
            }
            for slot in slots {
                let name = if kind.has_a_choice() { format!("Fit {}  {}", kind.name(), label(slot)) } else { format!("Fit {}", kind.name()) };
                choices.push(Choice { name, kind, order: vec![(slot, Some(i))] });
            }
        }
        // Offer the extension before its wheels, and sets before singles.
        choices.sort_by_key(|c| (c.kind != ItemKind::LadderFrame, std::cmp::Reverse(c.order.len())));
        // One step up from the top always reaches the complete rear assembly.
        let mut removable: Vec<_> = game.could_strip().map(|(i, _)| i).collect();
        removable.sort_by_key(|&i| game.items[i].fitted == Some(Slot::Frame));
        for i in removable {
            let it = &game.items[i];
            let slot = it.fitted.unwrap();
            let mut order = vec![(slot, None)];
            if slot == Slot::Frame {
                order.extend(fitted.iter().copied().filter(|(_, s, _)| matches!(s, Slot::Wheel(4..))).map(|(_, s, _)| (s, None)));
            }
            let name = if order.len() > 1 {
                "Store frame with wheels".into()
            } else if it.kind.has_a_choice() {
                format!("Store {}  {}", it.kind.name(), label(slot))
            } else {
                format!("Store {}", it.kind.name())
            };
            choices.push(Choice { name, kind: it.kind, order });
        }
        // Keep the complete set first. Move between assemblies vertically
        // and around the rover horizontally, even with a full parts store.
        let mut groups: Vec<Vec<Choice>> = Vec::new();
        for choice in choices {
            let remove = choice.order[0].1.is_none();
            if choice.kind != ItemKind::LadderFrame
                && let Some(group) = groups.iter_mut().find(|g| g[0].kind == choice.kind && g[0].order[0].1.is_none() == remove)
            {
                group.push(choice);
            } else {
                groups.push(vec![choice]);
            }
        }
        groups
    }

    pub fn shift(&mut self, back: bool) {
        let Some(group) = self.choices.get(self.row) else { return };
        let count = group.len();
        self.mount = (self.mount + if back { count - 1 } else { 1 }) % count;
        self.message.clear();
        self.revision += 1;
    }

    fn refresh(&mut self, game: &Game, exchange: Exchange) {
        self.history.push((exchange, self.row, self.mount));
        self.choices = Self::choices(game);
        self.row = 0;
        self.mount = 0;
    }

    pub fn store(&mut self, game: &mut Game) {
        self.revision += 1;
        if let Some((exchange, count)) = game.store_nearby() {
            self.refresh(game, exchange);
            self.message = format!("Stored {count} for use at any workshop.");
        } else {
            self.message = "No loose parts within five metres.".into();
        }
    }

    pub fn turn(&mut self, back: bool) {
        let count = self.choices.len().max(1);
        self.mount = 0;
        self.row = (self.row + if back { count - 1 } else { 1 }) % count;
        self.message.clear();
        self.revision += 1;
    }

    pub fn apply(&mut self, game: &mut Game) {
        let Some(group) = self.choices.get(self.row) else { return };
        let choice = &group[self.mount];
        let remove = choice.order[0].1.is_none();
        self.revision += 1;
        match game.workshop_change(&choice.order) {
            Ok(exchange) => {
                let verb = if remove { "Stored" } else { "Fitted" };
                self.message = if choice.kind == ItemKind::LadderFrame && choice.order.len() > 1 {
                    let wheels = if choice.order.len() == 3 { "both wheels" } else { "one wheel" };
                    format!("{verb}   Frame and {wheels}")
                } else {
                    format!("{verb}   {} x {}", choice.order.len(), choice.kind.name())
                };
                self.refresh(game, exchange);
            }
            Err(reason) => self.message = reason.into(),
        }
    }

    pub fn undo(&mut self, game: &mut Game) {
        if let Some((exchange, row, mount)) = self.history.pop() {
            exchange.undo(game);
            self.choices = Self::choices(game);
            self.row = row;
            self.mount = mount;
            self.message = "Undid the last change.".into();
            self.revision += 1;
        }
    }

    pub(super) fn draw(&self, play: &Play) -> Sheet {
        let mut sheet = Sheet::new(428, 194);
        sheet.write("WORKSHOP", 12, 9, 2, AMBER);
        let nearby = play.game.nearby_parts().count();
        let stored = play.game.stored_parts().count();
        let store = if play.by_pad { Btn::Y.name(play.menu.family) } else { "Tab" };
        write(&mut sheet, &format!("{stored} stored"), 128, 13, PAPER);
        if nearby > 0 {
            write(&mut sheet, &format!("{store}  Store {nearby} nearby"), 206, 13, AMBER);
        }
        let mut keys = if play.by_pad {
            let family = play.menu.family;
            format!("Up Down part   Left Right mount   {} apply   {} leave", Btn::A.name(family), Btn::B.name(family))
        } else {
            "Up Down part   Left Right mount   Enter or click apply   Esc leave".into()
        };
        if !self.history.is_empty() {
            let undo = if play.by_pad { Btn::X.name(play.menu.family) } else { "Backspace" };
            keys.push_str(&format!("   {undo} undo"));
        }
        write(&mut sheet, &keys, 12, 177, PAPER);
        write(&mut sheet, &self.message, 12, 160, AMBER);
        let Some(group) = self.choices.get(self.row) else {
            write(&mut sheet, "Bring parts close to the rover to fit them here.", 12, 66, PAPER);
            return sheet;
        };
        let choice = &group[self.mount];
        let mount = choice.order[0].0;
        let on = fitted(&play.game.items).map(|(_, s, k)| (s, k)).collect();
        let plan = Plan { mount, on, part: choice.kind };
        let remove = choice.order[0].1.is_none();
        let changed = |slot| choice.order.iter().any(|&(s, _)| s == slot);
        let mut proposed: Vec<_> = plan.on.iter().copied().filter(|&(s, _)| !changed(s)).collect();
        proposed.extend(choice.order.iter().filter_map(|&(s, i)| Some((s, play.game.items[i?].kind))));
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
        for (row, options) in self.choices.iter().enumerate().skip(start).take(5) {
            let y = 34 + (row - start) * 16;
            let selected = row == self.row;
            let index = if selected { self.mount } else { 0 };
            let entry = &options[index];
            if selected {
                sheet.fill(206..417, y-3..y+11, AMBER);
            }
            let ink = if selected { DARK } else { PAPER };
            write(&mut sheet, &entry.name, 211, y, ink);
            if options.len() > 1 {
                // A dot per possible placement, including the complete set.
                let start = 413 - options.len() * 5;
                for n in 0..options.len() {
                    let x = start + n * 5;
                    let inset = usize::from(n != index);
                    sheet.fill(x..x + 3, y + 1 + inset..y + 6 - inset, ink);
                    if n != index {
                        sheet.fill(x + 1..x + 2, y + 3..y + 4, if selected { AMBER } else { DARK });
                    }
                }
            }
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
                Slot::Frame if plan.at(Slot::Bed).is_none() => "Unload first. This takes off your only bed.",
                Slot::Frame => "Unload first. Shorter rover with less room for cargo.",
                _ => "Leaves this mount free.",
            }
        } else if mount == Slot::Frame && choice.order.len() > 1 {
            match proposed.iter().find(|(s, _)| *s == Slot::Wheel(4)).map(|(_, k)| *k) {
                Some(ItemKind::SwivelWheel) => "Long bed with rear steering. Watch the tail swing out!",
                Some(ItemKind::BushWheel) => "Long bed with wide rear tyres for soft ground.",
                _ => "Long bed with a fixed rear axle. Allow wider turns.",
            }
        } else if choice.order.len() == 2 && changed(Slot::Left) && changed(Slot::Right) {
            if choice.kind == ItemKind::PulseJet { "Matched jets push straight ahead. Mind the exhaust!" }
            else { "A float on each side keeps you level in water." }
        } else { plan.effect() };
        let exchange = match old.first() {
            _ if remove => format!("Store {} in amber", if old.len() > 1 { "parts" } else { "part" }),
            _ if mount == Slot::Frame => "Adds a bed and two hubs".into(),
            None => "Goes on empty mounts".into(),
            Some(k) if old.iter().all(|o| o == k) => format!("Stores {} x {}", old.len(), k.name()),
            _ => format!("Stores {} parts", old.len()),
        };
        write(&mut sheet, &exchange, 211, 119, DIM);
        {
            let kind = |&i: &usize| play.game.items[i].kind == choice.kind;
            let shelf = play.game.stored_parts().filter(kind).count();
            let here = play.game.nearby_parts().filter(kind).count();
            write(&mut sheet, &format!("{}   {here} nearby   {shelf} stored", choice.kind.name()), 211, 131, PAPER);
        }
        write(&mut sheet, effect, 12, 146, PAPER);
        sheet
    }
}
