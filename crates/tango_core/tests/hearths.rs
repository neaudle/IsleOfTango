// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Firewood: what burns it, who splits it, and what running out of it does.

use crate::shared_island as island;
use tango_core::game::events::HearthEvent;
use tango_core::game::{DAY, Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::hearth::{BUNDLE, BUNDLES, FULL};
use tango_core::island as places;
use tango_core::ledger::Deed;
use tango_core::people::{self, Act, Doing};
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::Look;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: true, reach: 0.0, wrist: 0.0 };

/// A dry day at this hour, everybody where they would be, the rover at the start.
fn at_hour(hour: f64) -> Game {
    let mut game = Game::in_world(island(), places::START, places::START_HEADING);
    game.force_sky(Some(Sky::FAIR));
    game.clock = 4.0 * DAY + hour * 3600.0;
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    run(&mut game, 2.0, |_, _| false);
    game
}

fn run(game: &mut Game, seconds: f32, mut done: impl FnMut(&Game, &[HearthEvent]) -> bool) -> bool {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&IDLE, 1.0 / 60.0);
        seen.extend(game.events.drain(..).filter_map(|e| if let Event::Hearth(e) = e { Some(e) } else { None }));
        if done(game, &seen) {
            return true;
        }
    }
    false
}

/// A lived-in pile by the village with a fire going behind it.
fn burning(game: &Game) -> usize {
    (0..game.hearths.piles.len()).find(|&k| game.keeps_fire(k).is_some() && game.hearths.lit.contains(&game.hearths.piles[k].house)).expect("somebody is in of an evening with a fire")
}

#[test]
fn every_pile_is_by_a_house_and_most_have_somewhere_to_split_wood() {
    let game = at_hour(12.0);
    let lived_in: Vec<usize> = (0..game.hearths.piles.len()).filter(|&k| game.keeps_fire(k).is_some()).collect();
    assert!(lived_in.len() >= 15, "{} houses burn wood", lived_in.len());
    let blocks = lived_in.iter().filter(|&&k| game.hearths.piles[k].block.is_some()).count();
    assert!(blocks * 3 >= lived_in.len() * 2, "{blocks} blocks for {} piles", lived_in.len());
    for p in &game.hearths.piles {
        assert_eq!(game.world.obstacles[p.ob].look, Look::Woodpile);
        assert_eq!(game.world.obstacles[p.house].look, Look::House);
        assert!((0.0..=FULL).contains(&p.wood));
    }
    for tag in BUNDLES {
        let i = places::tagged(&game.items, tag).expect("every bundle is a thing");
        assert!(game.items[i].pos.distance(game.items[i].home.0) < 0.5, "{tag} stays where it was put");
    }
}

#[test]
fn a_fire_burns_the_pile_down_and_goes_out_with_it() {
    let mut game = at_hour(18.5);
    let k = burning(&game);
    game.hearths.piles[k].rounds = 0.0;
    let (house, before) = (game.hearths.piles[k].house, game.hearths.piles[k].wood);
    run(&mut game, 20.0, |_, _| false);
    assert!(game.hearths.piles[k].wood < before, "{} of {before}", game.hearths.piles[k].wood);
    game.hearths.piles[k].wood = 0.001;
    assert!(run(&mut game, 60.0, |_, seen| seen.iter().any(|e| matches!(e, HearthEvent::RanOut(_, h) if *h == house))));
    run(&mut game, 2.0, |_, _| false);
    assert!(!game.hearths.lit.contains(&house), "nothing to burn, no fire");
    assert!(game.ledger.entries.iter().any(|e| matches!(e.deed, Deed::OutOfWood(_))));
}

#[test]
fn with_no_fire_at_home_they_go_down_to_the_village_one() {
    let mut game = at_hour(17.6);
    let k = burning(&game);
    let house = game.hearths.piles[k].house;
    (game.hearths.piles[k].wood, game.hearths.piles[k].rounds) = (0.0, 0.0);
    let warm = |g: &Game| g.people.iter().enumerate().any(|(i, p)| p.house == Some(house) && matches!(p.doing, Doing::At(Act::Warm | Act::Sit)) && tango_core::hearth::line(g, i).is_some_and(|l| l.starts_with("keeping warm")));
    assert!(run(&mut game, 200.0, |g, _| warm(g)), "{:?}", game.people.iter().filter(|p| p.house == Some(house)).map(|p| (p.name, p.doing, p.at())).collect::<Vec<_>>());
}

#[test]
fn somebody_who_lives_there_splits_the_rounds() {
    let mut game = at_hour(8.0);
    for p in &mut game.hearths.piles {
        (p.wood, p.rounds) = (1.0, 3.0);
    }
    let at_it = |g: &Game| g.people.iter().filter(|p| p.doing == Doing::At(Act::Split)).count();
    assert!(run(&mut game, 500.0, |g, _| at_it(g) >= 3), "{} at it by {}", at_it(&game), game.minute_of_day());
    assert!(run(&mut game, 120.0, |g, _| g.hearths.piles.iter().any(|p| p.rounds < 1.5 && p.wood > 1.5)), "and the logs come down to size");
}

#[test]
fn a_bundle_the_rover_brings_goes_on_the_pile_and_is_thanked_for() {
    let mut game = at_hour(18.5);
    let k = burning(&game);
    game.hearths.piles[k].wood = 0.4;
    let i = places::tagged(&game.items, BUNDLES[0]).unwrap();
    let credit = game.stores.credit;

    // On the lid for a moment, and then on the ground by the door.
    let lid = tango_core::cargo::on_rack(&game.rover, game.items[i].half);
    (game.items[i].pos, game.items[i].rot) = (lid, game.rover.rot);
    game.items[i].wake();
    run(&mut game, 2.0, |_, _| false);
    assert!(game.aboard(i), "it rides");
    let who = game.keeps_fire(k).unwrap();
    let door = game.people[who].door;
    let out = (door - game.world.obstacles[game.hearths.piles[k].house].centre.xz()).normalize();
    let at: Vec2 = door + out * 1.2;
    game.items[i].pos = Vec3::new(at.x, game.world.height(at.x, at.y) + 0.2, at.y);
    game.items[i].rot = Quat::IDENTITY;
    game.items[i].wake();

    let warmed = |seen: &[HearthEvent]| seen.iter().any(|e| matches!(e, HearthEvent::Warmed(..)));
    assert!(run(&mut game, 90.0, |_, seen| warmed(seen)), "the bundle is at {}, {:?}", game.items[i].pos, game.people[who].doing);
    assert!(game.hearths.piles[k].wood > BUNDLE, "{}", game.hearths.piles[k].wood);
    assert!(game.stores.credit > credit);
    assert!(game.items[i].pos.distance(game.items[i].home.0) < 0.5, "another waits where that one came from");
}

#[test]
fn piles_are_as_they_were_after_a_save() {
    let mut game = at_hour(12.0);
    game.hearths.piles[0].wood = 3.25;
    game.hearths.piles[1].wood = 0.0;
    game.hearths.piles[1].rounds = 1.5;
    let mut again = Game::in_world(island(), places::START, places::START_HEADING);
    again.hearths.restore(&game.hearths.save());
    for k in [0, 1] {
        assert_eq!((again.hearths.piles[k].wood, again.hearths.piles[k].rounds), (game.hearths.piles[k].wood, game.hearths.piles[k].rounds));
    }
}
