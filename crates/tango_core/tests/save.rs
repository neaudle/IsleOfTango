// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use tango_core::game::save::{Checkpoint, resume, snapshot};
use tango_core::glam::Vec2;
use tango_core::rover::Controls;

#[test]
fn a_delayed_checkpoint_keeps_even_overwritten_tracks() {
    let mut game = super::new_game();
    let drive = Controls { throttle: 1.0, ..Default::default() };
    game.tick(&drive, 0.016);
    let at = Vec2::new(2585.0, 2275.0);
    let roll = |g: &tango_core::game::Game| g.world.marks.stroke(at, at + Vec2::Y, 0.12, 0.3, 1.0);
    roll(&game);
    let expected = snapshot(&game).unwrap();
    let checkpoint = Checkpoint::capture(&game).unwrap();

    // Delay the worker until the same tile, water and rover have all moved.
    roll(&game);
    game.tick(&drive, 0.016);
    game.world.set_tide(-0.7);
    game.world.set_risen(0.5);
    let saved = checkpoint.encode().unwrap();
    assert!(saved == expected);
    assert!(saved != snapshot(&game).unwrap());
}

#[test]
fn leaving_mid_turn_keeps_the_whole_island_in_step() {
    let mut uninterrupted = super::new_game();
    let drive = Controls { throttle: 0.85, steer: 0.3, ..Default::default() };
    for _ in 0..145 {
        uninterrupted.tick(&drive, 0.016);
    }
    let saved = snapshot(&uninterrupted).unwrap();
    let mut resumed = resume(&saved).unwrap();
    for _ in 0..90 {
        uninterrupted.tick(&drive, 0.016);
        resumed.tick(&drive, 0.016);
    }
    let expected = snapshot(&uninterrupted).unwrap();
    let actual = snapshot(&resumed).unwrap();
    if actual != expected {
        let i = expected.bytes().zip(actual.bytes()).position(|(a,b)| a != b).unwrap_or(actual.len().min(expected.len()));
        panic!("diverged at {i}: {:?} vs {:?}", expected.get(i.saturating_sub(60)..i+80), actual.get(i.saturating_sub(60)..i+80));
    }
}

/// The parts are saved and the numbers they come to are not trusted: an island
/// from before the differential still opens, and has one.
#[test]
fn an_older_rover_drives_like_a_new_one() {
    let game = super::new_game();
    let saved = snapshot(&game).unwrap();
    let (header, rest) = saved.split_once('\n').unwrap();
    let body = rest.split_once('\n').unwrap().1;
    let written = format!("vectors:{:?},", game.rover.spec.vectors);
    assert_eq!(body.matches(&written).count(), 1, "how is it written now?");
    let old = body.replace(&written, "");
    let old = format!("{header}\n{:08x}\n{old}", crc32fast::hash(old.as_bytes()));
    assert_eq!(resume(&old).unwrap().rover.spec.vectors, game.rover.spec.vectors);
}

#[test]
fn damaged_save_is_rejected_before_loading() {
    let mut data = snapshot(&super::new_game()).unwrap();
    data.pop();
    assert_eq!(resume(&data).err().as_deref(), Some("damaged island save"));
}

#[test]
fn households_survive_a_different_scenery_order() {
    let mut game = super::new_game();
    // Nothing has happened at any house yet, not even the last gale.
    game.pasts = Default::default();
    let home = game.supper.kitchens[0].house;
    let visitor = game.people.iter_mut().find(|p| p.house != Some(home)).unwrap();
    visitor.guest = Some(home);
    game.lit.insert(home);
    game.supper.larders[0] = 1.25;
    game.umbrellas.all[0].house = home;
    game.slates.stuck.push(tango_core::slates::Sticker { house: home, when: 0.0 });
    assert!(!game.slates.asks.is_empty());
    let expected = snapshot(&game).unwrap();

    // Model the same island authored in reverse order in the previous build.
    // No simulation runs against the temporary obstacle list.
    let world = std::sync::Arc::make_mut(&mut game.world);
    world.obstacles.reverse();
    let reverse = |i: usize| world.obstacles.len() - 1 - i;
    for p in &mut game.people {
        p.house = p.house.map(reverse);
        p.guest = p.guest.map(reverse);
    }
    for u in &mut game.umbrellas.all {
        u.house = reverse(u.house);
    }
    game.lit = game.lit.iter().copied().map(reverse).collect();
    for b in &mut game.berries.baskets {
        b.house = reverse(b.house);
    }
    game.slates.asks = game.slates.asks.iter().map(|(h, want)| (reverse(*h), *want)).collect();
    game.slates.stuck[0].house = reverse(home);
    let kitchens = std::sync::Arc::make_mut(&mut game.supper.kitchens);
    kitchens.iter_mut().for_each(|k| k.house = reverse(k.house));
    kitchens.reverse();
    game.supper.larders.reverse();

    let restored = resume(&snapshot(&game).unwrap()).unwrap();
    let k = restored.supper.kitchens.iter().position(|k| k.house == home).unwrap();
    assert_eq!(restored.supper.larders[k], 1.25);
    assert!(snapshot(&restored).unwrap() == expected);
}

