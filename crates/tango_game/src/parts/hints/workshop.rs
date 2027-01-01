// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A paused fitting bench. Pick up an assembly, then snap it to the rover.
use super::*;
use crate::overlay::DIM;
use crate::rover_view::bench::View;
use std::sync::OnceLock;
use tango_core::game::{Exchange, Game};
use tango_core::arm::Socket;
use tango_core::rover::Ride;

const RIDES: [Ride; 3] = [Ride::Low, Ride::Stock, Ride::High];

fn ride_name(ride: Ride) -> &'static str {
    match ride {
        Ride::Low => "Low -3 cm",
        Ride::Stock => "Stock",
        Ride::High => "High +7 cm",
    }
}
use tango_core::rover::parts::Slot;

#[path = "builds.rs"]
mod builds;
#[path = "assemblies.rs"]
mod assemblies;
#[path = "packing.rs"]
mod packing;
#[path = "moves.rs"]
mod moves;
#[path = "hands.rs"]
mod hands;
pub use hands::Hands;
use hands::*;

#[path = "drag.rs"]
mod drag;
use drag::Drag;

#[derive(Clone)]
struct Choice {
    name: String,
    location: String,
    kind: ItemKind,
    order: Vec<(Slot, Option<usize>)>,
}

/// What is laid out on the bench. One page at a time, with what it is showing.
enum Tab {
    Parts,
    Setup(Socket, Ride),
    Moves(moves::Moves),
    Pack(packing::Tray),
    Builds(builds::Selection),
}

pub struct Workshop {
    pub(super) revision: usize,
    tab: Tab,
    roadside: bool,
    angle: Vec2,
    orbit_from: Option<Vec2>,
    view: OnceLock<View>,
    history: Vec<(Exchange, usize)>,
    choices: Vec<Vec<Choice>>,
    mount: usize,
    row: usize,
    placing: bool,
    drag: Option<Drag>,
    message: String,
}

impl Workshop {
    pub fn open(game: &Game) -> Self {
        let roadside = game.roadside_builds();
        let tab = if roadside {
            let first = game.builds.iter().position(|b| game.build_order(b)
                .is_ok_and(|p| !p.order.is_empty() || !game.set_up_as(b))).unwrap_or(0);
            Tab::Builds(builds::Selection::fitting(first))
        } else { Tab::Parts };
        Self {
            roadside, revision: 0, tab, angle: Vec2::new(std::f32::consts::FRAC_PI_8, 0.83), orbit_from: None, view: OnceLock::new(), history: Vec::new(),
            choices: if roadside { Vec::new() } else { Self::choices(game) }, row: 0, mount: 0, placing: false,
            drag: None, message: String::new(),
        }
    }

    pub(crate) fn view(&self, game: &Game) -> &View {
        self.view.get_or_init(|| {
            if let Tab::Builds(sel) = &self.tab && let Some(build) = sel.shows(game) {
                let mut preview = build.parts.clone();
                preview.extend(fitted(&game.items).filter(|(_, _, k)| !k.comes_off()).map(|(_, s, k)| (s, k)));
                let mut arm = game.arm.clone();
                arm.spec.base.x = build.socket.x();
                return View::new(preview, arm, build.ride, self.angle, None, CENTRE);
            }
            let choice = self.move_choice().or_else(|| self.placing.then(|| &self.choices[self.row][self.mount])).filter(|c| !c.removing());
            let pulling = self.drag.as_ref().is_some_and(|d| d.moving() || choice.is_some());
            let offered = if pulling { Some(self.choices[self.row][self.mount].kind) } else { choice.map(|c| c.kind) };
            let parts = choice.filter(|_| !pulling).map_or_else(
                || fitted(&game.items).map(|(_, s, k)| (s, k)).collect(),
                |c| c.proposed(game),
            );
            let mut arm = game.arm.clone();
            let (socket, ride) = if let Tab::Setup(s, r) = self.tab { (s, r) } else { (game.rover.socket, game.rover.spec.ride) };
            arm.spec.base.x = socket.x();
            View::new(parts, arm, ride, self.angle, offered, CENTRE)
        })
    }

