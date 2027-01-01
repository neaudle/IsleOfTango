// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Rearrange installed gear without drawing matching parts from stores.
use super::*;


pub(super) struct Moves {
    rows: Vec<Choice>,
    selected: usize,
}

fn leaves_bare_hub(c: &Choice) -> bool {
    c.order.iter().any(|&(s,i)| matches!(s, Slot::Wheel(_)) && i.is_none())
}

impl Moves {
    fn new(game: &Game, focus: Option<Slot>) -> Self {
        use Slot::*;
        let long = game.rover.spec.links > 0;
        let mut rows = Vec::new();
        let installed: Vec<_> = fitted(&game.items).collect();
        let at = |slot| installed.iter().find(|(_,s,_)| *s == slot).map(|&(i,_,_)| i);
        let kind = |i: usize| game.items[i].kind;
        let mut offer = |a: &[Slot], b: &[Slot], left: &str, right: &str| {
            // Prefer the more specialised part in the handling tip.
            let rank = |s| match at(s).map(kind) {
                None => 0, Some(ItemKind::RoadWheel) => 1,
                Some(ItemKind::SwivelWheel) => 3, _ => 2,
            };
            let (from, to, source, dest) = if rank(a[0]) >= rank(b[0]) {
                (a,b,left,right)
            } else { (b,a,right,left) };
            let Some(i) = at(from[0]) else { return };
            let part = kind(i);
            let other = at(to[0]).map(kind);
            if other == Some(part) || !part.slots().contains(&to[0]) { return; }
            if !long && (from[0].on_extension() || to[0].on_extension()) { return; }
            // Keep pairs together only when both ends are uniform.
            let mut order = Vec::new();
            for (&s,&t) in from.iter().zip(to) {
                if at(s).map(kind) != Some(part) || at(t).map(kind) != other { return; }
                order.push((t,at(s)));
                order.push((s,at(t)));
            }
            if game.can_rearrange(&order) {
                rows.push(Choice { name: source.into(), location: dest.into(), kind: part, order });
            }
        };
        let axles = [
            ([Wheel(0),Wheel(1)],"Front axle"),
            ([Wheel(2),Wheel(3)],if long { "Mid axle" } else { "Rear axle" }),
            ([Wheel(4),Wheel(5)],"Rear axle"),
        ];
        for (n,(a,label)) in axles.iter().enumerate() {
            for (b,name) in &axles[n+1..] { offer(a,b,label,name); }
        }
        offer(&[Left,Right], &[HighLeft,HighRight], "Both sides","High pair");
        let label = |s: Slot| match s {
            Wheel(2|3) if long => s.name().replace("rear-", "mid "),
            Wheel(4|5) => s.name().replace("last-", "rear "),
            _ => s.name().replace('-', " "),
        };
        for slots in [
            &[Wheel(0),Wheel(1),Wheel(2),Wheel(3),Wheel(4),Wheel(5),Twin(2),Twin(3)][..],
            &[Left,Right,Tail,HighLeft,HighRight],
            &[WingLeft,WingRight],
        ] {
            for (n,&a) in slots.iter().enumerate() {
                for &b in &slots[n+1..] { offer(&[a],&[b],&label(a),&label(b)); }
            }
        }
        rows.sort_by_key(|row| {
            let unrelated = focus.is_some_and(|slot| !row.order.iter().any(|&(s,_)| s == slot));
            (unrelated, leaves_bare_hub(row))
        });
        Self { rows, selected: 0 }
    }

    fn first(&self) -> usize { self.selected / 7 * 7 }

    fn step(&mut self, delta: i32) {
        if !self.rows.is_empty() {
            self.selected = (self.selected as i32 + delta).rem_euclid(self.rows.len() as i32) as usize;
        }
    }
}

impl Workshop {
    pub(super) fn drag_move(&mut self, game: &Game, from: Slot, to: Slot) {
        let mut moves = Moves::new(game,Some(from));
        let Some(i) = moves.rows.iter().position(|row| {
            row.order.len() == 2 && row.order.iter().any(|&(slot,_)| slot == to)
                && row.order.iter().any(|&(slot,_)| slot == from)
        }) else {
            self.message = "Those parts cannot trade places.".into();
            self.revision += 1;
            return;
        };
        moves.selected = i;
        self.select_build(None);
        self.moves = Some(moves);
    }

