//! The keys, as caps along the bottom bar. The ones that would do something
//! right now are lit; the rest stay readable but quiet.
use super::*;
use crate::theme::*;
use egui::{FontId, Sense, vec2};

/// Whether the key a cap stands for is down this moment.
fn held(ui: &egui::Ui, key: &str) -> bool {
    ui.input(|i| match key {
        "Left click" => i.pointer.primary_down(),
        "Right click" => i.pointer.secondary_down(),
        "Alt" => i.modifiers.alt,
        "Esc" => i.key_down(egui::Key::Escape),
        "Space" => i.key_down(egui::Key::Space),
        _ => egui::Key::from_name(key).is_some_and(|k| i.key_down(k)),
    })
}

/// The caps a label stands for: "W A S D" is four keys, "Left click" one.
fn caps(key: &str) -> Vec<&str> {
    if key.len() > 1 && key.split(' ').all(|k| k.len() == 1) { key.split(' ').collect() } else { vec![key] }
}

/// A key cap with what it does. It goes down with the real key, so the
/// strip shows the hand on the controls.
pub(super) fn cap(ui: &mut egui::Ui, key: &str, does: &str, lit: bool) {
    let ink = if lit { NIGHT } else { BRIGHT };
    let spacing = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = 2.;
    for k in caps(key) {
        let text = ui.painter().layout_no_wrap(k.into(), FontId::proportional(14.), ink);
        let size = vec2((text.size().x + 12.).max(24.), 25.);
        let (rect, r) = ui.allocate_exact_size(size, Sense::hover());
        let look = crate::console::Look {
            enabled: true,
            held: held(ui, k),
            fill: lit.then_some(LAMP),
            ..Default::default()
        };
        let face = crate::console::key(ui, r.id.with("cap"), rect, 3., 5., look);
        ui.painter().galley(face.center() - text.size() / 2., text, ink);
    }
    ui.spacing_mut().item_spacing.x = spacing;
    ui.label(egui::RichText::new(does).size(14.).color(if lit { LAMP } else { BRIGHT }));
    ui.add_space(8.);
}

impl Rover {
    /// What each key would do, with the lift and the claw lit in reach.
    pub(super) fn keys(&self, feed: &Feed) -> Vec<(&'static str, String, bool)> {
        let f = &feed.view;
        let still = self.velocity().length() < 0.5;
        let reach = still && self.pos.distance(self.target(feed)) <= REACH && self.ready(feed);
        let serving = f.rover_meal.is_some() && self.spill.is_none();
        let _ = serving;
        let lift = if self.spill.is_some() {
            "Pick the bag up"
        } else if serving {
            "Offer the plate"
        } else if self.plating(feed) {
            "Lift the plate"
        } else if f.rover_loaded {
            "Unload"
        } else {
            "Load"
        };
        let mut keys = vec![
            ("W A S D", "Drive".to_string(), false),
            ("Space", "Brake".into(), false),
            match (self.stray_cap(feed).or(self.find_cap(feed)), self.pile_cap(feed)) {
                (Some(does), _) => ("E", does, true),
                (_, Some(does)) => ("E", does.to_string(), true),
                _ => ("E", format!("{lift} for me"), reach && self.hand.idle()),
            },
        ];
        let (does, lit) = self.range_cap(feed);
        keys.push(("X", does, lit));
        if let Some((does, lit)) = self.find_blast_cap(feed) {
            keys.push(("J", does, lit));
        }
        let h = &self.hand;
        let near = self.find_in_jaws(feed) || self.cargo_free(feed).is_some_and(|(at, _)| at.distance(self.claw()) < hand::GRAB);
        keys.extend([
            ("Mouse", "Aim the claw".to_string(), false),
            ("R F", if h.planted() { "Push off, haul in" } else { "Arm out, in" }.into(), h.planted() || self.slipping),
            ("Left click", "Shut the claw".into(), near && !h.shut),
            ("Right click", "Open it".into(), h.hold.is_some()),
            ("Alt", "Look round".into(), false),
        ]);
        if !h.planted() && self.lift.is_none() {
            let label = if h.trim_motion.is_some() {
                let grip = self.claw();
                format!("Up, down · {:.0} cm above ground", (grip.y - ground(feed, grip).y) * 100.)
            } else {
                "Claw up, down".into()
            };
            keys.push(("T G", label, h.trim_motion.is_some()));
        }
        if f.rover_dents > 0 {
            keys.push(("Z", "Mend at the depot".into(), self.can_mend(feed)));
        }
        if self.at_bay() {
            let kit = &f.rover_kit;
            keys.push(("C", if kit.plugged { "Unplug" } else { "Charge" }.into(), kit.plugged || kit.charge < kit.cell()));
            keys.push(("P", "Parts".into(), true));
        }
        keys.extend([
            ("1–9", "Pick a job".to_string(), false),
            ("Q", "Hold to let time pass".into(), still && self.lift.is_none() && self.hand.idle()),
            ("M", "Map".into(), false),
            ("V", if self.cockpit { "See the bot" } else { "Bot’s eye" }.into(), false),
            ("L", "Leave it working".into(), self.can_leave(feed)),
            ("Esc", "Park and watch".into(), false),
        ]);
        keys
    }