    pub fn turn(&mut self, step: i32) {
        self.orbit(Vec2::X * step as f32 * std::f32::consts::FRAC_PI_8);
    }

    pub(crate) fn active(&self) -> bool { self.revision != 0 }

    pub(crate) fn orbit(&mut self, delta: Vec2) {
        if matches!(self.tab, Tab::Pack(_)) { return; }
        self.angle.x = (self.angle.x + delta.x).rem_euclid(std::f32::consts::TAU);
        self.angle.y = (self.angle.y + delta.y).clamp(0.08,1.54);
        self.view.take();
        self.revision += 1;
    }

    fn select(&mut self, row: usize, mount: usize, placing: bool) {
        if self.placing || placing { self.view.take(); }
        self.drag = None;
        (self.row, self.mount, self.placing) = (row, mount, placing);
        self.message.clear();
        self.revision += 1;
    }

    fn turn_to(&mut self, tab: Tab) {
        self.select(self.row, 0, false);
        self.view.take();
        self.tab = tab;
    }

    pub fn toggle_setup(&mut self, game: &Game) {
        let open = !matches!(self.tab, Tab::Setup(..));
        self.turn_to(if open { Tab::Setup(game.rover.socket, game.rover.spec.ride) } else { Tab::Parts });
    }

    fn preview_setup(&mut self, socket: Socket, ride: Ride) {
        if matches!(self.tab, Tab::Setup(s, r) if (s, r) == (socket, ride)) { return; }
        self.tab = Tab::Setup(socket, ride);
        self.view.take();
        self.revision += 1;
    }

    pub fn cancel(&mut self) -> bool {
        self.orbit_from = None;
        if self.roadside { return false; }
        let back = match &self.tab {
            Tab::Parts if !self.placing => return false,
            Tab::Pack(tray) => tray.return_to(),
            Tab::Builds(sel) if sel.confirm => Tab::Builds(builds::Selection { confirm: false, ..*sel }),
            _ => Tab::Parts,
        };
        self.turn_to(back);
        true
    }

    pub fn cycle(&mut self, game: &Game, step: isize) {
        if !matches!(self.tab, Tab::Parts) { return self.navigate(game, 0, step as i32); }
        let Some(group) = self.choices.get(self.row) else { return };
        let wrap = |i: usize, len: usize| (i as isize + step).rem_euclid(len as isize) as usize;
        if self.placing {
            self.select(self.row, wrap(self.mount, group.len()), true);
        } else {
            self.select(wrap(self.row, self.choices.len()), 0, false);
        }
    }

