// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Lettering for the map, drawn with one pen the way a draughtsman would:
//! each letter is a few strokes on a grid ten units high. Capitals only.

use bevy::math::Vec2;

/// Between one letter and the next, in units of a tenth of a capital.
const GAP: f32 = 2.7;
const SPACE: f32 = 4.6;

/// How wide a letter is and how it is drawn. `M` moves the pen, `L` draws to
/// a point, `A` draws round an ellipse (middle, half size, from one angle to
/// another in degrees) and `a` lifts the pen first.
fn letter(c: char) -> (f32, &'static str) {
    match c {
        'A' => (8.0, "M 0 0 L 4 10 L 8 0 M 1.4 3.4 L 6.6 3.4"),
        'B' => (6.5, "M 0 0 L 0 10 L 3.7 10 A 3.7 7.6 2.4 2.4 90 -90 L 0 5.2 M 3.7 5.2 A 3.9 2.6 2.6 2.6 90 -90 L 0 0"),
        'C' => (7.4, "a 4.4 5 4.4 5 48 312"),
        'D' => (7.5, "M 0 0 L 0 10 L 3 10 A 3 5 4.5 5 90 -90 L 0 0"),
        'E' => (5.6, "M 5.6 10 L 0 10 L 0 0 L 5.6 0 M 0 5.2 L 4.8 5.2"),
        'F' => (5.4, "M 5.4 10 L 0 10 L 0 0 M 0 5 L 4.6 5"),
        'G' => (8.8, "a 4.4 5 4.4 5 48 360 L 5.2 5"),
        'H' => (7.0, "M 0 0 L 0 10 M 7 0 L 7 10 M 0 5.2 L 7 5.2"),
        'I' => (0.0, "M 0 0 L 0 10"),
        'J' => (4.5, "M 4.5 10 L 4.5 2.6 A 2.25 2.6 2.25 2.6 0 -170"),
        'K' => (6.6, "M 0 0 L 0 10 M 6.3 10 L 0 3.8 M 2.3 6 L 6.6 0"),
        'L' => (5.2, "M 0 10 L 0 0 L 5.2 0"),
        'M' => (8.6, "M 0 0 L 0.6 10 L 4.3 2.4 L 8 10 L 8.6 0"),
        'N' => (7.2, "M 0 0 L 0 10 L 7.2 0 L 7.2 10"),
        'O' => (9.0, "a 4.5 5 4.5 5 0 360"),
        'P' => (6.2, "M 0 0 L 0 10 L 3.4 10 A 3.4 7.3 2.7 2.7 90 -90 L 0 4.6"),
        'Q' => (9.0, "a 4.5 5 4.5 5 0 360 M 5.6 2.4 L 8.8 -0.8"),
        'R' => (6.4, "M 0 0 L 0 10 L 3.4 10 A 3.4 7.3 2.7 2.7 90 -90 L 0 4.6 M 3.4 4.6 L 6.4 0"),
        'S' => (6.2, "a 3.1 7.5 2.8 2.5 35 270 A 3.1 2.5 3.1 2.5 90 -145"),
        'T' => (7.0, "M 0 10 L 7 10 M 3.5 10 L 3.5 0"),
        'U' => (7.0, "M 0 10 L 0 3.5 A 3.5 3.5 3.5 3.5 180 360 L 7 10"),
        'V' => (7.6, "M 0 10 L 3.8 0 L 7.6 10"),
        'W' => (11.0, "M 0 10 L 2.8 0 L 5.5 9 L 8.2 0 L 11 10"),
        'X' => (7.0, "M 0 0 L 7 10 M 0 10 L 7 0"),
        'Y' => (7.0, "M 0 10 L 3.5 4.8 L 7 10 M 3.5 4.8 L 3.5 0"),
        'Z' => (6.5, "M 0 10 L 6.5 10 L 0 0 L 6.5 0"),
        '0' => (6.4, "a 3.2 5 3.2 5 0 360"),
        '1' => (3.0, "M 0 7.8 L 2.6 10 L 2.6 0"),
        '2' => (6.0, "a 3 7.1 2.9 2.9 160 -35 L 0 0 L 6 0"),
        '3' => (6.0, "M 0.4 10 L 5.6 10 L 2.6 6 A 2.8 3 3.1 3 95 -150"),
        '4' => (6.8, "M 5 0 L 5 10 L 0 3 L 6.8 3"),
        '5' => (6.0, "M 5.4 10 L 1 10 L 0.5 5.6 A 2.8 3.2 3.1 3.2 130 -150"),
        '6' => (6.2, "M 4.8 10 L 0.6 4.7 A 3.1 3.1 3.1 3.1 150 510"),
        '7' => (6.0, "M 0 10 L 6 10 L 2 0"),
        '8' => (6.0, "a 3 7.6 2.5 2.4 -90 270 A 3 2.6 3 2.6 90 450"),
        '9' => (6.2, "M 1.4 0 L 5.6 5.3 A 3.1 6.9 3.1 3.1 -30 330"),
        // Bigger than a dot of the pen, or 1.1 km is 11.
        '.' => (1.0, "M 0 0.1 L 1 0.1 L 1 0.9 L 0 0.9 L 0 0.1"),
        ',' => (0.6, "M 0.6 0.2 L 0 -0.9"),
        '-' => (3.6, "M 0 4.6 L 3.6 4.6"),
        '\'' | '’' => (0.0, "M 0 10 L 0 7.8"),
        ':' => (0.8, "M 0 1.6 L 0.8 1.6 L 0.8 2.2 L 0 2.2 M 0 6.4 L 0.8 6.4 L 0.8 7 L 0 7"),
        '/' => (4.5, "M 0 -0.9 L 4.5 10"),
        '%' => (8.1, "M 0.6 0 L 7.5 10 a 1.9 8 1.9 1.9 0 360 a 6.2 2 1.9 1.9 0 360"),
        _ => (SPACE - GAP, ""),
    }
}

