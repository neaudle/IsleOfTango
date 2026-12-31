// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The back of the volcano: what each way over the Slip and up the Clinker
//! asks for.

use tango_core::cargo::ItemKind;
use tango_core::game::{Driver, Game};
use tango_core::glam::Vec2;
use tango_core::tide::RANGE;
use tango_core::world::Surface;

/// The end of the Back Road, over the heaps, to the end of the West Road.
const SLIP: [(f32, f32); 9] = [(2196.0, 722.0), (2160.0, 716.0), (2128.0, 712.0), (2094.0, 714.0), (2060.0, 716.0), (2026.0, 726.0), (1992.0, 738.0), (1960.0, 752.0), (1925.0, 765.0)];
/// From the foot of one brae to the foot of the other.
const BEACH: [(f32, f32); 9] = [(2230.0, 624.0), (2195.0, 598.0), (2160.0, 580.0), (2110.0, 566.0), (2058.0, 556.0), (2004.0, 582.0), (1950.0, 610.0), (1911.0, 650.0), (1885.0, 684.0)];

/// Whether a rover with these parts on gets to the end of a way.
pub(crate) fn arrives(way: &[(f32, f32)], parts: &[ItemKind]) -> bool {
    drive(way, parts, false)
}

fn drive(way: &[(f32, f32)], parts: &[ItemKind], low_water: bool) -> bool {
    let way: Vec<Vec2> = way.iter().map(|&p| p.into()).collect();
    let to = way[1] - way[0];
    let mut game = Game::in_world(crate::shared_island(), way[0], to.x.atan2(-to.y));
    if low_water {
        game.clock = tango_core::tide::high(0) - tango_core::tide::TURN / 2.0;
        game.look_up();
    }
    for kind in parts {
        let i = game.items.iter().position(|it| it.kind == *kind).unwrap();
        game.fit(i);
    }
    let mut driver = Driver::along(way, 7.0);
    for _ in 0..60 * 90 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        if driver.arrived() {
            return true;
        }
    }
    false
}

#[test]
fn bush_tyres_go_over_the_slip_and_road_tyres_do_not() {
    let back: Vec<_> = SLIP.into_iter().rev().collect();
    for way in [&SLIP[..], &back] {
        assert!(!arrives(way, &[]), "road tyres got over it from {:?}", way[0]);
        assert!(arrives(way, &[ItemKind::BushTyres]), "bush tyres did not from {:?}", way[0]);
    }
}

#[test]
fn the_beach_below_the_slip_is_lent_by_the_tide() {
    let world = crate::shared_island().apart();
    let wet = || BEACH.iter().filter(|p| world.ground(p.0, p.1).water.is_some()).count();
    world.set_tide(-RANGE);
    assert_eq!(wet(), 0, "it is under water when the tide is out");
    assert!(drive(&BEACH, &[], true), "road tyres cannot cross the exposed beach");
    world.set_tide(0.0);
    assert!(wet() >= 5, "it is dry when the tide is in");
}

#[test]
fn the_clinker_is_climbed_by_its_track_or_on_bush_tyres() {
    let world = crate::shared_island();
    let up = [(1545.0, 1112.0), (1545.0, 1160.0), (1545.0, 1206.0)];
    assert_eq!(world.ground(1545.0, 1160.0).surface, Surface::Gravel, "no cinders");
    assert!(!arrives(&up, &[]) && arrives(&up, &[ItemKind::BushTyres]));
    let track = world.roads.iter().find(|r| r.name == tango_core::island::lee::CLINKER_TRACK).unwrap();
    let track: Vec<_> = track.pts.iter().map(|p| (p.x, p.z)).collect();
    assert!(arrives(&track, &[]), "road tyres cannot get up the track");
}

/// Black rock, whatever the turf round it is doing, and rough enough to feel.
#[test]
fn the_boilover_is_bare_rock_and_the_road_goes_over_it() {
    let world = crate::shared_island();
    let spots: Vec<_> = (0..400).map(|k| Vec2::new(1230.0 + (k % 20) as f32 * 6.0, 1250.0 + (k / 20) as f32 * 5.0)).collect();
    let rock = spots.iter().filter(|p| world.ground(p.x, p.y).surface == Surface::Rock).count();
    assert!(rock > 280, "only {rock} of {} spots are lava", spots.len());
    assert!(world.crust(1384.0, 1300.0) > 0.5 && !world.off_road(1384.0, 1300.0, 1.0));
}
