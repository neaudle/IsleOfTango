// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Getting Tango TV back on the air: the drive up to the dish with the
//! part, the handover at any hour, and what it does for the village.

use tango_core::board::Job;
use tango_core::cargo;
use tango_core::game::events::PeopleEvent::{Finished, Handed};
use tango_core::game::{DAY, Driver, Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island::{self, RELAY_ERRAND, RENN};
use tango_core::people::{self, Stage};
use tango_core::rover::Controls;
use tango_core::telly::{self, Showing};
use tango_core::weather::Sky;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };

fn game() -> Game {
    let mut game = crate::new_game();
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

fn load_part(game: &mut Game) -> usize {
    let item = game.errands[RELAY_ERRAND].item;
    let it = &mut game.items[item];
    it.pos = cargo::on_rack(&game.rover, it.half);
    it.rot = game.rover.rot;
    (it.vel, it.ang) = (Vec3::ZERO, Vec3::ZERO);
    it.wake();
    item
}

fn dish(game: &Game) -> Vec2 {
    game.world.places[game.world.place_named(island::TV_DISH).unwrap()].pos
}

/// The first long drive most people take, on the rover as it leaves the
/// depot and at walking pace: the part stays on the rack, and Renn is there.
#[test]
fn a_dawdler_on_the_starter_build_gets_the_part_there() {
    let mut game = game();
    let item = load_part(&mut game);
    let mut driver = Driver::to(&game.world, &game.rover, dish(&game), 1.6);
    let mut seconds = 0.0f32;
    while !driver.arrived() && seconds < 420.0 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        seconds += 1.0 / 60.0;
    }
    assert!(driver.arrived() && !game.rover.tipped(), "stopped at {} after {seconds:.0} s", game.rover.pos);
    assert!(seconds > 200.0, "that was no dawdle: {seconds:.0} s");
    assert!(game.rover.charge() > 0.8, "{:.2} left in the battery", game.rover.charge());
    let seen = run(&mut game, 40.0);
    assert!(seen.contains(&Event::People(Handed(RENN, item))), "Renn is {:?} at {}", game.people[RENN].doing, game.people[RENN].at());
}

/// Somebody who has only read the card can follow the boards there: the post
/// where the road leaves the village names it.
#[test]
fn the_boards_in_the_village_say_which_way_the_dish_is() {
    let world = game().world.clone();
    let there = world.place_named(island::TV_DISH).unwrap();
    let way = world.route(island::START, world.places[there].pos);
    let naming: Vec<_> = world.signs.iter().filter(|s| s.fingers.iter().any(|f| f.place == there)).collect();
    assert!(naming.len() >= 3, "only {} posts name it", naming.len());
    // How near the drive there passes to each, along the road and not only at
    // the points the route is made of.
    let off = |at: Vec2| {
        let to = |w: &[Vec2]| {
            let (from, along) = (w[0], w[1] - w[0]);
            (from + along * ((at - from).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0)).distance(at)
        };
        way.windows(2).map(to).fold(f32::MAX, f32::min)
    };
    let passed: Vec<f32> = naming.iter().map(|s| off(s.pos)).collect();
    assert!(passed.iter().any(|&d| d < 6.0), "none is right by the way there: {passed:?} m");
}

/// Loose stones are for further up the hill, not for a first errand.
#[test]
fn no_stones_come_down_on_the_way_to_the_dish() {
    let game = game();
    let way = game.world.route(island::START, dish(&game));
    for lie in tango_core::scree::lies(&game.world) {
        let near = way.iter().map(|p| p.distance(lie.fall)).fold(f32::MAX, f32::min);
        assert!(near > 12.0, "{} comes down at {}, {near:.0} m from the way", lie.tag, lie.fall);
    }
}

