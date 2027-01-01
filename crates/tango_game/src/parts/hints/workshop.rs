// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A paused fitting bench. Pick up an assembly, then snap it to the rover.
use super::*;
use crate::overlay::DIM;
use crate::pad::Btn;
use crate::rover_view::bench::View;
use std::sync::OnceLock;
use tango_core::game::{Exchange, Game};
use tango_core::arm::Socket;
use tango_core::rover::parts::Slot;

#[path = "builds.rs"]
mod builds;
#[path = "packing.rs"]
mod packing;

struct Choice {
    name: String,
    location: String,
    kind: ItemKind,
    order: Vec<(Slot, Option<usize>)>,
}

pub struct Workshop {
    pub(super) revision: usize,
    socket: Option<Socket>,
    pack: Option<packing::Tray>,
    book: Option<builds::Selection>,
    angle: i32,
    view: OnceLock<View>,
    history: Vec<(Exchange, usize)>,
    choices: Vec<Vec<Choice>>,
    mount: usize,
    row: usize,
    placing: bool,
    dragging: bool,
    message: String,
}

impl Workshop {
    pub fn open(game: &Game) -> Self {
        Self {
            revision: 0, socket: None, pack: None, book: None, angle: 0, view: OnceLock::new(), history: Vec::new(), choices: Self::choices(game), row: 0, mount: 0, placing: false,
            dragging: false, message: String::new(),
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
                    location: String::new(),
                    name: format!("Frame with 2 {}S", kind.name()),
                    kind: ItemKind::LadderFrame,
                    order: vec![(Slot::Frame, Some(frame)), (Slot::Wheel(4), Some(i)), (Slot::Wheel(5), Some(other))],
                });
            }
            // Build each side from what is already there, then offer both
            // together if the loose wheels stretch that far.
            slots.retain(|s| !matches!(s, Slot::Twin(_)));
            if matches!(kind, ItemKind::RoadWheel | ItemKind::BushWheel) {
                let mut both = Vec::new();
                for (hub, side) in [(2, Slot::Left), (3, Slot::Right)] {
                    let outer = Slot::Twin(hub);
                    if on(side).is_some() || on(outer).is_some() { continue; }
                    let mut order = vec![(outer, Some(i))];
                    if on(Slot::Wheel(hub)) != Some(kind) {
                        let Some(other) = matching.clone().nth(1) else { continue };
                        order.push((Slot::Wheel(hub), Some(other)));
                    }
                    both.extend(order.iter().map(|&(s, _)| s));
                    choices.push(Choice { location: label(outer), name: format!("Double {}", kind.name()), kind, order });
                }
                if both.contains(&Slot::Twin(2)) && both.contains(&Slot::Twin(3)) && matching.clone().count() >= both.len() {
                    let order = both.into_iter().zip(matching.clone().map(Some)).collect();
                    choices.push(Choice { location: String::new(), name: "Double both sides".into(), kind, order });
                }
            }
            // Keep a matched pair together instead of putting one
            // on the tail and one outboard, or evicting a float.
            if kind == ItemKind::PulseJet && slots.contains(&Slot::HighLeft) && slots.contains(&Slot::HighRight)
                && [Slot::Left, Slot::Right].iter().any(|s| !slots.contains(s) || on(*s).is_some()) {
                slots.sort_by_key(|s| !s.on_extension());
            }
            let set: Vec<_> = slots.iter().copied().zip(matching.map(Some)).collect();
            if set.len() > 1 {
                choices.push(Choice { location: String::new(), name: format!("Fit {} x {}", set.len(), kind.name()), kind, order: set });
            }
            for slot in slots {
                let name = format!("Fit {}", kind.name());
                choices.push(Choice { name, location: label(slot), kind, order: vec![(slot, Some(i))] });
            }
        }
        // Offer the extension before its wheels, and sets before singles.
        choices.sort_by_key(|c| (c.kind != ItemKind::LadderFrame, c.twin(), std::cmp::Reverse(c.order.len())));
        let mut removable: Vec<_> = game.could_strip().map(|(i, _)| i).collect();
        removable.sort_by_key(|&i| game.items[i].fitted != Some(Slot::Frame));
        for i in removable {
            let it = &game.items[i];
            let slot = it.fitted.unwrap();
            let mut order = vec![(slot, None)];
            if slot == Slot::Frame {
                order.extend(fitted.iter().copied().filter(|(_, s, _)| s.on_extension()).map(|(_, s, _)| (s, None)));
            }
            let name = if slot == Slot::Frame && order.iter().any(|(s, _)| matches!(s, Slot::HighLeft | Slot::HighRight)) {
                "Store frame and gear".into()
            } else if order.len() > 1 {
                "Store frame with wheels".into()
            } else {
                format!("Store {}", it.kind.name())
            };
            choices.push(Choice { name, location: label(slot), kind: it.kind, order });
        }
        let mut groups: Vec<Vec<Choice>> = Vec::new();
        for choice in choices {
            let remove = choice.removing();
            let same = |g: &[Choice]| {
                if remove { g[0].removing() }
                else { choice.kind != ItemKind::LadderFrame && g[0].kind == choice.kind && !g[0].removing() && g[0].twin() == choice.twin() }
            };
            if let Some(group) = groups.iter_mut().find(|g| same(g)) {
                group.push(choice);
            } else {
                groups.push(vec![choice]);
            }
        }
        groups
    }

    pub(crate) fn view(&self, game: &Game) -> &View {
        self.view.get_or_init(|| {
            if let Some(sel) = self.book && !sel.save && let Some(parts) = &game.builds[sel.index] {
                let mut preview = parts.clone();
                preview.extend(fitted(&game.items).filter(|(_, _, k)| !k.comes_off()).map(|(_, s, k)| (s, k)));
                let mut arm = game.arm.clone();
                arm.spec.base.x = game.build_sockets[sel.index].x();
                return View::new(preview, arm, self.angle, None, CENTRE);
            }
            let choice = self.placing.then(|| &self.choices[self.row][self.mount]).filter(|c| !c.removing());
            let parts = choice.map_or_else(
                || fitted(&game.items).map(|(_, s, k)| (s, k)).collect(),
                |c| c.proposed(game),
            );
            let mut arm = game.arm.clone();
            if let Some(s) = self.socket { arm.spec.base.x = s.x(); }
            View::new(parts, arm, self.angle, choice.map(|c| c.kind), CENTRE)
        })
    }

    pub fn turn(&mut self, step: i32) {
        self.angle = (self.angle+step).rem_euclid(16);
        self.view.take();
        self.revision += 1;
    }

    fn select(&mut self, row: usize, mount: usize, placing: bool) {
        if self.placing || placing { self.view.take(); }
        if !placing || self.row != row { self.dragging = false; }
        (self.row, self.mount, self.placing) = (row, mount, placing);
        self.message.clear();
        self.revision += 1;
    }

    pub fn toggle_arm(&mut self, game: &Game) {
        let open = self.socket.is_none();
        self.pack = None;
        self.select_build(None);
        self.socket = open.then_some(game.rover.socket);
    }

    fn preview_arm(&mut self, socket: Socket) {
        self.socket = Some(socket);
        self.view.take();
        self.revision += 1;
    }

    pub fn cancel(&mut self) -> bool {
        if self.socket.take().is_some() {
            self.select_build(None);
            return true;
        }
        if self.pack.take().is_some() {
            self.select(self.row, 0, false);
            return true;
        }
        if let Some(sel) = self.book {
            self.select_build(sel.confirm.then_some(builds::Selection { confirm: false, ..sel }));
            return true;
        }
        if !self.placing { return false }
        self.select(self.row, 0, false);
        true
    }

    pub fn cycle(&mut self, game: &Game, step: isize) {
        if self.socket.is_some() || self.pack.is_some() || self.book.is_some() { return self.navigate(game, 0, step as i32); }
        let Some(group) = self.choices.get(self.row) else { return };
        let wrap = |i: usize, len: usize| (i as isize + step).rem_euclid(len as isize) as usize;
        if self.placing {
            self.select(self.row, wrap(self.mount, group.len()), true);
        } else {
            self.select(wrap(self.row, self.choices.len()), 0, false);
        }
    }

    pub fn navigate(&mut self, game: &Game, dx: i32, dy: i32) {
        if let Some(s) = self.socket {
            let index = Socket::ALL.iter().position(|&v| v == s).unwrap() as i32;
            return self.preview_arm(Socket::ALL[(index + dx + dy).rem_euclid(3) as usize]);
        }
        if let Some(pack) = &mut self.pack {
            pack.navigate(game, dx, dy);
            self.message.clear();
            self.revision += 1;
            return;
        }
        if let Some(sel) = self.book {
            let index = (sel.index as i32 + dy).rem_euclid(game.builds.len() as i32) as usize;
            let save = game.builds[index].is_none() || (dx != 0 && !sel.save);
            return self.select_build(Some(builds::Selection { index, save, confirm: false }));
        }
        let Some(group) = self.choices.get(self.row) else { return };
        if !self.placing {
            if dx != 0 || self.choices.len() <= 3 {
                self.cycle(game, (dx+dy) as isize);
            } else {
                let n = self.choices.len();
                let r = (self.row as i32 / 3 + dy).rem_euclid(n.div_ceil(3) as i32) as usize;
                self.select((3*r + self.row%3).min(n-1), 0, false);
            }
            return;
        }
        let view = self.view(game);
        let (x,y) = group[self.mount].point(view);
        // Prefer a mount straight ahead over a shorter diagonal.
        let next = group.iter().enumerate().filter_map(|(i,c)| {
            let (u,v) = c.point(view);
            let (a,b) = (u-x,v-y);
            let ahead = a*dx + b*dy;
            let across = (a*dy - b*dx).abs();
            (ahead > 0).then_some((ahead + across*2, i))
        }).min();
        if let Some((_, i)) = next { self.select(self.row, i, true); }
    }

    fn first(&self) -> usize { (self.row/3).saturating_sub(2)*3 }

    pub fn pointer(&mut self, game: &Game, window: &Window, click: bool, release: bool) -> bool {
        let drop = release && std::mem::take(&mut self.dragging);
        if release && !drop && !click { return false; }
        if click { self.dragging = false; }
        let Some(cursor) = window.physical_cursor_position() else { return false };
        let size = window.physical_size().as_vec2();
        let scale = super::bench_scale(size);
        let pos = ((cursor - size*0.5)/scale + CENTRE).floor().as_ivec2();
        let over_rover = (6..184).contains(&pos.x) && (28..203).contains(&pos.y);
        self.point_at(game, pos, click || (drop && over_rover && self.placing))
    }

    fn point_at(&mut self, game: &Game, pos: IVec2, click: bool) -> bool {
        let (x,y) = (pos.x,pos.y);
        if click && (376..453).contains(&x) && (6..28).contains(&y) {
            self.toggle_builds(game);
            return false;
        }
        if click && !self.placing && self.book.is_none() && (114..181).contains(&x) && (6..28).contains(&y) {
            self.toggle_pack(game);
            return false;
        }
        if self.pack.is_none() && self.book.is_none() && !self.placing && click && (9..109).contains(&x) && (6..28).contains(&y) {
            self.toggle_arm(game);
            return false;
        }
        if let Some(s) = self.socket {
            if (188..452).contains(&x) && (57..153).contains(&y) {
                let socket = Socket::ALL[((x-188)/88) as usize];
                if socket != s { self.preview_arm(socket); }
                return click;
            }
            return false;
        }
        if let Some(pack) = &mut self.pack {
            if !click { return false; }
            self.revision += 1;
            self.message.clear();
            return pack.click(game, x, y);
        }
        if let Some(sel) = self.book {
            if (188..452).contains(&x) && (34..194).contains(&y) {
                let index = ((y-34)/40) as usize;
                let save = x >= 388 || game.builds[index].is_none();
                if (index, save) != (sel.index, sel.save) {
                    self.select_build(Some(builds::Selection { index, save, confirm: false }));
                }
                return click;
            }
            return false;
        }
        if (188..452).contains(&x) && (34..154).contains(&y) {
            let row = self.first() + ((y-34)/40*3 + (x-188)/88) as usize;
            if row < self.choices.len() && (click || (!self.placing && (row != self.row || !self.message.is_empty()))) {
                // Selecting a fitted wheel first means "this hub", even
                // when there are enough spares for the whole machine.
                let mount = if self.placing && row != self.row {
                    let slot = self.choices[self.row][self.mount].order[0].0;
                    self.choices[row].iter().position(|c| !c.set() && c.order[0].0 == slot).unwrap_or(0)
                } else { 0 };
                self.select(row, mount, click);
                self.dragging = click && !self.choices[row][mount].removing();
            }
        } else if (6..184).contains(&x) && (28..203).contains(&y) {
            let row = if self.placing { self.row } else {
                let Some(r) = self.choices.iter().position(|g| g[0].removing()) else { return false };
                r
            };
            let group = &self.choices[row];
            let view = self.view(game);
            let hit = view.pick(pos);
            // Small targets also have a clickable centre. Honour a visible
            // triangle before falling back to a nearby empty socket.
            let nearest = group.iter().enumerate().filter_map(|(i,c)| {
                let (u,v) = c.point(view);
                let d = (x-u).pow(2)+(y-v).pow(2);
                if c.set() { return ((x-u).abs()<=13 && (y-v).abs()<=7).then_some((-3,i)) }
                if (self.placing || self.row==row) && d<=5*5 { return Some((-2,i)) }
                if hit==Some(c.order[0].0) {return Some((-1,i))}
                if hit.is_some_and(|slot| c.order.iter().any(|&(s,_)| s==slot)) {
                    return Some((0,i));
                }
                (d<=9*9).then_some((d,i))
            }).min();
            if let Some((_,i)) = nearest {
                let confirm = self.placing && click && (!group[i].removing() || i==self.mount);
                if self.row!=row || self.mount!=i || (!self.placing && (click || !self.message.is_empty())) {
                    self.select(row,i,self.placing || click);
                }
                return confirm;
            }
        }
        false
    }

    fn refresh(&mut self, game: &Game, exchange: Exchange) {
        self.socket = None;
        self.book = None;
        self.history.push((exchange, self.row));
        self.view.take();
        self.choices = Self::choices(game);
        self.dragging = false;
        self.placing = false;
        self.row = 0;
        self.mount = 0;
    }

    pub fn store(&mut self, game: &mut Game) {
        if self.pack.is_some() || self.socket.is_some() { return; }
        self.revision += 1;
        if let Some((exchange, count)) = game.store_nearby() {
            self.refresh(game, exchange);
            self.message = format!("Stored {count} for use at any workshop.");
        } else {
            self.message = "No loose parts within five metres.".into();
        }
    }

    pub fn apply(&mut self, game: &mut Game) {
        if let Some(socket) = self.socket {
            if socket == game.rover.socket {
                self.cancel();
            } else if let Ok(exchange) = game.workshop_build(&[], socket) {
                self.refresh(game, exchange);
                self.message = format!("Chompy   {}", socket_name(socket));
                self.revision += 1;
            }
            return;
        }
        if self.pack.is_some() { return self.pack_part(game); }
        if let Some(sel) = self.book { return self.choose_build(game, sel); }
        let Some(group) = self.choices.get(self.row) else { return };
        if !self.placing {
            self.select(self.row, self.mount, true);
            return;
        }
        let choice = &group[self.mount];
        let remove = choice.removing();
        self.revision += 1;
        match game.workshop_change(&choice.order) {
            Ok(exchange) => {
                let verb = if remove { "Stored" } else { "Fitted" };
                self.message = if choice.kind == ItemKind::LadderFrame && choice.order.len() > 1 {
                    let count = choice.order.len() - 1;
                    format!("{verb}   Frame + {count} part{}", if count == 1 { "" } else { "s" })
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
            self.socket = None;
            self.book = None;
            exchange.undo(game);
            if self.pack.is_some() { self.pack = Some(packing::Tray::new(game)); }
            self.view.take();
            self.choices = Self::choices(game);
            self.dragging = false;
            self.placing = false;
            self.row = row;
            self.mount = 0;
            self.message = "Undid the last change.".into();
            self.revision += 1;
        }
    }

    pub(crate) fn draw(&self, play: &Play) -> Sheet {
        let mut sheet = Sheet::new(W,H);
        if self.pack.is_none() { sheet.fill(1..184,28..203,[0; 4]); }

        let game = &play.game;
        let nearby = game.nearby_parts().count();
        let stored = game.stored_parts().count();
        let key = |btn: Btn, k: &'static str| if play.by_pad { btn.name(play.menu.family) } else { k };
        sheet.fill(376..453,7..27,AMBER);
        let tab = if self.book.is_some() { "Parts" } else { "Builds" };
        write(&mut sheet, &format!("{}  {tab}", key(Btn::R3,"F")), 385, 14, DARK);
        if let Some(sel) = self.book { return self.draw_builds(play, sheet, sel); }
        if let Some(pack) = &self.pack { return self.draw_pack(play, sheet, pack); }
        if self.placing {
            sheet.write("WORKSHOP", 12, 10, 2, AMBER);
        } else {
            sheet.fill(9..109,7..27,AMBER);
            let tab = if self.socket.is_some() { "Parts" } else { "Chompy" };
            write(&mut sheet, &format!("{}  {tab}", key(Btn::Lt,"C")), 18,14,DARK);
        }
        if !self.placing { pack_button(&mut sheet, key(Btn::L3,"P"), "Pack"); }
        if let Some(s) = self.socket {
            sheet.write("Chompy",188,34,2,AMBER);
            for (i, socket) in Socket::ALL.into_iter().enumerate() {
                let x = 188 + i * 88;
                let ink = if s == socket { AMBER } else { DIM };
                sheet.fill(x..x+85,57..153,ink);
                sheet.fill(x+1..x+84,58..152,DARK);
                // Plan view, with the jaws pointing up and the bed below.
                sheet.fill(x+22..x+63,86..115,DIM);
                sheet.fill(x+24..x+61,96..113,DARK);
                for a in [14,64] { sheet.fill(x+a..x+a+7,89..107,PAPER); }
                for a in [26,40,54] { sheet.fill(x+a..x+a+5,88..93,DARK); }
                let u = x+28+i*14;
                sheet.fill(u-4..u+5,79..94,ink);
                sheet.fill(u-8..u+9,72..81,ink);
                sheet.fill(u-5..u+6,72..77,DARK);
                let name = socket_name(socket);
                write(&mut sheet,name,x+42-width(name)/2,123,ink);
                if socket == game.rover.socket { write(&mut sheet,"Fitted",x+25,138,PAPER); }
            }
            write(&mut sheet,match s {
                Socket::Centre => "Equal reach on either side.",
                Socket::Left => "14 cm more reach on the left.",
                Socket::Right => "14 cm more reach on the right.",
            },188,170,PAPER);
            if s != Socket::Centre { write(&mut sheet,"14 cm less on the other side.",188,185,DIM); }
            sheet.fill(12..450,222..223,DIM);
            write(&mut sheet,"Park alongside a load with Chompy on the near side.",12,234,PAPER);
            let keys = format!("{} choose    {} fit    {} back    {} {} turn",
                if play.by_pad { "D-pad" } else { "Arrows" }, key(Btn::A,"Enter"),
                key(Btn::B,"Esc"), key(Btn::Lb,"Q"), key(Btn::Rb,"E"));
            write(&mut sheet,&keys,12,267,PAPER);
            return sheet;
        }
        write(&mut sheet, &format!("{stored} stored"), 190, 14, PAPER);
        if nearby > 0 {
            write(&mut sheet, &format!("{}  Store {nearby} nearby", key(Btn::Y,"Tab")), 258, 14, AMBER);
        }
        let mut keys = format!("{} move    {} {}    {} {}",
            if play.by_pad { "D-pad" } else { "Arrows" }, key(Btn::A,"Enter"),
            if !self.placing { "select" } else if self.choices[self.row][0].removing() { "store" } else { "attach" },
            key(Btn::B,"Esc"), if self.placing { "back" } else { "leave" });
        if !self.history.is_empty() { keys.push_str(&format!("    {} undo", key(Btn::X,"Backspace"))); }
        keys.push_str(&format!("    {} {} turn", key(Btn::Lb,"Q"), key(Btn::Rb,"E")));
        write(&mut sheet, &keys, 12, 267, PAPER);
        let receipt = !self.placing && !self.message.is_empty() && !self.choices.is_empty();
        if !receipt { write(&mut sheet, &self.message, 12, 250, AMBER); }
        let Some(group) = self.choices.get(self.row) else {
            write(&mut sheet, "Bring parts close to the rover to fit them here.", 12, 233, PAPER);
            return sheet;
        };
        let choice = &group[self.mount];
        let mount = choice.order[0].0;
        let on = fitted(&play.game.items).map(|(_, s, k)| (s, k)).collect();
        let plan = Plan { mount, on, part: choice.kind };
        let remove = choice.removing();
        let changed = |slot| choice.order.iter().any(|&(s, _)| s == slot);
        let proposed = choice.proposed(game);
        let weight = tango_core::rover::RoverSpec::fitted(proposed.iter().copied()).mass;
        let before = game.rover.spec.mass;
        let mass = if receipt { format!("{before:.1} kg") } else { format!("{before:.1} kg   to   {weight:.1} kg") };
        write(&mut sheet, &mass, 94-width(&mass)/2, 205, DIM);
        let view = self.view(game);
        let accent = if remove { [255,128,94,255] } else { AMBER };
        let marking = self.placing || (remove && !receipt);
        if marking {
            view.highlight(&mut sheet, changed, accent);
            for (i,c) in group.iter().enumerate() {
                let (x,y) = c.point(view);
                let (x,y) = (x as usize,y as usize);
                let active = self.mount == i;
                let ink = if active { accent } else { [102,211,218,255] };
                if c.set() {
                    sheet.fill(x-13..x+14,y-7..y+8,ink);
                    sheet.fill(x-12..x+13,y-6..y+7,DARK);
                    write(&mut sheet,"SET",x-7,y-3,ink);
                } else {
                    for r in 0..=4 {
                        let len = 4-r;
                        for v in [y-r,y+r] {
                            sheet.fill(x-len..x+len+1,v..v+1,DARK);
                            if len>0 { sheet.fill(x-len+1..x+len,v..v+1,ink); }
                        }
                    }
                }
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
        sheet.fill(188..449,159..160,DIM);
        if self.choices.len() > 9 {
            sheet.fill(389..452,152..162,DARK);
            write(&mut sheet,&format!("{} of {}",self.row+1,self.choices.len()),394,153,DIM);
        }
        if receipt {
            sheet.write(&self.message,188,166,if self.message.len() <= 21 { 2 } else { 1 },AMBER);
            write(&mut sheet,&format!("Next   {}",choice.name),188,196,PAPER);
            sheet.fill(12..450,222..223,DIM);
            write(&mut sheet,"Pick another part or leave to drive.",12,233,PAPER);
            return sheet;
        }
        let large = choice.name.len() <= 21;
        sheet.write(&choice.name,188,166,if large { 2 } else { 1 },accent);
        if choice.kind.has_a_choice() && !choice.set() {
            let x = 448-width(&choice.location);
            sheet.fill(x-4..453,184..197,accent);
            write(&mut sheet,&choice.location,x,187,DARK);
        }
        let note = if remove {
            if self.placing { "Store highlighted parts".into() } else { "Pick part on rover".into() }
        } else {
            let same = |&i: &usize| game.items[i].kind == choice.kind;
            format!("{} near   {} stored   {} fitted", game.nearby_parts().filter(same).count(),
                game.stored_parts().filter(same).count(),plan.on.iter().filter(|(_,k)| *k==choice.kind).count())
        };
        write(&mut sheet,&note,188,190,PAPER);
        let old: Vec<_> = choice.order.iter().filter_map(|(s,_)| plan.at(*s)).collect();
        let effect = if remove {
            match mount {
                Slot::Motor => "Chompy will have to pull you along.",
                Slot::Bed if plan.at(Slot::Frame).is_some() => "Only the bed on the rear frame remains.",
                Slot::Bed => "Leaves the frame bare. No room for cargo.",
                Slot::Twin(_) => "Narrower. Frees the side mount and the inner wheel.",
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
        } else if choice.order.len() == 2 && ((changed(Slot::Left) && changed(Slot::Right))
            || (changed(Slot::HighLeft) && changed(Slot::HighRight))
            || (changed(Slot::WingLeft) && changed(Slot::WingRight))) {
            // Describe the combination once both sides are fitted.
            Plan { on: proposed, ..plan }.effect()
        } else { plan.effect() };
        let exchange = match old.first() {
            _ if remove => format!("Stores {} part{}",old.len(),if old.len()==1 { "" } else { "s" }),
            _ if mount == Slot::Frame => "Adds bed, hubs and high jet mounts".into(),
            None => "Goes on empty mounts".into(),
            Some(k) if old.iter().all(|o| o == k) => format!("Stores {} x {}", old.len(), k.name()),
            _ => format!("Stores {} parts", old.len()),
        };
        write(&mut sheet, &exchange, 188, 204, DIM);
        sheet.fill(12..450,222..223,DIM);
        let help = if !self.placing && !play.by_pad { "Drag a tile to a mount, or click a part to swap or store it." }
            else if !self.placing { "Choose a part to fit, or Remove to pick one on the rover." }
            else if remove && !play.by_pad { "Click again to store, or pick a replacement from the tray." }
            else if group[0].set() { "Choose SET for the group or move to a single mount." }
            else if remove || group.len()>1 { "Move between the marked mounts." }
            else { "Ready to fit." };
        if self.message.is_empty() { write(&mut sheet,help,12,250,AMBER); }
        write(&mut sheet, effect, 12, 233, PAPER);
        if self.placing {
            let prompt = if remove { "Store" } else { "Preview" };
            write(&mut sheet,prompt,178-width(prompt),14,accent);
        }
        sheet
    }
}

fn socket_name(s: Socket) -> &'static str {
    match s { Socket::Left => "Left", Socket::Centre => "Centre", Socket::Right => "Right" }
}

fn pack_button(sheet: &mut Sheet, key: &str, label: &str) {
    sheet.fill(114..181,7..27,AMBER);
    write(sheet, &format!("{key}  {label}"), 122, 14, DARK);
}

const W: usize = 464;
const H: usize = 286;
const CENTRE: Vec2 = Vec2::new(W as f32 * 0.5, H as f32 * 0.5);

impl Choice {
    fn proposed(&self, game: &Game) -> Vec<(Slot, ItemKind)> {
        let kept = fitted(&game.items).filter(|(_, s, _)| !self.order.iter().any(|(slot, _)| slot == s));
        let added = self.order.iter().filter_map(|&(s, i)| Some((s, game.items[i?].kind)));
        kept.map(|(_, s, k)| (s, k)).chain(added).collect()
    }

    fn twin(&self) -> bool { matches!(self.order[0].0, Slot::Twin(_)) }
    fn removing(&self) -> bool { self.order[0].1.is_none() }
    fn set(&self) -> bool {
        if self.twin() { return self.order.iter().filter(|(s, _)| matches!(s, Slot::Twin(_))).count() == 2; }
        self.order.len()>1 && self.kind != ItemKind::LadderFrame
    }

    fn point(&self, view: &View) -> (i32,i32) {
        if self.set() { return (94,116) }
        view.point(self.order[0].0).into()
    }

    fn tile(&self, s: &mut Sheet, game: &Game, x: usize, y: usize, ink: crate::overlay::Ink) {
        use ItemKind::*;
        let kit = self.kind==LadderFrame && self.order.len()>1;
        let kind = if kit && !self.removing() { game.items[self.order[1].1.unwrap()].kind } else { self.kind };
        let label = if self.removing() { "Remove" }
            else if self.twin() { if kind == BushWheel { "Bush twins" } else { "Road twins" } }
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
                for t in if kit { &[28,56][..] } else if self.twin() { &[34,50][..] } else { &[42][..] } {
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
            GullWing => {
                for i in 0..6 { block(22+i*7,4+i,6,18-i*2); }
            }
            SpringLeg => {
                // A cap, the spring under it and a foot.
                block(37,3,11,5); block(35,19,15,3);
                for i in (9..19).step_by(3) { block(36,i,13,2); }
            }
            _ => {
                block(30,7,21,13); block(51,11,6,5);
                for i in (32..50).step_by(4) { s.fill(x+i..x+i+2,v-4..v+4,DARK); }
            }
        }
    }
}
