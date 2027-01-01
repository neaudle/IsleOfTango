// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A paused fitting bench. Pick up an assembly, then snap it to the rover.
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
    history: Vec<(Exchange, usize)>,
    choices: Vec<Vec<Choice>>,
    mount: usize,
    row: usize,
    placing: bool,
    message: String,
}

impl Workshop {
    pub fn open(game: &Game) -> Self {
        Self {
            revision: 0, history: Vec::new(), choices: Self::choices(game), row: 0, mount: 0, placing: false,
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
        let mut removable: Vec<_> = game.could_strip().map(|(i, _)| i).collect();
        removable.sort_by_key(|&i| game.items[i].fitted != Some(Slot::Frame));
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
        let mut groups: Vec<Vec<Choice>> = Vec::new();
        for choice in choices {
            let remove = choice.removing();
            let same = |g: &[Choice]| {
                if remove { g[0].removing() }
                else { choice.kind != ItemKind::LadderFrame && g[0].kind == choice.kind && !g[0].removing() }
            };
            if let Some(group) = groups.iter_mut().find(|g| same(g)) {
                group.push(choice);
            } else {
                groups.push(vec![choice]);
            }
        }
        groups
    }

    fn select(&mut self, row: usize, mount: usize, placing: bool) {
        (self.row, self.mount, self.placing) = (row, mount, placing);
        self.message.clear();
        self.revision += 1;
    }

    pub fn cancel(&mut self) -> bool {
        if !self.placing { return false }
        self.select(self.row, 0, false);
        true
    }

    pub fn cycle(&mut self, step: isize) {
        let Some(group) = self.choices.get(self.row) else { return };
        let wrap = |i: usize, len: usize| (i as isize + step).rem_euclid(len as isize) as usize;
        if self.placing {
            self.select(self.row, wrap(self.mount, group.len()), true);
        } else {
            self.select(wrap(self.row, self.choices.len()), 0, false);
        }
    }

    pub fn navigate(&mut self, game: &Game, dx: i32, dy: i32) {
        let Some(group) = self.choices.get(self.row) else { return };
        if !self.placing {
            if dx != 0 || self.choices.len() <= 3 {
                self.cycle((dx+dy) as isize);
            } else {
                let n = self.choices.len();
                let r = (self.row as i32 / 3 + dy).rem_euclid(n.div_ceil(3) as i32) as usize;
                self.select((3*r + self.row%3).min(n-1), 0, false);
            }
            return;
        }
        let long = game.rover.spec.links > 0;
        let (x,y) = group[self.mount].point(long);
        // Prefer a mount straight ahead over a shorter diagonal.
        let next = group.iter().enumerate().filter_map(|(i,c)| {
            let (u,v) = c.point(long);
            let (a,b) = (u-x,v-y);
            let ahead = a*dx + b*dy;
            let across = (a*dy - b*dx).abs();
            (ahead > 0).then_some((ahead + across*2, i))
        }).min();
        if let Some((_, i)) = next { self.select(self.row, i, true); }
    }

    fn first(&self) -> usize { (self.row/3).saturating_sub(2)*3 }

    pub fn pointer(&mut self, game: &Game, window: &Window, click: bool) -> bool {
        let Some(cursor) = window.physical_cursor_position() else { return false };
        let size = window.physical_size().as_vec2();
        let scale = (size / ROOM).min_element().floor().max(1.);
        let pos = ((cursor - size*0.5)/scale + Vec2::new(W as f32,H as f32)*0.5).floor().as_ivec2();
        self.point_at(game, pos, click)
    }

    fn point_at(&mut self, game: &Game, pos: IVec2, click: bool) -> bool {
        let (x,y) = (pos.x,pos.y);
        if (188..452).contains(&x) && (34..154).contains(&y) {
            let row = self.first() + ((y-34)/40*3 + (x-188)/88) as usize;
            if row < self.choices.len() && (click || (!self.placing && row != self.row)) {
                self.select(row, 0, click);
            }
        } else if self.placing && x < 188 {
            let nearest = self.choices[self.row].iter().enumerate().map(|(i,c)| {
                let (u,v) = c.point(game.rover.spec.links > 0);
                ((x-u).pow(2)+(y-v).pow(2), i)
            }).min();
            if let Some((d,i)) = nearest && d <= 22*22 {
                if i != self.mount { self.select(self.row,i,true); }
                return click;
            }
        }
        false
    }

    fn refresh(&mut self, game: &Game, exchange: Exchange) {
        self.history.push((exchange, self.row));
        self.choices = Self::choices(game);
        self.placing = false;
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

    pub fn apply(&mut self, game: &mut Game) {
        let Some(group) = self.choices.get(self.row) else { return };
        if !self.placing {
            self.select(self.row, 0, true);
            return;
        }
        let choice = &group[self.mount];
        let remove = choice.removing();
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
        if let Some((exchange, row)) = self.history.pop() {
            exchange.undo(game);
            self.choices = Self::choices(game);
            self.placing = false;
            self.row = row;
            self.mount = 0;
            self.message = "Undid the last change.".into();
            self.revision += 1;
        }
    }

    pub(crate) fn draw(&self, play: &Play) -> Sheet {
        let mut sheet = Sheet::new(W,H);
        sheet.write("WORKSHOP", 12, 10, 2, AMBER);
        let game = &play.game;
        let nearby = game.nearby_parts().count();
        let stored = game.stored_parts().count();
        let key = |btn: Btn, k: &'static str| if play.by_pad { btn.name(play.menu.family) } else { k };
        write(&mut sheet, &format!("{stored} stored"), 190, 14, PAPER);
        if nearby > 0 {
            write(&mut sheet, &format!("{}  Store {nearby} nearby", key(Btn::Y,"Tab")), 271, 14, AMBER);
        }
        let mut keys = format!("{} move    {} {}    {} {}",
            if play.by_pad { "D-pad" } else { "Arrows" }, key(Btn::A,"Enter"),
            if !self.placing { "select" } else if self.choices[self.row][0].removing() { "store" } else { "attach" },
            key(Btn::B,"Esc"), if self.placing { "back" } else { "leave" });
        if !self.history.is_empty() { keys.push_str(&format!("    {} undo", key(Btn::X,"Backspace"))); }
        write(&mut sheet, &keys, 12, 267, PAPER);
        write(&mut sheet, &self.message, 12, 250, AMBER);
        let Some(group) = self.choices.get(self.row) else {
            write(&mut sheet, "Bring parts close to the rover to fit them here.", 12, 66, PAPER);
            return sheet;
        };
        let choice = &group[self.mount];
        let mount = choice.order[0].0;
        let on = fitted(&play.game.items).map(|(_, s, k)| (s, k)).collect();
        let plan = Plan { mount, on, part: choice.kind };
        let remove = choice.removing();
        let changed = |slot| choice.order.iter().any(|&(s, _)| s == slot);
        let mut proposed: Vec<_> = plan.on.iter().copied().filter(|&(s, _)| !changed(s)).collect();
        proposed.extend(choice.order.iter().filter_map(|&(s, i)| Some((s, play.game.items[i?].kind))));
        let weight = tango_core::rover::RoverSpec::fitted(proposed.iter().copied()).mass;
        let before = game.rover.spec.mass;
        write(&mut sheet, &format!("{before:.1} kg   to   {weight:.1} kg"), 43, 205, DIM);
        let parts = if remove || !self.placing { &plan.on } else { &proposed };
        let mut icon = Sheet::new(52,47);
        Plan::picture(&mut icon, |slot| parts.iter().find(|(s,_)| *s == slot).map(|(_,k)| *k), |s| self.placing && changed(s));
        for (k,&ink) in icon.dots.iter().enumerate() {
            if [AMBER,PAPER,DIM,DARK].contains(&ink) {
                let (x,y) = diagram_point((k%52) as i32,(k/52) as i32);
                let (x,y) = (x as usize,y as usize);
                sheet.fill(x..x+4,y..y+4,ink);
            }
        }
        let long = game.rover.spec.links > 0;
        for (i,c) in group.iter().enumerate() {
            let (x,y) = c.point(long);
            let (x,y) = (x as usize,y as usize);
            let active = self.mount == i;
            if !self.placing { break }
            let ink = if active { AMBER } else { [102,211,218,255] };
            let r = if active { 15 } else { 6 };
            if !active {
                sheet.fill(x-7..x+8,y-7..y+8,DARK);
            }
            for u in [x-r,x+r] {
                for v in [y-r,y+r] {
                    let a = if u<x { u } else { u-3 };
                    let b = if v<y { v } else { v-3 };
                    sheet.fill(a..a+5,v..v+2,ink);
                    sheet.fill(u..u+2,b..b+5,ink);
                }
            }
            if c.set() {
                sheet.fill(x-9..x+10,y-5..y+6,DARK);
                write(&mut sheet,"SET",x-7,y-3,ink);
            }
        }
        let start = self.first();
        for (n,g) in self.choices.iter().skip(start).take(9).enumerate() {
            let (x,y) = (188+n%3*88,34+n/3*40);
            let selected = start+n == self.row;
            let ink = if selected { AMBER } else { DIM };
            sheet.fill(x..x+85,y..y+37,ink);
            sheet.fill(x+1..x+84,y+1..y+36,if selected { [65,49,30,255] } else { DARK });
            g[0].tile(&mut sheet,game,x,y,if selected { AMBER } else { PAPER });
        }
        if self.choices.len() > 9 {
            write(&mut sheet,&format!("{} of {}",self.row+1,self.choices.len()),390,14,DIM);
        }
        sheet.fill(188..449,159..160,DIM);
        sheet.write(&choice.name,188,166,if choice.name.len() <= 21 { 2 } else { 1 },AMBER);
        let note = if remove {
            if self.placing { "Amber parts go into storage".into() } else { "Select a part on the rover to store it".into() }
        } else {
            let same = |&i: &usize| game.items[i].kind == choice.kind;
            format!("{} nearby    {} stored    {} on rover", game.nearby_parts().filter(same).count(),
                game.stored_parts().filter(same).count(),plan.on.iter().filter(|(_,k)| *k==choice.kind).count())
        };
        write(&mut sheet,&note,188,190,PAPER);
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
            _ if remove => format!("Stores {} part{}",old.len(),if old.len()==1 { "" } else { "s" }),
            _ if mount == Slot::Frame => "Adds a bed and two hubs".into(),
            None => "Goes on empty mounts".into(),
            Some(k) if old.iter().all(|o| o == k) => format!("Stores {} x {}", old.len(), k.name()),
            _ => format!("Stores {} parts", old.len()),
        };
        write(&mut sheet, &exchange, 188, 204, DIM);
        sheet.fill(12..450,222..223,DIM);
        let help = if !self.placing { "" }
            else if group[0].set() { "Choose SET for the group or move to a single mount." }
            else if remove || group.len()>1 { "Move between the marked mounts." }
            else { "Ready to fit." };
        if self.message.is_empty() { write(&mut sheet,help,12,250,AMBER); }
        write(&mut sheet, effect, 12, 233, PAPER);
        let prompt = if !self.placing { "Your rover" } else if remove { "Remove" } else { "Choose mount" };
        write(&mut sheet,prompt,93-width(prompt)/2,31,if self.placing { AMBER } else { PAPER });
        sheet
    }
}

const W: usize = 464;
const H: usize = 286;

fn diagram_point(u: i32,v: i32) -> (i32,i32) { (93+4*(u-26),29+4*v) }

impl Choice {
    fn removing(&self) -> bool { self.order[0].1.is_none() }
    fn set(&self) -> bool { self.order.len()>1 && self.kind != ItemKind::LadderFrame }

