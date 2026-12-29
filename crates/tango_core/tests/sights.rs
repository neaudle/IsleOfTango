// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bring somebody what they were waiting for and they may have something
//! to show you: they come over, wave the rover along and walk there with
//! it behind. And what is there minds how it is come up to.

use std::sync::Arc;
use tango_core::cargo;
use tango_core::game::events::OttersEvent::Came;
use tango_core::game::events::PeopleEvent::{Answered, Bumped, Showed};
use tango_core::game::{Driver, Event, Game};
use tango_core::gesture::Gesture;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::ledger::Deed;
use tango_core::otters::{COVE, Doing as Otter};
use tango_core::people::Doing;
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::World;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const STEP: f32 = 1.0 / 60.0;

fn game() -> Game {
    let mut game = Game::in_world(Arc::new(World::new(42)), island::START, 0.0);
    game.bot = None;
    game.force_sky(Some(Sky::FAIR));
    game
}

/// Parked beside Tove with her paint on the rack.
fn with_paint() -> Game {
    let mut game = game();
    game.place_rover(game.people[island::TOVE].at() + Vec2::new(-3.0, 1.0), 0.0);
    let item = game.errands[island::PAINT_ERRAND].item;
    game.items[item].pos = cargo::rack_centre(&game.rover) + Vec3::Y * 0.08;
    game.items[item].rot = game.rover.rot;
    game
}

/// Run until she is doing what `want` says. What was seen on the way, and
/// whether it came to that.
fn until(game: &mut Game, seconds: f32, mut drive: impl FnMut(&Game) -> Controls, want: impl Fn(&Game) -> bool) -> (bool, Vec<Event>) {
    let mut seen = Vec::new();
    for _ in 0..(seconds / STEP) as usize {
        let input = drive(game);
        game.tick(&input, STEP);
        seen.append(&mut game.events);
        if want(game) {
            return (true, seen);
        }
    }
    (false, seen)
}

fn tove(game: &Game) -> Doing {
    game.people[island::TOVE].doing
}

/// Drive after her the way a player would, round what she goes round, and
/// stop a little short.
fn follow() -> impl FnMut(&Game) -> Controls {
    let mut steps: Vec<Vec2> = Vec::new();
    move |game| {
        let her = game.people[island::TOVE].at();
        let rover = game.rover.pos.xz();
        if steps.last().is_none_or(|s| s.distance(her) > 0.5) {
            steps.push(her);
        }
        // What is behind the rover, or under it, is done with.
        while steps.len() > 1 && steps[0].distance(rover) < 1.6 {
            steps.remove(0);
        }
        if her.distance(rover) < 4.5 { IDLE } else { Driver { precise: false, ..Driver::creep(steps[0]) }.controls_at(&game.rover, 2.4) }
    }
}

trait At {
    fn controls_at(self, rover: &tango_core::rover::Rover, cruise: f32) -> Controls;
}
impl At for Driver {
    fn controls_at(mut self, rover: &tango_core::rover::Rover, cruise: f32) -> Controls {
        self.cruise = cruise;
        self.controls(rover)
    }
}

#[test]
fn tove_walks_a_rover_that_brought_her_paint_down_to_the_otters() {
    let mut game = with_paint();
    let cove = game.world.place_named(COVE).unwrap();
    let (asked, _) = until(&mut game, 40.0, |_| IDLE, |g| matches!(tove(g), Doing::Inviting(_)));
    assert!(asked, "she never came over: {:?}", tove(&game));
    assert!(game.errands[island::PAINT_ERRAND].delivered.is_some());
    assert!(game.people[island::TOVE].at().distance(game.rover.pos.xz()) < 2.5);

    let (there, seen) = until(&mut game, 150.0, follow(), |g| matches!(tove(g), Doing::Showing(t) if t > 2.0));
    let p = &game.people[island::TOVE];
    assert!(there, "she never got there: {:?} at {}, rover at {}", p.doing, p.at(), game.rover.pos);
    assert!(seen.contains(&Event::People(Showed(island::TOVE, cove))));
    assert!(!seen.iter().any(|e| matches!(e, Event::People(Bumped(_)))), "it ran into her");
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Showed(..))), 1);
    // Dry, upright, and close enough to see what she is pointing at.
    assert!(!game.rover.flooded && !game.rover.tipped());
    let raft = game.otters.as_ref().unwrap();
    assert!(raft.met && game.rover.pos.xz().distance(raft.cove.middle) < 25.0);
    assert!(p.arm_out() > 0.9 && p.forward().xz().dot((raft.cove.middle - p.at()).normalize()) > 0.8);
    // It has come up behind her, and the cove goes in the logbook.
    until(&mut game, 2.0, follow(), |g| g.found[cove].is_some());
    assert!(game.found[cove].is_some(), "the rover is not at the cove: {}", game.rover.pos);

    // Then she goes back to her boat, and does not ask twice.
    let (back, _) = until(&mut game, 200.0, |_| IDLE, |g| matches!(tove(g), Doing::At(_)) && g.people[island::TOVE].at().distance(island::SKIFF) < 6.0);
    assert!(back, "she did not go back to work: {:?}", tove(&game));
    let beside = game.people[island::TOVE].at() + Vec2::new(-3.0, 1.0);
    game.place_rover(beside, 0.0);
    let (again, _) = until(&mut game, 20.0, |_| IDLE, |g| matches!(tove(g), Doing::ToInvite));
    assert!(!again);
}

