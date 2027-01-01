// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Workshop build cards. The picture can show a design even when a part is missing.
use super::*;
use tango_core::rover::build::Build;

/// How many cards there is room for at once. They turn a page at a time, so
/// that a card stays put while the pointer is on it.
const SHOWN: usize = 4;

/// What pressing the button on a card will do.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Will { Fit, Save, Forget }

/// A card. The one after the last is blank, for the rover as it stands.
#[derive(Clone, Copy)]
pub(super) struct Selection {
    pub index: usize,
    pub will: Will,
    pub confirm: bool,
}

impl Selection {
    pub(super) fn fitting(index: usize) -> Self {
        Self { index, will: Will::Fit, confirm: false }
    }

    fn of(game: &Game, index: usize, will: Will) -> Self {
        let will = if index < game.builds.len() { will } else { Will::Save };
        Self { index, will, confirm: false }
    }

    /// The build to look at, unless it is the parked rover that matters.
    pub(super) fn shows<'a>(&self, game: &'a Game) -> Option<&'a Build> {
        game.builds.get(self.index).filter(|_| self.will != Will::Save)
    }

    pub(super) fn step(&self, game: &Game, dx: i32, dy: i32) -> Self {
        if dy != 0 {
            let cards = game.builds.len() as i32 + 1;
            return Self::of(game, (self.index as i32 + dy).rem_euclid(cards) as usize, Will::Fit);
        }
        const ACROSS: [Will; 3] = [Will::Fit, Will::Save, Will::Forget];
        let now = ACROSS.iter().position(|w| *w == self.will).unwrap() as i32;
        Self::of(game, self.index, ACROSS[(now + dx).rem_euclid(3) as usize])
    }

    fn first(&self) -> usize { self.index / SHOWN * SHOWN }

    pub(super) fn under(&self, game: &Game, x: i32, y: i32) -> Option<Self> {
        if !(188..452).contains(&x) || !(34..194).contains(&y) { return None; }
        let (row, down) = ((y - 34) / 40, (y - 34) % 40);
        let index = self.first() + row as usize;
        let will = if x < 398 { Will::Fit } else if down < 19 { Will::Save } else { Will::Forget };
        (index <= game.builds.len()).then(|| Self::of(game, index, will))
    }
}

impl Workshop {
    pub fn toggle_builds(&mut self, game: &Game) {
        let open = !matches!(self.tab, Tab::Builds(_));
        self.turn_to(if open { Tab::Builds(Selection::of(game, 0, Will::Fit)) } else { Tab::Parts });
    }

    pub(super) fn choose_build(&mut self, game: &mut Game, sel: Selection) {
        self.revision += 1;
        let saved = game.builds.get(sel.index).cloned();
        if saved.is_some() && sel.will != Will::Fit && !sel.confirm {
            return self.turn_to(Tab::Builds(Selection { confirm: true, ..sel }));
        }
        match (sel.will, saved) {
            (Will::Fit, Some(build)) => match game.fit_build(&build) {
                Ok(Some(exchange)) => {
                    self.refresh(game, exchange);
                    self.message = format!("Fitted {}", build.nickname());
                }
                Ok(None) => self.message = "Already fitted.".into(),
                Err(reason) => self.message = reason,
            },
            (Will::Forget, Some(build)) => {
                game.builds.remove(sel.index);
                self.turn_to(Tab::Builds(Selection::of(game, sel.index, Will::Fit)));
                self.message = format!("Forgot the {}. Its parts are where they were.", build.nickname());
            }
            (_, saved) => {
                let build = game.current_build();
                let name = build.nickname();
                if let Some(twin) = game.builds.iter().position(|b| *b == build) {
                    self.turn_to(Tab::Builds(Selection::fitting(twin)));
                    self.message = format!("The {name} is already on card {}.", twin+1);
                    return;
                }
                if saved.is_some() { game.builds[sel.index] = build } else { game.builds.push(build) }
                self.turn_to(Tab::Builds(Selection::fitting(sel.index)));
                self.message = format!("Saved the {name}.");
            }
        }
    }

