// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Workshop build cards. The picture can show a design even when a part is missing.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Selection {
    pub index: usize,
    pub save: bool,
    pub confirm: bool,
}

impl Workshop {
    pub fn toggle_builds(&mut self, game: &Game) {
        self.pack = None;
        self.select_build(self.book.is_none().then_some(Selection {
            index: 0, save: game.builds[0].is_none(), confirm: false,
        }));
    }

    pub(super) fn select_build(&mut self, book: Option<Selection>) {
        self.moves = None;
        self.setup = None;
        self.select(self.row, 0, false);
        self.view.take();
        self.book = book;
    }

    pub(super) fn choose_build(&mut self, game: &mut Game, sel: Selection) {
        let n = sel.index + 1;
        let socket = game.build_sockets[sel.index];
        let saved = &game.builds[sel.index];
        self.revision += 1;
        if sel.save {
            if saved.is_some() && !sel.confirm {
                self.select_build(Some(Selection { confirm: true, ..sel }));
                return;
            }
            game.build_sockets[sel.index] = game.rover.socket;
            game.build_rides[sel.index] = game.rover.spec.ride;
            game.builds[sel.index] = Some(game.current_build());
            self.select_build(Some(Selection { save: false, confirm: false, ..sel }));
            self.message = format!("Saved build {n} for this island.");
        } else if let Some(build) = saved {
            match game.build_order(build) {
                Ok(order) if order.is_empty() && socket == game.rover.socket && game.build_rides[sel.index] == game.rover.spec.ride => self.message = "Already fitted.".into(),
                Ok(order) => match game.workshop_build(&order, socket, game.build_rides[sel.index]) {
                    Ok(exchange) => {
                        self.refresh(game, exchange);
                        self.message = format!("Fitted build {n}");
                    }
                    Err(reason) => self.message = reason.into(),
                },
                Err(reason) => self.message = reason,
            }
        }
    }