#[test]
fn a_rover_that_does_not_come_gets_a_shrug_and_she_gets_on_with_her_day() {
    let mut game = with_paint();
    let (off, _) = until(&mut game, 45.0, |_| IDLE, |g| matches!(tove(g), Doing::Leading(_)));
    assert!(off);
    // She looks back for it before she has gone far, and gives up in the end.
    let (gave_up, _) = until(&mut game, 80.0, |_| IDLE, |g| !matches!(tove(g), Doing::Leading(_)));
    assert!(gave_up);
    let p = &game.people[island::TOVE];
    assert!(p.shrug > 0.0 && p.at().distance(game.rover.pos.xz()) < 14.0);
    let (back, _) = until(&mut game, 60.0, |_| IDLE, |g| matches!(tove(g), Doing::At(_)));
    assert!(back);
}

#[test]
fn nobody_offers_before_the_rover_has_done_anything_for_them() {
    let mut game = game();
    game.place_rover(game.people[island::TOVE].at() + Vec2::new(-3.0, 1.0), 0.0);
    let (asked, _) = until(&mut game, 25.0, |_| IDLE, |g| matches!(tove(g), Doing::ToInvite));
    assert!(!asked);
}

/// On the sand above the raft, nose to the water.
fn on_the_beach() -> Game {
    let mut game = game();
    let shore = game.otters.as_ref().unwrap().cove.shore;
    // Wherever the tide has left the edge of the water.
    let shore = (0..200).map(|k| shore + Vec2::Y * (k as f32 * 0.1)).find(|p| game.world.ground(p.x, p.y).water.is_some()).unwrap();
    game.place_rover(shore - Vec2::Y * 3.0, std::f32::consts::PI);
    game
}

fn bold(game: &Game) -> tango_core::otters::Otter {
    *game.otters.as_ref().unwrap().all.iter().find(|o| o.bold).unwrap()
}

#[test]
fn a_rover_that_stands_still_gets_looked_at_and_can_answer() {
    let mut game = on_the_beach();
    let (came, seen) = until(&mut game, 60.0, |_| IDLE, |g| bold(g).doing == Otter::Watching);
    assert!(came && seen.contains(&Event::Otters(Came)), "nobody came: {:?}", bold(&game));
    let near = bold(&game).pos.distance(game.rover.pos.xz());
    assert!((1.5..9.0).contains(&near), "it stopped {near} m off");
    // Wiggle the wheels at it, and over it goes.
    let mut t = 0.0;
    let (rolled, seen) = until(&mut game, 4.0, |_| { t += STEP; Gesture::Wiggle.hands(t).unwrap_or(IDLE) }, |g| bold(g).doing == Otter::Rolling);
    assert!(rolled, "it took no notice: {:?}", bold(&game));
    assert!(!seen.iter().any(|e| matches!(e, Event::People(Answered(..)))));
    // It goes home when it has seen enough.
    let (home, _) = until(&mut game, 90.0, |_| IDLE, |g| bold(g).doing == Otter::Resting && bold(g).pos.distance(g.otters.as_ref().unwrap().cove.middle) < 6.0);
    assert!(home, "{:?}", bold(&game));
}

#[test]
fn a_rover_that_comes_tearing_down_the_beach_sends_them_all_under() {
    let mut game = game();
    let shore = game.otters.as_ref().unwrap().cove.shore;
    game.place_rover(shore - Vec2::Y * 24.0, std::f32::consts::PI);
    let go = Controls { throttle: 1.0, ..IDLE };
    let (under, _) = until(&mut game, 8.0, |_| go, |g| g.otters.as_ref().unwrap().all.iter().all(|o| o.doing == Otter::Diving));
    assert!(under, "they stayed put at {} m/s, {} m off", game.rover.vel.length(), game.rover.pos.xz().distance(shore));
    // Left alone they all come back to where they lay.
    game.place_rover(island::START, 0.0);
    let settled = |g: &Game| g.otters.as_ref().unwrap().all.iter().all(|o| o.pos.distance(g.otters.as_ref().unwrap().cove.middle) < 6.0 && o.doing != Otter::Watching);
    until(&mut game, 10.0, |_| IDLE, |_| false);
    let (back, _) = until(&mut game, 60.0, |_| IDLE, settled);
    assert!(back);
    let raft = game.otters.as_ref().unwrap();
    for o in &raft.all {
        assert!(game.world.water_level(o.pos.x, o.pos.y) - game.world.land_height(o.pos.x, o.pos.y) > 0.3, "an otter is aground at {}", o.pos);
    }
}
