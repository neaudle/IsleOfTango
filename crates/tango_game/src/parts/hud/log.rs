// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The logbook.

use super::*;

pub(super) fn log_panel(ctx: &egui::Context, play: &Play) {
    egui::Area::new(egui::Id::new("log")).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        sheet().show(ui, |ui| {
            ui.set_width(620.0);
            ui.label(RichText::new("Logbook").font(FontId::proportional(26.0)).color(INK));
            ui.label(
                RichText::new(format!("{:.1} km on the clock", play.game.rover.odometer / 1000.0))
                    .font(FontId::proportional(13.0))
                    .color(INK.gamma_multiply(0.7)),
            );
            ui.add_space(10.0);
            let pack = play.game.item_of(ItemKind::Battery);
            let status = if play.game.jetty_powered() {
                "The Saltgrass Jetty charger has its battery. Park there to top up."
            } else if pack.is_some_and(|i| play.game.aboard(i)) {
                "The jetty's battery is aboard. Its cradle is beside the yellow post at the end of Saltgrass Jetty."
            } else {
                "The charger at Saltgrass Jetty is dead: its battery is lying loose somewhere. It was last seen in the depot yard."
            };
            ui.label(RichText::new(status).color(INK));
            ui.add_space(8.0);
            // The depot's list: who is waiting on what, and what came of it.
            let stamp = |t: f64| {
                let minute = (t.rem_euclid(86_400.0) / 60.0) as u32;
                format!("Day {}, {:02}:{:02}", (t / 86_400.0) as u32, minute / 60, minute % 60)
            };
            // Nearest the depot first, as the yard would pile them: the list
            // must read the same whatever order the island counts them in.
            let mut known: Vec<_> = play.game.errands.iter().filter(|e| e.known).collect();
            let out = |e: &tango_core::people::Errand| Vec2::new(e.bench.x, e.bench.z).distance(tango_core::island::START);
            known.sort_by(|a, b| out(a).total_cmp(&out(b)));
            for e in known {
                let p = &play.game.people[e.who];
                let mut what = e.what.trim_start_matches("an ").trim_start_matches("a ").to_string();
                what[..1].make_ascii_uppercase();
                let head = match (e.find, e.stage) {
                    // Whose it is stays a question until they take it.
                    (true, Stage::Done) => format!("{what}, home with {}", p.name),
                    (true, _) => format!("{what}, found at {}", e.place),
                    (false, Stage::Waiting) => format!("Parcel for {}, {}", p.name, e.place),
                    (false, _) => format!("{}, {}", p.name, e.place),
                };
                ui.label(RichText::new(head).font(FontId::proportional(17.0)).color(INK).strong());
                let when = match (e.stage, e.delivered, e.finished) {
                    (Stage::Done, _, Some(t)) if e.find => format!("Brought home {}", stamp(t)),
                    (Stage::Done, _, Some(t)) => format!("Finished {}", stamp(t)),
                    (Stage::Working, Some(t), _) => format!("Delivered {}", stamp(t)),
                    _ if e.find => match e.told {
                        // Somebody pointed: which way, as near as the chart can say.
                        Some((who, at)) => {
                            let places = &play.game.world.places;
                            let near = places.iter().min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at)));
                            format!("Whose is it? {} pointed towards {}.", play.game.people[who].name, near.map_or("the village", |p| p.name))
                        }
                        None => "Whose is it? Somebody may know: show it to them with the \"?\" on the screen (E).".to_string(),
                    },
                    _ => format!("Contents: {}", e.what),
                };
                ui.label(RichText::new(when).font(FontId::proportional(12.0)).color(INK.gamma_multiply(0.65)));
                ui.label(RichText::new(e.notes[e.stage as usize]).font(FontId::proportional(15.0)).color(INK));
                ui.add_space(8.0);
            }
            // Walls gone through, and what became of them.
            for hole in play.game.holes.iter().rev().take(4) {
                let what = tango_core::walls::name(&play.game, hole.ob);
                let mut what = what.trim_start_matches("the ").to_string();
                what[..1].make_ascii_uppercase();
                let (head, when) = match hole.fix {
                    tango_core::walls::Fix::Mended { t } => (format!("{what}, boarded over"), format!("Mended {}", stamp(t))),
                    _ => (format!("{what}, a hole in the boards"), format!("Since {}", stamp(hole.t))),
                };
                ui.label(RichText::new(head).font(FontId::proportional(17.0)).color(INK).strong());
                ui.label(RichText::new(when).font(FontId::proportional(12.0)).color(INK.gamma_multiply(0.65)));
                let mut lines = Vec::new();
                if hole.open() {
                    tango_core::walls::keeper_lines(&play.game, hole, &mut lines);
                } else {
                    let by = hole.keeper.map_or("Somebody", |k| play.game.people[k].name);
                    lines.push(if hole.brought { format!("You brought the boards and {by} nailed them up.") } else { format!("{by} fetched the boards and nailed them up.") });
                }
                ui.label(RichText::new(lines.join(" ")).font(FontId::proportional(15.0)).color(INK));
                ui.add_space(8.0);
            }
            if let Some(bot) = play.game.bot.as_ref().filter(|b| b.met) {
                use tango_core::bot::Leg;
                ui.label(RichText::new(format!("{}, on the depot round", tango_core::bot::NAME)).font(FontId::proportional(17.0)).color(INK).strong());
                let now = match bot.leg {
                    _ if bot.rover.flooded => "It is in the water somewhere, waiting to be fetched.",
                    _ if bot.rover.tipped() => "It is lying on its side, waiting for somebody to set it up.",
                    Leg::Depot => "In its bay in the depot yard.",
                    Leg::Up => "On its way up the Saddle Road.",
                    Leg::Mast => "Stopped at the relay on Windy Saddle.",
                    Leg::Down => "On its way home down the Saddle Road.",
                };
                ui.label(RichText::new(now).font(FontId::proportional(12.0)).color(INK.gamma_multiply(0.65)));
                ui.label(
                    RichText::new("It keeps a round of its own. Every day after noon Maro sets Renn's dinner on its rack and it takes the tin up to the relay by road, then brings yesterday's empty home. A tin under a red cloth has dinner in it.")
                        .font(FontId::proportional(15.0))
                        .color(INK),
                );
                ui.add_space(8.0);
            }
            if let Some(flock) = play.game.flock.as_ref().filter(|f| f.met) {
                ui.label(RichText::new("Sorrel's flock, at Ramsfold").font(FontId::proportional(17.0)).color(INK).strong());
                let (count, penned, astray) = (flock.sheep.len(), flock.penned(), flock.astray());
                let now = match (penned, astray) {
                    (p, 0) if p == count => "All in the pen.".to_string(),
                    (0, 0) => "Out on the walk behind the pen.".to_string(),
                    (_, 0) => "On their way between the pen and the walk.".to_string(),
                    (_, 1) => "One of them is off on her own somewhere.".to_string(),
                    (_, n) => format!("{n} of them are off on their own somewhere."),
                };
                ui.label(RichText::new(now).font(FontId::proportional(12.0)).color(INK.gamma_multiply(0.65)));
                let mut note = "Eight ewes and two lambs, each with a smudge of Sorrel's red on the rump. She takes them up to the walk in the morning and fetches them down before dark. They keep clear of anything on wheels that is moving, and stay close to each other when they are worried.".to_string();
                if flock.followed {
                    note.push_str(" The dark one with the bell is not worried by wheels at all: go slowly and she comes along behind. She takes herself home at dusk.");
                }
                ui.label(RichText::new(note).font(FontId::proportional(15.0)).color(INK));
                ui.add_space(8.0);
            }
            let met: Vec<String> = play.game.people.iter().filter(|p| p.met).map(|p| format!("{}, who {}", p.name, p.role)).collect();
            if !met.is_empty() {
                ui.label(RichText::new(format!("Met so far: {}.", met.join("; "))).font(FontId::proportional(14.0)).color(INK.gamma_multiply(0.8)));
                ui.add_space(8.0);
            }
            let mut entries: Vec<(f64, usize)> = play.game.found.iter().enumerate().filter_map(|(i, t)| t.map(|t| (t, i))).collect();
            entries.sort_by(|a, b| b.0.total_cmp(&a.0));
            if entries.is_empty() {
                ui.label(RichText::new("Nothing written yet. Go and look.").font(FontId::proportional(16.0)).color(INK));
            }
            for (t, i) in entries {
                let place = &play.game.world.places[i];
                let minute = ((t.rem_euclid(86_400.0)) / 60.0) as u32;
                ui.label(RichText::new(place.name).font(FontId::proportional(19.0)).color(INK).strong());
                ui.label(
                    RichText::new(format!("Day {}, {:02}:{:02}", (t / 86_400.0) as u32, minute / 60, minute % 60))
                        .font(FontId::proportional(12.0))
                        .color(INK.gamma_multiply(0.65)),
                );
                ui.label(RichText::new(place.note).font(FontId::proportional(15.0)).color(INK));
                ui.add_space(12.0);
            }
        });
    });
}

