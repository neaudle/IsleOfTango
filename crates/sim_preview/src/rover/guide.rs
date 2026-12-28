//! While driving the road is left clear: a bearing and a distance at the top
//! edge, a line only when something can be done here, and the pad marked on
//! final approach. M brings up the errand, who it is for and the board.
use super::*;
use crate::theme;
use egui::{Align2, FontId, Stroke, pos2, vec2};

impl Rover {
    fn instruction(&self, feed: &Feed, distance: f32, angle: f32, forecast: Option<&braking::Runout>) -> String {
        let f = &feed.view;
        let stop = f.salt_stops[self.stop];
        let dropped = self.spill.is_some();
        let plating = !dropped && self.plating(feed);
        if let Some(text) = self.gear_instruction(feed) {
            return text;
        }
        if let Some(text) = self.lead_instruction(feed) {
            return text;
        }
        if let Some(text) = self.mend_instruction(feed) {
            return text;
        }
        if let Some(text) = self.knock_instruction(feed) {
            return text;
        }
        if let Some(text) = self.mire_instruction(feed) {
            return text;
        }
        if let Some(text) = self.shove_instruction() {
            return text;
        }
        if let Some(text) = self.air_instruction(feed) {
            return text;
        }
        if let Some((text, _)) = self.hand.note && self.hand.idle() && !self.assisting() {
            return text.into();
        }
        if let Some(text) = self.find_instruction(feed, forecast) {
            return text;
        }
        if let Some(text) = self.hand_instruction(feed) {
            return text;
        }
        if let Some(text) = self.stray_instruction(feed) {
            return text;
        }
        if let Some(text) = self.pile_instruction(feed) {
            return text;
        }
        if self.hand.fall.is_some() {
            return if f.rover_meal.is_some() { "Plate loose!" } else { "Watch where the bag lands" }.into();
        }
        if plating {
            if self.lift.is_some() {
                return if f.rover_meal.is_some() { "Offering the plate…" } else { "Lifting the plate…" }.into();
            }
            if !self.plate_ready(feed) {
                return "Pot empty · pick another job".into();
            }
            if distance <= REACH && self.velocity().length() < 0.5 {
                return if f.rover_meal.is_some() {
                    "E offer the plate   ·   or hold it out to them"
                } else {
                    "E lift plate   ·   or grip it with the claw"
                }
                .into();
            }
        } else if let Some(lift) = &self.lift {
            return match (dropped, lift.unload) {
                (true, _) => "Recovering bag…",
                (_, true) => "Unloading salt…",
                _ => "Loading salt…",
            }
            .into();
        } else if !self.can_transfer(stop, f.rover_loaded) {
            return if f.rover_loaded {
                "Shelf full · pick another shop on the board"
            } else {
                "Depot empty · waiting for salt"
            }
            .into();
        }
        let speed = self.velocity().length();
        if distance <= REACH {
            return if speed >= 0.5 {
                "Hold Space to stop"
            } else if dropped {
                if stop.space && self.pos.distance(dock(feed, stop.station)) < 5. {
                    "E recover bag   ·   or nudge it onto the pad"
                } else {
                    "E recover bag   ·   or grip it with the claw"
                }
            } else if f.rover_loaded {
                "E unload salt   ·   or set it down with the claw"
            } else {
                "E load salt   ·   or grip it with the claw"
            }
            .into();
        }
        if let Some(says) = self.range_says(feed) {
            return says;
        }
        if self.slipping {
            return "Wheels slipping · reverse, or shut the claw on the ground ahead and hold F".into();
        }
        if self.blocked {
            return "Blocked · reverse or turn".into();
        }
        let run = forecast.map_or_else(
            || speed * speed / (2. * self.grip.acceleration.max(2.)),
            |stop| stop.metres,
        );
        if self.speed > 0.
            && angle.abs() < 30.
            && distance < REACH + speed * 0.4 + run
        {
            return "Slow down · Space to brake".into();
        }
        String::new()
    }