    pub(super) fn draw_builds(&self, play: &Play, mut sheet: Sheet, sel: Selection) -> Sheet {
        let game = &play.game;
        sheet.write(if self.roadside { "ROADSIDE" } else { "BUILDS" }, 12, 10, 2, AMBER);
        write(&mut sheet, if sel.will == Will::Save { "Your rover" } else { "Preview" }, 112, 14, PAPER);
        write(&mut sheet, &format!("Ride   {}", ride_name(self.view(game).spec.ride)), 188, 14, PAPER);
        let cyan = [102, 211, 218, 255];
        let cards = game.builds.len() + 1;
        if cards > SHOWN {
            write(&mut sheet, &format!("{} of {cards}", sel.index+1), 318, 14, DIM);
        }
        for i in (sel.first()..cards).take(SHOWN) {
            let y = 34+(i-sel.first())*40;
            let build = game.builds.get(i);
            let here = sel.index == i;
            let ink = if here { AMBER } else { DIM };
            sheet.fill(188..452, y..y+37, ink);
            sheet.fill(189..451, y+1..y+36, DARK);
            sheet.write(&(i+1).to_string(), 196, y+11, 2, ink);
            if let Some(build) = build {
                let parts = &build.parts;
                write(&mut sheet, build.nickname(), 216, y+8, PAPER);
                let motor = build.at(Slot::Motor).map_or("No motor", |k| k.name());
                // Short of the nose of the little rover beside it.
                let motor = if width(motor) > 64 { motor.trim_end_matches(" MOTOR") } else { motor };
                write(&mut sheet, motor, 216, y+22, DIM);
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
                let v = y + match build.socket { Socket::Left => 10, Socket::Centre => 18, Socket::Right => 26 };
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
                let button = |sheet: &mut Sheet, x: std::ops::Range<usize>, v: std::ops::Range<usize>, word: &str, will, ink| {
                    let lit = here && sel.will == will;
                    if lit { sheet.fill(x.clone(), v.clone(), ink); }
                    write(sheet, word, x.start+(x.len()-width(word))/2, (v.start+v.end)/2-4, if lit { DARK } else { ink });
                };
                if self.roadside {
                    let (label, ink) = match game.build_order(build) {
                        Ok(p) if p.order.is_empty() && game.set_up_as(build) => ("Fitted", DIM),
                        Ok(_) => ("Fit", cyan),
                        Err(_) => ("Check", [255, 128, 94, 255]),
                    };
                    button(&mut sheet, 352..444, y+4..y+33, label, Will::Fit, ink);
                    continue;
                }
                let sure = |will, word| if here && sel.confirm && sel.will == will { "Sure?" } else { word };
                button(&mut sheet, 337..363, y+2..y+35, "Fit", Will::Fit, AMBER);
                sheet.fill(364..397, y+2..y+35, [28,69,76,255]);
                write(&mut sheet, "Pack", 369, y+15, cyan);
                button(&mut sheet, 398..450, y+2..y+18, sure(Will::Save, "Replace"), Will::Save, cyan);
                button(&mut sheet, 398..450, y+19..y+35, sure(Will::Forget, "Forget"), Will::Forget, [255, 128, 94, 255]);
            } else {
                write(&mut sheet, game.current_build().nickname(), 216, y+8, PAPER);
                write(&mut sheet, "As it stands", 216, y+22, DIM);
                if here { sheet.fill(398..450, y+2..y+35, cyan); }
                write(&mut sheet, "Save", 424-width("Save")/2, y+15, if here { DARK } else { cyan });
            }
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
        let help = match (sel.will, game.builds.get(sel.index)) {
            (Will::Save, Some(old)) if sel.confirm => format!("Write over the {} with the rover on the left?", old.nickname()),
            (Will::Forget, _) => "Takes the card away. No parts are lost.".into(),
            (Will::Fit, Some(build)) => match game.build_order(build) {
                Err(reason) => reason,
                Ok(plan) if plan.order.is_empty() && game.set_up_as(build) => "Already fitted.".into(),
                Ok(plan) if plan.order.is_empty() => format!("Chompy {}   Ride {}", socket_name(build.socket), ride_name(build.ride)),
                Ok(plan) => {
                    let order = plan.order;
                    view.highlight(&mut sheet, |slot| order.iter().any(|(s, i)| *s == slot && i.is_some()), AMBER);
                    let n = order.len() + usize::from(build.socket != game.rover.socket);
                    let plural = if n == 1 { "" } else { "s" };
                    if self.roadside {
                        let aboard = order.iter().filter_map(|&(_, i)| i).filter(|&i| game.on_rover(i)).count();
                        format!("Change {n} mount{plural}    Off rack {aboard}    Back on rack {}", plan.rack.len())
                    } else {
                        format!("Change {n} mount{plural} using parts on hand. Store any extras.")
                    }
                }
            },
            _ => "Save the current rover here. Chompy keeps his hat.".into(),
        };
        write(&mut sheet, &help, 12, 233, PAPER);
        let info = if !self.message.is_empty() {
            &self.message
        } else if self.roadside {
            "Fitted parts and rack only. Save your setup for the way back."
        } else if sel.will == Will::Save {
            "Return to any workshop with the parts to fit this build."
        } else if sel.will == Will::Forget {
            ""
        } else {
            "Pack spares here. Stop on the road for saved builds."
        };
        write(&mut sheet, info, 12, 250, AMBER);
        let mut actions = vec![(steps(play), "move"), (keyed(play, &[Act::Fit]), "select")];
        if !self.roadside && sel.will == Will::Fit { actions.push((keyed(play, &[Act::Pack]), "pack")); }
        actions.extend([(leaving(play), "back"), turning(play)]);
        foot(&mut sheet, &actions);
        sheet
    }
}

#[test]
fn the_longest_names_stop_short_of_the_little_rover() {
    for name in ["Rocket plane", "Flip machine", "Grasshopper", "Firecracker", "Paddle boat", "Wind-up toy", "Long hauler", "Bog hauler"] {
        assert!(width(name) <= 65, "{name} is {} across", width(name));
    }
}
