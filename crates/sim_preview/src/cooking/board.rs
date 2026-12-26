//! A block of concentrated stock. Cut it on the board, lift a slice to
//! judge the seasoning, then drop it in or put it back and trim it.
use super::{BAD, GOOD, WARN, capital, ease, simmer::Simmer, Cmd, Feed, Fire, StoveCmd};
use crate::bridge::StovePot;
use bevy_egui::egui::{self, Color32 as Ink, Vec2, Rect, Stroke, vec2};

pub(super) fn uses_stock(pot: &StovePot) -> bool {
    pot.fire == Fire::Pot && !pot.dish.contains("berr")
}

pub(super) fn play(ui: &mut egui::Ui, size: f32, feed: &Feed, who: usize, pot: &StovePot) {
    let id = egui::Id::new("stock - board");
    let key = (who, pot.serial);
    let mut board = ui.data(|d| d.get_temp::<Board>(id))
        .filter(|b| b.key == key)
        .unwrap_or_else(|| Board::new(key, pot.bowls, feed.view.stove.skill));
    if let Some(mark) = board.show(ui, size, pot)
        && feed.input.try_send(Cmd::Stove(StoveCmd::Play(who, mark))).is_ok() {
        board.sent = true;
    }
    ui.data_mut(|d| d.insert_temp(id, board));
}

const SOUP: Vec2 = vec2(0., -0.184);
const HALF: f32 = 0.39;
const Y: f32 = 0.163;
const HEIGHT: f32 = 0.112;
const CREAM: Ink = Ink::from_rgb(249, 243, 223);
const DARK: Ink = Ink::from_rgb(17, 27, 25);

#[derive(Clone, Copy)]
struct Slice { left: f32, right: f32 }
impl Slice {
    fn width(self) -> f32 { self.right - self.left }
    fn centre(self) -> Vec2 { vec2((self.left + self.right) * 0.5, Y) }
}

#[derive(Clone, Copy)]
enum Hand {
    Knife { start: Vec2, tip: Vec2 },
    Lift { index: usize, pos: Vec2 },
    Wait,
}

#[derive(Clone)]
struct Board {
    key: (usize, u32),
    pieces: Vec<Slice>,
    hand: Option<Hand>,
    target: f32,
    tolerance: f32,
    time: f32,
    splash: Option<(Vec2, f32, f32)>,
    sent: bool,
}

impl Board {
    fn new(key: (usize, u32), bowls: usize, skill: u32) -> Self {
        // Larger kitchens use a longer stick. Leave enough on the board
        // for a second cut even when cooking for the whole counter.
        let capacity = match bowls { 0..=18 => 24., 19..=36 => 48., _ => 96. };
        Self {
            key, pieces: vec![Slice { left: -HALF, right: HALF }], hand: None,
            target: 2. * HALF * bowls as f32 / capacity,
            tolerance: 0.044 + 0.034 * ease(skill),
            time: 0., splash: None, sent: false,
        }
    }

    fn added(&self) -> f32 {
        2. * HALF - self.pieces.iter().map(|s| s.width()).sum::<f32>()
    }

    fn grade(&self, salt: f32) -> (u8, Ink, &'static str) {
        let error = (salt - self.target) / self.tolerance;
        if error > 1. { (0, BAD, "Too salty") }
        else if error < -1. { (1, CREAM, "Needs more") }
        else if error.abs() <= 0.5 { (3, WARN, "Just right") }
        else { (2, GOOD, "Good") }
    }

