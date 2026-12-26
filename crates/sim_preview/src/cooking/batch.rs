use super::*;
use egui::{Color32 as Ink, Rect, Pos2, Vec2, Stroke, vec2};
use std::f32::consts::TAU;

const N: usize = 6;
const CREAM: Ink = Ink::from_rgb(255, 239, 201);
const DARK: Ink = Ink::from_rgb(17, 27, 25);
const TIME: f32 = 12.;

#[derive(Clone, Copy)]
struct Piece {
    // Seconds to reach the centre of the sweet spot.
    target: f32,
    progress: f32,
    lifted: bool,
}

#[derive(Clone)]
pub(super) struct Batch {
    pub key: (usize, u32, usize),
    pieces: [Piece; N],
    tolerance: f32,
    elapsed: f32,
    shown: f32,
    pub sent: bool,
}

fn spot(i: usize) -> Vec2 {
    Vec2::angled(TAU * (i as f32 + 0.5) / N as f32) * 0.205
}

impl Batch {
    pub fn new(who: usize, serial: u32, step: usize, skill: u32, fire: Fire) -> Self {
        let mut seed = ((who as u64) << 32) ^ serial as u64;
        let heat = step == 1;
        let first = match fire {
            Fire::Pan => 2.4,
            Fire::Pot => 3.1,
            Fire::Oven => 3.8,
        };
        // Stagger the centres before shuffling so even a novice has time
        // to cross the vessel between two consecutive pieces.
        let mut pieces = std::array::from_fn(|i| Piece {
            target: if heat {
                first + i as f32 * 1.06 + roll(&mut seed) * 0.7
            } else {
                0.48 + roll(&mut seed) * 0.45
            },
            progress: 0.,
            lifted: false,
        });
        for i in (1..N).rev() {
            pieces.swap(i, (roll(&mut seed) * (i + 1) as f32) as usize);
        }
        Self {
            key: (who, serial, step),
            pieces,
            tolerance: if heat { 0.55 + ease(skill) * 0.4 } else { 0.18 + ease(skill) * 0.13 },
            elapsed: 0.,
            shown: 0.,
            sent: false,
        }
    }

    fn heat(&self) -> bool {
        self.key.2 == 1
    }

    fn done(&self) -> bool {
        self.elapsed >= TIME || (self.heat() && self.pieces.iter().all(|p| p.lifted))
    }

    fn grade(&self, p: Piece) -> u8 {
        let off = (p.progress - p.target) / self.tolerance;
        if off > 1. { 0 } else if off < -1. { 1 } else if off.abs() <= 0.55 { 3 } else { 2 }
    }

    fn mark(&self) -> u8 {
        let grades = self.pieces.map(|p| self.grade(p));
        let count = |g| grades.iter().filter(|&&x| x == g).count();
        if count(0) >= 2 {
            0
        } else if count(3) >= 4 && count(1) + count(0) == 0 {
            3
        } else if count(2) + count(3) >= 4 {
            2
        } else {
            1
        }
    }

