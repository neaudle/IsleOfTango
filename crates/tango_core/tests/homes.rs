// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Saltgrass houses that are modelled inside and out: in at the door, a floor to
//! drive on, walls to stop at, and whoever is home somewhere in there.

use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::homes::{self, Kind};
use tango_core::people;
use tango_core::rover::Controls;
use tango_core::world::{Look, Obstacle};

const IDLE: Controls = Controls::IDLE;

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// The first house of this kind, and its index.
fn first(game: &Game, kind: Kind) -> (usize, Obstacle) {
    let (i, ob) = game.world.obstacles.iter().enumerate().find(|(_, o)| homes::kind(o) == Some(kind)).expect("a house of the kind in Saltgrass");
    (i, *ob)
}

#[test]
fn saltgrass_has_both_kinds_and_they_are_hollow() {
    let game = crate::new_game();
    for &kind in tango_core::homes::layout::KINDS {
        let (_, ob) = first(&game, kind);
        assert!(ob.hollow());
        let plot = game.world.plot_of(&ob).expect("its plot");
        // Out in the room and in the entry there is floor, level with the door.
        for m in [Vec2::new(0.0, 0.0), Vec2::new(0.0, kind.layout().doors[0].z - 0.6)] {
            let p = homes::from_model(&ob, kind, m.extend(0.0).xzy());
            assert!(game.world.home_at(p.xz()).is_some(), "{kind:?} floor at {m}");
            assert!((game.world.height(p.x, p.z) - plot.floor).abs() < 0.02, "{kind:?} floor height at {m}");
        }
    }
}

#[test]
fn the_rover_drives_in_at_the_door_and_stops_at_the_back_wall() {
    for &kind in tango_core::homes::layout::KINDS {
        let mut game = crate::new_game();
        let (_, ob) = first(&game, kind);
        let l = kind.layout();
        // Out past the foot of the steps, facing the door, and in along the middle of the house.
        let plot = *game.world.plot_of(&ob).unwrap();
        let at = |z: f32| homes::from_model(&ob, kind, Vec3::new(0.0, 0.0, z)).xz();
        let inward = ob.dir_to_world(Vec3::NEG_Z).xz();
        game.place_rover(at(l.hi.y + 1.5 + plot.run + 1.2), people::heading_to(inward));
        run(&mut game, IDLE, 0.5);
        let mut driver = Driver::along(vec![at(l.hi.y + 0.5), at(l.doors.last().unwrap().z - 1.5), at(l.lo.y - 2.0)], 1.0);
        for _ in 0..12 * 60 {
            let input = driver.controls(&game.rover);
            game.tick(&input, 1.0 / 60.0);
        }
        let p = game.rover.pos;
        let q = ob.to_local(p);
        assert!(game.world.home_at(p.xz()).is_some(), "{kind:?}: the rover got in, to {q}");
        assert!(!game.rover.tipped());
        assert!((p.y - plot.floor).abs() < 0.5, "{kind:?}: on the floor");
        // Through every door and well in, and not out through the back.
        assert!(q.z < l.doors.last().unwrap().z - l.middle().y - 1.0 && q.z > -ob.half.z, "{kind:?}: it stopped at {q}");
        // The store's back room is through an open doorway, past the shop.
        if kind == Kind::Store {
            assert!(q.z < -1.6, "{kind:?}: it stopped in the shop, at {q}");
        }
    }
}

#[test]
fn whoever_is_home_is_in_the_house() {
    let game = crate::new_game();
    let (mut seen, mut sat) = (0, 0);
    for p in game.people.iter().filter(|p| !p.outdoors()) {
        let Some(house) = p.house else { continue };
        let ob = &game.world.obstacles[house];
        if homes::kind(ob).is_none() {
            continue;
        }
        let q = ob.to_local(p.pos);
        assert!(q.x.abs() < ob.half.x && q.z.abs() < ob.half.z, "{} is at {q}, outside", p.name);
        // Nobody on top of anybody else they live with.
        let crowded = game.people.iter().filter(|o| o.house == p.house && !o.outdoors() && o.name != p.name).any(|o| o.pos.xz().distance(p.pos.xz()) < 0.6);
        assert!(!crowded, "{} shares a spot", p.name);
        seen += 1;
        sat += p.sat(0.0).is_some() as usize;
    }
    assert!(seen > 0, "nobody at home in a modelled house");
    assert!(sat > 0, "nobody at home sat down");
}

#[test]
fn furniture_and_walls_stand_inside_their_house() {
    let game = crate::new_game();
    let (_, ob) = first(&game, Kind::Gable);
    let inside = game.world.obstacles.iter().filter(|o| matches!(o.look, Look::Furniture) && ob.to_local(o.centre).xz().abs().cmple(ob.half.xz()).all());
    assert!(inside.count() >= 8);
}

#[test]
fn no_two_houses_of_a_kind_are_furnished_quite_alike() {
    let game = crate::new_game();
    for &kind in tango_core::homes::layout::KINDS {
        let houses: Vec<&Obstacle> = game.world.obstacles.iter().filter(|o| homes::kind(o) == Some(kind)).collect();
        let ways: Vec<Vec<usize>> = houses.iter().map(|o| kind.furniture(homes::furnishing(o)).iter().map(|f| f.prop).collect()).collect();
        let mut alike = ways.clone();
        alike.sort();
        alike.dedup();
        assert_eq!(alike.len(), ways.len(), "{kind:?}: two of its {} houses have the same furniture", ways.len());
        // And what each has is there to be run into.
        for o in &houses {
            let (_, layout) = homes::furnished(o).unwrap();
            let solid = game.world.obstacles.iter().filter(|p| p.look == Look::Furniture && p.centre.xz().distance(o.centre.xz()) < 8.0).count();
            assert!(solid >= layout.pieces.iter().filter(|p| p.look == Look::Furniture).count(), "{kind:?} at {} has its furniture in the world", o.centre);
        }
    }
}