    pub(super) fn guide(
        &self,
        ctx: &egui::Context,
        feed: &Feed,
        project: impl Fn(Vec3) -> Option<egui::Pos2>,
    ) {
        let owed = self.mend_title(feed).filter(|_| self.spill.is_none());
        let rescue = self.rescue(feed);
        let pad = rescue.map_or_else(|| owed.as_ref().map_or(self.target(feed), |(_, at)| *at), |(_, at)| at);
        let delta = pad - self.pos;
        let distance = delta.length();
        let local = Quat::from_rotation_y(-self.yaw) * delta;
        let angle = local.x.atan2(-local.z).to_degrees();
        let stop = feed.view.salt_stops[self.stop];
        let shop = &feed.data.rooms[stop.station].name;
        let title = if let Some((bot, _)) = rescue {
            format!("Detour to {}", bot.name)
        } else if let Some((title, _)) = owed {
            title
        } else if self.spill.is_some() {
            "Dropped bag".to_string()
        } else if let Some(title) = self.find_title(feed) {
            title
        } else if let Some(title) = self.plate_title(feed) {
            title
        } else if feed.view.rover_loaded && self.pile_aboard(feed) > 1 {
            format!("Deliver {} bags of salt to {shop}", self.pile_aboard(feed))
        } else if feed.view.rover_loaded {
            format!("Deliver salt to {shop}")
        } else {
            format!("Ferry depot · Salt for {shop}")
        };
        let area = ctx.available_rect().shrink(10.);
        if area.width() < 80. || area.height() < 90. {
            return;
        }
        let p = ctx
            .layer_painter(egui::LayerId::background())
            .with_clip_rect(area);
        let look = self.overview;
        let text = p.layout(
            if look { format!("{title}   {distance:.0} m") } else { format!("{distance:.0} m") },
            FontId::proportional(if look { 16. } else { 14. }),
            theme::BRIGHT,
            area.width() - 64.,
        );
        // Who it is for and what it means to them, when asked.
        let why = if !look {
            None
        } else if let Some((bot, _)) = rescue {
            crate::town_bots::cargo(feed, bot)
        } else {
            self.why(feed)
        }.map(|why| {
            p.layout(why, FontId::proportional(14.5), theme::FADED, (area.width() - 28.).min(620.))
        });
        let why_size = why.as_ref().map_or(egui::Vec2::ZERO, |w| w.size() + vec2(0., 5.));
        let forecast = if look { None } else { self.runout(feed) };
        let alert = forecast.as_ref().and_then(braking::Runout::alert);
        let ink = forecast.as_ref().filter(|_| alert.is_some()).map_or(theme::LAMP, braking::Runout::ink);
        let instruction = alert.unwrap_or_else(|| match rescue {
            Some(_) if distance > 12. => String::new(),
            Some(_) => "Line up with the marks · push steadily".into(),
            None => self.instruction(feed, distance, angle, forecast.as_ref()),
        });
        let action = (!instruction.is_empty()).then(|| p.layout(
            instruction,
            FontId::proportional(21.),
            ink,
            area.width() - 28.,
        ));
        let action_size = action.as_ref().map_or(egui::Vec2::ZERO, |a| a.size());
        let size = vec2(
            (text.size().x + 36.).max(action_size.x).max(why_size.x) + 28.,
            text.size().y + action_size.y + why_size.y + 17.,
        );
        let card = Align2::CENTER_TOP.anchor_size(area.center_top(), size);
        p.rect_filled(card, 10., theme::NIGHT.gamma_multiply(if look || action.is_some() { 1. } else { 0.6 }));
        let line = |width, y| pos2(card.center().x - width / 2., card.top() + y);
        let below = 10. + text.size().y + action_size.y;
        if let Some(action) = action {
            p.galley(line(action_size.x, 7. + text.size().y), action, theme::LAMP);
        }
        if let Some(why) = why {
            p.galley(line(why.size().x, below), why, theme::FADED);
        }
        // An arrow beside the distance: which way the stop lies from the nose.
        let heading = line(text.size().x + 30., 6.);
        let hub = heading + vec2(10., text.size().y / 2.);
        let turn = angle.to_radians();
        let along = vec2(turn.sin(), -turn.cos());
        let across = vec2(along.y, -along.x);
        let ink = if distance <= REACH { theme::GLASS } else { theme::LAMP };
        if distance <= REACH {
            p.circle_filled(hub, 5., ink);
        } else {
            p.add(egui::Shape::convex_polygon(
                vec![hub + along * 9., hub - along * 6. + across * 6.5, hub - along * 2.5, hub - along * 6. - across * 6.5],
                ink,
                Stroke::NONE,
            ));
        }
        p.galley(heading + vec2(30., 0.), text, theme::BRIGHT);

        let mut free = area;
        free.min.y = card.bottom() + 8.;
        // The board is looked up, not left standing over the road.
        if look || self.gear.shop {
            self.board(ctx, feed, pos2(area.right() - 278., area.top()), area.height());
        }
        if distance > 12. || rescue.is_some() {
            return;
        }
        let Some(tip) = project(pad + Vec3::Y * 0.52) else {
            return;
        };
        if !free.shrink(16.).contains(tip) {
            return;
        }
        let dir = vec2(0., 1.);
        let base = tip - dir * 23.;
        let wing = vec2(dir.y, -dir.x) * 13.;
        p.add(egui::Shape::convex_polygon(
            vec![tip, base + wing, base - wing],
            theme::LAMP,
            Stroke::new(2_f32, theme::NIGHT),
        ));
        p.circle(base, 13., theme::NIGHT, Stroke::new(2_f32, theme::LAMP));
        p.circle_filled(
            base,
            6.,
            if distance <= REACH {
                theme::GLASS
            } else {
                theme::LAMP
            },
        );
    }
}

#[cfg(test)]
pub(super) fn check_hud(r: &Rover, feed: &Feed, expected: &str) {
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1024., 640.));
    for projected in [Some(screen.center()), None] {
        // The board is an egui area: it sizes itself on one pass and is
        // drawn on the next.
        let run = || ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..default()
            },
            |ctx| {
                hud(ctx, feed, r, |_| projected);
            },
        );
        run();
        let output = run();
        assert!(
            output.shapes.iter().any(|s| match &s.shape {
                egui::Shape::Text(t) =>
                    t.galley.text().contains(expected)
                        && screen.contains_rect(t.visual_bounding_rect()),
                _ => false,
            }),
            "missing {expected} in {}",
            plate::shown(r, feed)
        );
        let has_pin = output.shapes.iter().any(|s| match &s.shape {
            egui::Shape::Circle(c) => c.radius == 6.,
            _ => false,
        });
        assert_eq!(
            has_pin,
            projected.is_some() && r.pos.distance(r.target(feed)) <= 12. && !r.overview
        );
        // The board and the errand's name are there when asked for and
        // gone when not.
        let has = |needle: &str| output.shapes.iter().any(|s| matches!(&s.shape,
            egui::Shape::Text(t) if t.galley.text().contains(needle)));
        assert_eq!(has("Who needs something"), r.overview && !r.gear.shop);
        assert!(!has("All stops") && !has("Follow the arrow"));
    }
}
