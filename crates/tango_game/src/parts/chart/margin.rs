// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What is drawn on the map while it is used: the way and its flags, the
//! rover if it is to be found, and round the edge the scale, north, what the
//! journey comes to and which button does what.
//!
//! Each says what it was drawn for, so that it is only drawn again when that
//! is no longer so.

use super::ink::{ALWAYS, Hand, Ink, On, colour};
use super::sheet::{INK, PAPER, on_the_map};
use crate::Play;
use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use tango_core::game::DAY;
use tango_core::journey::{Journey, SHEER, STEEP, Step};
use tango_core::tide;

type Drawn = Option<(String, Ink)>;

const EARTH: u32 = 0x7a4a28;
const WAY: u32 = 0x6a2c91;

/// The colour of a stretch by what it asks of the rover.
fn asks(step: &Step) -> u32 {
    match step.grade.abs() {
        _ if step.water => 0x1f6fb5,
        g if g >= SHEER => 0x7a0f1c,
        g if g >= STEEP => 0xd0342c,
        _ => WAY,
    }
}

pub fn way(play: &Play) -> Drawn {
    let steps = &play.chart.way.steps;
    if steps.is_empty() {
        return None;
    }
    let mut ink = Ink::default();
    let on = |s: &Step| On::Land(on_the_map(&play.game.world, s.at));
    for (wide, casing) in [(7.0, true), (3.6, false)] {
        for w in steps.windows(2) {
            let rgb = if casing { PAPER } else { asks(&w[1]) };
            ink.line(on(&w[0]), on(&w[1]), wide, 0.0, colour(rgb), ALWAYS);
        }
    }
    Some((play.chart.edition.to_string(), ink))
}

pub fn flags(play: &Play) -> Drawn {
    if play.chart.stops.is_empty() {
        return None;
    }
    let mut ink = Ink::default();
    let top = Vec2::Y * 24.0;
    for (k, stop) in play.chart.stops.iter().enumerate() {
        let on = On::Over(on_the_map(&play.game.world, *stop));
        for (more, rgb) in [(3.0, PAPER), (0.0, WAY)] {
            ink.stroke(on, Vec2::ZERO, top, 2.4 + more, colour(rgb), ALWAYS);
            ink.stroke(on, top, top, 19.0 + more, colour(rgb), ALWAYS);
        }
        let letter = char::from(b'A' + k as u8).to_string();
        ink.centred(on, top - Vec2::Y * 4.3, &letter, Hand::plain(8.6, PAPER));
    }
    Some((play.chart.edition.to_string(), ink))
}

pub fn rover(play: &Play) -> Drawn {
    if !play.chart.finds_rover {
        return None;
    }
    let (at, facing) = play.game.shown_rover();
    let nose = facing * Vec3::NEG_Z;
    let yaw = if play.chart.open { play.chart.now().yaw } else { play.chart.corner(&play.game.world, at.xz()).yaw };
    let turn = nose.x.atan2(-nose.z) - yaw;
    let what = format!("{:.1} {:.1} {turn:.2}", at.x, at.z);
    let mut ink = Ink::default();
    let on = On::Over(on_the_map(&play.game.world, at.xz()));
    let p = |x: f32, y: f32| Vec2::from_angle(-turn).rotate(Vec2::new(x, y));
    let arrow = [p(0.0, 10.0), p(6.5, -7.5), p(0.0, -4.0), p(-6.5, -7.5), p(0.0, 10.0)];
    for (wide, rgb) in [(8.5, PAPER), (4.5, 0x0f7f86)] {
        for side in arrow.windows(2) {
            ink.stroke(on, side[0], side[1], wide, colour(rgb), ALWAYS);
        }
        ink.stroke(on, arrow[0], arrow[2], wide, colour(rgb), ALWAYS);
    }
    Some((what, ink))
}

/// Paper stuck on the glass: its lower left and upper right, off `on`.
fn card(ink: &mut Ink, on: On, lo: Vec2, hi: Vec2) {
    const ROUND: f32 = 7.0;
    for (more, rgb) in [(1.4, INK), (0.0, PAPER)] {
        let (a, b) = (lo + ROUND, hi - ROUND);
        // Close enough together that the edge is straight.
        let rows = ((b.y - a.y) / 2.0).ceil().max(1.0) as usize;
        for k in 0..=rows {
            let y = a.y + (b.y - a.y) * k as f32 / rows as f32;
            ink.stroke(on, Vec2::new(a.x, y), Vec2::new(b.x, y), (ROUND + more) * 2.0, colour(rgb), ALWAYS);
        }
    }
}

