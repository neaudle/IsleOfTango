// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Keep the chassis and all drop targets still until the part lands.
use super::*;

pub(super) struct Drag {
    start: IVec2,
    cursor: Option<IVec2>,
    destinations: Vec<(Slot, Choice)>,
    snap: Option<usize>,
    store: bool,
}

impl Drag {
    pub(super) fn new(start: IVec2) -> Self {
        Self { start, cursor: None, destinations: Vec::new(), snap: None, store: false }
    }

    fn target(&self) -> Option<&(Slot, Choice)> {
        self.destinations.get(self.snap?)
    }

    pub(super) fn moving(&self) -> bool { self.cursor.is_some() }
}

impl Workshop {
    pub(crate) fn floating(&self, game: &Game) -> Option<(ItemKind, Transform)> {
        let drag = self.drag.as_ref()?;
        let pos = drag.cursor?;
        let choice = &self.choices[self.row][self.mount];
        let kind = choice.kind;
        let view = self.view(game);
        let slot = drag.target().map_or(choice.order[0].0, |t| t.0);
        let (at, rotation) = view.drop_pose(slot, kind);
        let pose = if drag.snap.is_some() {
            Transform::from_translation(at).with_rotation(rotation)
        } else {
            view.in_hand(pos, rotation, kind)
        };
        Some((kind, pose))
    }

    pub(super) fn pull(&mut self, game: &mut Game, pos: IVec2, release: bool) {
        let mut drag = self.drag.take().unwrap();
        let source = &self.choices[self.row][self.mount];
        let old = (drag.moving(),drag.store,drag.snap);
        if !drag.moving() {
            if (pos-drag.start).length_squared() < 9 {
                if !release { self.drag = Some(drag); }
                else {
                    self.view.take();
                    self.revision += 1;
                }
                return;
            }
            drag.destinations = if source.removing() {
                moves::Moves::destinations(game, source.order[0].0)
            } else {
                self.choices[self.row].iter().map(|c| (c.order[0].0,c.clone())).collect()
            };
            self.view.take();
        }
        drag.cursor = Some(pos);
        drag.store = source.removing() && (188..450).contains(&pos.x) && (72..122).contains(&pos.y);
        self.drag = Some(drag);
        let view = self.view(game);
        let hit = view.pick(pos);
        let groups = if source.removing() { 0 } else { set_count(&self.choices[self.row]) };
        let snap = self.drag.as_ref().unwrap().destinations.iter().enumerate().filter_map(|(i,(slot,_))| {
            if i < groups {
                return ((7..27).contains(&pos.y) && set_button(i,groups).contains(&(pos.x as usize))).then_some((0,0,i));
            }
            let d = (view.point(*slot)-pos).length_squared();
            if d <= 25 { Some((0,d,i)) }
            else if Some(*slot) == hit { Some((1,d,i)) }
            else if d <= 100 { Some((2,d,i)) }
            else { None }
        }).min().map(|(_,_,i)| i);
        let held = self.drag.as_mut().unwrap();
        held.snap = snap;
        // Moving the mesh alone does not need a new overlay texture.
        if release || old != (true,held.store,snap) { self.revision += 1; }
        if !release { return; }
        self.view.take();
        let drag = self.drag.take().unwrap();
        if drag.store {
            self.apply(game);
        } else if let Some((slot,c)) = drag.target() {
            if source.removing() {
                let verb = if c.order.iter().all(|(_,i)| i.is_some()) { "Swapped" } else { "Moved" };
                let message = format!("{verb} {} to {}",source.kind.name(),destination_name(c,*slot));
                self.commit_move(game,c,message);
            } else {
                self.mount = self.choices[self.row].iter().position(|x| x.order == c.order).unwrap();
                self.apply(game);
            }
        } else {
            self.select(self.row,0,false);
        }
    }

