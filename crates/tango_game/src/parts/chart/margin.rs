// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What goes on the map after it is printed: roads that come and go with the
//! tide and with the boards somebody lays, what the driver has learned, the
//! way they mean to go and what is in it, the rover, and round the edge the
//! scale, north and which button does what.
//!
//! Each says what it was drawn for, so that it is only drawn again when that
//! is no longer so.

use super::ink::{ALWAYS, Hand, Ink, On, colour};
use super::sheet::{INK, PAPER, on_the_map};
use crate::Play;
use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use tango_core::game::DAY;
use tango_core::island::nab::Bridge;
use tango_core::journey::Snag;
use tango_core::tide;
use tango_core::world::Surface;

type Drawn = Option<(String, Ink)>;

const EARTH: u32 = 0x7a4a28;
const PENCIL: u32 = 0x4b3a8f;
const WARNING: u32 = 0xc02a22;
const WATER: u32 = 0x2d5f74;
const PENNANT: u32 = 0xe2661c;

/// The Strand as the sea leaves it, and the bridge as far as it goes.
pub fn comes_and_goes(play: &Play) -> Drawn {
    let world = &play.game.world;
    let sands = || world.roads.iter().filter(|r| r.kind == Surface::Sand).flat_map(|r| r.pts.windows(2));
    let under = |leg: &[Vec3]| leg[0].y.min(leg[1].y) < world.tide();
    let bridge = Bridge::of(world);
    let what = format!("{} {:?}", sands().filter(|leg| under(leg)).count(), bridge.map(|b| b.short(world)));
    let mut ink = Ink::default();
    for leg in sands().step_by(2) {
        let on = [0, 1].map(|k| On::Land(on_the_map(world, leg[k].xz())));
        ink.line(on[0], on[1], 2.0, 1.6, colour(if under(leg) { 0x7fb0bd } else { 0x6b4a30 }), ALWAYS);
    }
    if let Some(b) = bridge {
        let (from, to) = b.hole();
        let on = |s: f32| On::Land(b.at(s, 0.0, 0.0) * Vec3::new(1.0, super::view::TALLER, 1.0) + Vec3::Y * 2.0);
        // The gap is longer on paper, or nobody would see it.
        let ends = if b.short(world) == 0 { vec![(0.0, b.long)] } else { vec![(0.0, from - 6.0), (to + 6.0, b.long)] };
        for (wide, rgb) in [(5.0, 0x5b4636), (2.4, 0xf7ecd0)] {
            for (a, z) in &ends {
                ink.line(on(*a), on(*z), wide, 0.0, colour(rgb), ALWAYS);
            }
        }
    }
    Some((what, ink))
}

/// The names that have been learned, a ring for whatever else is there, and
/// the pennants that have been seen.
pub fn written(play: &Play) -> Drawn {
    let (world, atlas) = (&play.game.world, &play.game.atlas);
    let halo = Some(PAPER);
    let mut ink = Ink::default();
    for place in &world.places {
        let on = On::Over(on_the_map(world, place.pos));
        // From far off the village's own name stands for what is in it.
        let inside = place.pos.distance(tango_core::island::village().1) < 230.0;
        let shows = [0.0, if inside { 0.82 } else { 7.0 }];
        let known = atlas.knows(place.name);
        let rgb = if !known { EARTH } else if world.height(place.pos.x, place.pos.y) < 6.0 { WATER } else { INK };
        let ring: Vec<Vec2> = (0..=12).map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 12.0) * 4.4).collect();
        for (wide, rgb) in [(5.4, PAPER), (if known { 2.2 } else { 1.3 }, rgb)] {
            for p in ring.windows(2) {
                ink.stroke(on, p[0], p[1], wide, colour(rgb), shows);
            }
            if known {
                ink.stroke(on, Vec2::ZERO, Vec2::ZERO, wide, colour(rgb), shows);
            }
        }
        if known {
            ink.write(on, Vec2::new(11.0, -4.2), place.name, Hand { halo, spread: 0.5, shows, ..Hand::plain(8.4, rgb) });
        }
    }
    for (top, been) in atlas.sighted(world) {
        let on = On::Over(on_the_map(world, top.xz()));
        let rgb = if been { 0x8d8578 } else { PENNANT };
        let pole = [Vec2::ZERO, Vec2::new(1.5, 17.0)];
        let fly = [pole[1], Vec2::new(12.0, 13.0), Vec2::new(1.0, 9.5)];
        for (more, rgb) in [(3.2, PAPER), (0.0, rgb)] {
            ink.stroke(on, pole[0], pole[1], 1.8 + more, colour(rgb), ALWAYS);
            for side in fly.windows(2) {
                ink.stroke(on, side[0], side[1], 2.0 + more, colour(rgb), ALWAYS);
            }
            // Coloured in until somebody has been to see.
            if !been {
                ink.stroke(on, Vec2::new(2.5, 13.2), Vec2::new(8.0, 13.0), 3.6 + more, colour(rgb), ALWAYS);
            }
        }
    }
    Some((atlas.learned().to_string(), ink))
}