fn metres(m: f32) -> String {
    if m < 995.0 { format!("{:.0} m", (m / 10.0).round() * 10.0) } else { format!("{:.1} km", m / 1000.0) }
}

/// The text in lines no wider than this.
fn lines(text: &str, hand: Hand, wide: f32) -> Vec<String> {
    let mut all: Vec<String> = vec![String::new()];
    for word in text.split_whitespace() {
        let last = all.last_mut().expect("there is always a line");
        let longer = if last.is_empty() { word.to_owned() } else { format!("{last} {word}") };
        if last.is_empty() || hand.width(&longer) <= wide { *last = longer } else { all.push(word.to_owned()) }
    }
    all
}

pub fn margin(play: &Play) -> Drawn {
    let chart = &play.chart;
    let mut ink = Ink::default();
    if !chart.open {
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|c| On::Glass(c.into()));
        for (wide, rgb) in [(9.0, INK), (6.0, PAPER)] {
            for side in corners.windows(2) {
                ink.line(side[0], side[1], wide, 0.0, colour(rgb), ALWAYS);
            }
        }
        let yaw = chart.corner(&play.game.world, Vec2::ZERO).yaw;
        north(&mut ink, On::Glass(Vec2::ONE), Vec2::new(-24.0, -26.0), 13.0, yaw);
        return Some((format!("folded {yaw:.2}"), ink));
    }
    let pose = chart.now();
    let aspect = chart.glass.x / chart.glass.y;
    let place = chart.place(&play.game.world, aspect);
    let bar = scale(pose.metres());
    let sea = sea(&chart.way, play.game.clock);
    let what = format!(
        "{} {} {:.2} {:.0} {} {place:?} {} {} {aspect:.3} {sea:?}",
        chart.edition, chart.by_pad, pose.yaw, bar.0 / pose.metres(), rules(pose.metres()), chart.finds_rover, chart.pointer.is_none()
    );

    let corner = |x: f32, y: f32| On::Glass(Vec2::new(x, y));
    // Top left: what this is.
    let title = Hand { spread: 3.0, ..Hand::plain(14.0, INK) };
    let small = Hand { spread: 0.6, ..Hand::plain(6.6, EARTH) };
    let contours = format!("Contours every {} m", rules(pose.metres()));
    card(&mut ink, corner(-1.0, 1.0), Vec2::new(18.0, -74.0), Vec2::new(46.0 + title.width("Isle of Tango"), -18.0));
    ink.write(corner(-1.0, 1.0), Vec2::new(32.0, -45.0), "Isle of Tango", title);
    ink.write(corner(-1.0, 1.0), Vec2::new(32.0, -62.0), &contours, small);
    north(&mut ink, corner(1.0, 1.0), Vec2::new(-46.0, -48.0), 24.0, pose.yaw);

    // Bottom left: how far is far, and over it whatever is pointed at.
    let foot = corner(-1.0, -1.0);
    let long = bar.0 / pose.metres();
    card(&mut ink, foot, Vec2::new(18.0, 18.0), Vec2::new(46.0 + long.max(60.0), 52.0));
    for (a, b, rgb) in [(0.0, 1.0, INK), (0.5, 0.99, PAPER)] {
        ink.stroke(foot, Vec2::new(32.0 + long * a, 28.0), Vec2::new(32.0 + long * b, 28.0), if rgb == INK { 5.0 } else { 2.4 }, colour(rgb), ALWAYS);
    }
    ink.write(foot, Vec2::new(32.0, 37.0), &bar.1, Hand { ink: INK, ..small });
    if let Some(place) = place.map(|k| &play.game.world.places[k]) {
        let text = Hand::plain(6.4, INK);
        let note = lines(place.note, text, 300.0);
        let high = note.len() as f32 * 13.0;
        card(&mut ink, foot, Vec2::new(18.0, 64.0), Vec2::new(346.0, 64.0 + high + 40.0));
        ink.write(foot, Vec2::new(32.0, 64.0 + high + 17.0), place.name, Hand::plain(10.0, EARTH));
        for (k, line) in note.iter().enumerate() {
            ink.write(foot, Vec2::new(32.0, 64.0 + high - 2.0 - k as f32 * 13.0), line, text);
        }
    }

    journey(&mut ink, corner(1.0, -1.0), &chart.way, chart.stops.len(), sea);
    hints(&mut ink, corner(0.0, -1.0), chart.by_pad, chart.finds_rover, chart.stops.is_empty());
    // Without a pointer it is the middle that is meant.
    if chart.pointer.is_none() {
        for (wide, rgb) in [(5.0, PAPER), (2.0, INK)] {
            for way in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
                ink.stroke(corner(0.0, 0.0), way * 6.0, way * 15.0, wide, colour(rgb), ALWAYS);
            }
        }
    }
    Some((what, ink))
}