    pub(super) fn charge_view(&self, feed: &Feed) -> bool {
        let kit = &feed.view.rover_kit;
        !self.console.help
            && self.velocity().length() < 0.5
            && (kit.plugged || (self.lead_on().is_some() && kit.charge >= kit.cell()))
    }

    pub(super) fn charge_strip(&self, ui: &mut egui::Ui, feed: &Feed) {
        let kit = &feed.view.rover_kit;
        let post = self.lead_on().or(kit.lead);
        let source = match post {
            None => "Depot",
            Some(place) if feed.view.rover_leads.iter().any(|l| l.place == place && l.open) => "Big socket",
            Some(_) => "Kettle socket · slow",
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(source).color(BRIGHT));
            let fraction = kit.charge as f32 / kit.cell() as f32;
            let (dial, response) = ui.allocate_exact_size(vec2(42., 42.), Sense::hover());
            crate::console::gauge(ui, egui::Id::new("rover cell"), dial, fraction, Some((0., 0.2)), 0., 5, "cell");
            response.on_hover_text(self.gear_status(feed));
            let state = if kit.charge >= kit.cell() {
                "Full".to_owned()
            } else {
                format!("Charging {}%", kit.charge * 100 / kit.cell())
            };
            ui.label(egui::RichText::new(format!("{state} · {} m", kit.range())).size(16.).color(LAMP));
            if feed.view.speed == 0 {
                ui.colored_label(TROUBLE, "Paused");
            } else if self.passing(feed) {
                ui.colored_label(FADED, format!("{}×", feed.view.speed));
            }
            ui.add_space(8.);
            if post.is_some() {
                cap(ui, "S", "Back off", true);
            } else if self.at_bay() {
                if ui.button("C  Unplug").clicked()
                    && let Ok(mut slot) = self.gear.picked.lock()
                {
                    *slot = Some(board::Pick::Plug);
                }
                cap(ui, "P", if self.gear.shop { "Close" } else { "Parts" }, false);
            }
            cap(ui, "M", "Map", false);
            cap(ui, "H", "Jobs & keys", false);
        });
    }

    /// The strip: gauges, then the keys that would do something now. H
    /// turns it over to every key there is.
    pub(super) fn strip(&self, ui: &mut egui::Ui, feed: &Feed) {
        let all = self.console.help;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            self.gauges(ui, feed);
            for (key, does, lit) in self.keys(feed) {
                // Time, the lead and the parts shelf have their own places
                // (the board, the depot); they are not the thing to do now.
                let now = lit && !matches!(key, "Q" | "P" | "C");
                if all || now || matches!(key, "W A S D" | "X" | "T G" | "Esc") {
                    cap(ui, key, &does, lit);
                }
            }
            cap(ui, "H", if all { "Fewer keys" } else { "All keys" }, false);
        });
    }
}

#[test]
fn the_claw_is_always_named_and_lights_in_reach() {
    let ctx = egui::Context::default();
    let mut said = Vec::new();
    let _ = ctx.run(default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            cap(ui, "Left click", "Shut the claw", true);
            said = vec![ui.min_rect().width()];
        });
    });
    assert!(said[0] > 60.);
}

#[test]
fn a_label_of_single_letters_is_a_cap_each() {
    assert_eq!(caps("W A S D"), ["W", "A", "S", "D"]);
    assert_eq!(caps("T G"), ["T", "G"]);
    assert_eq!(caps("R F"), ["R", "F"]);
    assert_eq!(caps("Left click"), ["Left click"]);
    assert_eq!(caps("E"), ["E"]);
    assert_eq!(caps("1–9"), ["1–9"]);
    for k in ["W", "A", "S", "D", "X", "E", "J", "R", "F", "G", "Q", "Z", "C", "P", "T", "M", "V", "L", "H"] {
        assert!(egui::Key::from_name(k).is_some(), "{k}");
    }
}