/// Hours late, in the middle of the night, and it is still the right time.
#[test]
fn the_picture_comes_back_whenever_the_part_does() {
    let mut game = game();
    assert_eq!((game.on_air(), game.showing()), (None, Showing::Snow));
    game.clock = 4.0 * DAY + 2.6 * 3600.0;
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    let (job, credit) = (Job::Errand(RELAY_ERRAND), game.stores.credit);
    let at = dish(&game);
    game.place_rover(at, 0.0);
    let item = load_part(&mut game);
    let seen = run(&mut game, 14.0);
    assert!(seen.contains(&Event::People(Handed(RENN, item))), "{:?}", game.people[RENN].doing);
    assert_eq!(game.stores.credit, credit + game.pay(job), "paid at the handover");
    // A save from the middle of it carries on.
    let saved = game.save();
    game.load(&saved).unwrap();
    // The work is done there and then, with whoever brought it looking on.
    let seen = run(&mut game, 40.0);
    assert!(seen.contains(&Event::People(Finished(RELAY_ERRAND))), "{:?}, {:.2} done", game.errands[RELAY_ERRAND].stage, game.errands[RELAY_ERRAND].progress);
    assert!(game.on_air().is_some() && game.showing() != Showing::Snow);
    assert_eq!(game.stores.credit, credit + game.pay(job), "and only once");
    let saved = game.save();
    let mut later = crate::new_game();
    later.load(&saved).unwrap();
    assert_eq!(later.errands[RELAY_ERRAND].stage, Stage::Done);
    assert!(later.on_air().is_some());
}

#[test]
fn the_neighbours_come_out_to_see_it_and_go_back_to_their_day() {
    let mut game = game();
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    let set = game.world.obstacles[telly::find(&game.world).unwrap()].centre.xz();
    let watching = |game: &Game| (0..game.people.len()).filter(|&i| telly::line(game, i) == Some("watching Tango TV")).collect::<Vec<_>>();
    run(&mut game, 5.0);
    assert!(watching(&game).is_empty(), "nobody stands about in front of snow");
    crate::mend_the_dish(&mut game);
    run(&mut game, 60.0);
    let crowd = watching(&game);
    assert!(crowd.len() >= 3, "only {} came", crowd.len());
    for &i in &crowd {
        let p = &game.people[i];
        assert!(p.at().distance(set) < 5.0);
        let off = game.world.obstacles[telly::find(&game.world).unwrap()].to_local(Vec3::new(p.at().x, 0.0, p.at().y)).x;
        assert!(off.abs() > 1.1, "{} stands between the rover and the picture, {off:.1} m off the middle", p.name);
        assert!(crowd.iter().all(|&j| i == j || game.people[j].at().distance(p.at()) > 0.5), "{} has no room", p.name);
    }
    // Tango pulling up behind them gets a glance, not a whole audience turned
    // round with its back to the picture.
    let front = game.world.obstacles[telly::find(&game.world).unwrap()].dir_to_world(Vec3::Z).xz();
    game.place_rover(set + front * 6.5, 0.0);
    run(&mut game, 12.0);
    let crowd = watching(&game);
    assert!(crowd.len() >= 3, "only {} stayed", crowd.len());
    let away = crowd.iter().filter(|&&i| (game.people[i].heading - people::heading_to(set - game.people[i].at())).cos() < 0.7).count();
    assert!(away <= 1, "{away} of {} have their backs to it", crowd.len());
    // Rain sends them in, and the novelty wears off by itself.
    game.clock += 3.5 * 3600.0;
    if game.minute_of_day() < 1050.0 {
        run(&mut game, 20.0);
        assert!(watching(&game).is_empty(), "still there: {:?}", watching(&game));
    }
}

/// Every bulletin gets its turn, and says what is so.
#[test]
fn what_is_on_is_true() {
    let mut game = game();
    crate::mend_the_dish(&mut game);
    let start = game.clock;
    let mut titles = Vec::new();
    for slot in 0..10 {
        game.clock = start + slot as f64 * 360.0 + 1.0;
        let (title, lines) = game.bulletin();
        assert!(!lines.is_empty() && lines.iter().all(|l| l.chars().count() <= telly::LETTERS), "{lines:?}");
        if let Showing::Lost(e) = game.showing() {
            assert_eq!(game.errands[e].stage, Stage::Waiting);
            assert!(!game.errands[e].known);
        }
        if title == "Next boat" {
            let next = tango_core::ferry::hhmm(tango_core::ferry::next_from(false, game.minute_of_day()));
            assert!(lines[0].ends_with(&next), "{lines:?}, but {next}");
        }
        titles.push(title);
    }
    for title in ["Tango TV", "Weather", "Lost and found", "Tern Holm road", "Next boat"] {
        assert!(titles.contains(&title), "never {title}: {titles:?}");
    }
}