/// How far apart the closest contours are from here (`relief.wgsl`), m.
fn rules(metres: f32) -> u32 {
    if metres < 0.6 { 2 } else if metres < 3.4 { 10 } else { 50 }
}

/// A round number of metres that makes a bar of a handy length.
fn scale(per_pixel: f32) -> (f32, String) {
    let most = per_pixel * 190.0;
    let ten = 10f32.powf(most.log10().floor());
    let m = [5.0, 2.0, 1.0].map(|k| k * ten).into_iter().find(|m| *m <= most).unwrap_or(ten);
    (m, if m < 1000.0 { format!("{m:.0} m") } else { format!("{:.0} km", m / 1000.0) })
}

fn north(ink: &mut Ink, on: On, at: Vec2, size: f32, yaw: f32) {
    let p = |x: f32, y: f32| at + Vec2::from_angle(yaw).rotate(Vec2::new(x, y)) * size;
    ink.stroke(on, at, at, size * 2.35, colour(INK), ALWAYS);
    ink.stroke(on, at, at, size * 2.35 - 3.0, colour(PAPER), ALWAYS);
    for (tip, rgb) in [(0.45, 0xc2372c), (-0.8, INK)] {
        for x in [-0.2, -0.1, 0.0, 0.1, 0.2] {
            ink.stroke(on, p(x, -0.15), p(0.0, tip), size * 0.1, colour(rgb), ALWAYS);
        }
    }
    let n = Hand::plain(size * 0.36, INK);
    ink.centred(on, p(0.0, 0.76) - Vec2::Y * n.cap * 0.5, "N", n);
}

/// What the sea has to say about a journey: when it is off the lowest of it,
/// or when it next will be.
fn sea(way: &Journey, clock: f64) -> Option<String> {
    if way.crosses_lake || way.lowest <= -tide::RANGE {
        return Some("Through water".to_owned());
    }
    if way.lowest >= 0.0 {
        return None;
    }
    let (from, to) = tide::bare(clock, way.lowest);
    let (until, what) = if from <= clock { (to, "Clear of the tide until") } else { (from, "Under the tide until") };
    let minute = (until.rem_euclid(DAY) / 60.0) as u32;
    Some(format!("{what} {}:{:02}", minute / 60, minute % 60))
}

