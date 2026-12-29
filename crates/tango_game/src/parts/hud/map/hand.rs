// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The hand the chart is lettered in, and the little pictures drawn on it.
//! Both are pen strokes: nothing here comes out of a font.

use super::*;

/// A letter in strokes. Each pair of digits is a point, across 0..4 and
/// down 0..6. A stroke of four points or more is drawn as a curve through
/// them, so a corner is where one stroke ends and another starts.
fn strokes(c: char) -> &'static str {
    match c {
        'A' => "06 20 46|14 34",
        'B' => "00 06|00 40 33 03|03 43 46 06",
        'C' => "41 20 02 04 26 45",
        'D' => "00 06|00 40 46 06",
        'E' => "40 00 06|06 46|03 33",
        'F' => "40 00 06|03 33",
        'G' => "41 20 02 04 26 45|45 43 23",
        'H' => "00 06|40 46|03 43",
        'I' => "00 06",
        'J' => "30 34 26 05",
        'K' => "00 06|40 03 46",
        'L' => "00 06 46",
        'M' => "06 00 24|24 40 46",
        'N' => "06 00 46|46 40",
        'O' | '0' => "03 01 20 41 43 45 26 05 03",
        'P' => "00 06|00 40 43 03",
        'Q' => "03 01 20 41 43 45 26 05 03|24 46",
        'R' => "00 06|00 40 43 03|13 46",
        'S' => "41 20 01 23 45 26 05",
        'T' => "00 40|20 26",
        'U' => "00 04 26 44 40",
        'V' => "00 26 40",
        'W' => "00 16 22|22 36 40",
        'X' => "00 46|40 06",
        'Y' => "00 23 40|23 26",
        'Z' => "00 40 06|06 46",
        '1' => "01 10 16",
        '2' => "01 20 41 33 06|06 46",
        '3' => "00 40 23|23 43 45 26 05",
        '4' => "30 04 44|30 36",
        '5' => "40 00 03|03 43 45 26 05",
        '6' => "40 12 04 26 45 33 04",
        '7' => "00 40 16",
        '8' => "23 01 20 41 23|23 05 26 45 23",
        '9' => "42 23 01 20 42 36",
        '\'' | '’' => "10 01",
        ',' => "15 07",
        '.' => "05 06",
        ':' => "02 03|05 06",
        '-' => "03 23",
        '?' => "01 20 41 24|25 26",
        '(' => "20 02 04 26",
        ')' => "00 22 24 06",
        '/' => "40 06",
        _ => "",
    }
}

/// Cut the corners off a line until it reads as a curve. The ends stay put.
fn curve(mut pts: Vec<V2>) -> Vec<V2> {
    if pts.len() < 4 {
        return pts;
    }
    for _ in 0..3 {
        let mut next = vec![pts[0]];
        for (i, w) in pts.windows(2).enumerate() {
            if i > 0 {
                next.push(w[0] + (w[1] - w[0]) * 0.25);
            }
            if i + 2 < pts.len() {
                next.push(w[0] + (w[1] - w[0]) * 0.75);
            }
        }
        next.push(pts[pts.len() - 1]);
        pts = next;
    }
    pts
}

/// Letters laid out from the top left of their line, and how far they run.
/// A small letter is a capital four fifths the height.
fn written(text: &str, cap: f32) -> (Vec<Vec<V2>>, f32) {
    let mut lines = Vec::new();
    let mut x = 0.0;
    for (n, c) in text.chars().enumerate() {
        let tall = if c.is_lowercase() { 0.8 } else { 1.0 } * cap;
        let unit = tall / 6.0;
        if c == ' ' {
            x += 0.5 * cap;
            continue;
        }
        // No two are quite alike, but the same word is always the same.
        let r = |salt| tango_core::noise::rand01(n as i32, c as i32, salt) - 0.5;
        let (lean, lift) = (0.1 + 0.07 * r(1), 0.07 * cap * r(2));
        let mut wide = 0.0f32;
        for stroke in strokes(c.to_ascii_uppercase()).split('|').filter(|s| !s.is_empty()) {
            let pts = stroke.split(' ').map(|p| {
                let (a, d) = ((p.as_bytes()[0] - b'0') as f32, (p.as_bytes()[1] - b'0') as f32);
                wide = wide.max(a);
                V2::new(x + (a * 0.92 + lean * (6.0 - d)) * unit, cap - tall + d * unit + lift)
            });
            lines.push(curve(pts.collect()));
        }
        x += (wide * 0.92 + 1.9) * unit;
    }
    (lines, (x - 0.3 * cap).max(0.0))
}

pub(super) fn width(text: &str, cap: f32) -> f32 {
    written(text, cap).1
}

