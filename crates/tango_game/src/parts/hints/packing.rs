// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Load real, loose spares. The plan looks down on the rack, nose up.
use super::*;

const OVERHANG: &str = "Overhang! Ease off early. Hard stops and turns can spill the load.";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Source { Spare, Aboard, Away }

struct Row {
    item: usize,
    count: usize,
    source: Source,
}

pub(super) struct Tray {
    kit: Option<(usize, Vec<(usize, Vec3)>)>,
    rows: Vec<Row>,
    selected: usize,
    spot: usize,
}

impl Tray {
    pub(super) fn new(game: &Game) -> Self {
        let mut rows: Vec<Row> = Vec::new();
        for item in game.stored_parts().chain(game.nearby_parts()) {
            let unpack = game.on_rover(item);
            if !unpack && let Some(row) = rows.iter_mut().find(|r| r.source == Source::Spare && game.items[r.item].kind == game.items[item].kind) {
                row.count += 1;
            } else {
                rows.push(Row { item, count: 1, source: if unpack { Source::Aboard } else { Source::Spare } });
            }
        }
        rows.extend(game.away_parts().map(|item| Row { item, count: 1, source: Source::Away }));
        rows.sort_by_key(|r| (r.source, game.items[r.item].kind.name()));
        Self { kit: None, rows, selected: 0, spot: 0 }
    }

    pub(super) fn return_to(&self) -> Tab {
        self.kit.as_ref().map_or(Tab::Parts, |(index, _)| Tab::Builds(builds::Selection::fitting(*index)))
    }

    fn first(&self) -> usize {
        self.selected.saturating_sub(3).min(self.rows.len().saturating_sub(7))
    }

    pub(super) fn navigate(&mut self, game: &Game, dx: i32, dy: i32) {
        let Some(row) = self.rows.get(self.selected) else { return };
        if dy != 0 {
            self.selected = (self.selected as i32 + dy).rem_euclid(self.rows.len() as i32) as usize;
            self.spot = 0;
        } else if row.source == Source::Spare && let Ok(places) = game.packing_places(row.item) {
            self.spot = (self.spot as i32 + dx).rem_euclid(places.len() as i32) as usize;
        }
    }

    pub(super) fn click(&mut self, game: &Game, x: i32, y: i32) -> bool {
        if self.kit.is_some() { return (188..452).contains(&x) && (204..226).contains(&y); }
        if (302..370).contains(&x) && (6..28).contains(&y) {
            if let Some(first) = self.rows.iter().position(|r| r.source == Source::Away) {
                self.selected = first;
                self.spot = 0;
            }
        } else if (188..452).contains(&x) && (36..197).contains(&y) {
            let row = self.first() + ((y-36)/23) as usize;
            if row < self.rows.len() {
                self.selected = row;
                self.spot = 0;
            }
        } else if (204..226).contains(&y) {
            if (330..452).contains(&x) { return true; }
            if (188..322).contains(&x) { self.navigate(game, if x < 255 { -1 } else { 1 }, 0); }
        }
        false
    }
}

impl Workshop {
    pub fn toggle_pack(&mut self, game: &Game) {
        if let Tab::Pack(tray) = &self.tab {
            let back = tray.return_to();
            return self.turn_to(back);
        }
        let tray = if let Tab::Builds(sel) = &self.tab && let Some(build) = sel.shows(game) {
            match game.packing_list(build) {
                Ok(plan) => Tray { kit: Some((sel.index, plan)), rows: Vec::new(), selected: 0, spot: 0 },
                Err(reason) => {
                    self.message = reason;
                    self.revision += 1;
                    return;
                }
            }
        } else {
            Tray::new(game)
        };
        self.turn_to(Tab::Pack(tray));
    }

    pub(super) fn pack_part(&mut self, game: &mut Game) {
        let Tab::Pack(tray) = &self.tab else { return };
        if let Some((index, _)) = tray.kit {
            let build = game.builds[index].clone();
            self.revision += 1;
            match game.pack_build(&build) {
                Ok(exchange) => {
                    self.refresh(game, exchange);
                    self.tab = Tab::Pack(Tray::new(game));
                    self.message = format!("Packed for the {}. Park on land to open Roadside builds.", build.nickname());
                }
                Err(reason) => self.message = reason,
            }
            return;
        }
        let Some(row) = tray.rows.get(tray.selected) else { return };
        let item = row.item;
        let kind = game.items[item].kind;
        let source = row.source;
        let selected = tray.selected;
        self.revision += 1;
        let (verb, result) = match source {
            Source::Spare => ("Packed", game.workshop_cargo(row.item, Some(tray.spot))),
            Source::Aboard => ("Stored", game.workshop_cargo(row.item, None)),
            Source::Away => ("Recovered", game.recover_part(row.item)),
        };
        match result {
            Ok(exchange) => {
                self.refresh(game, exchange);
                let mut next = Tray::new(game);
                let focus = if source == Source::Away { Source::Spare } else { source };
                next.selected = next.rows.iter().position(|r| r.source == focus && game.items[r.item].kind == kind)
                    .unwrap_or(selected.min(next.rows.len().saturating_sub(1)));
                // The tray groups identical spares. Offer the one just recovered
                // first, even when another of its kind was already in storage.
                if source == Source::Away {
                    next.rows[next.selected].item = item;
                }
                self.tab = Tab::Pack(next);
                self.message = format!("{verb} {}", kind.name());
            }
            Err(reason) => self.message = reason.into(),
        }
    }