/// How wide a line of lettering is, in units, with this much more than usual
/// between the letters.
pub fn width(text: &str, spread: f32) -> f32 {
    let caps = text.chars().flat_map(char::to_uppercase);
    caps.map(|c| letter(c).0 + GAP + spread).sum::<f32>() - GAP - spread
}

/// Every stroke of a line of lettering, from the left end of its foot.
pub fn write(text: &str, spread: f32, mut stroke: impl FnMut(Vec2, Vec2)) {
    let mut left = 0.0;
    for c in text.chars().flat_map(char::to_uppercase) {
        let (wide, how) = letter(c);
        draw(how, |a, b| stroke(a + Vec2::X * left, b + Vec2::X * left));
        left += wide + GAP + spread;
    }
}

fn draw(how: &str, mut stroke: impl FnMut(Vec2, Vec2)) {
    let mut words = how.split(' ');
    let mut pen: Option<Vec2> = None;
    while let Some(what) = words.next().filter(|w| !w.is_empty()) {
        let mut next = || words.next().and_then(|w| w.parse::<f32>().ok()).expect("a letter is spelt with numbers");
        match what {
            "M" => pen = Some(Vec2::new(next(), next())),
            "L" => {
                let to = Vec2::new(next(), next());
                if let Some(from) = pen {
                    stroke(from, to);
                }
                pen = Some(to);
            }
            _ => {
                let (middle, half) = (Vec2::new(next(), next()), Vec2::new(next(), next()));
                let (from, to) = (next().to_radians(), next().to_radians());
                if what == "a" {
                    pen = None;
                }
                let steps = ((to - from).abs() / 0.4).ceil() as usize;
                for k in 0..=steps {
                    let at = middle + half * Vec2::from_angle(from + (to - from) * k as f32 / steps as f32);
                    if let Some(from) = pen {
                        stroke(from, at);
                    }
                    pen = Some(at);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_on_the_map_can_be_spelt() {
        let world = tango_core::world::World::new(42);
        let places = world.places.iter().map(|p| p.name);
        let names = places.chain(world.plots.all.iter().map(|p| p.name)).chain(world.roads.iter().map(|r| r.name));
        for c in names.flat_map(str::chars).chain("0123456789%.-/".chars()).filter(|c| *c != ' ') {
            let c = c.to_ascii_uppercase();
            assert!(!letter(c).1.is_empty(), "no letter for {c:?}");
        }
    }

    #[test]
    fn letters_keep_to_their_own_width() {
        for c in ('A'..='Z').chain('0'..='9') {
            write(&c.to_string(), 0.0, |a, b| {
                for p in [a, b] {
                    assert!(p.x > -0.3 && p.x < letter(c).0 + 0.3 && p.y > -1.0 && p.y < 10.1, "{c} goes out to {p}");
                }
            });
        }
    }
}