    fn touch(&mut self, pos: Vec2, release: bool) {
        let at = |x| self.pieces.iter().position(|s| s.left <= x && x <= s.right);
        let hand = self.hand.unwrap_or(if pos.y >= 0. && pos.y < Y + HEIGHT * 0.68 {
            Hand::Knife { start: pos, tip: pos }
        } else {
            Hand::Wait
        });
        self.hand = Some(match hand {
            Hand::Knife { start, .. } => {
                if (start.y - Y).abs() <= HEIGHT * 0.68 && pos.y < start.y - 0.025
                    && let Some(index) = at(start.x) {
                    Hand::Lift { index, pos }
                } else if start.y < Y + HEIGHT * 0.4 && pos.y > Y + HEIGHT * 0.5 && pos.y - start.y > 0.035 {
                    // Intersect the swipe with the middle of the block, even
                    // if a fast stroke crossed it between two frames.
                    let x = start.x + (pos.x - start.x) * ((Y - start.y) / (pos.y - start.y)).max(0.);
                    if let Some(index) = at(x) {
                        let old = self.pieces[index];
                        if (x - old.left).min(old.right - x) >= 0.035 {
                            self.pieces[index].right = x;
                            self.pieces.insert(index + 1, Slice { left: x, right: old.right });
                        }
                    }
                    Hand::Wait
                } else { Hand::Knife { start, tip: pos } }
            }
            Hand::Lift { index, .. } => Hand::Lift { index, pos },
            Hand::Wait => Hand::Wait,
        });
        if release && let Some(Hand::Lift { index, pos }) = self.hand.take()
            && (pos - SOUP).length() <= 0.20 {
            let slice = self.pieces.remove(index);
            self.splash = Some((pos, self.time, slice.width()));
        }
    }