    pub fn toggle_moves(&mut self, game: &Game) {
        let open = self.moves.is_none();
        let focus = self.placing.then(|| self.choices[self.row][self.mount].order[0].0);
        self.pack = None;
        self.select_build(None);
        if open { self.moves = Some(Moves::new(game,focus)); }
    }

    pub(super) fn move_choice(&self) -> Option<&Choice> {
        let m = self.moves.as_ref()?;
        m.rows.get(m.selected)
    }

    pub(super) fn step_move(&mut self, delta: i32) {
        self.moves.as_mut().unwrap().step(delta);
        self.message.clear();
        self.view.take();
        self.revision += 1;
    }

    pub(super) fn point_move(&mut self, x: i32, y: i32) -> bool {
        let m = self.moves.as_ref().unwrap();
        if !(188..452).contains(&x) { return false; }
        if (36..197).contains(&y) {
            let index = m.first() + ((y-36)/23) as usize;
            if index < m.rows.len() && index != m.selected {
                self.step_move(index as i32 - m.selected as i32);
            }
        } else if (201..221).contains(&y) {
            if x >= 346 { return true; }
            self.step_move(if x < 264 { -1 } else { 1 });
        }
        false
    }

    pub(super) fn apply_move(&mut self, game: &mut Game) {
        let Some(c) = self.move_choice() else { return };
        let message = if c.order.len() == 4 {
            format!("Moved pair to {}",c.location)
        } else { format!("Moved {} to {}",c.kind.name(),c.location) };
        match game.workshop_change(&c.order) {
            Ok(exchange) => {
                self.refresh(game,exchange);
                self.message = message;
            }
            Err(reason) => self.message = reason.into(),
        }
        self.revision += 1;
    }

    pub(super) fn draw_moves(&self, play: &Play, mut s: Sheet, m: &Moves) -> Sheet {
        let key = |btn: Btn, k: &'static str| if play.by_pad { btn.name(play.menu.family) } else { k };
        let teal = [102,211,218,255];
        s.write("MOVE",12,10,2,AMBER);
        let Some(c) = self.move_choice() else {
            write(&mut s,"No different mounts to try yet.",188,70,PAPER);
            write(&mut s,"Fit different tyres or a side part.",188,90,DIM);
            write(&mut s,&format!("{} back",key(Btn::B,"Esc")),12,267,PAPER);
            return s;
        };
        for (i,row) in m.rows.iter().enumerate().skip(m.first()).take(7) {
            let y = 36 + (i-m.first())*23;
            let ink = if i == m.selected {
                s.fill(188..452,y..y+21,AMBER);
                DARK
            } else { PAPER };
            write(&mut s,row.kind.name(),192,y+7,ink);
            write(&mut s,&row.name,280,y+7,ink);
            write(&mut s,if row.order[1].1.is_some() { "<>" } else { ">" },353,y+7,ink);
            write(&mut s,&row.location,374,y+7,ink);
        }
        let view = self.view(&play.game);
        for (side,ink) in [AMBER,teal].into_iter().enumerate() {
            view.highlight(&mut s, |slot| c.order.iter().skip(side).step_by(2).any(|&(t,_)| t==slot), ink);
        }
        let other = c.order[1].1;
        for (x,name) in [(188,"< Prev"),(266,"Next >"),(346,if other.is_some() {"Swap"} else {"Move"})] {
            s.fill(x..if x==346 {452} else {x+74},201..221,if x==346 { AMBER } else { DIM });
            write(&mut s,name,x+18,208,DARK);
        }
        write(&mut s,&format!("Preview   {} of {}",m.selected+1,m.rows.len()),30,207,DIM);
        write(&mut s,&format!("{} to {}",c.kind.name(),c.location),12,233,AMBER);
        if let Some(i) = other {
            write(&mut s,&format!("{} to {}",play.game.items[i].kind.name(),c.name),242,233,teal);
        }
        let plan = Plan { mount: c.order[0].0, part: c.kind, on: view.parts.clone() };
        let tip = if !self.message.is_empty() { self.message.as_str() }
            else if leaves_bare_hub(c) { "Leaves a bare hub. That corner will drag on the ground." }
            else { plan.effect() };
        write(&mut s,tip,12,250,PAPER);
        let keys = format!("{} choose    {} confirm    {} back    {} {} turn",
            if play.by_pad { "D-pad" } else { "Arrows" },key(Btn::A,"Enter"),key(Btn::B,"Esc"),key(Btn::Lb,"Q"),key(Btn::Rb,"E"));
        write(&mut s,&keys,12,267,PAPER);
        s
    }
}