    pub(super) fn draw_drag(&self, play: &Play, sheet: &mut Sheet) {
        let drag = self.drag.as_ref().unwrap();
        let source = &self.choices[self.row][self.mount];
        let view = self.view(&play.game);
        let teal = [102,211,218,255];
        let coral = [255,128,94,255];
        if source.removing() {
            view.highlight(sheet, |s| source.order.iter().any(|&(slot,_)| s == slot), coral);
            sheet.write(source.kind.name(),12,10,2,PAPER);
            write(sheet,"FROM",188,14,DIM);
            write(sheet,&source.location,224,14,coral);
            let hint = match drag.destinations.len() {
                0 => "No other mounts available".into(),
                1 => "One mount available".into(),
                n => format!("{n} mounts available"),
            };
            write(sheet,&hint,188,42,teal);
            sheet.fill(188..450,72..122,if drag.store { coral } else { DIM });
            sheet.fill(189..449,73..121,if drag.store { [75,39,30,255] } else { DARK });
            source.tile(sheet,&play.game,193,79,if drag.store { coral } else { DIM });
            write(sheet,if drag.store { &source.name } else { "Drop here to store" },284,94,if drag.store { coral } else { DIM });
        } else {
            self.draw_tiles(&play.game,sheet);
            let groups = set_count(&self.choices[self.row]);
            for i in 0..groups {
                let button = set_button(i,groups);
                let label = &self.choices[self.row][i].location;
                let x = (button.start + button.end - width(label))/2;
                let active = drag.snap == Some(i);
                sheet.fill(button.clone(),7..27,if active { AMBER } else { teal });
                if !active { sheet.fill(button.start+1..button.end-1,8..26,DARK); }
                write(sheet,label,x,14,if active { DARK } else { teal });
            }
        }
        if let Some((to,c)) = drag.target() {
            view.highlight(sheet, |s| c.order.iter().any(|&(slot,_)| slot == s) && (!source.removing() || s == *to), AMBER);
            let verb = if !source.removing() { "Fit" } else if c.order.iter().all(|(_,i)| i.is_some()) { "Swap" } else { "Move" };
            let location = if source.removing() { destination_name(c,*to) } else { &c.location };
            let line = format!("{verb}   {}   >   {}",source.kind.name(),location);
            let plan = Plan { mount: *to, on: c.proposed(&play.game), part: source.kind };
            write(sheet, plan.effect(), 12, 214, PAPER);
            sheet.write(location,188,173,2,AMBER);
            write(sheet,&line,12,234,AMBER);
        } else {
            write(sheet,source.kind.name(),12,234,PAPER);
        }
        for (i,(slot,c)) in drag.destinations.iter().enumerate() {
            if !source.removing() && c.set() { continue; }
            let p = view.point(*slot).as_uvec2();
            let ink = if Some(i) == drag.snap || (!source.removing() && drag.target().is_some_and(|(_,c)| c.order.iter().any(|(s,_)| s==slot))) { AMBER } else { teal };
            let (x,y) = (p.x as usize,p.y as usize);
            if source.removing() && (drag.snap == Some(i) || drag.snap.is_none() && drag.destinations.len() <= 2) {
                let label = destination_name(c,*slot);
                let w = width(label);
                let u = x.saturating_sub(w/2).clamp(5,180-w);
                let v = if y < 48 { y+8 } else { y-16 };
                sheet.fill(u-2..u+w+2,v-2..v+9,DARK);
                write(sheet,label,u,v,ink);
            }
            socket(sheet,x,y,ink);
        }
        let help = if drag.store { "Release to store" }
            else if drag.snap.is_some() { "Release to snap into place" }
            else if drag.destinations.is_empty() { "Drag to storage or release here to cancel" }
            else { "Aim for a blue socket. Release in empty space to cancel." };
        write(sheet,help,12,250,teal);
        foot(sheet,&[(leaving(play),"cancel"),turning(play)]);
    }
}

// Moves puts the more specialized part first, whichever end was grabbed.
fn destination_name(choice: &Choice, to: Slot) -> &str {
    if choice.order[0].0 == to { &choice.location } else { &choice.name }
}

pub(super) fn socket(sheet: &mut Sheet,x: usize,y: usize,ink: crate::overlay::Ink) {
    for r in 0..=4 {
        let len = 4-r;
        for v in [y-r,y+r] {
            sheet.fill(x-len..x+len+1,v..v+1,DARK);
            if len>0 { sheet.fill(x-len+1..x+len,v..v+1,ink); }
        }
    }
}
