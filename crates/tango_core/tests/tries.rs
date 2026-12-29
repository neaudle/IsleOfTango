// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The try-out yard: what the cooler gets over as it left the depot, what
//! it needs setting up for, and what the slate remembers of it.

use std::sync::{Arc, OnceLock};
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::events::TriesEvent;
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::kit::Fitting;
use tango_core::people::heading_to;
use tango_core::rover::{Controls, DriveMode};
use tango_core::setup::Setup;
use tango_core::tries::{AUKLET, TAGS};
use tango_core::winch::{Hook, Lever};
use tango_core::world::trials::{Shape, Trial, beams_at, worst};
use tango_core::world::World;

fn world() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

fn index(tag: &str) -> usize {
    world().trials.all.iter().position(|t| t.tag == tag).unwrap()
}

/// What came of a go at something.
#[derive(Debug)]
struct Went {
    done: bool,
    tipped: bool,
    /// The furthest along it got, m.
    along: f32,
    /// How often it was called done for the first time on the way.
    called: usize,
}

fn setting_out(tag: &str) -> Game {
    let t: Trial = world().trials.all[index(tag)];
    let mut game = Game::in_world(world(), t.at(Vec2::new(0.0, -1.0)), heading_to(t.way));
    // A dry night with nobody about to lend a hand.
    game.clock = 4.0 * 86_400.0 + 2.0 * 3600.0;
    tango_core::people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game
}

/// Drive at a trial the way a person would: hold a speed, keep to the line,
/// and give up once it is getting nowhere. Stops when a go at it is over.
fn drive(game: &mut Game, tag: &str, kmh: f32) -> Went {
    let k = index(tag);
    let t: Trial = game.world.trials.all[k];
    let line = |y: f32| if t.shape == Shape::Beams { beams_at(y, t.long) } else { 0.0 };
    let patience = if game.winch.stowed() { 4.0 } else { 40.0 };
    let end = t.long + 0.4;
    let mut went = Went { done: false, tipped: false, along: -9.0, called: 0 };
    let mut since = 0.0;
    while since < patience && went.along < end && !went.tipped {
        let r = &game.rover;
        let ahead = t.local(r.pos.xz()).y + 0.7;
        let to = t.at(Vec2::new(line(ahead), ahead)) - r.pos.xz();
        let f = r.forward().xz();
        let off = f.perp_dot(to).atan2(f.dot(to));
        let throttle = ((kmh / 3.6 - r.speed()) * 1.6 + 0.25).clamp(-1.0, 1.0);
        game.events.clear();
        game.tick(&Controls { throttle, steer: (off * 2.4).clamp(-1.0, 1.0), ..Default::default() }, 1.0 / 60.0);
        went.called += game.events.iter().filter(|e| **e == Event::Tries(TriesEvent::Cleared(k))).count();
        let along = t.local(game.rover.pos.xz()).y;
        since += 1.0 / 60.0;
        if along > went.along + 0.02 {
            (went.along, since) = (along, 0.0);
        }
        went.tipped = game.rover.tipped();
    }
    went.done = game.tries.done(k);
    went
}

/// A go at it set up some way, tyres already at their pressure.
fn go(tag: &str, kmh: f32, setup: Setup, soft: bool, boost: bool) -> Went {
    let mut game = setting_out(tag);
    let (at, heading) = (game.rover.pos.xz(), heading_to(game.rover.forward().xz()));
    game.setup = setup;
    game.rover.spec = setup.spec();
    game.place_rover(at, heading);
    if soft {
        game.rover.tyres.toggle();
    }
    if boost {
        game.rover.drive.mode = DriveMode::Boost;
    }
    while (game.rover.tyres.pressure() - game.rover.tyres.target()).abs() > 1.0 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    drive(&mut game, tag, kmh)
}

#[test]
fn as_it_left_the_depot_it_gets_over_most_of_the_yard() {
    for tag in ["logs", "humps", "lean", "beams", "table", "saddle"] {
        let went = go(tag, 9.0, Setup::default(), false, false);
        assert!(went.done && went.called == 1, "{tag}: {went:?}");
    }
}

#[test]
fn a_belly_let_down_low_hangs_up_on_the_logs_and_the_twist() {
    let low = Setup { ride: -2, ..Setup::default() };
    for tag in ["logs", "humps"] {
        let went = go(tag, 9.0, low, false, false);
        assert!(!went.done && !went.tipped, "{tag}: {went:?}");
    }
}

