// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Takes a grown-up, a child and nobody home down the bay road on the trailer
//! at one speed after another: how long it takes, how hard they have to hold
//! on, and where they come off if they do.

use std::sync::Arc;
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island;
use tango_core::people::{Doing, balance, heading_to};
use tango_core::rover::Controls;
use tango_core::trailer::Trailer;
use tango_core::world::World;

fn trip(world: &Arc<World>, who: Option<usize>, cruise: f32) -> String {
    let mut game = Game::in_world(world.clone(), island::START, island::START_HEADING);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    let door = game.people[who.unwrap_or(island::MARO)].door;
    let way = world.route(Vec2::new(2946.0, 2269.0), door);
    let ahead = (way[2] - way[1]).normalize();
    game.place_rover(way[1], heading_to(ahead));
    game.trailer = Some(Trailer::behind(&game.world, &game.rover));
    if let Some(who) = who {
        game.people[who].stand_at(world, way[1] - ahead + ahead.perp() * 2.5);
        let mut waited = 0;
        while game.people[who].doing != Doing::Riding && waited < 1200 {
            game.tick(&Controls::default(), 1.0 / 60.0);
            waited += 1;
        }
        for _ in 0..90 {
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
    }
    let mut driver = Driver::along(way, cruise);
    driver.next = 2;
    let (mut most, mut frames, mut fastest) = (0.0f32, 0, 0.0f32);
    while !driver.arrived() && frames < 60 * 150 && game.rover.pos.xz().distance(door) > 16.0 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        frames += 1;
        fastest = fastest.max(game.rover.speed());
        let t = game.trailer.as_ref().unwrap();
        if !t.hitched || t.body.tipped() || game.rover.tipped() {
            return format!("{:.0} s, the pair came to grief at {:.0?}", frames as f32 / 60.0, game.rover.pos.xz());
        }
        if let Some(p) = who.map(|w| &game.people[w]) {
            let Some(r) = p.lift() else {
                return format!("{:.0} s, off at {:.1} m/s ({:?}) at {:.0?}", frames as f32 / 60.0, game.rover.speed(), p.doing, p.at());
            };
            most = most.max(r.strain());
        }
    }
    format!("{:.0} s, up to {fastest:.1} m/s, strain {most:.2}", frames as f32 / 60.0)
}

fn main() {
    let world = Arc::new(World::new(42));
    let game = Game::in_world(world.clone(), island::START, island::START_HEADING);
    let child = game.people.iter().position(|p| p.young);
    let world = &world;
    std::thread::scope(|s| {
        let mut trips = Vec::new();
        for who in [None, Some(island::MARO), child] {
            let name = who.map_or("nobody".into(), |w| format!("{}, {:.0} kg", game.people[w].name, balance::mass(&game.people[w].build)));
            for cruise in [4.0, 7.0, 10.0, 13.0] {
                trips.push((format!("{name} at {cruise}"), s.spawn(move || trip(world, who, cruise))));
            }
        }
        for (name, trip) in trips {
            println!("{name}: {}", trip.join().unwrap());
        }
    });
}
