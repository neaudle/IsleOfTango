//! Estimate a straight stop with the driver's current load. The marks
//! follow the skid, even when the nose points somewhere else.
use super::*;
use crate::theme;

pub(super) struct Runout {
    pub metres: f32,
    pub(super) end: Vec3,
    direction: Vec3,
    hazard: Option<(&'static str, f32, Vec3)>,
    impact: bool,
}

impl Rover {
    pub(super) fn runout(&self, feed: &Feed) -> Option<Runout> {
        if self.velocity().length_squared() < 1.5 * 1.5 || self.flying() {
            return None;
        }
        let mut stop = self.brake_path(feed, 0)?;
        // A second path answers "what if I keep driving for another
        // 0.65 s?" Accelerating into a short yard matters most here.
        if !stop.impact && !self.stopping && self.motor_target != 0.
            && let Some(late) = self.brake_path(feed, 39)
        {
            stop.hazard = late.hazard.or(stop.hazard);
        }
        Some(stop)
    }

    fn brake_path(&self, feed: &Feed, mut delay: usize) -> Option<Runout> {
        let mut v = self.velocity();
        let load = self.loads(feed);
        let heading = self.heading();
        let handling = self.handling(feed);
        let mut at = self.pos;
        let mut direction = v.normalize_or_zero();
        let mut metres = 0.;
        // Sample terrain roughly once per axle interval. Accumulate small
        // displacements locally to preserve precision far from the origin.
        let mut offset = Vec3::ZERO;
        let mut hazard = None;
        for _ in 0..96 {
            let (grip, _) = self.purchase(feed, at, load);
            let before = offset;
            for _ in 0..30 {
                let (wanted, rate) = if delay > 0 {
                    delay -= 1;
                    (self.motor_target, handling.pick_up)
                } else {
                    (0., handling.brake)
                };
                v = grip.drive(v, heading, wanted, rate, 1. / 60.);
                offset += v / 60.;
                if v.length_squared() < 0.0001 || offset.distance_squared(before) >= 0.09 {
                    break;
                }
            }
            let step = offset - before;
            let run = step.length();
            if run > 0.001 {
                direction = step / run;
            }
            metres += run;
            let next = ground(feed, self.pos + offset);
            let grade = (next.y - at.y) / run.max(0.3);
            let blocked = if next.y <= water::LEVEL + 0.1 {
                Some("Water")
            } else if !self.clear(next) {
                Some("Wall")
            } else if grade > 1.15 {
                Some("Steep bank")
            } else {
                None
            };
            if blocked.is_some() || (grade > grip.grade && hazard.is_none()) {
                hazard = Some((blocked.unwrap_or("Steep climb"), metres, next));
            }
            at = next;
            if v.length_squared() < 0.0001 || blocked.is_some() {
                return Some(Runout {
                    metres,
                    end: at,
                    direction,
                    hazard,
                    impact: blocked.is_some(),
                });
            }
        }
        None
    }
}

impl Runout {
    pub(super) fn alert(&self) -> Option<String> {
        let (what, gap, _) = self.hazard?;
        let action = if self.impact {
            "Space + steer"
        } else if what == "Steep climb" {
            "Try a gentler angle"
        } else {
            "Space to brake"
        };
        Some(format!("{what} in {gap:.1} m   ·   {action}"))
    }

    pub(super) fn ink(&self) -> egui::Color32 {
        if self.impact {
            theme::TROUBLE
        } else if self.hazard.is_some() {
            theme::WARN
        } else {
            theme::GLASS
        }
    }

    pub(super) fn paint(&self, p: &egui::Painter, project: &impl Fn(Vec3) -> Option<egui::Pos2>) {
        // Put the warning on the obstruction while the brackets show how
        // much room the driver would have left by braking now.
        if let Some((_, _, at)) = self.hazard
            && let Some(tip) = project(at + Vec3::Y * 0.25)
        {
            for (width, ink) in [(7., theme::NIGHT), (3.5, self.ink())] {
                for side in [-1., 1.] {
                    let wing = tip + egui::vec2(side * 10., -9.);
                    p.line_segment([tip, wing], (width, ink));
                }
            }
        }
        if self.metres < 0.55 {
            return;
        }
        // Mark the bumper, so short stops are visible beyond the lid.
        let bumper = self.end + self.direction * 0.56 + Vec3::Y * 0.09;
        let across = self.direction.cross(Vec3::Y);
        let point = |side| project(bumper + across * side);
        let (Some(a), Some(b)) = (point(-0.52), point(0.52)) else { return };
        if a.distance(b) > p.clip_rect().width() * 0.5 {
            return;
        }
        for (width, ink) in [(5., theme::NIGHT), (2., self.ink())] {
            for (start, end) in [(a, b), (b, a)] {
                p.line_segment([start, start.lerp(end, 0.35)], (width, ink));
                p.line_segment([start, start - egui::vec2(0., 7.)], (width, ink));
            }
        }
    }
}

#[cfg(test)]
pub(super) fn check_warning(rover: &Rover, feed: &Feed, camera: Transform) {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 600.));
    let project = |at: Vec3| {
        let local = camera.rotation.inverse() * (at - camera.translation);
        let focal = screen.height() * 0.5 / (1.18_f32 * 0.5).tan();
        (local.z < 0.).then(|| screen.center() + egui::vec2(local.x, -local.y) * (focal / -local.z))
    };
    let output = egui::Context::default().run(
        egui::RawInput { screen_rect: Some(screen), ..default() },
        |ctx| hud(ctx, feed, rover, project),
    );
    let mut wings = 0;
    let mut warning = false;
    for shape in output.shapes {
        match shape.shape {
            egui::Shape::Text(t) if t.galley.text().contains("Wall in") => {
                assert!(t.galley.text().contains("Space to brake"));
                assert!(shape.clip_rect.contains_rect(t.visual_bounding_rect()));
                warning = true;
            }
            egui::Shape::LineSegment { points, stroke }
                if stroke.color == theme::WARN && stroke.width == 3.5 =>
            {
                assert!(points.iter().all(|&p| shape.clip_rect.contains(p)));
                eprintln!("warning at {points:?}");
                wings += 1;
            }
            _ => {}
        }
    }
    assert!(warning);
    assert_eq!(wings, 2);
}
