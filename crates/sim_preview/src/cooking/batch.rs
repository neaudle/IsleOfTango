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
    large: bool,
    pieces: Vec<Piece>,
    simmer: Option<simmer::Simmer>,
    tolerance: f32,
    elapsed: f32,
    shown: f32,
    pub sent: bool,
}

fn spot(i: usize, count: usize) -> Vec2 {
    Vec2::angled(TAU * (i as f32 + 0.5) / count as f32) * if count == N { 0.205 } else { 0.235 }
}

impl Batch {
    pub fn new(who: usize, serial: u32, step: usize, skill: u32, fire: Fire, large: bool) -> Self {
        let mut seed = ((who as u64) << 32) ^ serial as u64;
        let heat = step == 1;
        let simmer = (heat && fire == Fire::Pot)
            .then(|| simmer::Simmer::new(skill, large, roll(&mut seed)));
        let first = if fire == Fire::Oven { 3.8 } else { 2.4 };
        // Stagger the centres before shuffling so even a novice has time
        // to cross the vessel between two consecutive pieces.
        let count = if simmer.is_some() { 0 } else if large { 8 } else { N };
        let spacing = if large { 0.84 } else { 1.06 };
        let mut pieces: Vec<_> = (0..count).map(|i| Piece {
            target: if heat {
                first + i as f32 * spacing + roll(&mut seed) * 0.7
            } else {
                0.48 + roll(&mut seed) * 0.45
            },
            progress: 0.,
            lifted: false,
        }).collect();
        for i in (1..count).rev() {
            pieces.swap(i, (roll(&mut seed) * (i + 1) as f32) as usize);
        }
        Self {
            key: (who, serial, step),
            pieces,
            simmer,
            large,
            tolerance: if heat { 0.55 + ease(skill) * 0.4 } else { 0.18 + ease(skill) * 0.13 },
            elapsed: 0.,
            shown: 0.,
            sent: false,
        }
    }

    pub fn large(&self) -> bool {
        self.large
    }

    fn heat(&self) -> bool {
        self.key.2 == 1
    }

    fn done(&self) -> bool {
        self.elapsed >= TIME || (self.heat() && self.simmer.is_none() && self.pieces.iter().all(|p| p.lifted))
    }

    fn grade(&self, p: Piece) -> u8 {
        let off = (p.progress - p.target) / self.tolerance;
        if off > 1. { 0 } else if off < -1. { 1 } else if off.abs() <= 0.55 { 3 } else { 2 }
    }

    fn mark(&self) -> u8 {
        if let Some(pot) = &self.simmer { return pot.mark(); }
        let grades = self.pieces.iter().map(|&p| self.grade(p));
        let count = |g| grades.clone().filter(|&x| x == g).count();
        if count(0) >= 2 {
            0
        } else if count(3) >= self.pieces.len() - 2 && count(1) + count(0) == 0 {
            3
        } else if count(2) + count(3) >= self.pieces.len() - 2 {
            2
        } else {
            1
        }
    }

    // Stop fast-forward at the very first lift window. A held button
    // must carry us into green, even on a slow frame.
    fn until_ready(&self) -> f32 {
        self.pieces.iter()
            .filter(|p| !p.lifted && p.progress <= p.target + self.tolerance)
            .map(|p| (p.target - p.progress - self.tolerance).max(0.))
            .fold(f32::INFINITY, f32::min)
    }