#[test]
fn a_new_household_joins_without_replacing_the_neighbours() {
    let mut game = super::new_game();
    // Model a previous build in which this house stood empty and
    // everybody else was listed in reverse order.
    let k = game.supper.larders.iter().position(|&food| food > 0.0).unwrap();
    let house = std::sync::Arc::make_mut(&mut game.supper.kitchens).remove(k).house;
    let food = game.supper.larders.remove(k);
    let newcomers: Vec<_> = game.people.iter().filter(|p| p.house == Some(house)).map(|p| p.name).collect();
    game.people.retain(|p| p.house != Some(house));
    game.people.reverse();
    game.umbrellas.all[0].who = Some(0);
    game.people[0].stride = 123.0;
    game.supper.larders.fill(0.25);

    let mut loaded = resume(&snapshot(&game).unwrap()).unwrap();
    let who = loaded.umbrellas.all[0].who.unwrap();
    assert_eq!(loaded.people[who].name, game.people[0].name);
    assert_eq!(loaded.people[who].stride, 123.0);
    let arrived = &loaded.people[game.people.len()..];
    assert_eq!(arrived.iter().map(|p| p.name).collect::<Vec<_>>(), newcomers);
    assert!(arrived.iter().all(|p| p.house == Some(house) && !p.outdoors()));
    assert_eq!(loaded.supper.larders[k], food);
    loaded.supper.larders[k] = 0.25;
    assert!(loaded.supper.larders.iter().all(|&f| f == 0.25));

    loaded.tick(&Controls::default(), 0.1);
    let saved = snapshot(&loaded).unwrap();
    assert!(snapshot(&resume(&saved).unwrap()).unwrap() == saved);
}

#[test]
fn a_missing_or_repeated_name_cannot_take_over_another_life() {
    let mut game = super::new_game();
    game.people[0].name = game.people[1].name;
    assert!(resume(&snapshot(&game).unwrap()).err().unwrap().contains("repeated resident"));
    game.people[0].name = "No such neighbour";
    assert!(resume(&snapshot(&game).unwrap()).err().unwrap().contains("missing resident"));
}

#[test]
fn new_loose_stock_joins_once_without_displacing_anything() {
    use tango_core::island::tagged;
    let mut game = super::new_game();
    // An older island without the duck. Something else has its place in the list.
    let slot = tagged(&game.items, "duck").unwrap();
    let last = game.items.last().unwrap().tag.clone();
    let duck = game.items.swap_remove(slot);
    let hat = tagged(&game.items, "hard-hat").unwrap();
    game.items[hat].pos.x += 10.0;

    let mut loaded = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(loaded.items[hat].pos, game.items[hat].pos);
    assert_eq!(tagged(&loaded.items, &last), Some(slot));
    let new = tagged(&loaded.items, "duck").unwrap();
    assert_eq!(new, game.items.len());
    assert_eq!(loaded.items[new].pos, duck.pos);
    loaded.items[new].pos.z += 2.0;
    let saved = snapshot(&loaded).unwrap();
    let mut again = resume(&saved).unwrap();
    let drive = Controls { throttle: 0.7, ..Default::default() };
    for _ in 0..60 {
        loaded.tick(&drive, 0.016);
        again.tick(&drive, 0.016);
    }
    assert!(snapshot(&loaded).unwrap() == snapshot(&again).unwrap());
}

#[test]
fn ambiguous_cargo_cannot_silently_replace_a_saved_item() {
    use tango_core::island::tagged;
    let mut game = super::new_game();
    let board = tagged(&game.items, "board-a").unwrap();
    game.items[board].tag = "board-b".into();
    let saved = snapshot(&game).unwrap();
    assert!(resume(&saved).err().unwrap().contains("repeated cargo"));
}
