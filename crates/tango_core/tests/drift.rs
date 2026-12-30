// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tideline: what the sea leaves on the beaches, the whale Edda builds
//! out of it, and what the rover can do for that and to it.

use crate::shared_island as island;
use tango_core::cargo;
use tango_core::drift::{EDDA, Fate, PIECES, Part, Yard};
use tango_core::game::events::DriftEvent;
use tango_core::game::{DAY, Event, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::inspect::{self, Subject};
use tango_core::island;
use tango_core::people;
use tango_core::ledger::Deed;
use tango_core::rover::Controls;
use tango_core::tide;
use tango_core::weather::Sky;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: true, reach: 0.0, wrist: 0.0 };
/// Well away from the sands.
const VILLAGE: Vec2 = Vec2::new(2600.0, 2400.0);

/// The rover on the sand some way off, on a dry morning.
fn morning(at: Vec2, heading: f32, hour: f64) -> Game {
    let mut game = Game::in_world(island(), at, heading);
    game.force_sky(Some(Sky::FAIR));
    game.clock = 4.0 * DAY + hour * 3600.0;
    people::settle(&mut game.people, &game.world, game.clock);
    for _ in 0..3 {
        game.tick(&IDLE, 1.0 / 60.0);
    }
    game.events.clear();
    game
}

fn run_until(game: &mut Game, input: Controls, limit: f32, mut done: impl FnMut(&Game, &[DriftEvent]) -> bool) -> bool {
    let mut seen = Vec::new();
    for _ in 0..(limit * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        seen.extend(game.events.drain(..).filter_map(|e| if let Event::Drift(e) = e { Some(e) } else { None }));
        if done(game, &seen) {
            return true;
        }
    }
    false
}

fn yard(game: &Game) -> Yard {
    Yard::find(&game.world).expect("the island has a Wrack Sands")
}

fn item(game: &Game, k: usize) -> usize {
    island::tagged(&game.items, PIECES[k].tag).expect("every piece is a thing")
}

fn edda(game: &Game) -> usize {
    game.people.iter().position(|p| p.name == EDDA).expect("Edda lives here")
}

fn count(game: &Game, fate: Fate) -> usize {
    game.drift.bits.iter().filter(|b| b.fate == fate).count()
}

#[test]
fn every_piece_has_a_place_clear_of_the_rest_and_somewhere_to_stand() {
    let game = morning(Vec2::new(2880.0, 2552.0), 1.5, 9.0);
    let yard = yard(&game);
    let slots: Vec<_> = PIECES.iter().map(|p| yard.slot(&game.world, p.part, p.kind.build().0)).collect();
    for (k, (at, _, stand)) in slots.iter().enumerate() {
        for (j, (other, ..)) in slots.iter().enumerate().skip(k + 1) {
            assert!(at.distance(*other) > 0.2, "{} and {} share a place", PIECES[k].tag, PIECES[j].tag);
        }
        assert!(stand.distance(at.xz()) < 1.5, "{} is out of reach from where she stands", PIECES[k].tag);
        assert!(game.world.water_level(stand.x, stand.y) < game.world.height(stand.x, stand.y) + 0.05, "she stands on the dry");
    }
    // The ribs meet the backbone rather than the sky.
    for (p, (at, rot, _)) in PIECES.iter().zip(&slots) {
        if let Part::Rib(s, _) = p.part {
            let top = *at + *rot * tango_core::glam::Vec3::Z * p.kind.build().0.z;
            let mid = yard.along(s);
            let ridge = game.world.height(mid.x, mid.y) + tango_core::drift::ridge(s);
            assert!((top.y - ridge).abs() < 0.3 && top.xz().distance(mid) < 0.3, "{} rests on it: {top}", p.tag);
        }
    }
}

#[test]
fn a_new_game_has_a_begun_whale_and_things_on_the_beaches() {
    let game = morning(Vec2::new(2880.0, 2552.0), 1.5, 9.0);
    assert_eq!(count(&game, Fate::Built), 3);
    assert!(count(&game, Fate::Ashore) >= 3, "{:?}", game.drift.bits);
    for (k, bit) in game.drift.bits.iter().enumerate() {
        let it = &game.items[item(&game, k)];
        assert_eq!(it.planted, bit.fate == Fate::Built, "{}", it.tag);
        if bit.fate == Fate::Ashore {
            let (ground, sea) = (game.world.land_height(it.pos.x, it.pos.z), 0.0);
            assert!((it.pos.y - ground).abs() < 0.4 && ground > sea, "{} lies on dry sand: {} over {ground}", it.tag, it.pos);
        }
    }
}