    pub fn navigate(&mut self, game: &Game, dx: i32, dy: i32) {
        match &mut self.tab {
            Tab::Parts => {}
            Tab::Moves(_) => return self.step_move(dx + dy),
            Tab::Setup(s, ride) => {
                let index = Socket::ALL.iter().position(|v| v == s).unwrap() as i32;
                let height = RIDES.iter().position(|v| v == ride).unwrap() as i32;
                return self.preview_setup(Socket::ALL[(index + dx).rem_euclid(3) as usize],
                    RIDES[(height - dy).clamp(0, 2) as usize]);
            }
            Tab::Pack(pack) => {
                pack.navigate(game, dx, dy);
                self.message.clear();
                self.revision += 1;
                return;
            }
            Tab::Builds(sel) => {
                if self.roadside && dx != 0 { return; }
                let to = sel.step(game, dx, dy);
                return self.turn_to(Tab::Builds(to));
            }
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
        let sets = set_count(group);
        if self.mount < sets && dx != 0 {
            let next = (self.mount as i32 + dx).rem_euclid(sets as i32);
            return self.select(self.row, next as usize, true);
        }
        let (x,y) = mount_point(group, self.mount, view);
        // Prefer a mount straight ahead over a shorter diagonal.
        let next = group.iter().enumerate().filter_map(|(i,_)| {
            // Down from an axle or pair goes to one of its own sockets.
            // Only Up can take us from a socket back to the group buttons.
            if i < sets && dy >= 0 { return None; }
            if self.mount < sets && !group[self.mount].order.iter().any(|&(s, _)| s == group[i].order[0].0) {
                return None;
            }
            let (u,v) = mount_point(group, i, view);
            let (a,b) = (u-x,v-y);
            let ahead = a*dx + b*dy;
            let across = (a*dy - b*dx).abs();
            (ahead > 0).then_some((ahead + across*2, i))
        }).min();
        if let Some((_, i)) = next { self.select(self.row, i, true); }
    }

    fn first(&self) -> usize { (self.row/3).saturating_sub(2)*3 }

    pub fn pointer(&mut self, game: &mut Game, window: &Window, click: bool, release: bool) -> bool {
        if let Some(last) = self.orbit_from.take() {
            if !release && let Some(now) = window.physical_cursor_position() {
                self.orbit_from = Some(now);
                self.orbit((now-last) * (0.018/super::bench_scale(window.physical_size().as_vec2())));
            }
            return false;
        }
        if release && self.drag.is_none() && !click { return false; }
        if release && window.physical_cursor_position().is_none() {
            self.select(self.row,0,false);
            return false;
        }
        let Some(cursor) = window.physical_cursor_position() else { return false };
        let size = window.physical_size().as_vec2();
        let scale = super::bench_scale(size);
        let pos = ((cursor - size*0.5)/scale + CENTRE).floor().as_ivec2();
        let over_rover = (6..184).contains(&pos.x) && (6..203).contains(&pos.y);
        if self.drag.is_some() {
            self.pull(game,pos,release);
            return false;
        }
        if click && over_rover && pos.y >= 28 && !matches!(self.tab, Tab::Pack(_))
            && self.view(game).pick(pos).is_none() && !self.view(game).near_mount(pos) {
            self.orbit_from = Some(cursor);
            return false;
        }
        self.point_at(game,pos,click)
    }

    fn point_at(&mut self, game: &mut Game, pos: IVec2, click: bool) -> bool {
        let (x,y) = (pos.x,pos.y);
        if self.roadside && click && (376..453).contains(&x) && (6..28).contains(&y) {
            self.undo(game);
            return false;
        }
        if click && (376..453).contains(&x) && (6..28).contains(&y) {
            self.toggle_builds(game);
            return false;
        }
        if click && matches!(self.tab, Tab::Parts | Tab::Moves(_)) && (188..255).contains(&x) && (6..28).contains(&y) {
            self.toggle_moves(game);
            return false;
        }
        if matches!(self.tab, Tab::Moves(_)) { return click && self.point_move(x,y); }
        if click && !self.placing && !matches!(self.tab, Tab::Builds(_)) && (114..181).contains(&x) && (6..28).contains(&y) {
            self.toggle_pack(game);
            return false;
        }
        if matches!(self.tab, Tab::Parts | Tab::Setup(..)) && !self.placing && click && (9..109).contains(&x) && (6..28).contains(&y) {
            self.toggle_setup(game);
            return false;
        }
        if matches!(self.tab, Tab::Setup(..)) {
            // Crossing another row with the pointer must not silently fit it.
            if (188..452).contains(&x) {
                let col = ((x-188)/88) as usize;
                match y {
                    53..120 => self.preview_setup(Socket::ALL[col], game.rover.spec.ride),
                    159..202 => self.preview_setup(game.rover.socket, RIDES[col]),
                    _ => return false,
                }
                return click;
            }
            return false;
        }
        if let Tab::Pack(pack) = &mut self.tab {
            if !click { return false; }
            self.revision += 1;
            self.message.clear();
            return pack.click(game, x, y);
        }
        if let Tab::Builds(sel) = self.tab {
            let Some(mut to) = sel.under(game, x, y) else { return false };
            if self.roadside && to.index < game.builds.len() {
                to.will = builds::Will::Fit;
            }
            if (to.index, to.will) != (sel.index, sel.will) {
                self.turn_to(Tab::Builds(to));
            }
            if !self.roadside && click && to.will == builds::Will::Fit && (364..398).contains(&x) {
                self.toggle_pack(game);
                return false;
            }
            return click;
        }
        if self.placing && (7..27).contains(&y) && (8..180).contains(&x) {
            let sets = set_count(&self.choices[self.row]);
            if let Some(i) = (0..sets).find(|&i| set_button(i, sets).contains(&(x as usize))) {
                if self.mount != i { self.select(self.row, i, true); }
                return click;
            }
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
                self.drag = (click && !self.choices[row][mount].removing()).then(|| Drag::new(pos));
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
                if c.set() { return None; }
                let (u,v) = c.point(view);
                let d = (x-u).pow(2)+(y-v).pow(2);
                if (self.placing || self.row==row) && d<=5*5 { return Some((-2,i)) }
                if hit==Some(c.order[0].0) {return Some((-1,i))}
                if hit.is_some_and(|slot| c.order.iter().any(|&(s,_)| s==slot)) {
                    return Some((0,i));
                }
                (d<=9*9).then_some((d,i))
            }).min();
            if let Some((_,i)) = nearest {
                let dragging_part = click && !self.placing && group[i].removing();
                let confirm = self.placing && click && (!group[i].removing() || i==self.mount);
                if self.row!=row || self.mount!=i || (!self.placing && (click || !self.message.is_empty())) {
                    self.select(row,i,self.placing || click);
                }
                if dragging_part { self.drag = Some(Drag::new(pos)); }
                return confirm;
            }
        }
        false
    }

    fn refresh(&mut self, game: &Game, exchange: Exchange) {
        self.history.push((exchange, self.row));
        self.view.take();
        if self.roadside { return; }
        self.tab = Tab::Parts;
        self.choices = Self::choices(game);
        self.drag = None;
        self.placing = false;
        self.row = 0;
        self.mount = 0;
    }

    pub fn store(&mut self, game: &mut Game) {
        if !matches!(self.tab, Tab::Parts | Tab::Builds(_)) { return; }
        self.revision += 1;
        if let Some((exchange, count)) = game.store_nearby() {
            self.refresh(game, exchange);
            self.message = format!("Stored {count} for use at any workshop.");
        } else {
            self.message = "No loose parts within five metres.".into();
        }
    }

    pub fn apply(&mut self, game: &mut Game) {
        match self.tab {
            Tab::Parts => {}
            Tab::Moves(_) => return self.apply_move(game),
            Tab::Pack(_) => return self.pack_part(game),
            Tab::Builds(sel) => return self.choose_build(game, sel),
            Tab::Setup(socket, ride) => {
                if socket == game.rover.socket && ride == game.rover.spec.ride {
                    self.cancel();
                } else if let Ok(exchange) = game.workshop_build(&[], socket, ride) {
                    self.refresh(game, exchange);
                    self.message = format!("Chompy {}   Ride {}", socket_name(socket), ride_name(ride));
                    self.revision += 1;
                }
                return;
            }
        }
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
            exchange.undo(game);
            if !self.roadside {
                self.tab = if matches!(self.tab, Tab::Pack(_)) { Tab::Pack(packing::Tray::new(game)) } else { Tab::Parts };
                self.choices = Self::choices(game);
            }
            self.view.take();
            self.drag = None;
            self.placing = false;
            self.row = row;
            self.mount = 0;
            self.message = "Undid the last change.".into();
            self.revision += 1;
        }
    }

    fn draw_tiles(&self,game: &Game,sheet: &mut Sheet) {
        let start = self.first();
        for (n,g) in self.choices.iter().skip(start).take(9).enumerate() {
            let (x,y) = (188+n%3*88,34+n/3*40);
            let selected = start+n == self.row;
            let ink = if selected { AMBER } else { DIM };
            sheet.fill(x..x+85,y..y+37,ink);
            sheet.fill(x+1..x+84,y+1..y+36,if selected { [65,49,30,255] } else { DARK });
            g[0].tile(sheet,game,x,y,if selected { AMBER } else { PAPER });
        }
        sheet.fill(188..449,159..160,DIM);
        if self.choices.len() > 9 {
            sheet.fill(389..452,152..162,DARK);
            write(sheet,&format!("{} of {}",self.row+1,self.choices.len()),394,153,DIM);
        }
    }

    pub(crate) fn draw(&self, play: &Play) -> Sheet {
        let mut sheet = Sheet::new(W,H);
        if !matches!(self.tab, Tab::Pack(_)) { sheet.fill(1..184,28..203,[0; 4]); }

        if self.drag.as_ref().is_some_and(Drag::moving) {
            self.draw_drag(play,&mut sheet);
            return sheet;
        }
        let game = &play.game;
        let nearby = game.nearby_parts().count();

        let tab = if matches!(self.tab, Tab::Builds(_)) { "Parts" } else { "Builds" };
        if self.roadside {
            if !self.history.is_empty() { chip(&mut sheet, play, 376..453, Act::Undo, "Undo"); }
        } else {
            chip(&mut sheet, play, 376..453, Act::Builds, tab);
        }
        match &self.tab {
            Tab::Builds(sel) => return self.draw_builds(play, sheet, *sel),
            Tab::Pack(pack) => return self.draw_pack(play, sheet, pack),
            Tab::Moves(m) => {
                chip(&mut sheet, play, 188..255, Act::Trade, "Parts");
                return self.draw_moves(play, sheet, m);
            }
            Tab::Parts => chip(&mut sheet, play, 188..255, Act::Trade, "Move"),
            Tab::Setup(..) => {}
        }
        if self.placing {
            if set_count(&self.choices[self.row]) == 0 {
                sheet.write("WORKSHOP", 12, 10, 2, AMBER);
            }
        } else {
            let tab = if matches!(self.tab, Tab::Setup(..)) { "Parts" } else { "Setup" };
            chip(&mut sheet, play, 9..109, Act::Socket, tab);
            chip(&mut sheet, play, PACK, Act::Pack, "Pack");
        }
        if let Tab::Setup(s, ride) = self.tab {
            sheet.write("Chompy",188,32,2,AMBER);
            write(&mut sheet,"Left / right",358,37,DIM);
            sheet.write("Ride height",188,137,2,AMBER);
            write(&mut sheet,"Up / down",377,142,DIM);
            for (i, socket) in Socket::ALL.into_iter().enumerate() {
                let x = 188 + i * 88;
                let ink = if s == socket { AMBER } else { DIM };
                sheet.fill(x..x+85,53..120,ink);
                sheet.fill(x+1..x+84,54..119,DARK);
                sheet.fill(x+22..x+63,70..92,DIM);
                sheet.fill(x+24..x+61,80..90,DARK);
                for a in [14,64] { sheet.fill(x+a..x+a+7,72..90,PAPER); }
                let u = x+28+i*14;
                sheet.fill(u-4..u+5,64..78,ink);
                sheet.fill(u-8..u+9,59..67,ink);
                sheet.fill(u-5..u+6,59..63,DARK);
                let name = socket_name(socket);
                write(&mut sheet,name,x+42-width(name)/2,97,ink);
                if socket == game.rover.socket { write(&mut sheet,"Fitted",x+25,108,PAPER); }

                let setting = RIDES[i];
                let ink = if ride == setting { AMBER } else { DIM };
                sheet.fill(x..x+85,159..202,ink);
                sheet.fill(x+1..x+84,160..201,DARK);
                let name = ride_name(setting);
                write(&mut sheet,name,x+42-width(name)/2,169,ink);
                if setting == game.rover.spec.ride { write(&mut sheet,"Fitted",x+25,185,PAPER); }
            }
            write(&mut sheet,match s {
                Socket::Centre => "Equal reach on either side.",
                Socket::Left => "14 cm more reach on the left.",
                Socket::Right => "14 cm more reach on the right.",
            },188,124,PAPER);
            let spec = &self.view(game).spec;
            let tyres = spec.wheels.iter().filter(|w| w.tyre.is_some()).count();
            if tyres == spec.wheels.len() {
                let cargo: f32 = game.items.iter().enumerate().filter(|(i, _)| game.on_rover(*i))
                    .fold(0.0, |kg, (_, item)| kg + item.mass);
                let sag = cargo * tango_core::rover::GRAVITY / (tyres as f32 * spec.spring);
                let gap = (spec.ride_height() - spec.body_half.y - sag).max(0.) * 100.;
                write(&mut sheet, &format!("Est. belly clearance   {gap:.0} cm"), 188, 209, PAPER);
                write(&mut sheet, &format!("Cargo   {cargo:.1} kg"), 12, 209, DIM);
            } else {
                write(&mut sheet, "Missing wheels can leave the frame tilted.", 188, 209, DIM);
            }
            sheet.fill(12..450,222..223,DIM);
            write(&mut sheet,match ride {
                Ride::Low => "Less lean in bends. A heavy load can scrape the belly.",
                Ride::Stock => "For everyday loads. Try raising the frame for deep ruts.",
                Ride::High => "More room under the belly. Take bends gently with a load.",
            },12,234,PAPER);
            foot(&mut sheet, &[(steps(play), "choose"), (keyed(play, &[Act::Fit]), "fit"), (leaving(play), "back"), turning(play)]);
            return sheet;
        }
        if nearby == 0 {
            write(&mut sheet, &format!("{} stored",game.stored_parts().count()), 265, 14, PAPER);
        } else {
            write(&mut sheet, &fitting_key(play, Act::Stow, &format!("Store {nearby} loose"), 374-258), 258, 14, AMBER);
        }
        let does = if !self.placing { "select" } else if self.choices[self.row][0].removing() { "store" } else { "attach" };
        let mut keys = vec![(steps(play), "move"), (keyed(play, &[Act::Fit]), does), (leaving(play), if self.placing { "back" } else { "leave" })];
        if !self.history.is_empty() { keys.push((keyed(play, &[Act::Undo]), "undo")); }
        keys.push(turning(play));
        foot(&mut sheet, &keys);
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
        let preview = tango_core::rover::RoverSpec::fitted(proposed.iter().copied());
        let weight = preview.mass;
        let before = game.rover.spec.mass;
        let mass = if receipt { format!("{before:.1} kg") } else { format!("{before:.1} kg   to   {weight:.1} kg") };
        write(&mut sheet, &mass, 94-width(&mass)/2, 205, DIM);
        let view = self.view(game);
        let accent = if remove { [255,128,94,255] } else { AMBER };
        let marking = self.placing || (remove && !receipt);
        if marking {
            view.highlight(&mut sheet, changed, accent);
            for (i,c) in group.iter().enumerate() {
                let (x,y) = mount_point(group, i, view);
                let (x,y) = (x as usize,y as usize);
                let active = self.mount == i;
                let ink = if active { accent } else { [102,211,218,255] };
                if c.set() {
                    let button = set_button(i, set_count(group));
                    sheet.fill(button.clone(),7..27,ink);
                    if !active { sheet.fill(button.start+1..button.end-1,8..26,DARK); }
                    write(&mut sheet,&c.location,x-width(&c.location)/2,14,if active { DARK } else { ink });
                } else {
                    drag::socket(&mut sheet,x,y,ink);
                }
            }
        }
        self.draw_tiles(game,&mut sheet);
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
        let instruction;
        let effect = if preview.can_crab() && !game.rover.spec.can_crab() {
            let button = play.key(Act::Jets);
            instruction = format!("Hold {button} and steer to drive diagonally. Release for tight turns.");
            &instruction
        } else if !remove && preview.twin_jets() && !game.rover.spec.twin_jets() {
            let brake = play.key(Act::Handbrake);
            instruction = format!("Under thrust hold {brake} and steer hard. Center to catch the spin.");
            &instruction
        } else if !remove && preview.bolted[..2] == [Some(ItemKind::SpringLeg); 2]
            && preview.bolted[2] != Some(ItemKind::SpringLeg)
            && (choice.kind == ItemKind::SpringLeg || game.rover.spec.legs_on_lever() && !preview.legs_on_lever())
        {
            let leg = play.key(Act::Legs);
            let lever = play.key(Act::Jets);
            instruction = if preview.wings == [true; 2] {
                format!("Hold {leg}, spread wings with {lever}, release {leg} to launch.")
            } else if preview.bolts().any(|(_, k)| k == ItemKind::PulseJet) {
                format!("Hold {leg} and release to leap. Hold {lever} for thrust.")
            } else {
                format!("Hold {leg}, release to leap. Wind again and release on BOUNCE!")
            };
            &instruction
        } else if remove {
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
                Some(ItemKind::PaddleWheel) => "Split paddle drive. Add floats for a faster crossing.",
                Some(ItemKind::BushWheel) => "Long bed with wide rear tyres for soft ground.",
                _ => "Long bed with a fixed rear axle. Allow wider turns.",
            }
        } else if choice.set() {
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
        let help = if !preview.can_crab() && game.rover.spec.can_crab() {
            "This change takes away crab steering."
        } else if !self.placing && self.row == 0 && game.away_parts().next().is_some() {
            "Left a part behind? Open Pack and choose Away to recover it."
        } else if !self.placing && !play.by_pad { "Drag empty space to orbit. Drag parts to fit, swap or store." }
            else if !self.placing { "Choose a part to fit, or Remove to pick one on the rover." }
            else if remove && !play.by_pad { "Click again to store, choose Move or pick a replacement." }
            else if group[0].set() { "Choose a group above the rover or move down to a single mount." }
            else if remove || group.len()>1 { "Move between the marked mounts." }
            else { "Ready to fit." };
        if self.message.is_empty() { write(&mut sheet,help,12,250,AMBER); }
        write(&mut sheet, effect, 12, 233, PAPER);
        if self.placing && set_count(group) == 0 {
            let prompt = if remove { "Store" } else { "Preview" };
            write(&mut sheet,prompt,178-width(prompt),14,accent);
        }
        sheet
    }
}

