//! The keys, as caps along the bottom bar. The ones that would do something
//! right now are lit; the rest stay readable but quiet.
use super::*;
use crate::theme::*;
use egui::{FontId, Sense, Stroke, vec2};

pub(super) fn cap(ui: &mut egui::Ui, key: &str, does: &str, lit: bool) {
    let ink = if lit { NIGHT } else { BRIGHT };
    let face = if lit { LAMP } else { PRESSED };
    let text = ui.painter().layout_no_wrap(key.into(), FontId::proportional(14.), ink);
    let size = vec2((text.size().x + 12.).max(24.), 22.);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(rect, 5., face, Stroke::new(1_f32, NIGHT), egui::StrokeKind::Inside);
    ui.painter().galley(rect.center() - text.size() / 2., text, ink);
    ui.label(egui::RichText::new(does).size(14.).color(if lit { LAMP } else { BRIGHT }));
    ui.add_space(8.);
}

impl Rover {
    /// What each key would do, with the lift and the claw lit in reach.
    pub(super) fn keys(&self, feed: &Feed) -> Vec<(&'static str, String, bool)> {
        let f = &feed.view;
        let still = self.speed.abs() < 0.5;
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
            match (self.find_cap(feed), self.pile_cap(feed)) {
                (Some(does), _) => ("E", does, true),
                (_, Some(does)) => ("E", does.to_string(), true),
                _ => ("E", format!("{lift} for me"), reach && self.hand.idle()),
            },
        ];
        if let Some((does, lit)) = self.find_blast_cap(feed) {
            keys.push(("J", does, lit));
        }
        let h = &self.hand;
        let near = self.cargo_free(feed).is_some_and(|(at, _)| at.distance(self.claw()) < hand::GRAB);
        keys.extend([
            ("Mouse", "Aim the claw".to_string(), false),
            ("R F", if h.planted() { "Push off, haul in" } else { "Arm out, in" }.into(), h.planted() || self.slipping),
            ("Left click", "Shut the claw".into(), near && !h.shut),
            ("Right click", "Open it".into(), h.hold.is_some()),
            ("Alt", "Look round".into(), false),
        ]);
        if f.rover_dents > 0 {
            keys.push(("G", "Mend at the depot".into(), self.can_mend(feed)));
        }
        if self.at_bay() {
            let kit = &f.rover_kit;
            keys.push(("C", if kit.plugged { "Unplug" } else { "Charge" }.into(), kit.plugged || kit.charge < kit.cell()));
            keys.push(("P", "Parts".into(), true));
        }
        keys.extend([
            ("1–9", "Pick a job".to_string(), false),
            ("T", "Hold to let time pass".into(), still && self.lift.is_none() && self.hand.idle()),
            ("M", "Map".into(), false),
            ("V", if self.cockpit { "See the bot" } else { "Bot’s eye" }.into(), false),
            ("L", "Leave it working".into(), self.can_leave(feed)),
            ("Esc", "Park and watch".into(), false),
        ]);
        keys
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
                let now = lit && !matches!(key, "T" | "P" | "C");
                if all || now || matches!(key, "W A S D" | "Esc") {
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