#[test]
fn edda_finds_what_comes_in_on_her_own_beach_and_builds_it_in() {
    let mut game = morning(Vec2::new(2866.0, 2548.0), 1.5, 7.5);
    let k = PIECES.iter().position(|p| p.tag == "drift-buoy-a").unwrap();
    assert_eq!(game.drift.bits[k].fate, Fate::Ashore);
    let i = item(&game, k);
    assert!(run_until(&mut game, IDLE, 420.0, |g, _| g.drift.bits[k].fate == Fate::Built), "she never built it in: {:?}, Edda at {}", game.items[i].pos, game.people[edda(&game)].pos);
    let (at, ..) = yard(&game).slot(&game.world, PIECES[k].part, game.items[i].half);
    assert!(game.items[i].planted && game.items[i].pos.distance(at) < 0.01);
    assert!(game.ledger.entries.iter().any(|e| matches!(e.deed, Deed::SetWrack(p, x) if p == edda(&game) && x == i)));
    assert!(!game.ledger.entries.iter().any(|e| matches!(e.deed, Deed::Handed(_, x) if x == i)), "the rover had no part in it");
}

#[test]
fn a_piece_the_rover_brings_is_taken_off_the_rack_and_credited() {
    let mut game = morning(Vec2::new(2902.0, 2554.0), 1.5, 8.0);
    // From the far side of the island, by way of the rack.
    let k = PIECES.iter().position(|p| p.tag == "drift-log-e").unwrap();
    let i = item(&game, k);
    let half = game.items[i].half;
    game.items[i].pos = cargo::rack_centre(&game.rover) + game.rover.up() * (half.y + 0.01);
    game.items[i].rot = game.rover.rot;
    game.items[i].wake();
    let mut credited = false;
    let built = run_until(&mut game, IDLE, 420.0, |_, seen| {
        credited = seen.iter().any(|e| matches!(e, DriftEvent::Placed(_, x, true) if *x == i));
        credited
    });
    assert!(built && credited, "piece at {} ({:?}), Edda at {}", game.items[i].pos, game.drift.bits[k], game.people[edda(&game)].pos);
    assert!(game.ledger.entries.iter().any(|e| matches!(e.deed, Deed::Handed(p, x) if p == edda(&game) && x == i)));
    let brought = inspect::card(&game, Subject::Item(i));
    assert!(brought.now.iter().any(|l| l.contains("whale")), "{:?}", brought.now);
}

/// Drive at the near side of the whale from the landward side, at a speed.
fn charge(speed: f32, hour: f64) -> (Game, bool) {
    let mut game = morning(Vec2::new(2866.0, 2548.0), 1.5, hour);
    game.build_whale(0);
    let yard = yard(&game);
    let at = yard.along(2.2) - Vec2::Y * 3.0;
    game.place_rover(at, std::f32::consts::PI);
    run_until(&mut game, IDLE, 1.0, |_, _| false);
    game.events.clear();
    game.rover.vel = tango_core::glam::Vec3::new(0.0, game.rover.vel.y, speed);
    // Foot down for a ram, and otherwise just enough to keep it at that.
    let mut loose = false;
    for _ in 0..60 * 6 {
        let throttle = if speed > 1.0 { 1.0 } else { (speed - game.rover.speed()).clamp(-1.0, 1.0) };
        loose |= run_until(&mut game, Controls { throttle, handbrake: false, ..IDLE }, 0.017, |_, seen| seen.iter().any(|e| matches!(e, DriftEvent::Dislodged(_))));
        if loose {
            break;
        }
    }
    (game, loose)
}

#[test]
fn a_nudge_does_nothing_and_a_ram_has_a_rib_out() {
    let (game, loose) = charge(0.3, 1.0);
    assert!(!loose && game.drift.whole, "leaning on it is not enough");
    let (mut game, loose) = charge(3.5, 1.0);
    assert!(loose && !game.drift.whole, "a ram is");
    // What came out is a loose thing again, and does not fly off.
    run_until(&mut game, IDLE, 6.0, |_, _| false);
    let yard = yard(&game);
    for (k, bit) in game.drift.bits.iter().enumerate().filter(|(_, b)| b.fate == Fate::Ashore) {
        let at = game.items[item(&game, k)].pos;
        assert!(at.xz().distance(yard.along(2.2)) < 12.0, "{bit:?} went to {at}");
    }
}

#[test]
fn edda_lets_the_rover_know_and_then_puts_it_back() {
    let (mut game, loose) = charge(3.5, 12.0);
    let e = edda(&game);
    assert!(loose && game.people[e].point.is_some() && game.people[e].cross > 0.0, "she was there and saw it: {:?}", game.people[e].pos);
    let mut waved = false;
    run_until(&mut game, IDLE, 5.0, |g, _| {
        waved |= g.people[e].wave > 0.0;
        false
    });
    assert!(!waved, "no hello for that");
    // Out of her way, it all goes back up.
    game.place_rover(VILLAGE, 0.0);
    let mut thanked = false;
    assert!(run_until(&mut game, IDLE, 120.0, |g, seen| {
        thanked = seen.iter().any(|e| matches!(e, DriftEvent::Placed(.., true)));
        g.drift.whole
    }), "{:?}", game.drift.bits);
    assert!(!thanked && !game.ledger.entries.iter().any(|e| matches!(e.deed, Deed::BroughtWrack(..))), "knocking it down is not bringing it");
}