/// Letter `text` with the middle of its left end at `at`. The paper is left
/// a little clean round it, so it can be read across hachures.
pub(super) fn letter(painter: &egui::Painter, at: Pos2, text: &str, cap: f32, ink: Color32) {
    let (lines, _) = written(text, cap);
    let from = at - V2::new(0.0, cap * 0.5);
    let nib = (cap * 0.125).max(1.05);
    let lines: Vec<Vec<Pos2>> = lines.into_iter().map(|l| l.into_iter().map(|p| from + p).collect()).collect();
    // The paper scraped pale round the letters, softest furthest out.
    for more in [5.5, 4.2, 3.0, 2.0] {
        for l in &lines {
            painter.add(egui::Shape::line(l.clone(), Stroke::new(nib + more, wash(CLEAN, 0.27))));
        }
    }
    for l in lines {
        painter.add(egui::Shape::line(l, Stroke::new(nib, ink)));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Picture {
    Depot,
    Village,
    Hut,
    Cairn,
    Jetty,
    Slip,
    Shore,
    Summit,
    Water,
    /// Somewhere to charge.
    Bolt,
    /// Wheels in the air.
    Over,
    Drowned,
    /// Boards with a hole through them.
    Wall,
    /// Something came off the rack.
    Spill,
    /// Somebody lent a hand.
    Hand,
    Sheep,
    Otter,
}

/// A picture about `r` across either way, in one ink with dabs of colour.
pub(super) fn picture(painter: &egui::Painter, at: Pos2, what: Picture, r: f32, ink: Color32) {
    let p = |x: f32, y: f32| at + V2::new(x, y) * r;
    let pen = Stroke::new((r * 0.15).clamp(1.0, 2.2), ink);
    let line = |pts: &[(f32, f32)]| {
        painter.add(egui::Shape::line(curve(pts.iter().map(|q| V2::new(q.0, q.1)).collect()).into_iter().map(|q| p(q.x, q.y)).collect(), pen));
    };
    let solid = |pts: &[(f32, f32)], fill: Color32| {
        painter.add(egui::Shape::convex_polygon(pts.iter().map(|q| p(q.0, q.1)).collect(), fill, pen));
    };
    let house = |x: f32, y: f32, s: f32, wall: Color32| {
        solid(&[(x - 0.5 * s, y), (x - 0.5 * s, y - 0.6 * s), (x + 0.5 * s, y - 0.6 * s), (x + 0.5 * s, y)], wall);
        solid(&[(x - 0.68 * s, y - 0.56 * s), (x, y - 1.15 * s), (x + 0.68 * s, y - 0.56 * s)], CLEAN);
    };
    let wave = |x: f32, y: f32| line(&[(x - 0.8, y), (x - 0.45, y - 0.32), (x - 0.1, y + 0.05), (x + 0.3, y - 0.3), (x + 0.8, y)]);
    match what {
        Picture::Depot => {
            house(0.0, 0.8, 1.6, RED);
            line(&[(-0.24, 0.8), (-0.24, 0.25)]);
            line(&[(0.24, 0.8), (0.24, 0.25)]);
        }
        Picture::Village => {
            house(0.55, 0.45, 0.95, SEA);
            house(-0.4, 0.8, 1.15, OCHRE);
        }
        Picture::Hut => {
            house(0.0, 0.8, 1.2, OCHRE);
            line(&[(0.5, -0.35), (0.75, -0.65), (0.5, -0.85), (0.8, -1.2)]);
        }
        Picture::Cairn => {
            for (y, w) in [(0.6, 0.72), (0.2, 0.52), (-0.16, 0.34)] {
                solid(&[(-w, y + 0.2), (-w * 0.8, y - 0.17), (w * 0.8, y - 0.17), (w, y + 0.2)], CLEAN);
            }
            line(&[(0.0, -0.35), (0.0, -1.15)]);
            solid(&[(0.0, -1.15), (0.6, -0.92), (0.0, -0.7)], RED);
        }
        Picture::Jetty => {
            solid(&[(-0.95, -0.2), (0.95, -0.2), (0.95, 0.05), (-0.95, 0.05)], OCHRE);
            for x in [-0.65, 0.0, 0.65] {
                line(&[(x, 0.05), (x, 0.65)]);
            }
            wave(0.0, 0.85);
        }
        Picture::Slip => {
            solid(&[(-0.95, 0.05), (0.95, 0.05), (0.62, 0.6), (-0.62, 0.6)], CLEAN);
            solid(&[(-0.05, 0.05), (-0.05, -0.55), (0.5, -0.55), (0.5, 0.05)], RED);
            line(&[(0.22, -0.55), (0.22, -0.95)]);
            wave(0.0, 0.95);
        }
        Picture::Shore => {
            wave(0.0, -0.1);
            wave(0.0, 0.35);
            for (x, y) in [(-0.55, 0.75), (0.0, 0.85), (0.5, 0.72)] {
                painter.circle_filled(p(x, y), pen.width * 0.7, ink);
            }
        }
        Picture::Summit => {
            solid(&[(-1.0, 0.75), (-0.35, -0.65), (0.35, -0.65), (1.0, 0.75)], CLEAN);
            line(&[(-0.35, -0.65), (-0.1, -0.4), (0.12, -0.45), (0.35, -0.65)]);
            line(&[(0.3, -0.3), (0.62, 0.45)]);
            line(&[(0.1, -0.1), (0.3, 0.5)]);
        }
        Picture::Water => {
            wave(0.0, -0.3);
            wave(0.0, 0.15);
            wave(0.0, 0.6);
        }
        Picture::Bolt => {
            painter.circle(at, r * 0.95, Color32::from_rgb(240, 196, 70), pen);
            line(&[(0.18, -0.62), (-0.26, 0.1), (0.1, 0.1)]);
            line(&[(0.1, 0.1), (-0.14, 0.65)]);
        }
        Picture::Over => {
            solid(&[(-0.75, 0.0), (0.75, 0.0), (0.62, 0.6), (-0.62, 0.6)], CLEAN);
            for x in [-0.48, 0.48] {
                painter.circle(p(x, -0.12), r * 0.27, OCHRE, pen);
            }
            line(&[(-0.25, -0.75), (0.0, -1.05), (0.25, -0.75), (0.0, -0.55)]);
        }
        Picture::Drowned => {
            solid(&[(-0.5, 0.0), (-0.5, -0.5), (0.5, -0.5), (0.5, 0.0)], CLEAN);
            wave(0.0, 0.1);
            wave(0.0, 0.5);
        }
        Picture::Wall => {
            for x in [-0.75, -0.25, 0.25, 0.75] {
                line(&[(x, -0.8), (x + 0.02, 0.8)]);
            }
            solid(&[(-0.5, -0.1), (-0.1, -0.5), (0.2, -0.28), (0.5, -0.4), (0.42, 0.25), (0.05, 0.5), (-0.38, 0.32)], ink);
        }
        Picture::Spill => {
            solid(&[(-0.05, -0.55), (0.6, -0.2), (0.3, 0.45), (-0.35, 0.1)], OCHRE);
            line(&[(0.27, -0.38), (-0.02, 0.28)]);
            line(&[(-0.95, -0.35), (-0.55, -0.2)]);
            line(&[(-1.0, 0.1), (-0.6, 0.15)]);
            line(&[(-0.6, 0.75), (0.7, 0.75)]);
        }
        Picture::Hand => {
            solid(&[(-0.42, 0.75), (-0.5, 0.0), (0.5, 0.0), (0.38, 0.75)], CLEAN);
            for x in [-0.42, -0.14, 0.14, 0.42] {
                line(&[(x, 0.0), (x * 1.35, -0.75 + x.abs() * 0.5)]);
            }
            line(&[(-0.48, 0.25), (-0.95, -0.05)]);
        }
        Picture::Sheep => {
            for x in [-0.4, 0.35] {
                line(&[(x, 0.35), (x, 0.8)]);
            }
            solid(&[(-0.75, 0.1), (-0.55, -0.4), (0.0, -0.55), (0.5, -0.4), (0.68, 0.1), (0.4, 0.42), (-0.45, 0.42)], CLEAN);
            painter.circle_filled(p(0.82, -0.28), r * 0.28, ink);
        }
        Picture::Otter => {
            solid(&[(-0.85, 0.1), (-0.4, -0.22), (0.35, -0.22), (0.75, 0.1), (0.3, 0.32), (-0.45, 0.32)], Color32::from_rgb(156, 116, 82));
            painter.circle(p(0.78, -0.18), r * 0.32, CLEAN, pen);
            wave(0.0, 0.65);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_and_name_can_be_lettered() {
        let game = tango_core::game::Game::new(42);
        let words = game.world.places.iter().map(|p| p.name).chain(game.people.iter().map(|p| p.name));
        for c in words.flat_map(str::chars).chain("0123456789:.,-?()/".chars()).filter(|c| *c != ' ') {
            assert!(!strokes(c.to_ascii_uppercase()).is_empty(), "no strokes for {c:?}");
        }
        // A curve still starts and ends where the pen did.
        let (lines, wide) = written("Saltgrass", 10.0);
        assert!(wide > 40.0 && wide < 90.0, "{wide}");
        assert!(lines.iter().flatten().all(|p| p.x > -2.0 && p.x < wide + 4.0 && p.y > -2.0 && p.y < 13.0));
    }
}