    fn advance(&mut self, dt: f32, contact: Option<Vec2>) {
        if self.done() {
            self.shown += dt;
            return;
        }
        if let Some(pot) = &mut self.simmer {
            if self.elapsed == 0. && !contact.is_some_and(|v| v.length() <= 0.31) {
                return;
            }
            pot.advance(dt, contact);
            self.elapsed += dt;
            return;
        }
        let heat = self.heat();
        let count = self.pieces.len();
        let touching = |i| contact.is_some_and(|v| (v - spot(i, count)).length() < if count == N { 0.101 } else { 0.089 });
        if self.elapsed == 0. {
            let start = if heat {
                contact.is_some_and(|v| v.length() < 0.10)
            } else {
                (0..count).any(touching)
            };
            if !start {
                return;
            }
        }
        // Hold the burner to hurry the wait, never the window for lifting.
        let dt = if heat && contact.is_some_and(|v| v.length() < 0.1) {
            (self.until_ready() + 0.001).clamp(dt, dt * 3.)
        } else { dt };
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

    pub fn show(&mut self, ui: &mut egui::Ui, size: f32, pot: &crate::bridge::StovePot) -> Option<StoveCmd> {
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
            let font = egui::FontId::proportional(scale * size);
            let width = p.layout_no_wrap(text.to_owned(), font.clone(), color).size().x;
            let fitted = egui::FontId::proportional(font.size * (0.9 * size / width).min(1.));
            p.text(c + vec2(0., y * size), egui::Align2::CENTER_CENTER, text, fitted, color);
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
        if let Some(simmer) = &self.simmer {
            simmer.paint(&p, c, size, self.elapsed, &pot.dish);
        } else {
            for (i, piece) in self.pieces.iter().copied().enumerate() {
                let at = c + spot(i, self.pieces.len()) * size;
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
            return (self.shown >= 1.3 && !self.sent).then_some(StoveCmd::Play(self.key.0, mark))
        }

        if let Some(simmer) = &self.simmer {
            if self.elapsed > 0. {
                let (cue, color) = simmer.cue();
                label(0.4, &format!("{cue}   {:.0}s", (TIME - self.elapsed).ceil()), color, 0.042);
                label(0.45, "Circle to cool • pause to warm", CREAM, 0.036);
                return None;
            }
            label(-0.373, "Drag circles in the soup to start", CREAM, 0.034);
        } else if heat {
            let held = contact.is_some_and(|v| v.length() < 0.1);
            let hurry = self.until_ready() > 0.;
            let rim = if !hurry { GOOD } else if held { WARN } else { metal };
            p.circle_filled(c, 0.092 * size, DARK);
            p.circle_stroke(c, 0.092 * size, Stroke::new(0.005 * size, rim));
            if held && hurry {
                for i in 0..16 {
                    let angle = TAU * i as f32 / 16.;
                    let flame = 0.104 + 0.012 * (angle * 5. + self.elapsed * 6.).sin();
                    p.line_segment([c + Vec2::angled(angle) * size * 0.094,
                        c + Vec2::angled(angle + 0.04) * size * flame],
                        Stroke::new(0.008 * size, WARN));
                }
            }
            if self.elapsed == 0. {
                label(0., "Start", WARN, 0.041);
            } else {
                let cue = if !hurry { "Lift!" } else if held { "Fast" } else { "Heat" };
                label(-0.022, cue, if !hurry { GOOD } else { WARN }, 0.037);
                label(0.024, &format!("{:.0}s", (TIME - self.elapsed).ceil()), CREAM, 0.032);
            }
        } else if self.elapsed > 0. {
            label(-0.025, "Finish", CREAM, 0.033);
            label(0.023, &format!("{:.0}s", (TIME - self.elapsed).ceil()), WARN, 0.031);
        } else {
            label(0., "Salt", CREAM, 0.035);
        }
        if heat && self.elapsed == 0. {
            let salty = pot.marks.first() == Some(&0);
            if let Some((extra, ingredient)) = &pot.extra {
                let button = Rect::from_center_size(c + vec2(0., 0.415 * size), vec2(0.93, 0.138) * size);
                let over = response.hover_pos().is_some_and(|pos| button.contains(pos));
                let ink = if salty { GOOD } else { WARN };
                p.rect_filled(button, 12., ink.gamma_multiply(if over { 1. } else { 0.86 }));
                label(0.389, &format!("Mix in {ingredient}  +{extra} servings"), DARK, 0.038);
                if self.simmer.is_some() {
                    label(0.444, if salty { "Fix the salt • a heavier pot to stir" } else { "Milder seasoning • a heavier pot to stir" }, DARK, 0.034);
                } else {
                    label(0.444, if salty { "Fix the salt • lift eight instead of six" } else { "Milder seasoning • lift eight instead of six" }, DARK, 0.034);
                    label(-0.373, "Tap Start or hold to heat faster", CREAM, 0.034);
                }
                return (response.clicked() && over && !self.sent)
                    .then_some(StoveCmd::Stretch(self.key.0, pot.serial));
            }
            if salty {
                label(0.4, "Too salty • no spare food to mix in", WARN, 0.039);
                label(0.45, if self.simmer.is_some() { "Stir to cook it anyway" } else { "Tap Start to cook it anyway" }, CREAM, 0.038);
                return None;
            }
        }
        let (action, tip) = if self.simmer.is_some() {
            ("Keep the heat in the green", "Circle to cool • pause to warm")
        } else if heat {
            let action = if self.elapsed > 0. {
                "Watch the rings close"
            } else {
                "Tap Start or hold to heat faster"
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
    fn pointer_can_hold_salt_stretch_and_lift_a_full_tray() {
        use egui::{Event, PointerButton, RawInput};
        let ctx = egui::Context::default();
        let mut pot = crate::bridge::StovePot {
            serial: 3, dish: "cod and potato pie".into(), place: String::new(),
            fire: Fire::Oven, on: 0, bowls: 12, marks: vec![], extra: None, stretch: None,
        };
        let mut time = 0.;
        let mut centre = Pos2::ZERO;
        let mut frame = |batch: &mut Batch, pot: &crate::bridge::StovePot, press: Option<(Vec2, bool)>| {
            time += 1. / 60.;
            let mut input = RawInput { time: Some(time), ..Default::default() };
            if let Some((at, pressed)) = press {
                let pos = centre + at * 400.;
                input.events.push(Event::PointerMoved(pos));
                input.events.push(Event::PointerButton { pos, button: PointerButton::Primary,
                    pressed, modifiers: Default::default() });
            }
            let mut cmd = None;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    centre = ui.available_rect_before_wrap().min + Vec2::splat(200.);
                    cmd = batch.show(ui, 400., pot);
                });
            });
            cmd
        };
        let mut salt = Batch::new(2, 3, 0, 15, pot.fire, false);
        frame(&mut salt, &pot, None);
        for i in 0..2 {
            let at = spot(i, N);
            frame(&mut salt, &pot, Some((at, true)));
            for _ in 0..80 { frame(&mut salt, &pot, None); }
            frame(&mut salt, &pot, Some((at, false)));
        }
        assert_eq!(salt.mark(), 0);
        pot.marks.push(0);
        // A single held press reaches the first green ring at triple speed.
        for fire in [Fire::Pan, Fire::Oven] {
            pot.fire = fire;
            let mut held = Batch::new(2, 3, 1, 15, fire, false);
            let frames = (held.until_ready() * 60. / 3.).ceil() as usize;
            frame(&mut held, &pot, Some((Vec2::ZERO, true)));
            for _ in 1..frames { frame(&mut held, &pot, None); }
            assert!(held.pieces.iter().any(|&piece| held.grade(piece) == 2));
            frame(&mut held, &pot, Some((Vec2::ZERO, false)));
        }
        pot.extra = Some((4, "cod and potatoes".into()));
        let mut heat = Batch::new(2, 3, 1, 15, pot.fire, false);
        let mix = vec2(0., 0.415);
        frame(&mut heat, &pot, Some((mix, true)));
        assert!(matches!(frame(&mut heat, &pot, Some((mix, false))), Some(StoveCmd::Stretch(2, 3))));
        pot.stretch = Some((4, 0));
        pot.extra = None;
        pot.marks[0] = 2;
        pot.bowls += 4;
        let mut full = Batch::new(2, 3, 1, 15, pot.fire, true);
        frame(&mut full, &pot, Some((Vec2::ZERO, true)));
        for _ in 0..60 { frame(&mut full, &pot, None); }
        frame(&mut full, &pot, Some((Vec2::ZERO, false)));
        assert!(full.elapsed > 2.8);
        for _ in 0..600 {
            if full.done() { break; }
            if let Some(i) = full.pieces.iter().position(|p| !p.lifted && full.grade(*p) == 3) {
                let at = spot(i, 8);
                frame(&mut full, &pot, Some((at, true)));
                frame(&mut full, &pot, Some((at, false)));
            } else {
                frame(&mut full, &pot, None);
            }
        }
        assert!(full.done());
        assert_eq!(full.mark(), 3);
    }

    #[test]
    fn one_drag_can_simmer_a_whole_pot_and_send_the_result_once() {
        use egui::{Event, PointerButton, RawInput};
        let ctx = egui::Context::default();
        let pot = crate::bridge::StovePot {
            serial: 4, dish: "base stew with luncheon meat, noodles and kelp".into(),
            place: String::new(), fire: Fire::Pot, on: 0, bowls: 12, marks: vec![2],
            extra: Some((3, "noodles and kelp".into())), stretch: None,
        };
        let mut batch = Batch::new(2, 4, 1, 15, Fire::Pot, false);
        let mut centre = Pos2::ZERO;
        let mut sent = 0;
        for tick in 0..850 {
            let time = tick as f64 / 60.;
            let mut input = RawInput { time: Some(time), ..Default::default() };
            let pos = centre + Vec2::angled(time as f32 * 3.65) * 80.;
            if tick > 0 {
                input.events.push(Event::PointerMoved(pos));
                if tick == 1 || tick == 720 {
                    input.events.push(Event::PointerButton { pos, button: PointerButton::Primary,
                        pressed: tick == 1, modifiers: Default::default() });
                }
            }
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    centre = ui.available_rect_before_wrap().min + Vec2::splat(200.);
                    if let Some(command) = batch.show(ui, 400., &pot) {
                        assert!(matches!(command, StoveCmd::Play(2, 3)));
                        batch.sent = true;
                        sent += 1;
                    }
                });
            });
        }
        assert_eq!(sent, 1);
    }

    #[test]
    fn one_ruined_piece_is_recoverable() {
        for step in [0, 1] {
            let mut batch = Batch::new(0, 0, step, 30, Fire::Oven, false);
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
                    let mut batch = Batch::new(1, serial, step, skill, Fire::Pan, false);
                    batch.advance(1., None);
                    assert_eq!(batch.elapsed, 0.);
                    let mut ignored = batch.clone();
                    ignored.advance(0.02, Some(if step == 1 { Vec2::ZERO } else { spot(0, N) }));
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
                        batch.advance(0.02, contact.map(|i| spot(i, N)));
                    }
                    assert!(batch.done());
                    assert!(batch.mark() >= 2);
                }
            }
        }
    }
}