#[test]
fn a_thing_floats_in_and_is_left_where_the_water_reached() {
    let mut game = morning(Vec2::new(2880.0, 2552.0), 1.5, 9.0);
    let to = game.bring_in().expect("something is still out there");
    let k = game.drift.bits.iter().position(|b| b.fate == Fate::Adrift).unwrap();
    let i = item(&game, k);
    run_until(&mut game, IDLE, 1.0, |_, _| false);
    let out = game.items[i].pos;
    assert!(out.xz().distance(to) > 20.0 && (out.y - game.world.water_level(out.x, out.z)).abs() < 0.3, "it is afloat out in the bay: {out}");
    let mut last = out;
    let mut leap: f32 = 0.0;
    assert!(run_until(&mut game, IDLE, 100.0, |g, _| {
        let at = g.items[i].pos;
        leap = leap.max(at.distance(last));
        last = at;
        g.drift.bits[k].fate == Fate::Ashore
    }));
    assert!(leap < 0.2, "it comes in without jumping: {leap}");
    assert!(game.items[i].pos.xz().distance(to) < 0.3 && !game.items[i].carried);
}

#[test]
fn the_whale_gets_finished_and_a_gale_undoes_it() {
    let mut game = morning(Vec2::new(2866.0, 2548.0), 1.5, 9.0);
    game.build_whale(0);
    assert!(game.drift.whole);
    game.place_rover(VILLAGE, 0.0);
    game.force_sky(Some(Sky { wind: Vec2::new(9.5, 0.0), ..Sky::FAIR }));
    let next = tide::high(tide::next_high(game.clock));
    game.clock = next - 46.0 * 60.0;
    assert!(run_until(&mut game, IDLE, 10.0, |g, _| !g.drift.whole), "nobody's ribs are safe");
    assert_eq!(count(&game, Fate::Built), PIECES.len() - 1);
}

#[test]
fn a_save_keeps_the_whale_and_the_beaches() {
    let mut game = morning(Vec2::new(2866.0, 2548.0), 1.5, 9.0);
    game.build_whale(4);
    game.bring_in();
    run_until(&mut game, IDLE, 5.0, |_, _| false);
    let text = game.save();
    let mut again = Game::in_world(island(), Vec2::new(2866.0, 2548.0), 1.5);
    again.load(&text).unwrap();
    for (a, b) in game.drift.bits.iter().zip(&again.drift.bits) {
        assert_eq!(a.fate, b.fate);
    }
    for k in (0..PIECES.len()).filter(|&k| game.drift.bits[k].fate == Fate::Built) {
        let (a, b) = (&game.items[item(&game, k)], &again.items[item(&again, k)]);
        assert!(a.pos.distance(b.pos) < 1e-3, "{}", a.tag);
    }
    again.tick(&IDLE, 1.0 / 60.0);
    assert_eq!(game.drift.whole, again.drift.whole);

    // One from before there was a whale starts it off like a new game.
    let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
    old.as_object_mut().unwrap().remove("drift").expect("the section is called that");
    let items = old.as_object_mut().unwrap().get_mut("items").and_then(|v| v.as_array_mut()).expect("a list of things");
    items.retain(|it| !it["tag"].as_str().unwrap_or("").starts_with("drift-"));
    let mut fresh = Game::in_world(island(), Vec2::new(2866.0, 2548.0), 1.5);
    fresh.load(&old.to_string()).unwrap();
    fresh.tick(&IDLE, 1.0 / 60.0);
    assert_eq!(count(&fresh, Fate::Built), 3);
}

/// Left alone for a day the shores fill and empty, and nothing is lost.
#[test]
fn a_day_passes_and_the_sea_keeps_bringing_things() {
    let mut game = Game::in_world(island(), VILLAGE, 0.0);
    let start = count(&game, Fate::Built);
    let mut landed = 0;
    // Round both high waters of the day, and straight past the hours between.
    for high in [1, 2].map(tide::high) {
        game.clock = high - 50.0 * 60.0;
        people::settle(&mut game.people, &game.world, game.clock);
        let before = landed;
        while game.clock < high + 25.0 * 60.0 {
            game.tick(&IDLE, 1.0 / 60.0);
            landed += game.events.drain(..).filter(|e| matches!(e, Event::Drift(DriftEvent::Beached(_)))).count();
        }
        assert!(landed > before, "each tide leaves something");
    }
    let built = count(&game, Fate::Built);
    assert!(built > start, "she got on with it: {start} to {built}");
    for (k, bit) in game.drift.bits.iter().enumerate() {
        let it = &game.items[item(&game, k)];
        assert!(it.pos.is_finite());
        assert_eq!(bit.fate == Fate::Built, it.planted, "{}", it.tag);
    }
}