    fn show(&mut self, ui: &mut egui::Ui, size: f32, pot: &StovePot) -> Option<u8> {
        let (r, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click_and_drag());
        let at = |v: Vec2| r.center() + v * size;
        let rect = |v, w, h| Rect::from_center_size(at(v), vec2(w, h) * size);
        let finish = rect(vec2(0.345, -0.16), 0.236, 0.106);
        self.time += ui.input(|i| i.stable_dt.min(0.08));
        let cursor = response.interact_pointer_pos().map(|p| (p - r.center()) / size);
        // A quick stroke can start and end between frames without egui
        // ever reporting a drag. Follow the captured pointer to release.
        if !self.sent {
            let owns_press = response.contains_pointer() || response.is_pointer_button_down_on()
                || response.clicked() || response.drag_stopped();
            ui.input(|input| {
                for event in &input.events {
                    match *event {
                        egui::Event::PointerButton { pos, pressed, button: egui::PointerButton::Primary, .. } => {
                            if (pressed && owns_press && r.contains(pos)) || (!pressed && self.hand.is_some()) {
                                self.touch((pos - r.center()) / size, !pressed);
                            }
                        }
                        egui::Event::PointerMoved(pos) if self.hand.is_some() => {
                            self.touch((pos - r.center()) / size, false);
                        }
                        egui::Event::PointerGone | egui::Event::WindowFocused(false) => self.hand = None,
                        _ => {}
                    }
                }
                if !input.pointer.primary_down() { self.hand = None; }
            });
        }

        let p = ui.painter_at(r);
        let rgb = Ink::from_rgb;
        let label = |v, text: &str, scale: f32, width: f32, color| {
            let font = egui::FontId::proportional(scale * size);
            let w = p.layout_no_wrap(text.to_owned(), font.clone(), color).size().x;
            let fitted = egui::FontId::proportional(font.size * (width * size / w).min(1.));
            p.text(at(v), egui::Align2::CENTER_CENTER, text, fitted, color);
        };
        let lift = match self.hand {
            Some(Hand::Lift { index, pos }) => Some((index, pos)),
            _ => None,
        };
        let salt = self.added();
        let preview = salt + lift.map_or(0., |(i, _)| self.pieces[i].width());
        let (grade, color, taste) = self.grade(preview);
        p.rect_filled(r, 22., DARK);
        label(vec2(0., -0.445), &capital(&pot.dish), 0.046, 0.92, CREAM);
        label(vec2(-0.333, -0.21), &format!("{} bowls", pot.bowls), 0.041, 0.265, CREAM);
        label(vec2(-0.333, -0.155), taste, 0.041, 0.265, color);
        let metal = rgb(111, 137, 130);
        p.rect_filled(rect(SOUP, 0.435, 0.079), 9., metal);
        p.circle_filled(at(SOUP), size * 0.188, metal);
        p.circle_filled(at(SOUP), size * 0.18, DARK);
        let soup = Simmer::new(0, false, 0.);
        soup.broth(&p, at(SOUP), size * 0.548, self.time, &pot.dish);
        if let Some((pos, drop, width)) = self.splash {
            let age = (self.time - drop) / 0.65;
            if age < 1. {
                for i in 0..16 {
                    let dir = Vec2::angled(i as f32 * 2.4);
                    let v = pos + dir * (age * (0.07 + width * 0.25)) - vec2(0., 0.27 * age * (1. - age));
                    p.circle_filled(at(v), size * 0.012, CREAM.gamma_multiply(1. - age));
                }
                p.circle_stroke(at(pos), size * age * 0.12, Stroke::new(size * 0.007, CREAM.gamma_multiply(1. - age)));
            }
        }
        let ready = salt > 0.001 && lift.is_none();
        if ready {
            p.rect_filled(finish, 12., if grade == 0 { BAD } else { WARN });
            label(vec2(0.345, -0.16), "Finish", 0.043, 0.223, DARK);
        }
        if let Some((_, pos)) = lift {
            let over = (pos - SOUP).length() <= 0.20;
            p.circle_stroke(at(SOUP), size * 0.188, Stroke::new(size * 0.008, if over { color } else { CREAM }));
            let cue = if grade == 0 { "Trim it" } else if over { "Release" } else { "Into pot" };
            label(vec2(0.348, -0.18), cue, 0.043, 0.235, if grade == 0 { BAD } else { CREAM });
        }
        // End grain, knife marks and a salt-flecked pressed block.
        p.rect_filled(rect(vec2(0., 0.19), 0.91, 0.297), 16., rgb(158, 96, 54));
        p.rect_filled(rect(vec2(0., 0.18), 0.91, 0.294), 16., rgb(214, 159, 95));
        for i in 0..12 {
            let y = 0.055 + i as f32 * 0.022;
            p.line_segment([at(vec2(-0.433, y)), at(vec2(0.433, y + 0.004))], Stroke::new(size * 0.003, rgb(190, 132, 76)));
        }
        let stock = |s: Slice, centre: Vec2, scale: f32| {
            let w = s.width() - 0.007;
            for (dy, h, ink) in [(0.010, HEIGHT + 0.012, rgb(82, 37, 24)), (0., HEIGHT, rgb(182, 77, 32)), (-0.010, HEIGHT - 0.02, rgb(236, 144, 56))] {
                p.rect_filled(rect(centre + vec2(0., dy * scale), w * scale, h * scale), 4., ink);
            }
            for j in 0..96 {
                let x = (j as f32 * 0.618).fract() * HALF * 2. - HALF;
                if x < s.left + 0.011 || x > s.right - 0.011 { continue; }
                let y = 0.067 * (j as f32 * 7.419).sin() * 0.5 - 0.01;
                let v = centre + vec2(x - s.centre().x, y) * scale;
                p.circle_filled(at(v), size * 0.005 * scale, if j % 3 == 0 { rgb(87, 84, 34) } else { CREAM });
            }
        };
        for (i, &s) in self.pieces.iter().enumerate() {
            if lift.is_none_or(|(j, _)| i != j) { stock(s, s.centre(), 1.); }
        }
        let bar = |a: f32, b: f32, ink| p.rect_filled(rect(vec2((a + b) * 0.5 - HALF, 0.279), b - a, 0.045), 2., ink);
        bar(0., 2. * HALF, DARK);
        for (ratio, ink) in [(1., GOOD), (0.5, WARN)] {
            bar(self.target - ratio * self.tolerance, self.target + ratio * self.tolerance, ink);
        }
        if preview > 0. {
            let x = preview - HALF;
            p.line_segment([at(vec2(-HALF, 0.279)), at(vec2(x, 0.279))], Stroke::new(size * 0.008, CREAM));
            p.circle_filled(at(vec2(x, 0.279)), size * 0.019, DARK);
            p.circle_filled(at(vec2(x, 0.279)), size * 0.014, color);
        }
        if let Some(Hand::Knife { start, tip }) = self.hand && start.y > 0. && start.y < Y + HEIGHT * 0.4 && tip.y >= start.y {
            let end = vec2(tip.x, tip.y.min(Y + HEIGHT));
            p.line_segment([at(start), at(end)], Stroke::new(size * 0.008, CREAM));
            let side: f32 = if end.x > 0.23 { -1. } else { 1. };
            let knife = |x, y| at(end + vec2(side * x, y));
            let blade = vec![knife(0., 0.), knife(0.01, -0.045), knife(0.107, -0.105), knife(0.128, -0.074)];
            p.add(egui::Shape::convex_polygon(blade, rgb(176, 197, 192), Stroke::new(1_f32, DARK)));
            p.line_segment([knife(0., 0.), knife(0.128, -0.074)], Stroke::new(size * 0.007, CREAM));
            p.line_segment([knife(0.122, -0.095), knife(0.20, -0.14)], Stroke::new(size * 0.033, DARK));
            for (x, y) in [(0.14, -0.105), (0.18, -0.129)] {
                p.circle_filled(knife(x, y), size * 0.005, WARN);
            }
        }
        if let Some((i, pos)) = lift {
            let s = self.pieces[i];
            // Tip the slice edge-on as it clears the board.
            let scale = 1. - 0.52 * ((Y - pos.y) / 0.22).clamp(0., 1.);
            stock(s, pos, scale);
        }
        let (action, tip) = if lift.is_some() && grade == 0 {
            ("That would oversalt the pot", "Release outside the pot to put it back")
        } else if lift.is_some() {
            ("Drop in the broth to add salt", "Release outside to put it back")
        } else if grade == 0 {
            ("Too salty • finish for now", "Check for spare food at the stove")
        } else if grade >= 2 {
            ("Seasoned • tap Finish", "More stock adds more salt")
        } else {
            ("Slice down through the salted stock", "Drag a piece up • aim for the gold mark")
        };
        label(vec2(0., 0.389), action, 0.043, 0.915, CREAM);
        label(vec2(0., 0.447), tip, 0.039, 0.915, WARN);
        (ready && !self.sent && response.clicked() && cursor.is_some_and(|v| finish.contains(at(v)))).then_some(grade)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput, Pos2};