    pub(super) fn draw_builds(&self, play: &Play, mut sheet: Sheet, sel: Selection) -> Sheet {
        let game = &play.game;
        sheet.write("BUILDS", 12, 10, 2, AMBER);
        write(&mut sheet, if sel.save { "Your rover" } else { "Preview" }, 112, 14, PAPER);
        write(&mut sheet, &format!("Ride   {}", ride_name(self.view(game).spec.ride)), 188, 14, PAPER);
        let cyan = [102, 211, 218, 255];
        for (i, build) in game.builds.iter().enumerate() {
            let y = 34+i*40;
            let here = sel.index == i;
            let ink = if here { AMBER } else { DIM };
            sheet.fill(188..452, y..y+37, ink);
            sheet.fill(189..451, y+1..y+36, DARK);
            sheet.write(&(i+1).to_string(), 196, y+11, 2, ink);
            if let Some(parts) = build {
                let motor = parts.iter().find(|(s,_)| *s == Slot::Motor).map_or("No motor", |(_, k)| k.name());
                write(&mut sheet, motor, 216, y+8, PAPER);
                let long = parts.iter().any(|(s,_)| *s == Slot::Frame);
                // Two rows of tyres, nose to the left. Distinguish mixed axles.
                for hub in 0..if long { 6 } else { 4 } {
                    let x = 294+13*(hub as usize/2);
                    let v = y+8+12*(hub as usize%2);
                    let tyre = parts.iter().find(|(s,_)| *s == Slot::Wheel(hub)).map(|(_, k)| *k);
                    sheet.fill(x..x+10, v+2..v+5, DIM);
                    if parts.iter().any(|(s,_)| *s == Slot::Twin(hub)) {
                        let outer = if hub == 2 { y+2 } else { y+30 };
                        sheet.fill(x+1..x+9, outer..outer+5, PAPER);
                    }
                    if let Some(k) = tyre {
                        let h = if k == ItemKind::BushWheel {4} else {2};
                        sheet.fill(x+1..x+9, v+3-h..v+4+h, if k == ItemKind::PaddleWheel {cyan} else if k == ItemKind::SwivelWheel {AMBER} else {PAPER});
                    }
                }
                let v = y + match game.build_sockets[i] { Socket::Left => 10, Socket::Centre => 18, Socket::Right => 26 };
                sheet.fill(283..292,v-2..v+3,AMBER);
                // Side pontoons and jets hug the tyre rows. Tail is at the right.
                for (slot, x, v, w, h) in [
                    (Slot::WingLeft, 283, y+2, 9, 5),
                    (Slot::WingRight, 283, y+30, 9, 5),
                    (Slot::Left, 294, y+2, 23, 3),
                    (Slot::Right, 294, y+32, 23, 3),
                    (Slot::HighLeft, 319, y+2, 13, 3),
                    (Slot::HighRight, 319, y+32, 13, 3),
                    (Slot::Tail, 332, y+10, 3, 17),
                ] {
                    if let Some((_, kind)) = parts.iter().find(|(s, _)| *s == slot) {
                        let ink = if *kind == ItemKind::Float { cyan } else if *kind == ItemKind::GullWing { [255, 231, 172, 255] } else { [255, 128, 94, 255] };
                        sheet.fill(x..x+w, v..v+h, ink);
                    }
                }
                let deck = match (long, parts.iter().any(|(s, _)| *s == Slot::Bed)) {
                    (true, true) => "Long bed", (false, true) => "Flatbed", (true, false) => "Rear bed",_ => "Bare",
                };
                write(&mut sheet, deck, 216, y+22, DIM);
                if here && !sel.save { sheet.fill(337..363, y+2..y+35, AMBER); }
                write(&mut sheet, "Fit", 341, y+15, if here && !sel.save {DARK} else {AMBER});
                sheet.fill(364..397, y+2..y+35, [28,69,76,255]);
                write(&mut sheet, "Pack", 369, y+15, cyan);
            } else {
                write(&mut sheet, "Empty", 216, y+15, DIM);
            }
            if here && sel.save { sheet.fill(398..450, y+2..y+35, cyan); }
            let word = if build.is_none() {"Save"} else if here && sel.confirm {"Sure?"} else {"Replace"};
            write(&mut sheet, word, 424-width(word)/2, y+15, if here && sel.save {DARK} else {cyan});
        }
        let view = self.view(game);
        let before = game.rover.spec.mass;
        let after = view.spec.mass;
        let mass = if before == after { format!("{before:.1} kg") } else { format!("{before:.1} kg   to   {after:.1} kg") };
        write(&mut sheet, &mass, 94-width(&mass)/2, 205, DIM);
        let mount = |slot| view.parts.iter().find(|(s,_)| *s == slot).map_or("-", |(_, k)| k.name());
        let mut mounts = if view.parts.iter().any(|(s, _)| matches!(s, Slot::Left | Slot::Tail | Slot::Right)) {
            format!("Left {}   Tail {}   Right {}", mount(Slot::Left), mount(Slot::Tail), mount(Slot::Right))
        } else {
            "Sides and tail clear".into()
        };
        if view.spec.wings.contains(&true) {
            let side = |s| mount(s).to_lowercase();
            mounts = format!("{} / {} / {}", side(Slot::Left), side(Slot::Tail), side(Slot::Right));
            mounts.push_str(match view.spec.wings {
                [true, true] => " + wings",
                [true, false] => " + L wing",
                _ => " + R wing",
            });
        }
        if view.spec.pylons.contains(&true) {
            let high = match view.spec.pylons {
                [true, true] => "Twin high jets",
                [true, false] => "High jet L",
                _ => "High jet R",
            };
            write(&mut sheet, high, 188, 194, AMBER);
        }
        write(&mut sheet, &mounts, 188, 205, PAPER);
        sheet.fill(12..450, 222..223, DIM);
        let help = if sel.confirm {
            format!("Replace build {} with the rover on the left?", sel.index+1)
        } else if sel.save {
            "Save the current rover here. Chompy keeps his hat.".into()
        } else {
            let socket = game.build_sockets[sel.index];
            let build = game.builds[sel.index].as_ref().unwrap();
            match game.build_order(build) {
                Err(reason) => reason,
                Ok(order) if order.is_empty() && socket == game.rover.socket && game.build_rides[sel.index] == game.rover.spec.ride => "Already fitted.".into(),
                Ok(order) if order.is_empty() => format!("Chompy {}   Ride {}", socket_name(socket), ride_name(view.spec.ride)),
                Ok(order) => {
                    view.highlight(&mut sheet, |slot| order.iter().any(|(s, i)| *s == slot && i.is_some()), AMBER);
                    let n = order.len() + usize::from(socket != game.rover.socket);
                    let plural = if n == 1 { "" } else { "s" };
                    format!("Change {n} mount{plural} using parts on hand. Store any extras.")
                }
            }
        };
        write(&mut sheet, &help, 12, 233, PAPER);
        let info = if !self.message.is_empty() {
            &self.message
        } else if sel.save {
            "Return to any workshop with the parts to fit this build."
        } else {
            "Pack brings the spares along. Fit changes the rover here."
        };
        write(&mut sheet, info, 12, 250, AMBER);
        let mut actions = vec![(steps(play), "move"), (keyed(play, &[Act::Fit]), "select")];
        if !sel.save { actions.push((keyed(play, &[Act::Pack]), "pack")); }
        actions.extend([(leaving(play), "back"), turning(play)]);
        foot(&mut sheet, &actions);
        sheet
    }
}