    // Centres in the same nose-up drawing used for fitting by claw.
    fn point(&self, long: bool) -> (i32,i32) {
        use Slot::*;
        let long = long || self.kind == ItemKind::LadderFrame;
        let y = if long { 6 } else { 12 };
        let end = y + if long { 30 } else { 18 };
        let (u,v) = match self.order[0].0 {
            _ if self.set() => (26,y+9),
            Wheel(n) => (if n%2==0 {15} else {37},y+4+11*i32::from(n/2)),
            Left => (8,y+9),
            Right => (44,y+9),
            Tail => (26,end+3),
            Bed => (26,y+8),
            Frame => (26,y+21),
            Motor => (26,end-4),
            Hat => (26,y),
        };
        diagram_point(u,v)
    }

    fn tile(&self, s: &mut Sheet, game: &Game, x: usize, y: usize, ink: crate::overlay::Ink) {
        use ItemKind::*;
        let kit = self.kind==LadderFrame && self.order.len()>1;
        let kind = if kit && !self.removing() { game.items[self.order[1].1.unwrap()].kind } else { self.kind };
        let label = if self.removing() { "Remove" }
            else if kit { match kind { BushWheel=>"Bush axle",SwivelWheel=>"Swivel axle",_=>"Road axle" } }
            else { kind.name() };
        write(s,label,x+42-width(label)/2,y+25,ink);
        let (u,v) = (x+42,y+13);
        let mut block = |a:usize,b:usize,w:usize,h:usize| s.fill(x+a..x+a+w,y+b..y+b+h,ink);
        match kind {
            _ if self.removing() => {
                block(31,14,22,2); block(31,14,2,6); block(51,14,2,6); block(31,19,22,2);
                block(41,4,2,9);
                for i in 0..5 { block(37+i,8+i,2,2); block(45-i,8+i,2,2); }
            }
            RoadWheel|BushWheel|SwivelWheel => {
                let w = if kind==BushWheel { 7 } else { 5 };
                if kit { block(28,12,28,3); }
                for t in if kit { &[28,56][..] } else { &[42][..] } {
                    s.fill(t+x-w..t+x+w,v-7..v+7,ink);
                    s.fill(t+x-w+2..t+x+w-2,v-9..v+9,ink);
                    for d in [5,9,13,17] { s.fill(t+x-w+2..t+x+w-2,y+d..y+d+1,DARK); }
                    if kind==SwivelWheel { s.fill(t+x-2..t+x+2,v-3..v+3,DARK); }
                }
            }
            Flatbed|LadderFrame => {
                block(27,5,30,2); block(27,18,30,2);
                for i in (28..57).step_by(if kind==Flatbed {4} else {9}) { block(i,8,3,9); }
            }
            Float|PulseJet => {
                block(26,10,31,7); block(29,8,26,11);
                if kind==PulseJet { block(56,7,3,13); s.fill(u-9..u+10,v-2..v+3,DARK); }
            }
            _ => {
                block(30,7,21,13); block(51,11,6,5);
                for i in (32..50).step_by(4) { s.fill(x+i..x+i+2,v-4..v+4,DARK); }
            }
        }
    }
}
