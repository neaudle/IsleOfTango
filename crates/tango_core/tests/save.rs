// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An island put away and opened again is the same one.

use crate::{new_game, shared_island};
use std::sync::Arc;
use tango_core::cargo::Item;
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island;
use tango_core::people::shopping::Whereabouts;
use tango_core::people::{self, Doing};
use tango_core::rover::Controls;
use tango_core::save::Saved;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// By way of a file, onto land nobody has set foot on.
fn reopened(game: &Game) -> Game {
    let bytes = Saved::of(game).bytes(&game.world.marks);
    Game::resume(Arc::new(shared_island().apart()), &Saved::read(&bytes).unwrap()).unwrap()
}

fn item(game: &Game, tag: &str) -> usize {
    island::tagged(&game.items, tag).unwrap()
}

#[test]
fn a_drive_and_what_it_left_behind_are_still_there() {
    let mut game = new_game();
    let tyres = item(&game, "bush-tyres");
    let old = game.fit(tyres).unwrap();
    let by = game.rover.pos.xz() + Vec2::new(2.0, 1.0);
    let laid = Item::on_ground(game.items[old].kind, &game.world, by.x, by.y, 0.4);
    game.items[old].stand(laid.pos, laid.rot);
    game.toggle_lights();
    let to = game.rover.pos.xz() + Vec2::new(40.0, 30.0);
    let mut driver = Driver::to(&game.world, &game.rover, to, 5.0);
    for _ in 0..60 * 8 {
        let c = driver.controls(&game.rover);
        game.tick(&c, 1.0 / 60.0);
    }
    wait(&mut game, 3.0);

    let mut back = reopened(&game);
    assert_eq!(back.clock, game.clock);
    assert!(back.rover.pos.distance(game.rover.pos) < 1e-3);
    assert!(back.rover.odometer > 5.0 && back.rover.odometer == game.rover.odometer);
    assert_eq!(back.lights_asked(), game.lights_asked());
    assert_eq!(back.rover.spec.wheel_radius, game.rover.spec.wheel_radius);
    assert!(back.items[item(&back, "bush-tyres")].fitted && !back.items[item(&back, "road-tyres")].fitted);
    let tracks = back.world.marks.pack();
    assert!(!tracks.is_empty() && tracks.len() == game.world.marks.pack().len());

    // It stands there, and so does everything else.
    wait(&mut back, 3.0);
    let off = back.rover.pos.distance(game.rover.pos);
    assert!(off < 0.03, "the rover is {off} m off");
    for (a, b) in game.items.iter().zip(&back.items).filter(|(a, _)| a.asleep && !a.carried) {
        assert!(a.pos.distance(b.pos) < 0.05, "{} moved", a.tag);
    }
}

#[test]
fn what_is_in_the_claw_stays_in_it() {
    let mut game = new_game();
    let parcel = item(&game, "yard-box-a");
    let (grip, turn) = (game.arm.grip(&game.rover), game.arm.claw_rot(&game.rover));
    game.items[parcel].stand(grip, turn);
    game.arm.chompy.on = true;
    assert_eq!(game.claw_close(), Some(parcel));
    game.arm.chompy.start(tango_core::chompy::Task::Draw);
    wait(&mut game, 2.0);
    let mut back = reopened(&game);
    back.arm.chompy.on = true;
    wait(&mut back, 3.0);
    assert_eq!(back.arm.held.map(|h| h.item), Some(parcel));
    assert!(back.items[parcel].pos.distance(back.rover.pos) < 1.2);
}

/// Right through a day everybody is where they were, or as near as makes no
/// difference, whether they had got to where they were going or not.
#[test]
fn nobody_is_moved_by_it() {
    let mut game = new_game();
    let mut walking = 0;
    for hour in [7.5, 9.7, 12.4, 16.1, 19.2, 23.0] {
        game.clock = (4.0 * 24.0 + hour) * 3600.0;
        people::settle(&mut game.people, &game.world, game.clock);
        // Some of them are due somewhere else by now, and on their way.
        game.clock += 1200.0;
        wait(&mut game, 12.0);
        let mut back = reopened(&game);
        for (a, b) in game.people.iter().zip(&back.people) {
            assert_eq!(a.outdoors(), b.outdoors(), "{} at {hour}", a.name);
            if a.outdoors() && a.doing != Doing::Rowing {
                let off = a.at().distance(b.at());
                assert!(off < 1.0, "{} is {off} m off at {hour}, {:?}", a.name, a.doing);
                walking += (a.speed > 0.3) as u32;
            }
        }
        wait(&mut back, 2.0);
    }
    assert!(walking > 5, "only {walking} of them were going anywhere");
}

#[test]
fn an_errand_goes_on() {
    let mut game = new_game();
    wait(&mut game, 0.1);
    let who = game.people.iter().position(|p| p.name == "Marit").unwrap();
    let it = item(&game, "marit-cabbage");
    let world = game.world.clone();
    game.shopping.hand(&mut game.people[who], &mut game.items[it], &world);
    wait(&mut game, 1.0);
    let mut back = reopened(&game);
    assert_eq!(back.shopping.all.iter().find(|c| c.tag == "marit-cabbage").unwrap().at, Whereabouts::Arms);
    let home = (0..240).any(|_| {
        wait(&mut back, 1.0);
        back.shopping.of(it).is_some_and(|c| c.at == Whereabouts::Home)
    });
    assert!(home, "it never got there: {:?}, {:?}", back.shopping.of(it), back.people[who].doing);
}

#[test]
fn a_bad_file_is_turned_down_and_a_strange_one_made_the_best_of() {
    let mut game = new_game();
    wait(&mut game, 1.0);
    let good = Saved::of(&game).bytes(&game.world.marks);
    assert!(Saved::read(b"").is_err() && Saved::read(&good[..good.len() / 2]).is_err());
    let end = good.iter().enumerate().filter(|(_, b)| **b == b'\n').nth(1).unwrap().0;
    let head = std::str::from_utf8(&good[..end]).unwrap();
    let with = |from: &str, to: &str| {
        assert!(head.contains(from), "{from}");
        [head.replacen(from, to, 1).as_bytes(), &good[end..]].concat()
    };
    let open = |bytes: Vec<u8>| Game::resume(Arc::new(shared_island().apart()), &Saved::read(&bytes)?);
    assert!(open(with(r#""version":1"#, r#""version":999"#)).err().unwrap().contains("newer"));
    assert!(open(with(r#""seed":42"#, r#""seed":7"#)).is_err());
    // Something this game has never heard of, and something new to the island.
    let back = open(with("yard-box-a", "gramophone")).unwrap();
    assert_eq!(back.items.len(), game.items.len());
    let k = item(&game, "yard-box-a");
    assert!(back.items[k].pos.distance(game.items[k].pos) < 0.2);
}
