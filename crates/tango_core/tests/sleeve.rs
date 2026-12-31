// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ravine on the north side of the eastern peak: which of the ways up it
//! takes what, and that it is a wood with a view of the falls.

use crate::lee::arrives;
use tango_core::cargo::ItemKind;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island::sleeve::{FALLS, HEM, PLUNGE, PLUNGE_TRACK, SEAM, SEAM_BRAE, SLEEVE_TRACK, TARN, BUTTON, YOKE_TRACK};
use tango_core::world::Look;

const BUSH: &[ItemKind] = &[ItemKind::BushTyres];

fn both_ways(name: &str, legs: usize) {
    let world = crate::shared_island();
    let road = world.roads.iter().find(|r| r.name == name).unwrap();
    let mut way: Vec<_> = road.pts.iter().map(|p| (p.x, p.z)).collect();
    for _ in 0..2 {
        for k in 0..legs {
            let leg = &way[way.len() * k / legs..way.len() * (k + 1) / legs];
            assert!(arrives(leg, &[]), "road tyres cannot get along {name} from {:?}", leg[0]);
        }
        way.reverse();
    }
}

#[test]
fn any_rover_goes_up_the_sleeve_through_both_fords_and_down_again() {
    both_ways(SLEEVE_TRACK, 3);
}

#[test]
fn any_rover_goes_over_the_yoke_from_one_coast_to_the_other() {
    both_ways(YOKE_TRACK, 2);
}

#[test]
fn any_rover_comes_in_by_the_hem_and_gets_out_to_look_at_things() {
    for name in [HEM, PLUNGE_TRACK, SEAM_BRAE] {
        both_ways(name, 1);
    }
}

#[test]
fn bush_tyres_go_up_the_pitch_on_the_seam_and_anybody_comes_down_it() {
    // From where the track stops, over the top to the edge of the tarn.
    let mut way = vec![(3308.0, 1386.0)];
    way.extend(SEAM[5..].iter().map(|c| (c.0, c.1)));
    way.push((3246.0, 1590.0));
    assert!(!arrives(&way, &[]), "road tyres got up it");
    assert!(arrives(&way, BUSH), "bush tyres did not");
    way.reverse();
    assert!(arrives(&way, &[]), "road tyres do not get down it");
}

#[test]
fn it_is_a_wood_up_to_the_falls_and_open_hill_above_them() {
    let world = crate::shared_island();
    let trees = |z: std::ops::Range<f32>| world.obstacles.iter().filter(|o| matches!(o.look, Look::Spruce | Look::Alder) && (3140.0..3300.0).contains(&o.centre.x) && z.contains(&o.centre.z)).count();
    assert!(trees(1240.0..1440.0) > 200, "only {} trees in the ravine", trees(1240.0..1440.0));
    assert!(trees(1540.0..1740.0) < 20, "{} trees round the tarn", trees(1540.0..1740.0));
}

/// Down at the pool the falls show, and up at the end of the track the tarn does.
#[test]
fn what_the_places_are_for_can_be_seen_from_them() {
    let world = crate::shared_island();
    for (name, to, up) in [(PLUNGE, FALLS, 8.0), (BUTTON, TARN.centre, 0.2)] {
        let from = world.places[world.place_named(name).unwrap()].pos;
        let from = from.extend(world.height(from.x, from.y) + 1.0).xzy();
        let to = to.extend(world.water_level(to.x, to.y) + up).xzy();
        for k in 1..18 {
            let p = from.lerp(to, k as f32 / 20.0);
            let ground = world.height(p.x, p.z).max(world.water_level(p.x, p.z));
            assert!(ground < p.y, "the hill is in the way of {name} at {:.0}", Vec2::new(p.x, p.z));
        }
    }
}