fn socket_name(s: Socket) -> &'static str {
    match s { Socket::Left => "Left", Socket::Centre => "Centre", Socket::Right => "Right" }
}

const PACK: std::ops::Range<usize> = 114..181;

const W: usize = 464;
const H: usize = 286;
const CENTRE: Vec2 = Vec2::new(W as f32 * 0.5, H as f32 * 0.5);

fn set_count(group: &[Choice]) -> usize {
    group.iter().take_while(|c| c.set()).count()
}

fn set_button(i: usize, count: usize) -> std::ops::Range<usize> {
    12 + i*172/count .. 4 + (i+1)*172/count
}

fn mount_point(group: &[Choice], i: usize, view: &View) -> (i32, i32) {
    if group[i].set() {
        let button = set_button(i, set_count(group));
        (((button.start + button.end)/2) as i32, 17)
    } else {
        group[i].point(view)
    }
}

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
        view.point(self.order[0].0).into()
    }

    fn tile(&self, s: &mut Sheet, game: &Game, x: usize, y: usize, ink: crate::overlay::Ink) {
        use ItemKind::*;
        let kit = self.kind==LadderFrame && self.order.len()>1;
        let kind = if kit && !self.removing() { game.items[self.order[1].1.unwrap()].kind } else { self.kind };
        let label = if self.removing() { "Remove" }
            else if self.twin() { if kind == BushWheel { "Bush twins" } else { "Road twins" } }
            else if kit { match kind { BushWheel=>"Bush axle",SwivelWheel=>"Swivel axle",PaddleWheel=>"Paddle axle",_=>"Road axle" } }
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
            RoadWheel|BushWheel|SwivelWheel|PaddleWheel => {
                let w = if kind==BushWheel { 7 } else { 5 };
                if kit { block(28,12,28,3); }
                for t in if kit { &[28,56][..] } else if self.twin() { &[34,50][..] } else { &[42][..] } {
                    s.fill(t+x-w..t+x+w,v-7..v+7,ink);
                    s.fill(t+x-w+2..t+x+w-2,v-9..v+9,ink);
                    for d in [5,9,13,17] { s.fill(t+x-w+2..t+x+w-2,y+d..y+d+1,DARK); }
                    if kind==PaddleWheel { for d in [6,10,14,18] { s.fill(t+x-8..t+x+8,y+d..y+d+2,ink); } }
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
