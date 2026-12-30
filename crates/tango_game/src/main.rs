// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Isle of Tango: the window on the game. All rules live in `tango_core`.

mod chase;
mod chomp;
mod focus;
mod help;
mod mount;
mod rest;
mod roadside;
mod sight;
mod save;

use bevy::prelude::*;
use tango_core::game::Game;
use tango_core::rover::Controls;

pub use help::HELP;
pub use play::{CamMode, Island, MainCam, Play, Shot};

/// The order of a frame. Systems in one stage do not depend on each other
/// unless they say so themselves.
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Stage {
    /// Keys, mouse and playtest requests.
    Input,
    /// The island moves on.
    Simulate,
    /// Everything drawn is put where the game now has it.
    Show,
    /// The camera takes up its place.
    Camera,
    /// Whatever follows the camera: ground, plants, sky, light.
    Surroundings,
    /// Pictures and replies for tools, and leaving.
    Report,
}

// Every part of the client that adds systems of its own is a file (or a
// folder with a `mod.rs`) in `parts/`, found by the build and added in
// name order.
macro_rules! parts {
    ($($name:ident $file:literal,)*) => {
        $(
            #[path = $file]
            mod $name;
        )*

        const PARTS: &[fn(&mut App)] = &[$($name::plugin,)*];
    };
}

include!(concat!(env!("OUT_DIR"), "/parts.rs"));

fn arg_after<'a>(args: &'a [String], flag: &str) -> Option<&'a [String]> {
    args.iter().position(|a| a == flag).map(|i| &args[i + 1..])
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        return;
    }
    let seed = args.first().and_then(|a| a.parse::<u32>().ok()).unwrap_or(42);
    let launch = match harness::parse(&args) {
        Ok(launch) => launch,
        Err(why) => {
            eprintln!("{why}\nsee --help");
            std::process::exit(2);
        }
    };
    let windowless = launch.windowless();
    let size = arg_after(&args, "--window-size")
        .and_then(|rest| Some((rest.first()?.parse::<u32>().ok()?, rest.get(1)?.parse::<u32>().ok()?)))
        .filter(|(w, h)| (640..=4096).contains(w) && (480..=4096).contains(h))
        .unwrap_or((1440, 900));

    let save_path = arg_after(&args, "--save").map(|rest| {
        let Some(path) = rest.first().filter(|p| !p.is_empty() && !p.starts_with("--")) else {
            eprintln!("--save needs a file path");
            std::process::exit(2);
        };
        if matches!(launch, harness::Launch::Capture { .. }) {
            eprintln!("--save cannot be used with still captures");
            std::process::exit(2);
        }
        path.clone()
    });
    let resumed = save_path.as_ref().and_then(|path| {
        save::open(path.as_ref()).unwrap_or_else(|why| {
            eprintln!("Cannot open island {path}: {why}");
            std::process::exit(2);
        })
    });
    if resumed.is_some() && args.iter().any(|a| a == "--at" || a == "--minute") {
        eprintln!("--at and --minute only apply to new islands");
        std::process::exit(2);
    }
    let (mut game, saved_view) = match resumed {
        Some((game, mode)) => (game, Some(mode)),
        None => (Game::new(seed), None),
    };
    let seed = game.world.seed;
    let world = game.world.clone();
    if let Some(m) = arg_after(&args, "--minute").and_then(|r| r.first()?.parse::<f64>().ok()) {
        game.clock = m * 60.0;
    }
    if let Some(rest) = arg_after(&args, "--at")
        && let (Some(x), Some(z)) = (rest.first().and_then(|v| v.parse().ok()), rest.get(1).and_then(|v| v.parse().ok()))
    {
        let heading = rest.get(2).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0).to_radians();
        game.place_rover(Vec2::new(x, z), heading);
    }
    let still = matches!(launch, harness::Launch::Capture { .. });
    if still {
        // A still is one paused moment: stand everybody where that minute has
        // them, let the rover settle on its springs, then hold the island
        // there for every view.
        let minute = game.clock;
        tango_core::people::settle(&mut game.people, &game.world, minute);
        game.look_up();
        for _ in 0..120 {
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
        game.clock = minute;
        game.events.clear();
    }
    let play = if let Some(mode) = saved_view {
        Play::loaded(game, mode, windowless)
    } else {
        let mut play = Play::new(game, windowless);
        play.still = still;
        play.paused = still;
        if !still {
            play.toggle_cinema();
        }
        play
    };
    println!("Isle of Tango seed {seed}, minute {:.0}", play.game.clock / 60.0);

    let mut plugins = DefaultPlugins.set(WindowPlugin {
        primary_window: (!windowless).then(|| Window {
            title: "Isle of Tango".into(),
            resolution: size.into(),
            ..default()
        }),
        exit_condition: if windowless { bevy::window::ExitCondition::DontExit } else { bevy::window::ExitCondition::OnAllClosed },
        ..default()
    });
    if windowless {
        // No display server: a paced loop ticks the app and cameras draw to an image.
        plugins = plugins
            .disable::<bevy::winit::WinitPlugin>()
            .set(bevy::render::RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
    }
    let rig = camera::Rig::behind(&play.game.rover);
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::srgb(0.7, 0.8, 0.9)))
        .add_plugins(plugins)
        .configure_sets(Update, (Stage::Input, Stage::Simulate, Stage::Show, Stage::Camera, Stage::Surroundings, Stage::Report).chain())
        .insert_resource(Island(world))
        .insert_resource(play)
        .insert_resource(rig)
        .init_resource::<focus::Focus>()
        .insert_resource(harness::Target { windowless, size })
        .insert_resource(harness::Session::new(launch));
    for part in PARTS {
        part(&mut app);
    }
    if windowless {
        app.add_plugins(bevy::app::ScheduleRunnerPlugin::run_loop(std::time::Duration::from_secs_f64(1.0 / 60.0)));
        harness::install(&mut app, size);
    }
    if let Some(path) = save_path {
        save::install(&mut app, path);
    }
    if let AppExit::Error(code) = app.run()
        && windowless
    {
        std::process::exit(i32::from(code.get()));
    }
}