    fn advance(&mut self, dt: f32, contact: Option<Vec2>) {
        if self.done() {
            self.shown += dt;
            return;
        }
        let heat = self.heat();
        let touching = |i| contact.is_some_and(|v| (v - spot(i)).length() < 0.101);
        if self.elapsed == 0. {
            let start = if heat {
                contact.is_some_and(|v| v.length() < 0.10)
            } else {
                (0..N).any(touching)
            };
            if !start {
                return;
            }
        }
        self.elapsed += dt;
        for (i, p) in self.pieces.iter_mut().enumerate() {
            if heat {
                if !p.lifted {
                    p.progress += dt;
                    p.lifted = touching(i);
                }
            } else if touching(i) {
                p.progress += dt;
            }
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, size: f32, pot: &crate::bridge::StovePot) -> Option<u8> {
        let (r, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click_and_drag());
        let c = r.center();
        let contact = response.interact_pointer_pos()
            .filter(|_|response.is_pointer_button_down_on() || response.clicked())
            .map(|pos|(pos - c) / size);
        let dt = ui.input(|input|input.stable_dt.min(0.08));
        if response.clicked() && !self.heat() && self.elapsed > 0. && contact.is_some_and(|v|v.length() < 0.09) {
            self.elapsed = TIME;
        }
        self.advance(dt, contact);
        let p = ui.painter_at(r);
        let heat = self.heat();
        let oven = pot.fire == Fire::Oven;
        let label = |y: f32, text: &str, color: Ink, scale: f32| {
            p.text(c + vec2(0., y * size), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(scale * size), color);
        };
        p.rect_filled(r, 22., DARK);
        label(-0.435, &capital(&pot.dish), CREAM, 0.047);
        let body = |radius: f32, color: Ink| {
            let d = size * radius;
            if oven { p.rect_filled(Rect::from_center_size(c, Vec2::splat(2. * d)), 16., color); }
            else { p.circle_filled(c, d, color); }
        };
        let metal = Ink::from_rgb(108, 120, 113);
        for side in [-1., 1.] {
            let long = side > 0. && pot.fire == Fire::Pan;
            if !long && pot.fire == Fire::Pan { continue }
            p.rect_filled(Rect::from_center_size(c + vec2(if long { 0.39 } else { side * 0.344 }, 0.) * size,
                vec2(if long { 0.185 } else { 0.09 }, if long { 0.055 } else { 0.14 }) * size), 8., metal);
        }
        body(0.34, metal);
        body(0.328, Ink::from_rgb(39, 43, 42));
        if pot.fire == Fire::Pot { body(0.308, Ink::from_rgb(142, 75, 40)); }
        for (i, piece) in self.pieces.iter().copied().enumerate() {
            let at = c + spot(i) * size;
            let grade = self.grade(piece);
            let color = match grade { 0 => BAD, 1 => CREAM, 2 => GOOD, _ => WARN };
            let t = piece.progress / piece.target;
            let radius = 0.08 * size;
            if !piece.lifted {
                food(&p, at, radius, &pot.dish, i, heat, t, heat && grade == 0);
                // The opening in the ring closes just as the food reaches green.
                let fill = if grade == 1 {
                    piece.progress / (piece.target - self.tolerance)
                } else {
                    // After green, the same ring counts down to burning.
                    ((piece.target + self.tolerance - piece.progress) / (2. * self.tolerance)).clamp(0., 1.)
                };
                if fill > 0. {
                    let points = (0..=36).map(|j|at + Vec2::angled(TAU * (fill * j as f32 / 36. - 0.25)) * radius).collect();
                    p.add(egui::Shape::line(points, Stroke::new(size * 0.009, color)));
                }
                if heat && t > 0.58 {
                    for j in 0..3 {
                        let age = (self.elapsed * 1.5 + i as f32 * 0.61 + j as f32 / 3.).fract();
                        let offset = vec2(0.32 * (j as f32 - 1.) + 0.1 * (age * 8.).sin(), -0.38 - age * 0.92);
                        let steam = if grade == 0 { Ink::BLACK } else { Ink::WHITE };
                        p.circle_filled(at + offset * radius, radius * (0.06 + age * 0.13), steam.gamma_multiply(0.65 * (1. - age)));
                    }
                }
            }
            if piece.lifted || grade != 1 {
                let word = match grade { 0 => if heat { "Burnt" } else { "Salty" }, 1 => "Early", 2 => "Good", _ => "Just right" };
                p.rect_filled(Rect::from_center_size(at, vec2(0.15, 0.05) * size), 6., DARK);
                p.text(at, egui::Align2::CENTER_CENTER, word, egui::FontId::proportional(0.034 * size), color);
            }
        }
        if !heat && let Some(v) = contact && !self.done() {
            for j in 0..10 {
                let age = (self.elapsed * 3. + j as f32 * 0.1).fract();
                p.circle_filled(c + (v + vec2(0.023 * (j as f32 * 7.).sin(), 0.11 * (age - 1.))) * size, size * 0.005, CREAM);
            }
        }
        if self.done() {
            let mark = self.mark();
            label(0.42, &capital(pot.fire.mark_words(self.key.2, mark)), if mark < 2 { BAD } else { GOOD }, 0.039);
            return (self.shown >= 1.3 && !self.sent).then_some(mark)
        }

        if !heat && self.elapsed > 0. {
            label(-0.025, "Finish", CREAM, 0.033);
            label(0.023, &format!("{:.0}s", (TIME - self.elapsed).ceil()), WARN, 0.031);
        } else if self.elapsed == 0. {
            label(0., if heat { "Start" } else { "Salt" }, CREAM, 0.035);
        } else {
            label(0., &format!("{:.0}s", (TIME - self.elapsed).ceil()), CREAM, 0.034);
        }
        let (action, tip) = if heat {
            let action = if self.elapsed > 0. {
                "Watch the rings close"
            } else {
                "Tap the centre to start cooking"
            };
            (action, "Lift each with a tap on green or gold")
        } else {
            ("Hold over each piece to sprinkle salt", "Stop on green or gold before it goes red")
        };
        label(0.398, action, CREAM, 0.041);
        label(0.45, tip, WARN, 0.038);
        None
    }
}

fn food(p: &egui::Painter, at: Pos2, r: f32, name: &str, i: usize, heat: bool, t: f32, burnt: bool) {
    let berry = name.contains("berry");
    let rice = name.contains("rice");
    let dark = Ink::from_rgb(81, 43, 28);
    let crust = if burnt { dark } else if heat && t > 0.8 { Ink::from_rgb(224, 141, 59) } else { Ink::from_rgb(245, 198, 121) };
    let point = |x, y|at + vec2(x, y) * r;
    let radius = r * 0.69;
    p.circle_filled(point(0., 0.09), radius, dark);
    p.circle_filled(at, radius, crust);
    if burnt { return }
    if rice {
        for j in 0..36 {
            let axis = Vec2::angled(j as f32 * 2.4);
            let centre = at + axis * r * (j as f32).sqrt() * 0.10;
            let a = vec2(axis.y, -axis.x) * r * 0.09;
            p.line_segment([centre - a, centre + a], Stroke::new(r * 0.072, CREAM));
        }
    }
    let garnish = if berry { Ink::from_rgb(90, 53, 103) } else if name.contains("kelp") || name.contains("seaweed") { Ink::from_rgb(56, 107, 71) } else { Ink::from_rgb(204, 98, 69) };
    for j in 0..3 {
        let pos = at + Vec2::angled(i as f32 * 1.34 + j as f32 * 2.09) * r * 0.33;
        p.rect_filled(Rect::from_center_size(pos, Vec2::splat(0.37 * r)), if berry { r * 0.2 } else { r * 0.06 }, garnish);
        p.circle_filled(pos - Vec2::splat(0.065 * r), r * 0.054, CREAM);
    }
    for j in 0..2 {
        p.line_segment([at, point(0.24 - j as f32 * 0.38, -0.22)], Stroke::new(0.115 * r, Ink::from_rgb(134, 178, 69)));
    }
    if !heat {
        for j in 0..(t * 20.).min(45.) as usize {
            p.circle_filled(at + Vec2::angled(j as f32 * 2.4) * r * (j as f32).sqrt() * 0.098, 0.042 * r, Ink::WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_ruined_piece_is_recoverable() {
        for step in [0, 1] {
            let mut batch = Batch::new(0, 0, step, 30, Fire::Pot);
            for p in &mut batch.pieces {
                p.progress = p.target;
            }
            assert_eq!(batch.mark(), 3);
            batch.pieces[0].progress += 2.;
            assert_eq!(batch.mark(), 2);
            batch.pieces[1].progress += 2.;
            assert_eq!(batch.mark(), 0);
        }
    }

    #[test]
    fn a_late_hand_can_save_the_batch_but_neglect_burns_it() {
        for skill in [15, 90] {
            for serial in 0..40 {
                for step in [0, 1] {
                    let mut batch = Batch::new(1, serial, step, skill, Fire::Pan);
                    batch.advance(1., None);
                    assert_eq!(batch.elapsed, 0.);
                    let mut ignored = batch.clone();
                    ignored.advance(0.02, Some(if step == 1 { Vec2::ZERO } else { spot(0) }));
                    for _ in 0..610 {
                        ignored.advance(0.02, None);
                    }
                    assert_eq!(ignored.mark(), if step == 1 { 0 } else { 1 });
                    if step == 1 {
                        batch.advance(0.02, Some(Vec2::ZERO));
                    }
                    for _ in 0..610 {
                        // React to green after a short delay.
                        let contact = batch.pieces.iter().position(|p| {
                            !p.lifted && if step == 0 {
                                p.progress < p.target - batch.tolerance + 0.15
                            } else {
                                p.progress >= p.target - batch.tolerance + 0.35
                            }
                        });
                        batch.advance(0.02, contact.map(spot));
                    }
                    assert!(batch.done());
                    assert!(batch.mark() >= 2);
                }
            }
        }
    }
}
