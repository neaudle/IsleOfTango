// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The weather to come, half-hour by half-hour, over the depot, the Shoulder
//! and the summit. `cargo run -p tango_core --example forecast -- [DAYS] [SEED]`
use tango_core::{game::Game, glam::Vec2};

fn main() {
    let mut args = std::env::args().skip(1);
    let days: f64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(3.0);
    let seed: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(42);
    let game = Game::new(seed);
    let spots = [("depot", Vec2::new(2596.0, 2372.0)), ("shoulder", Vec2::new(2946.0, 2269.0)), ("summit", Vec2::new(2250.0, 1450.0))];
    let (mut rainy, mut foggy, mut grey, mut n) = (0, 0, 0, 0);
    let mut t = game.clock;
    println!("{:>9}  {}", "", spots.map(|s| format!("{:<27}", s.0)).join(" "));
    while t < game.clock + days * 86_400.0 {
        let row = spots.map(|(_, at)| {
            let sky = game.weather.at(t, at, game.world.height(at.x, at.y));
            n += 1;
            rainy += (sky.rain > 0.04) as u32;
            foggy += (sky.fog > 0.45) as u32;
            grey += (sky.cover > 0.6) as u32;
            format!("c{:.2} r{:.2} f{:.2} w{:.2}  ", sky.cover, sky.rain, sky.fog, sky.wet)
        });
        let m = (t.rem_euclid(86_400.0) / 60.0) as u32;
        println!("D{} {:02}:{:02}  {}  wind {:.0} m/s", (t / 86_400.0) as u32, m / 60, m % 60, row.join(" "), game.weather.wind(t).length());
        t += 1800.0;
    }
    let pc = |k: u32| 100.0 * k as f32 / n as f32;
    println!("rain {:.0}%  fog {:.0}%  overcast {:.0}%", pc(rainy), pc(foggy), pc(grey));
}