#[test]
fn the_goat_track_bank_asks_for_more_than_a_steady_foot() {
    let stock = go("goat", 9.0, Setup::default(), false, false);
    assert!(!stock.done && !stock.tipped, "{stock:?}");
    let geared = go("goat", 9.0, Setup { gearing: -2, ..Setup::default() }, true, false);
    assert!(geared.along > stock.along + 0.3, "low gears and soft tyres should tell: {geared:?} against {stock:?}");
    let boosted = go("goat", 9.0, Setup::default(), false, true);
    assert!(boosted.done, "{boosted:?}");
}

#[test]
fn only_a_line_over_the_top_gets_it_up_the_back() {
    let all = Setup { ride: -2, wheelbase: 2, gearing: -2, ..Setup::default() };
    let wheels = go("back", 9.0, all, true, true);
    assert!(!wheels.done && wheels.along < 1.0, "{wheels:?}");

    let mut game = setting_out("back");
    game.items.push(Item::at(ItemKind::Winch, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged("kit-winch"));
    game.fit(Fitting::Winch);
    assert!(game.cast_winch(None));
    for _ in 0..180 {
        game.tick(&Controls { handbrake: true, ..Controls::default() }, 1.0 / 60.0);
    }
    game.winch_lever(Lever::In);
    let hauled = drive(&mut game, "back", 6.0);
    assert!(hauled.done && !hauled.tipped, "{hauled:?} {:?}", game.winch.hook);
    let Hook::Set { pos, fast: true, .. } = game.winch.hook else { panic!("{:?}", game.winch.hook) };
    let t = game.world.trials.all[index("back")];
    assert!(pos.xz().distance(t.at(t.hitch().unwrap())) < 0.3, "caught on the hitching post");
}

#[test]
fn a_bank_is_as_steep_as_its_road_and_nothing_stands_in_the_way() {
    let w = world();
    assert_eq!(w.trials.all.len(), TAGS.len());
    for t in &w.trials.all {
        assert!(TAGS.contains(&t.tag));
        if let (Shape::Climb(grade), Some(name)) = (t.shape, t.road) {
            let road = w.roads.iter().find(|r| r.name == name).unwrap();
            assert_eq!((grade, t.surface), (worst(road), road.kind), "{name}");
            // And the ground the wheels are given really does climb like that.
            let up = |y: f32| {
                let p = t.at(Vec2::new(0.0, y));
                w.height(p.x, p.y) - w.untrodden(p.x, p.y)
            };
            assert!(((up(t.long * 0.8) - up(t.long * 0.2)) / (t.long * 0.6) - grade).abs() < 0.01, "{name}");
        }
        for ob in &w.obstacles {
            let p = t.local(ob.centre.xz());
            assert!(p.x.abs() > t.half || !(-1.2..t.long).contains(&p.y), "{:?} stands on {}", ob.look, t.tag);
        }
    }
    assert!(AUKLET.iter().all(|tag| TAGS.contains(tag)) && !AUKLET.contains(&"back"));
}

#[test]
fn the_slate_counts_what_was_driven_and_is_kept() {
    let k = index("beams");
    let t = world().trials.all[k];
    let start = t.at(Vec2::new(0.0, -1.0));
    // Picked up half way and set down past the end is a go, and no more.
    let mut game = setting_out("beams");
    while t.local(game.rover.pos.xz()).y < 0.4 {
        game.tick(&Controls { throttle: 0.4, ..Controls::default() }, 1.0 / 60.0);
    }
    game.place_rover(t.at(Vec2::new(0.0, t.long + 0.6)), heading_to(t.way));
    game.tick(&Controls::default(), 1.0 / 60.0);
    assert_eq!(game.tries.book[k], (None, 1), "set down at the far end, it has not been over");
    game.place_rover(start, heading_to(t.way));
    assert!(drive(&mut game, "beams", 6.0).done);
    let (first, goes) = game.tries.book[k];
    assert!(first.is_some() && goes == 2);

    let mut later = setting_out("logs");
    later.load(&game.save()).unwrap();
    assert_eq!(later.tries.book, game.tries.book);
    // Done again, it is one more go; the day it was first done stands.
    later.place_rover(start, heading_to(t.way));
    let again = drive(&mut later, "beams", 6.0);
    assert!(again.along > t.long && again.called == 0, "{again:?}");
    assert_eq!(later.tries.book[k], (first, 3));
}
