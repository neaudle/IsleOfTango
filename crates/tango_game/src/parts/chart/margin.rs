// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What goes on the map after it is printed: roads that come and go with the
//! tide and with the boards somebody lays, what the driver has learned, the
//! stops they have marked, the rover, and round the edge the scale, north,
//! which button does what and the notebook.
//!
//! Each says what it was drawn for, so that it is only drawn again when that
//! is no longer so.

use super::ink::{ALWAYS, Hand, Ink, On, colour};
use super::sheet::{INK, PAPER, on_the_map};
use crate::Play;
use crate::binds::Act;
use crate::pad::Btn;
use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use tango_core::island::nab::Bridge;
use tango_core::world::Surface;

use super::view::Pose;

type Hints = Vec<(String, &'static str)>;
type Notes = Vec<(String, String, bool)>;

/// Compare what the player would see before laying out lettering or building strokes.
#[derive(PartialEq)]
pub(super) enum Layer {
    Crossing { submerged: usize, missing: Option<usize> },
    Places(Vec<bool>),
    Stops(Vec<(OnMap, u32)>),
    Rover { position: Option<Vec2>, turn: f32 },
    Compass(f32),
    Border { yaw: f32, long: f32, label: String, keys: Hints, cross: bool },
    Notebook(Notes),
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum OnMap {
    Cross(Vec3),
    Tip(Vec2),
}

impl Layer {
    pub fn draw(&self, play: &Play) -> Ink {
        match self {
            Self::Crossing { .. } => draw_crossing(play),
            Self::Places(known) => draw_places(play, known),
            Self::Stops(points) => draw_stops(points),
            Self::Rover { position, turn } => draw_rover(play, *position, *turn),
            Self::Compass(yaw) => compass(*yaw),
            Self::Border { yaw, long, label, keys, cross } => border(*yaw, *long, label, keys, *cross),
            Self::Notebook(notes) => draw_notes(notes),
        }
    }
}

const EARTH: u32 = 0x7a4a28;
const PENCIL: u32 = 0x4b3a8f;
const WATER: u32 = 0x2d5f74;

/// The Strand as the sea leaves it, and the bridge as far as it goes.
fn sands(world: &tango_core::world::World) -> impl Iterator<Item = &[Vec3]> {
    world.roads.iter().filter(|r| r.kind == Surface::Sand).flat_map(|r| r.pts.windows(2)).step_by(2)
}

fn submerged(leg: &[Vec3], tide: f32) -> bool {
    leg[0].y.min(leg[1].y) < tide
}

pub(super) fn comes_and_goes(play: &Play, _: Pose) -> Option<Layer> {
    let world = &play.game.world;
    let tide = world.tide();
    Some(Layer::Crossing {
        submerged: sands(world).filter(|leg| submerged(leg, tide)).count(),
        missing: Bridge::of(world).map(|b| b.short(world)),
    })
}

fn draw_crossing(play: &Play) -> Ink {
    let world = &play.game.world;
    let mut ink = Ink::default();
    for leg in sands(world) {
        let on = [0, 1].map(|k| On::Land(on_the_map(world, leg[k].xz())));
        ink.line(on[0], on[1], 2.0, 1.6, colour(if submerged(leg, world.tide()) { 0x7fb0bd } else { 0x6b4a30 }), ALWAYS);
    }
    if let Some(b) = Bridge::of(world) {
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
    ink
}

/// From far off the village's own name stands for what is in it.
pub(super) fn ring_limit(at: Vec2) -> f32 {
    if at.distance(tango_core::island::village().1) < 230.0 { 0.82 } else { 7.0 }
}

/// The names that have been learned, and a ring for every other place.
pub(super) fn written(play: &Play, _: Pose) -> Option<Layer> {
    Some(Layer::Places(play.game.world.places.iter().map(|p| play.game.atlas.knows(p.name)).collect()))
}

fn draw_places(play: &Play, known: &[bool]) -> Ink {
    let world = &play.game.world;
    let halo = Some(PAPER);
    let mut ink = Ink::default();
    for (place, &known) in world.places.iter().zip(known) {
        let on = On::Over(on_the_map(world, place.pos));
        let shows = [0.0, ring_limit(place.pos)];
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
    ink
}

/// Project with the folded sheet's own tilt and relief. Clip before dividing
/// by depth so even a stop behind the map camera points to the right edge.
fn edge(local: Vec3) -> Option<Vec2> {
    let half = super::FOLDED * 0.5;
    let per_pixel = -local.z * (super::view::FOV * 0.5).tan() / half.y;
    let at = local.truncate();
    if at.abs().cmple((half - 13.0) * per_pixel).all() {
        return None;
    }
    let extent = (at.abs() / (half - 9.0)).max_element();
    (extent > 0.0).then(|| (at / extent).round())
}

/// A cross at every stop. The way there is the driver's to find.
pub(super) fn stops(play: &Play, pose: Pose) -> Option<Layer> {
    let stops = &play.game.atlas.stops;
    let patch = play.game.berry_ride().map(|(_, to)| to);
    if stops.is_empty() && patch.is_none() {
        return None;
    }
    let eye = (!play.chart.open).then(|| pose.eye());
    let points = stops.iter().chain(patch.iter()).enumerate().map(|(index, stop)| {
        let pencil = if index == stops.len() { 0xd45120 } else { PENCIL };
        let point = on_the_map(&play.game.world, *stop);
        let tip = eye.and_then(|eye| edge(eye.rotation.inverse() * (point - eye.translation)));
        (tip.map_or(OnMap::Cross(point), OnMap::Tip), pencil)
    }).collect();
    Some(Layer::Stops(points))
}

fn draw_stops(points: &[(OnMap, u32)]) -> Ink {
    let mut ink = Ink::default();
    for &(mark, pencil) in points {
        if let OnMap::Tip(tip) = mark {
            let out = tip.normalize();
            for (wide, rgb) in [(7.5, PAPER), (3.6, pencil)] {
                for side in [-6.5, 6.5] {
                    let wing = tip - out * 8.0 + out.perp() * side;
                    ink.stroke(On::Glass(Vec2::ZERO), wing, tip, wide, colour(rgb), ALWAYS);
                }
            }
        } else if let OnMap::Cross(point) = mark {
            let on = On::Over(point);
            for (wide, rgb) in [(7.5, PAPER), (3.6, pencil)] {
                for (a, b) in [((-7.0, -6.0), (7.5, 7.0)), ((-6.5, 7.0), (7.0, -7.0))] {
                    ink.stroke(on, a.into(), b.into(), wide, colour(rgb), ALWAYS);
                }
            }
        }
    }
    ink
}

pub(super) fn rover(play: &Play, pose: Pose) -> Option<Layer> {
    let (at, facing) = play.game.shown_rover();
    let nose = facing * Vec3::NEG_Z;
    let turn = nose.x.atan2(-nose.z) - pose.yaw;
    // The folded sheet moves under a fixed arrow. Only steering changes its shape.
    Some(Layer::Rover {
        position: play.chart.open.then_some(at.xz()),
        turn: (turn * 100.).round() / 100.,
    })
}

fn draw_rover(play: &Play, position: Option<Vec2>, turn: f32) -> Ink {
    let mut ink = Ink::default();
    let on = position.map_or(On::Glass(Vec2::ZERO), |at| On::Over(on_the_map(&play.game.world, at)));
    let p = |x: f32, y: f32| Vec2::from_angle(-turn).rotate(Vec2::new(x, y));
    let arrow = [p(0.0, 10.0), p(6.5, -7.5), p(0.0, -4.0), p(-6.5, -7.5), p(0.0, 10.0)];
    for (wide, rgb) in [(9.0, PAPER), (5.0, 0x0f7f86)] {
        for side in arrow.windows(2) {
            ink.stroke(on, side[0], side[1], wide, colour(rgb), ALWAYS);
        }
        ink.stroke(on, arrow[0], arrow[2], wide, colour(rgb), ALWAYS);
    }
    ink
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

pub(super) fn margin(play: &Play, pose: Pose) -> Option<Layer> {
    if !play.chart.open {
        return Some(Layer::Compass(pose.yaw));
    }
    let (metres, label) = scale(pose.metres());
    Some(Layer::Border {
        yaw: (pose.yaw * 100.).round() / 100.,
        long: (metres / pose.metres()).round(),
        label,
        keys: hints(play, !play.game.atlas.stops.is_empty()),
        cross: play.chart.pointer.is_none(),
    })
}

fn compass(yaw: f32) -> Ink {
    let mut ink = Ink::default();
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|c| On::Glass(c.into()));
    for (wide, rgb) in [(9.0, INK), (6.0, PAPER)] {
        for side in corners.windows(2) {
            ink.line(side[0], side[1], wide, 0.0, colour(rgb), ALWAYS);
        }
    }
    north(&mut ink, On::Glass(Vec2::ONE), Vec2::new(-39.0, -39.0), 13.0, yaw);
    ink
}

fn border(yaw: f32, long: f32, label: &str, all: &Hints, cross: bool) -> Ink {
    let mut ink = Ink::default();
    let corner = |x: f32, y: f32| On::Glass(Vec2::new(x, y));
    let title = Hand { spread: 4.0, halo: Some(PAPER), ..Hand::plain(15.0, INK) };
    ink.write(corner(-1.0, 1.0), Vec2::new(34.0, -50.0), "Isle of Tango", title);
    for y in [-60.0, -64.0] {
        ink.stroke(corner(-1.0, 1.0), Vec2::new(34.0, y), Vec2::new(34.0 + title.width("Isle of Tango"), y), 1.4, colour(INK), ALWAYS);
    }
    north(&mut ink, corner(1.0, 1.0), Vec2::new(-46.0, -48.0), 24.0, yaw);

    // How far is far.
    let foot = corner(-1.0, -1.0);
    for (a, b, rgb) in [(0.0, 1.0, INK), (0.5, 0.99, PAPER)] {
        ink.stroke(foot, Vec2::new(34.0 + long * a, 28.0), Vec2::new(34.0 + long * b, 28.0), if rgb == INK { 5.0 } else { 2.4 }, colour(rgb), ALWAYS);
    }
    ink.write(foot, Vec2::new(34.0, 38.0), label, Hand { halo: Some(PAPER), ..Hand::plain(7.0, INK) });

    line_up(&mut ink, corner(0.0, -1.0), all);
    // Without a pointer it is the middle that is meant.
    if cross {
        for (wide, rgb) in [(5.0, PAPER), (2.0, INK)] {
            for way in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
                ink.stroke(corner(0.0, 0.0), way * 7.0, way * 16.0, wide, colour(rgb), ALWAYS);
            }
        }
    }
    ink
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

/// Which key does what, as the player has them.
fn hints(play: &Play, planned: bool) -> Vec<(String, &'static str)> {
    let (by_pad, family) = (play.chart.by_pad, play.menu.family);
    let key = |act| {
        let name = play.menu.binds.first(act, by_pad, family);
        // Only the short ones on a controller are printed in capitals.
        if name.len() < 3 { name } else { name[..1].to_owned() + &name[1..].to_lowercase() }
    };
    let fixed = |button: Btn| button.name(family).to_owned();
    let mut all = if by_pad {
        vec![
            ("L stick".into(), "move"),
            (format!("{} {}", key(Act::Nearer), key(Act::Further)), "zoom"),
            ("R stick".into(), "turn"),
            (key(Act::Mark), "mark a stop"),
            (fixed(Btn::Y), "keep in the corner"),
            (fixed(Btn::B), "close"),
        ]
    } else {
        vec![
            ("Drag".into(), "move"),
            ("Wheel".into(), "zoom"),
            ("Right drag".into(), "turn"),
            ("Click".into(), "mark a stop"),
            (key(Act::Corner), "keep in the corner"),
            (key(Act::Chart), "close"),
        ]
    };
    if planned {
        all.insert(4, (key(Act::Rub), "rub out"));
    }
    all
}

/// What the driver has been told, on a page of its own beside the map. What is seen to is crossed off.
pub(super) fn notebook(play: &Play, _: Pose) -> Option<Layer> {
    if !play.chart.open {
        return None;
    }
    let notes = play.game.notebook();
    (!notes.is_empty()).then_some(Layer::Notebook(notes))
}

fn draw_notes(notes: &Notes) -> Ink {
    /// As many as there is room for under the title.
    const MOST: usize = 7;
    const WIDE: f32 = 330.0;
    const LEFT: f32 = 48.0;
    const TOP: f32 = -98.0;
    const LINE: f32 = 17.0;
    let corner = On::Glass(Vec2::new(-1.0, 1.0));
    let (head, body, faint) = (Hand::plain(9.0, 0xb4531f), Hand::plain(8.2, INK), Hand::plain(8.2, 0x8d8370));
    let mut rows: Vec<(f32, String, Hand, bool)> = Vec::new();
    let mut y = TOP;
    for (title, rest, done) in notes.iter().take(MOST).cloned() {
        rows.push((y, title, if done { Hand { ink: faint.ink, ..head } } else { head }, done));
        y -= LINE;
        for line in broken(&rest, body, WIDE) {
            rows.push((y, line, if done { faint } else { body }, false));
            y -= LINE;
        }
        y -= 8.0;
    }
    let mut ink = Ink::default();
    card(&mut ink, corner, Vec2::new(LEFT - 12.0, y + 11.0), Vec2::new(LEFT + WIDE + 12.0, TOP + 18.0));
    for (y, text, hand, over) in rows {
        ink.write(corner, Vec2::new(LEFT, y), &text, hand);
        if over {
            let mid = y + hand.cap * 0.5;
            ink.stroke(corner, Vec2::new(LEFT - 3.0, mid), Vec2::new(LEFT + hand.width(&text) + 3.0, mid), 1.4, colour(hand.ink), ALWAYS);
        }
    }
    ink
}

/// Broken between words where the page ends.
fn broken(text: &str, hand: Hand, room: f32) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match all.last_mut() {
            Some(line) if hand.width(&format!("{line} {word}")) <= room => {
                line.push(' ');
                line.push_str(word);
            }
            _ => all.push(word.to_owned()),
        }
    }
    all
}

fn line_up(ink: &mut Ink, on: On, all: &Hints) {
    let key = Hand::plain(6.8, 0xb4531f);
    let what = Hand::plain(6.8, INK);
    const NEXT: f32 = 6.0;
    const APART: f32 = 17.0;
    let wide = all.iter().map(|h| key.width(&h.0) + NEXT + what.width(h.1) + APART).sum::<f32>() - APART;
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
    fn bearings_stay_on_the_paper_until_the_whole_cross_fits() {
        assert_eq!(edge(Vec3::new(100.0, 0.0, -1000.0)), None);
        assert_eq!(edge(Vec3::new(260.0, 0.0, -1000.0)), Some(Vec2::new(156.0, 0.0)));
        assert_eq!(edge(Vec3::new(-400.0, 200.0, -1000.0)), Some(Vec2::new(-156.0, 78.0)));
        assert_eq!(edge(Vec3::new(0.0, -400.0, 100.0)), Some(Vec2::new(0.0, -116.0)));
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
