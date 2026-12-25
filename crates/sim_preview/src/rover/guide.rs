//! Keep the next action steady while the pin follows the actual loading pad.
use super::*;
use crate::theme;
use egui::{Align2, FontId, Stroke, pos2, vec2};

impl Rover {
    fn instruction(&self, feed: &Feed, distance: f32, angle: f32) -> String {
        let f = &feed.view;
        let stop = f.salt_stops[self.stop];
        let dropped = self.spill.is_some();
        if let Some(lift) = &self.lift {
            return match (dropped, lift.unload) {
                (true, _) => "Recovering bag…",
                (_, true) => "Unloading salt…",
                _ => "Loading salt…",
            }.into();
        }
        if !self.can_transfer(stop, f.rover_loaded) {
            return if f.rover_loaded {
                "Shelf full · Tab to change destination"
            } else {
                "Depot empty · waiting for salt"
            }.into();
        }
        let speed = self.speed.abs();
        if distance <= REACH {
            return if speed >= 0.5 {
                "Hold Space to stop"
            } else if dropped {
                "E recover bag   ·   R use claw"
            } else if f.rover_loaded {
                "E unload salt   ·   R use claw"
            } else {
                "E load salt   ·   R use claw"
            }.into();
        }
        if self.slipping {
            return "Wheels slipping · reverse or F to pull".into();
        }
        if self.blocked {
            return "Blocked · reverse or turn".into();
        }
        // Allow a little reaction time before braking at 20 m/s².
        if self.speed > 0. && angle.abs() < 30. && distance < REACH + speed * 0.25 + speed * speed / 40. {
            return "Slow down · Space to brake".into();
        }
        if angle.abs() <= 6. {
            "W drive toward the pin".into()
        } else {
            format!("{} {:.0}°", if angle < 0. { "A turn left" } else { "D turn right" }, angle.abs())
        }
    }

    pub(super) fn guide(&self, ctx: &egui::Context, feed: &Feed, project: impl Fn(Vec3) -> Option<egui::Pos2>) {
        let pad = self.target(feed);
        let delta = pad - self.pos;
        let distance = delta.length();
        let local = Quat::from_rotation_y(-self.yaw) * delta;
        let angle = local.x.atan2(-local.z).to_degrees();
        let stop = feed.view.salt_stops[self.stop];
        let shop = &feed.data.rooms[stop.station].name;
        let title = if self.spill.is_some() {
            "Dropped bag".to_string()
        } else if feed.view.rover_loaded {
            format!("Deliver salt to {shop}")
        } else {
            format!("Ferry depot · Salt for {shop}")
        };
        let area = ctx.available_rect().shrink(10.);
        if area.width() < 80. || area.height() < 90. { return; }
        let p = ctx.layer_painter(egui::LayerId::background()).with_clip_rect(area);
        let text = p.layout(format!("{title}   {distance:.1} m"), FontId::proportional(16.), theme::BRIGHT, area.width() - 28.);
        let action = p.layout(self.instruction(feed, distance, angle), FontId::proportional(21.), theme::LAMP, area.width() - 28.);
        let size = vec2(text.size().x.max(action.size().x)+28., text.size().y+action.size().y+17.);
        let card = Align2::CENTER_TOP.anchor_size(area.center_top(), size);
        p.rect_filled(card, 10., theme::NIGHT);
        let line = |width, y| pos2(card.center().x-width/2., card.top()+y);
        p.galley(line(action.size().x, 7.+text.size().y), action, theme::LAMP);
        p.galley(line(text.size().x, 6.), text, theme::BRIGHT);

        let bounds = area.shrink(16.);
        let point = project(pad + Vec3::Y * 0.52);
        let (tip, dir) = if let Some(at) = point.filter(|at| bounds.contains(*at)) {
            (at, vec2(0., 1.))
        } else if angle.abs() < 30. {
            (bounds.center_bottom(), vec2(0., 1.))
        } else if angle < 0. {
            (bounds.left_center(), vec2(-1., 0.))
        } else {
            (bounds.right_center(), vec2(1., 0.))
        };
        let base = tip - dir * 23.;
        let wing = vec2(dir.y, -dir.x) * 13.;
        p.add(egui::Shape::convex_polygon(vec![tip, base + wing, base - wing], theme::LAMP, Stroke::new(2_f32, theme::NIGHT)));
        p.circle(base, 13., theme::NIGHT, Stroke::new(2_f32, theme::LAMP));
        p.circle_filled(base, 6., if distance <= REACH { theme::GLASS } else { theme::LAMP });
    }
}

#[cfg(test)]
pub(super) fn check_hud(r: &Rover, feed: &Feed, expected: &str) {
    let ctx = egui::Context::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1024., 640.));
    for projected in [Some(screen.center()), None] {
        let output = ctx.run(egui::RawInput { screen_rect: Some(screen), ..default() }, |ctx| {
            hud(ctx, feed, r, |_| projected);
        });
        assert!(output.shapes.iter().any(|s| match &s.shape {
            egui::Shape::Text(t) => t.galley.text().contains(expected)
                && screen.contains_rect(t.visual_bounding_rect()),
            _ => false,
        }), "missing {expected}");
        assert!(output.shapes.iter().any(|s| match &s.shape {
            egui::Shape::Circle(c) if c.radius == 6. => {
                if let Some(at) = projected {
                    c.center == at - vec2(0., 23.)
                } else {
                    screen.contains(c.center)
                }
            }
            _ => false,
        }));
    }
}
