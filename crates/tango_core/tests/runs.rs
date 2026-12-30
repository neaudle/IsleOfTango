// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Regular work: loads that are packed, carried, used up and packed again.

use tango_core::board::{self, Job, Pinned};
use tango_core::cargo::on_rack;
use tango_core::game::events::{PeopleEvent, RunsEvent};
use tango_core::game::{DAY, Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island::{self, FEED_RUN, FISH_RUN, FLOUR_RUN, FUEL_RUN, PLANKS_RUN, Town, WOOL_RUN};
use tango_core::people::Stage;
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::Look;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };

/// Whether a load's card is up on that settlement's board.
fn card_up(game: &Game, town: Town, k: usize) -> bool {
    game.nails(town).contains(&Job::Run(k)) && game.pinned(Job::Run(k)).is_some()
}

fn game() -> Game {
    let mut game = Game::in_world(crate::shared_island(), island::START, island::START_HEADING);
    game.force_sky(Some(Sky::FAIR));
    game
}

fn run(game: &mut Game, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&IDLE, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

/// Move the clock on and let the village catch up with it.
fn at(game: &mut Game, day: f64, hour: f64) -> Vec<Event> {
    game.clock = day * DAY + hour * 3600.0;
    game.sail();
    tango_core::people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    run(game, 2.5)
}

fn put_aboard(game: &mut Game, item: usize) {
    let it = &mut game.items[item];
    it.pos = on_rack(&game.rover, it.half);
    it.rot = game.rover.rot;
    it.vel = Vec3::ZERO;
    it.ang = Vec3::ZERO;
    it.wake();
}

/// Bring a run's load to within a few steps of where it is wanted.
fn deliver(game: &mut Game, k: usize) -> Vec<Event> {
    let r = &game.runs.all[k];
    let (item, near) = (r.item, r.route.into.stand);
    let mut seen = Vec::new();
    // On whichever side there is room to stand and get by.
    let spot = (0..16)
        .map(|n| near + Vec2::from_angle(n as f32 * 0.393) * 3.0)
        .find(|p| game.world.ground(p.x, p.y).water.is_none() && game.world.slope_at(p.x, p.y) < 0.2 && game.world.obstacles_near(p.x, p.y).all(|o| {
            let q = o.to_local(Vec3::new(p.x, o.centre.y, p.y)).abs();
            q.x > o.half.x + 1.0 || q.z > o.half.z + 1.0
        }))
        .expect("somewhere to park");
    game.place_rover(spot, 0.0);
    put_aboard(game, item);
    for _ in 0..60 {
        seen.extend(run(game, 1.0));
        if seen.contains(&Event::Runs(RunsEvent::Supplied(k))) {
            break;
        }
    }
    seen
}

#[test]
fn everything_stands_clear_and_lies_still() {
    let mut game = game();
    run(&mut game, 6.0);
    for r in &game.runs.all {
        let it = &game.items[r.item];
        assert!(it.pos.distance(r.route.out.at) < 0.15, "{} walked off: {:?} from {:?}", r.route.tag, it.pos, r.route.out.at);
        assert!((it.rot * Vec3::Y).y > 0.95, "{} fell over", r.route.tag);
        for (what, spot) in [("out", r.route.out), ("in", r.route.into)] {
            for p in [spot.at.xz(), spot.stand] {
                assert!(game.world.ground(p.x, p.y).water.is_none());
                let hit = game.world.obstacles_near(p.x, p.y).find(|o| {
                    let q = o.to_local(Vec3::new(p.x, o.centre.y, p.y)).abs();
                    q.x < o.half.x + 0.1 && q.z < o.half.z + 0.1
                });
                assert!(hit.is_none(), "{} {what} is inside {:?}", r.route.tag, hit.map(|o| o.look));
            }
        }
    }
    let own: Vec<_> = game.world.obstacles.iter().filter(|o| matches!(o.look, Look::JobBoard | Look::Store)).collect();
    assert_eq!(own.len(), 8);
    for a in own {
        for b in game.world.obstacles.iter().filter(|b| b.centre != a.centre) {
            let reach = a.half.x.max(a.half.z) + b.half.x.max(b.half.z);
            let q = a.to_local(b.centre).abs();
            // The trough stands along its fence, and the stores stand in a row.
            assert!(a.centre.xz().distance(b.centre.xz()) > reach || q.x > a.half.x || q.z > a.half.z, "{:?} is in {:?}", a.look, b.look);
        }
    }
}

#[test]
fn a_load_is_taken_off_the_rack_and_used_up_and_wanted_again() {
    let mut game = game();
    assert!(card_up(&game, Town::Saltgrass, FISH_RUN));
    let seen = deliver(&mut game, FISH_RUN);
    let item = game.runs.all[FISH_RUN].item;
    assert!(seen.contains(&Event::People(PeopleEvent::Handed(island::MARO, item))), "Maro takes it off the rack: {:?}", game.people[island::MARO].doing);
    assert!(seen.contains(&Event::Runs(RunsEvent::Supplied(FISH_RUN))), "and hangs it: {:?}", game.people[island::MARO].doing);
    let r = &game.runs.all[FISH_RUN];
    assert!(!r.packed && r.store > 0.99 && r.trips == 1);
    assert!(game.items[item].mass < 1.0 && !game.items[item].carried, "an empty box, loose for anybody");
    assert!(!card_up(&game, Town::Saltgrass, FISH_RUN), "its card is down");
    // It goes home in the night while nobody is looking, and is packed once
    // there is little enough left.
    game.place_rover(Vec2::new(2800.0, 2280.0), 0.0);
    at(&mut game, 4.0, 3.0);
    assert!(game.items[item].pos.distance(game.runs.all[FISH_RUN].route.out.at) < 0.2);
    at(&mut game, 4.0, 9.0);
    assert!(!game.runs.all[FISH_RUN].packed, "there is plenty left");
    at(&mut game, 5.0, 9.0);
    assert!(game.runs.all[FISH_RUN].packed);
    assert!(card_up(&game, Town::Saltgrass, FISH_RUN));
}

#[test]
fn every_load_can_be_handed_over_to_whoever_wants_it() {
    for k in [FUEL_RUN, FEED_RUN, PLANKS_RUN, FLOUR_RUN] {
        let mut game = game();
        // Renn wants no fuel at the bunker before there is somebody in it.
        if k == FUEL_RUN {
            assert!(!card_up(&game, Town::Saltgrass, k));
            crate::mend_the_dish(&mut game);
            at(&mut game, 3.0, 17.0);
            assert!(game.people[island::RENN].at().distance(island::RELAY) < 10.0);
            assert!(card_up(&game, Town::Saltgrass, k));
        }
        let seen = deliver(&mut game, k);
        assert!(seen.contains(&Event::Runs(RunsEvent::Supplied(k))), "{}: {:?} at {} with the rover at {}", game.runs.all[k].route.tag, game.people[game.runs.all[k].route.to].doing, game.people[game.runs.all[k].route.to].at(), game.rover.pos);
    }
}

#[test]
fn what_nobody_takes_a_neighbour_does() {
    let mut game = game();
    game.place_rover(Vec2::new(2700.0, 2040.0), 0.0);
    assert!(at(&mut game, 4.0, 3.0).iter().all(|e| !matches!(e, Event::Runs(_))), "one night is no time at all");
    let seen = at(&mut game, 6.0, 3.0);
    assert!(seen.contains(&Event::Runs(RunsEvent::Covered(FEED_RUN))), "{seen:?}");
    let r = &game.runs.all[FEED_RUN];
    assert!(!r.packed && r.store > 0.9 && r.trips == 0);
}

#[test]
fn a_load_on_the_rack_is_the_drivers_for_as_long_as_it_takes() {
    let mut game = game();
    game.place_rover(Vec2::new(2700.0, 2040.0), 0.0);
    let item = game.runs.all[FEED_RUN].item;
    put_aboard(&mut game, item);
    run(&mut game, 2.0);
    at(&mut game, 9.0, 3.0);
    assert!(game.runs.all[FEED_RUN].packed && game.aboard(item));
}

#[test]
fn an_empty_left_beside_a_parked_rover_still_gets_home() {
    let mut game = game();
    deliver(&mut game, FISH_RUN);
    let r = &game.runs.all[FISH_RUN];
    let (item, out, into) = (r.item, r.route.out.at, r.route.into.at);
    game.place_rover(into.xz() - Vec2::new(8.0, 0.0), 0.0);
    at(&mut game, 4.0, 3.0);
    assert!(game.items[item].pos.distance(into) < 0.5, "not from under its nose the first night");
    at(&mut game, 5.0, 3.0);
    assert!(game.items[item].pos.distance(out) < 0.5);
}

#[test]
fn there_is_wool_once_the_engine_runs() {
    let mut game = game();
    at(&mut game, 3.0, 13.0);
    assert!(!game.runs.all[WOOL_RUN].packed);
    game.errands[island::BELT_ERRAND].stage = Stage::Done;
    game.errands[island::BELT_ERRAND].finished = Some(game.clock);
    run(&mut game, 2.5);
    assert!(game.runs.all[WOOL_RUN].packed);
    assert!(card_up(&game, Town::Ramsfold, WOOL_RUN) && card_up(&game, Town::Saltgrass, WOOL_RUN));
}

#[test]
fn a_save_remembers_and_an_old_one_starts_fresh() {
    let mut game = game();
    deliver(&mut game, FISH_RUN);
    let text = game.save();
    let mut back = self::game();
    back.load(&text).unwrap();
    let (a, b) = (&game.runs.all[FISH_RUN], &back.runs.all[FISH_RUN]);
    assert_eq!((a.packed, a.rode, a.trips, a.since), (b.packed, b.rode, b.trips, b.since));
    assert!((a.store - b.store).abs() < 1e-4);
    let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
    old.as_object_mut().unwrap().remove("runs");
    back.load(&old.to_string()).unwrap();
    assert!(back.runs.all[FISH_RUN].packed && back.runs.all[FISH_RUN].trips == 0);
}

#[test]
fn matting_comes_after_a_few_loads_and_holds_the_next_one() {
    use tango_core::wear::{Gift, Keepsake};
    let mut game = game();
    assert!(!Keepsake::DeckMat.earned(&game.errands, &game.ledger));
    let item = game.runs.all[FUEL_RUN].item;
    for _ in 0..tango_core::runs::REGULAR {
        game.ledger.write(game.clock, Vec2::ZERO, tango_core::ledger::Deed::Supplied(island::RENN, item));
    }
    assert!(Keepsake::DeckMat.earned(&game.errands, &game.ledger));
    // The same hard stop with and without it: the load slides less.
    let mut slid = [0.0f32; 2];
    for (n, slid) in slid.iter_mut().enumerate() {
        let mut game = self::game();
        if n == 1 {
            game.wear.gifts.push(Gift { what: Keepsake::DeckMat, t: 0.0 });
        }
        game.place_rover(Vec2::new(2597.0, 2384.0), 0.0);
        let item = game.runs.all[FEED_RUN].item;
        put_aboard(&mut game, item);
        run(&mut game, 1.0);
        let place = |g: &Game| g.rover.rot.inverse() * (g.items[item].pos - g.rover.pos);
        let before = place(&game);
        let forward = game.rover.rot * Vec3::NEG_Z;
        // A steady shove a bare lid cannot hold and the ribs can.
        for _ in 0..12 {
            let it = &mut game.items[item];
            let (p, f) = (it.pos, forward * it.mass * 9.81 * 0.8);
            it.shove(p, f);
            game.tick(&IDLE, 1.0 / 240.0);
        }
        *slid = place(&game).distance(before);
    }
    assert!(slid[1] < slid[0], "matted {:.4} m, bare {:.4} m", slid[1], slid[0]);
}

#[test]
fn a_board_has_room_for_every_card_and_says_what_the_trip_is() {
    let mut game = game();
    for town in Town::ALL {
        let nails = game.nails(town);
        assert!(!nails.is_empty() && nails.len() <= board::room(town), "{} cards", nails.len());
        for job in nails {
            let trip = game.trip(job);
            assert!(trip.metres > 100.0 && trip.metres < 20_000.0, "{job:?} {trip:?}");
            assert_eq!(trip.ferry, game.nails(Town::Ramsfold).contains(&job), "{job:?} {trip:?}");
            assert_eq!(trip.tide, job == Job::Run(island::OIL_RUN), "only the holm lies over the sands: {job:?} {trip:?}");
        }
    }
    assert!(game.trip(Job::Run(FUEL_RUN)).climb > board::STEEP && game.trip(Job::Run(FISH_RUN)).climb < board::STEEP);
    // Wanted, being fitted, and then a word of thanks on the same nail.
    let belt = Job::Errand(island::BELT_ERRAND);
    assert_eq!(game.pinned(belt), Some(Pinned::Wanted));
    game.errands[island::BELT_ERRAND].stage = Stage::Working;
    assert_eq!(game.pinned(belt), None);
    game.errands[island::BELT_ERRAND].stage = Stage::Done;
    assert_eq!(game.pinned(belt), Some(Pinned::Thanks));
}

#[test]
fn a_card_is_looked_at_by_itself_and_remembered_until_the_load_arrives() {
    use tango_core::inspect::{Subject, card, place_of, rank};
    let game = game();
    let (k, ob) = game.world.obstacles.iter().enumerate().find(|(_, o)| o.look == Look::JobBoard && o.tint == 0).unwrap();
    let eye = ob.centre + ob.dir_to_world(Vec3::Z) * 4.0;
    let mut seen = 0;
    for (nail, job) in game.nails(Town::Saltgrass).into_iter().enumerate() {
        let card_there = Subject::Notice(k, nail);
        let Some((at, _)) = place_of(&game, card_there) else {
            assert_eq!(game.pinned(job), None);
            continue;
        };
        assert_eq!(rank(&game, eye, at - eye, 45.0).first(), Some(&card_there), "{job:?}");
        assert!(card(&game, card_there).now.len() >= 2);
        seen += 1;
    }
    assert!(seen >= 6);
}