pub fn way(play: &Play) -> Drawn {
    let steps = &play.chart.way.steps;
    if steps.is_empty() {
        return None;
    }
    let mut ink = Ink::default();
    let on = |p: Vec2| On::Land(on_the_map(&play.game.world, p) + Vec3::Y * 0.4);
    for (wide, casing) in [(7.0, true), (3.4, false)] {
        for w in steps.windows(2) {
            let rgb = if casing { PAPER } else if w[1].snag().is_some() { WARNING } else { PENCIL };
            ink.line(on(w[0].at), on(w[1].at), wide, 0.0, colour(rgb), ALWAYS);
        }
    }
    Some((play.chart.edition.to_string(), ink))
}

fn hour(clock: f64) -> String {
    let minute = (clock.rem_euclid(DAY) / 60.0) as u32;
    format!("{}:{:02}", minute / 60, minute % 60)
}

fn says(snag: Snag, clock: f64) -> String {
    match snag {
        Snag::Ford(deep) => format!("Ford {deep:.1} m deep"),
        Snag::Water => "Open water".to_owned(),
        Snag::Bridge(1) => "1 board missing".to_owned(),
        Snag::Bridge(short) => format!("{short} boards missing"),
        Snag::Steep(grade) => format!("{:.0}% slope", grade * 100.0),
        Snag::Tide(height) => match tide::bare(clock, height) {
            (from, to) if from <= clock => format!("Dry until {}", hour(to)),
            (from, _) => format!("Under water until {}", hour(from)),
        },
    }
}

fn distance(m: f32) -> String {
    if m < 995.0 { format!("{:.0} m", (m / 10.0).round() * 10.0) } else { format!("{:.1} km", m / 1000.0) }
}

/// A cross at every stop, how far it comes to at the last of them, and what is
/// in the way where it is in the way.
pub fn stops(play: &Play) -> Drawn {
    let (game, chart) = (&play.game, &play.chart);
    let last = game.atlas.stops.last()?;
    let mut notes: Vec<(Vec2, String, u32)> = chart.way.snags().into_iter().map(|(at, snag)| (at, says(snag, game.clock), WARNING)).collect();
    notes.push((*last, format!("{}, up {:.0} m", distance(chart.way.metres), chart.way.up), PENCIL));
    let mut ink = Ink::default();
    let on = |p: Vec2| On::Over(on_the_map(&game.world, p));
    for (at, text, rgb) in &notes {
        // Names go beside the mark, trouble under it and the distance over it.
        let off = if *rgb == WARNING { -24.0 } else { 15.0 };
        ink.centred(on(*at), Vec2::new(0.0, off), text, Hand { halo: Some(PAPER), ..Hand::plain(8.2, *rgb) });
        if *rgb == WARNING {
            for (wide, rgb) in [(9.0, PAPER), (6.0, WARNING)] {
                ink.stroke(on(*at), Vec2::ZERO, Vec2::ZERO, wide, colour(rgb), ALWAYS);
            }
        }
    }
    for stop in &game.atlas.stops {
        for (wide, rgb) in [(7.5, PAPER), (3.6, PENCIL)] {
            for (a, b) in [((-7.0, -6.0), (7.5, 7.0)), ((-6.5, 7.0), (7.0, -7.0))] {
                ink.stroke(on(*stop), a.into(), b.into(), wide, colour(rgb), ALWAYS);
            }
        }
    }
    let what = notes.iter().fold(format!("{}", chart.edition), |all, n| all + &n.1);
    Some((what, ink))
}

