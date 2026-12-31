// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who goes fishing and what they catch, with nobody driving:
//! `cargo run --release -p tango_core --example angling -- [HOURS] [FROM]`, both
//! in island hours. Run it after changing how well they
//! bite, or when and how far anybody goes (`supper.rs`, `fishing.rs`).

use tango_core::cargo::ItemKind;
use tango_core::fishing::{Stage, biting};
use tango_core::game::Game;
use tango_core::people::{Act, Doing};
use tango_core::rover::Controls;

fn main() {
    let mut args = std::env::args().skip(1).filter_map(|a| a.parse::<f64>().ok());
    let hours = args.next().unwrap_or(6.0) as usize;
    let mut game = Game::new(42);
    if let Some(from) = args.next() {
        game.clock = (3.0 * 24.0 + from) * 3600.0;
        game.look_up();
        game.gather();
    }
    println!("{} places to fish from, {} houses", game.supper.marks.len(), game.supper.kitchens.len());
    let mut was: Vec<(Option<Stage>, bool)> = vec![(None, false); game.people.len()];
    let (mut bites, mut landed, mut lost) = (0, 0, 0);
    for _ in 0..hours {
        let (mut most, mut chats) = (0, 0);
        for k in 0..7200 {
            game.tick(&Controls::default(), 1.0 / 60.0);
            if k % 6 > 0 {
                continue;
            }
            let time = format!("{:02}:{:02}", (game.minute_of_day() / 60.0) as u32, game.minute_of_day() as u32 % 60);
            for (i, p) in game.people.iter().enumerate() {
                let now = (p.rod.map(|r| r.stage), p.rod.is_some());
                if now == was[i] {
                    continue;
                }
                match (was[i].0, now.0) {
                    (None, Some(_)) => println!("  {time} {} off out, {:.0} m", p.name, p.drawn.map_or(0.0, |d| d.at.distance(p.door))),
                    (_, Some(Stage::Playing)) => bites += 1,
                    (_, Some(Stage::Lost)) => {
                        lost += 1;
                        println!("  {time} {} loses one of {:.1} kg", p.name, p.rod.unwrap().kg);
                    }
                    (_, Some(Stage::Landing)) => {
                        landed += 1;
                        println!("  {time} {} lands one of {:.1} kg", p.name, p.rod.unwrap().kg);
                    }
                    (Some(_), None) => println!("  {time} {} home", p.name),
                    _ => {}
                }
                was[i] = now;
            }
            let fishing = |p: &&tango_core::people::Resident| matches!(p.doing, Doing::At(Act::Fish) | Doing::Hooked);
            most = most.max(game.people.iter().filter(fishing).count());
            chats += game.people.iter().filter(fishing).filter(|p| p.talk.is_some_and(|t| t.mine && t.t < 0.12 && !t.passing())).count();
        }
        println!(
            "{:02}:00  tide {:.1}  biting {:.2}  rain {:.1}  up to {most} fishing, {chats} talks there, {} fish on the bank, {} out of doors",
            (game.minute_of_day() / 60.0).round(), game.world.tide(), biting(game.clock), game.sky.rain,
            game.items.iter().filter(|it| it.kind == ItemKind::Fish && !it.carried).count(),
            game.people.iter().filter(|p| p.outdoors()).count(),
        );
    }
    println!("{bites} bites, {landed} landed, {lost} lost");
}