    pub(super) fn draw_pack(&self, play: &Play, mut s: Sheet, tray: &Tray) -> Sheet {
        let game = &play.game;
        let teal = [102,211,218,255];
        let coral = [255,128,94,255];
        s.write("RACK",12,10,2,AMBER);
        chip(&mut s, play, PACK, Act::Pack, if tray.kit.is_some() { "Back" } else { "Parts" });
        let away = tray.rows.iter().filter(|r| r.source == Source::Away).count();
        if away > 0 {
            s.fill(302..370,6..28,coral);
            let label = format!("Away   {away}");
            write(&mut s,&label,336-width(&label)/2,14,DARK);
        }
        write(&mut s,"Loose spares",188,14,PAPER);
        if !tray.rows.is_empty() {
            write(&mut s,&format!("{} of {}",tray.selected+1,tray.rows.len()),251,14,DIM);
        }
        let choice = tray.rows.get(tray.selected);
        let (front, back) = game.rover.spec.rack();
        let scale = 160. / (back-front).max(0.83);
        let block = |s: &mut Sheet, x: f32, z: f32, w: f32, l: f32, ink, fill| {
            let u = |a: f32| (94. + a*scale).clamp(6.,181.) as usize;
            let v = |a: f32| (49. + (a-front)*scale).clamp(43.,212.) as usize;
            let (a,b,c,d) = (u(x-w),u(x+w),v(z-l),v(z+l));
            s.fill(a..b,c..d,ink);
            s.fill(a+2..b.saturating_sub(2),c+2..d.saturating_sub(2),fill);
        };
        let half = game.rover.spec.body_half.x;
        block(&mut s,0.,(front+back)*0.5,half,(back-front)*0.5,DIM,[39,48,52,255]);
        // Slats and wheels keep the orientation legible even on the long frame.
        if back > front {
            for z in game.rover.spec.axles() {
                for x in [-half-0.034,half+0.034] {
                    block(&mut s,x,z,0.028,0.08,DIM,DARK);
                }
            }
            let mut z = front + 0.09;
            while z < back - 0.02 {
                block(&mut s,0.,z,half-0.012,0.004,[57,69,71,255],DARK);
                z += 0.09;
            }
        }
        let wheel = |s: &mut Sheet, p: Vec3, radius: f32, ink| {
            let r = (radius * scale * 0.88) as i32;
            let x = (94. + p.x*scale) as i32;
            let y = (49. + (p.z-front)*scale) as i32;
            for j in -r..=r {
                for i in -r..=r {
                    let d = i*i+j*j;
                    if d <= r*r && (d >= (r-2).pow(2) || d < 10 || (d < r*r/2 && (i.abs() < 2 || j.abs() < 2)))
                        && (6..181).contains(&(x+i)) && (43..212).contains(&(y+j)) {
                        s.dots[(y+j) as usize*W+(x+i) as usize] = ink;
                    }
                }
            }
        };
        let mut kg = 0.;
        for (i,it) in game.items.iter().enumerate().filter(|(i,_)| game.on_rover(*i)) {
            kg += it.mass;
            let (p,h) = game.rack_bounds(i);
            let ink = if choice.is_some_and(|r| r.item == i) { coral } else { teal };
            block(&mut s,p.x,p.z,h.x,h.z,ink,[28,69,76,255]);
            if it.kind.is_wheel() { wheel(&mut s,p,it.half.x,ink); }
        }
        if let Some((index, plan)) = &tray.kit {
            let mut overhang = false;
            let mut total = 0.;
            for (n, &(i, p)) in plan.iter().enumerate() {
                let it = &game.items[i];
                total += it.mass;
                overhang |= p.z + it.half.z > back;
                block(&mut s,p.x,p.z,it.half.x,it.half.z,AMBER,[89,59,24,255]);
                if it.kind.is_wheel() { wheel(&mut s,p,it.half.x,AMBER); }
                let y = 37 + n*16;
                write(&mut s,it.kind.name(),195,y,AMBER);
                write(&mut s,&format!("{:.2} kg",it.mass),393,y,PAPER);
            }
            write(&mut s,"Front",81,33,DIM);
            let mass = format!("{:.2} kg loaded", kg+total);
            write(&mut s,&mass,94-width(&mass)/2,219,teal);
            write(&mut s,&format!("{} {}    +{total:.2} kg",index+1,game.builds[*index].nickname()),195,183,PAPER);
            s.fill(188..452,204..226,AMBER);
            let words = fitting_key(play, Act::Fit, "Pack together", 254);
            write(&mut s,&words,320-width(&words)/2,211,DARK);
            let prompt = format!("Amber rides as cargo. Park on land and press {} for Roadside builds.", play.key(Act::Hitch));
            write(&mut s,&prompt,12,238,PAPER);
            write(&mut s,if overhang { OVERHANG }
                else { "Loose on the rack. Stop and use Chompy to swap parts." },12,252,if overhang { coral } else { teal });
            foot(&mut s, &[(leaving(play), "back to builds")]);
            return s;
        }
        for (n,r) in tray.rows.iter().enumerate().skip(tray.first()).take(7) {
            let it = &game.items[r.item];
            let y = 36+(n-tray.first())*23;
            let selected = n == tray.selected;
            let (label, color) = match r.source {
                Source::Spare => ("Spare", PAPER),
                Source::Aboard => ("Aboard", teal),
                Source::Away => ("Away", coral),
            };
            let ink = if selected { AMBER } else { color };
            s.fill(188..452,y..y+21,if selected { [78,55,31,255] } else { DARK });
            write(&mut s,label,195,y+7,ink);
            write(&mut s,it.kind.name(),251,y+7,ink);
            let qty = if r.source == Source::Away {
                format!("{:.0}m", it.pos.distance(game.rover.pos))
            } else { format!("x{}",r.count) };
            write(&mut s,&qty,352,y+7,ink);
            write(&mut s,&format!("{:.2} kg",it.mass),393,y+7,ink);
        }
        let location;
        let mut note = "Bring parts close or remove one from the rover.";
        if let Some(row) = choice {
            let it = &game.items[row.item];
            let mut action = "Store";
            note = "Return this part to workshop storage.";
            if row.source == Source::Away {
                let d = it.pos - game.rover.pos;
                let sector = (d.x.atan2(-d.z) / std::f32::consts::FRAC_PI_4).round().rem_euclid(8.) as usize;
                let dir = ["N","NE","E","SE","S","SW","W","NW"][sector % 8];
                location = format!("{:.0} m {dir} of here. Recover this part into workshop storage.", d.length());
                note = &location;
                action = "Recover";
            } else if row.source == Source::Spare {
                match game.packing_places(row.item) {
                    Ok(places) => {
                        let p = places[tray.spot];
                        block(&mut s,p.x,p.z,it.half.x,it.half.z,AMBER,[89,59,24,255]);
                        if it.kind.is_wheel() { wheel(&mut s,p,it.half.x,AMBER); }
                        note = if p.z+it.half.z > back { OVERHANG }
                            else { "Amber shows where it will ride. Pick it up with Chompy on the road." };
                        s.fill(188..322,204..226,PAPER);
                        write(&mut s,&format!("Left   {} / {}   Right",tray.spot+1,places.len()),202,211,DARK);
                        action = "Pack";
                    }
                    Err(reason) => { note = reason; action = ""; }
                }
            }
            if !action.is_empty() {
                s.fill(330..452,204..226,AMBER);
                let words = fitting_key(play, Act::Fit, action, 116);
                write(&mut s,&words,391-width(&words)/2,211,DARK);
            }
        }
        write(&mut s,"Front",81,33,DIM);
        let mass = format!("{kg:.2} kg aboard");
        write(&mut s,&mass,94-width(&mass)/2,219,teal);
        write(&mut s,note,12,238,PAPER);
        if self.message != note { write(&mut s,&self.message,12,252,AMBER); }
        let (part, spot) = if play.by_pad {
            ("D-pad".into(), "Left / right".into())
        } else {
            (keyed(play, &[Act::Ahead, Act::Back]), keyed(play, &[Act::Left, Act::Right]))
        };
        foot(&mut s, &[(part, "choose part"), (spot, "shift"), (leaving(play), "back"), (keyed(play, &[Act::Undo]), "undo")]);
        s
    }
}