/// What the journey comes to, and its ups and downs from the side.
fn journey(ink: &mut Ink, on: On, way: &Journey, stops: usize, sea: Option<String>) {
    const WIDE: f32 = 316.0;
    const HIGH: f32 = 62.0;
    let left = -18.0 - WIDE - 28.0;
    let small = Hand { spread: 0.3, ..Hand::plain(6.8, INK) };
    let (Some(first), true) = (way.steps.first(), way.metres > 1.0) else {
        if stops == 1 {
            card(ink, on, Vec2::new(left, 18.0), Vec2::new(-18.0, 52.0));
            ink.write(on, Vec2::new(left + 14.0, 31.5), "One flag in. Now where to?", small);
        }
        return;
    };
    // What to look out for, if there is anything.
    let mut beware = Vec::new();
    if way.rough > 25.0 {
        beware.push(format!("{} off the road", metres(way.rough)));
    }
    beware.extend(sea);
    let more = if beware.is_empty() { 0.0 } else { 16.0 };
    card(ink, on, Vec2::new(left, 18.0), Vec2::new(-18.0, 18.0 + HIGH + 66.0 + more));
    let top = 18.0 + HIGH + 42.0 + more;
    ink.write(on, Vec2::new(left + 14.0, top), &metres(way.metres), Hand::plain(12.0, WAY));
    let sums = format!("Up {:.0} m  Down {:.0} m  Steepest {:.0}%", way.up, way.down, way.steepest * 100.0);
    ink.write(on, Vec2::new(left + 14.0, top - 18.0), &sums, small);
    if !beware.is_empty() {
        ink.write(on, Vec2::new(left + 14.0, top - 34.0), &beware.join(".  "), Hand { ink: 0xb02a24, ..small });
    }
    let (lo, hi) = way.steps.iter().fold((first.height, first.height), |(lo, hi), s| (lo.min(s.height), hi.max(s.height)));
    // Flat ground is to look flat.
    let tall = (hi - lo).max(way.metres * 0.04).max(5.0);
    let foot = Vec2::new(left + 14.0, 30.0);
    let columns = (WIDE / 2.0) as usize;
    for k in 0..=columns {
        let step = &way.steps[k * (way.steps.len() - 1) / columns];
        let x = WIDE * k as f32 / columns as f32;
        let up = foot + Vec2::new(x, 3.0 + (step.height - lo) / tall * (HIGH - 10.0));
        ink.stroke(on, foot + Vec2::X * x, up, 2.2, colour(asks(step)), ALWAYS);
    }
}

fn hints(ink: &mut Ink, on: On, by_pad: bool, found: bool, unplanned: bool) {
    let find = if found { "hide rover" } else { "find rover" };
    let mut all = if by_pad {
        vec![("L stick", "move"), ("RT LT", "zoom"), ("R stick", "turn"), ("A", "flag"), ("X", "take back"), ("Up", find), ("B", "close")]
    } else {
        vec![("Drag", "move"), ("Wheel", "zoom"), ("Right drag", "turn"), ("Click", "flag"), ("X", "take back"), ("G", find), ("M", "close")]
    };
    if unplanned {
        all.retain(|h| h.0 != "X");
    }
    let key = Hand::plain(6.8, EARTH);
    let what = Hand::plain(6.8, INK);
    const NEXT: f32 = 6.0;
    const APART: f32 = 17.0;
    let wide = all.iter().map(|h| key.width(h.0) + NEXT + what.width(h.1) + APART).sum::<f32>() - APART;
    card(ink, on, Vec2::new(-wide * 0.5 - 16.0, 18.0), Vec2::new(wide * 0.5 + 16.0, 46.0));
    let mut x = -wide * 0.5;
    for (k, w) in all {
        ink.write(on, Vec2::new(x, 28.5), k, Hand { ink: 0xb4531f, ..key });
        x += key.width(k) + NEXT;
        ink.write(on, Vec2::new(x, 28.5), w, what);
        x += what.width(w) + APART;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_tide_does_not_clear_a_lake() {
        let mut way = Journey { lowest: -0.95, ..default() };
        let high = tide::high(0);
        let low = high + tide::TURN / 2.0;
        assert!(sea(&way, high).unwrap().starts_with("Under the tide"));
        assert!(sea(&way, low).unwrap().starts_with("Clear of the tide"));
        way.crosses_lake = true;
        assert_eq!(sea(&way, low).as_deref(), Some("Through water"));
    }

    #[test]
    fn the_scale_is_a_round_number_that_fits() {
        for span in [90.0, 400.0, 1700.0, 4600.0] {
            let (m, _) = scale(span / 900.0);
            assert!((60.0..=191.0).contains(&(m / (span / 900.0))), "{m} m over {span}");
        }
        assert_eq!(scale(2.0).1, "200 m");
    }

    #[test]
    fn a_note_is_broken_between_words() {
        let hand = Hand::plain(6.4, INK);
        let text = "The crook of the bay, where the swell gives up and the kelp lies flat.";
        let all = lines(text, hand, 150.0);
        assert!(all.len() > 2 && all.iter().all(|l| hand.width(l) <= 150.0));
        assert_eq!(all.join(" "), text);
    }
}
