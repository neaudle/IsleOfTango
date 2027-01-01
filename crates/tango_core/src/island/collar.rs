// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A high crossing from the Yoke to Cold Shoulder. Two broken walls
//! run down the western face with a hanging strip of turf between them.

use crate::world::{Flow, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const COLLAR: &str = "The Collar";
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(3104., 1912.), Vec2::new(2250., 1450.));

pub(super) fn threads(p: Vec2) -> bool {
    (1736.0..1920.0).contains(&p.y) && (p.x - 3128.0).abs() < 5.0
}

pub(super) fn connect(layout: &mut Layout) {
    let turf = |line| Flow { line, side: 36., ragged: 6., heaps: 0.45, bare: 0.06 };
    let rock = |line| Flow { line, side: 23., ragged: 8., heaps: 3.5, bare: 0.95 };
    layout.flows.extend([
        // The north approach curls east against the headwall, then back
        // along the top of the broken ridge to the grassy nose.
        turf(vec![
            (3128., 1744., 9., 193.), (3184., 1752., 12., 207.),
            (3232., 1784., 16., 224.), (3240., 1824., 13., 236.),
            (3208., 1856., 14., 246.), (3176., 1896., 15., 251.),
            (3128., 1920., 13., 255.), (3104., 1920., 15., 255.),
        ]),
        // The fold rolls over twice before it meets the crest.
        turf(vec![
            (3128., 1744., 9., 193.), (3128., 1776., 11., 204.),
            (3128., 1824., 10., 226.), (3128., 1848., 11., 233.),
            (3128., 1896., 11., 255.), (3128., 1920., 12., 255.),
        ]),
        rock(vec![(3096., 1800., 5., 215.), (3088., 1856., 9., 260.), (3096., 1880., 5., 255.)]),
        rock(vec![(3168., 1800., 6., 251.), (3168., 1824., 8., 283.), (3160., 1856., 4., 254.)]),
        // Spires rise in steps towards the summit, leaving a notch
        // above the tarn through which the south coast comes into view.
        rock(vec![(3240., 1880., 8., 297.), (3272., 1856., 12., 336.), (3296., 1808., 6., 305.)]),
        rock(vec![(3280., 1768., 6., 270.), (3304., 1744., 9., 293.)]),
        rock(vec![(3336., 1816., 9., 362.), (3360., 1832., 14., 393.), (3392., 1880., 6., 332.)]),
        rock(vec![(3384., 1776., 7., 337.), (3416., 1800., 5., 312.)]),
        // A shelf runs out over the southern glen.
        turf(vec![
            (3096., 1936., 13., 253.), (3112., 1968., 13., 247.),
            (3168., 1984., 15., 235.), (3224., 1976., 10., 224.),
            (3264., 1968., 9., 215.), (3288., 1984., 8., 212.),
        ]),
    ]);
    layout.roads.push(RoadPlan {
        name: "Collar Track", kind: Surface::Dirt, half_width: 1.25, max_grade: 0.27,
        through: vec![
            super::sleeve::YOKE_AT, (3152., 1744.), (3184., 1752.), (3216., 1768.),
            (3232., 1784.), (3240., 1808.), (3236., 1832.), (3208., 1856.),
            (3176., 1896.), (3128., 1920.), (3104., 1924.), (3096., 1936.),
            (3100., 1952.), (3112., 1968.), (3168., 1984.), (3224., 1976.),
            (3264., 1968.), super::teacups::HOLLOW,
        ],
    });
    layout.places.push(Place { name: COLLAR, pos: Vec2::new(3128., 1920.), radius: 16. });
}