    #[test]
    fn two_slices_add_up_and_the_whole_block_is_too_salty() {
        for bowls in [4, 8, 18, 19, 36, 37, 60] {
            let mut b = Board::new((1, 0), bowls, 15);
            let width = b.target / 2.;
            for i in 0..2 {
                let x = -HALF + (i + 1) as f32 * width;
                b.touch(vec2(x, Y), false);
                b.touch(vec2(x, Y + HEIGHT), true);
                b.touch(vec2(x - width / 2., Y), false);
                b.touch(SOUP, true);
                assert_eq!(b.grade(b.added()).0, if i == 0 { 1 } else { 3 });
            }
            b.touch(vec2(0.35, Y), false);
            b.touch(SOUP, true);
            assert_eq!(b.grade(b.added()).0, 0);
        }
    }

    #[test]
    fn cut_check_put_back_trim_and_season() {
        let ctx = egui::Context::default();
        let pot = StovePot {
            serial: 1, dish: "base stew with luncheon meat, noodles and kelp".into(),
            place: String::new(), fire: Fire::Pot, on: 0, bowls: 8, marks: vec![],
            extra: None, stretch: None,
        };
        let mut board = Board::new((0, 1), pot.bowls, 15);
        let mut centre = Pos2::ZERO;
        let mut tick = 0;
        let mut frame = |board: &mut Board, v: Vec2, button: Option<bool>| {
            tick += 1;
            let pos = centre + v * 440.;
            let mut input = RawInput { time: Some(tick as f64 / 30.), ..Default::default() };
            input.events.push(Event::PointerMoved(pos));
            if let Some(pressed) = button {
                input.events.push(Event::PointerButton { pos, button: PointerButton::Primary,
                    pressed, modifiers: Default::default()});
            }
            let mut mark = None;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    centre = ui.available_rect_before_wrap().min + Vec2::splat(220.);
                    mark = board.show(ui, 440., &pot);
                });
            });
            mark
        };
        frame(&mut board, Vec2::ZERO, None);
        for (x, drop) in [(0.04, false), (-0.12, true)] {
            frame(&mut board, vec2(x, 0.06), Some(true));
            // The second stroke crosses the entire block in one frame.
            if !drop { frame(&mut board, vec2(x, 0.17), None); }
            frame(&mut board, vec2(x, 0.27), Some(false));
            frame(&mut board, vec2(-0.25, Y), Some(true));
            frame(&mut board, SOUP, None);
            assert!(matches!(board.hand, Some(Hand::Lift { .. })));
            frame(&mut board, if drop { SOUP } else { vec2(-0.34, 0.) }, Some(false));
            assert_eq!(board.grade(board.added()).0, if drop { 3 } else { 1 });
        }
        let finish = vec2(0.32, -0.16);
        frame(&mut board, finish, Some(true));
        assert_eq!(frame(&mut board, finish, Some(false)), Some(3));
    }
}