pub fn rover(play: &Play) -> Drawn {
    let (at, facing) = play.game.shown_rover();
    let nose = facing * Vec3::NEG_Z;
    let yaw = if play.chart.open { play.chart.now().yaw } else { play.chart.corner(&play.game.world, at.xz()).yaw };
    let turn = nose.x.atan2(-nose.z) - yaw;
    let what = format!("{:.1} {:.1} {turn:.2}", at.x, at.z);
    let mut ink = Ink::default();
    let on = On::Over(on_the_map(&play.game.world, at.xz()));
    let p = |x: f32, y: f32| Vec2::from_angle(-turn).rotate(Vec2::new(x, y));
    let arrow = [p(0.0, 10.0), p(6.5, -7.5), p(0.0, -4.0), p(-6.5, -7.5), p(0.0, 10.0)];
    for (wide, rgb) in [(9.0, PAPER), (5.0, 0x0f7f86)] {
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
    let bar = scale(pose.metres());
    let long = bar.0 / pose.metres();
    let planned = !play.game.atlas.stops.is_empty();
    let what = format!("{} {:.2} {long:.0} {planned} {}", chart.by_pad, pose.yaw, chart.pointer.is_none());

    let corner = |x: f32, y: f32| On::Glass(Vec2::new(x, y));
    let title = Hand { spread: 4.0, halo: Some(PAPER), ..Hand::plain(15.0, INK) };
    ink.write(corner(-1.0, 1.0), Vec2::new(34.0, -50.0), "Isle of Tango", title);
    for y in [-60.0, -64.0] {
        ink.stroke(corner(-1.0, 1.0), Vec2::new(34.0, y), Vec2::new(34.0 + title.width("Isle of Tango"), y), 1.4, colour(INK), ALWAYS);
    }
    north(&mut ink, corner(1.0, 1.0), Vec2::new(-46.0, -48.0), 24.0, pose.yaw);

    // How far is far.
    let foot = corner(-1.0, -1.0);
    for (a, b, rgb) in [(0.0, 1.0, INK), (0.5, 0.99, PAPER)] {
        ink.stroke(foot, Vec2::new(34.0 + long * a, 28.0), Vec2::new(34.0 + long * b, 28.0), if rgb == INK { 5.0 } else { 2.4 }, colour(rgb), ALWAYS);
    }
    ink.write(foot, Vec2::new(34.0, 38.0), &bar.1, Hand { halo: Some(PAPER), ..Hand::plain(7.0, INK) });

    hints(&mut ink, corner(0.0, -1.0), chart.by_pad, planned);
    // Without a pointer it is the middle that is meant.
    if chart.pointer.is_none() {
        for (wide, rgb) in [(5.0, PAPER), (2.0, INK)] {
            for way in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
                ink.stroke(corner(0.0, 0.0), way * 7.0, way * 16.0, wide, colour(rgb), ALWAYS);
            }
        }
    }
    Some((what, ink))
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

fn hints(ink: &mut Ink, on: On, by_pad: bool, planned: bool) {
    let mut all = if by_pad {
        vec![("L stick", "move"), ("RT LT", "zoom"), ("R stick", "turn"), ("A", "mark a stop"), ("X", "rub out"), ("Y", "keep in the corner"), ("B", "close")]
    } else {
        vec![("Drag", "move"), ("Wheel", "zoom"), ("Right drag", "turn"), ("Click", "mark a stop"), ("X", "rub out"), ("Tab", "keep in the corner"), ("M", "close")]
    };
    if !planned {
        all.retain(|h| h.0 != "X");
    }
    let key = Hand::plain(6.8, 0xb4531f);
    let what = Hand::plain(6.8, INK);
    const NEXT: f32 = 6.0;
    const APART: f32 = 17.0;
    let wide = all.iter().map(|h| key.width(h.0) + NEXT + what.width(h.1) + APART).sum::<f32>() - APART;
    card(ink, on, Vec2::new(-wide * 0.5 - 16.0, 18.0), Vec2::new(wide * 0.5 + 16.0, 46.0));
    let mut x = -wide * 0.5;
    for (k, w) in all {
        ink.write(on, Vec2::new(x, 28.5), k, key);
        x += key.width(k) + NEXT;
        ink.write(on, Vec2::new(x, 28.5), w, what);
        x += what.width(w) + APART;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tide_is_told_by_the_clock() {
        let high = tide::high(0);
        assert!(says(Snag::Tide(-0.95), high).starts_with("Under water until"));
        assert!(says(Snag::Tide(-0.95), high + tide::TURN / 2.0).starts_with("Dry until"));
    }

    #[test]
    fn the_scale_is_a_round_number_that_fits() {
        for span in [90.0, 400.0, 1700.0, 4600.0] {
            let (m, _) = scale(span / 900.0);
            assert!((60.0..=191.0).contains(&(m / (span / 900.0))), "{m} m over {span}");
        }
        assert_eq!(scale(2.0).1, "200 m");
    }
}
