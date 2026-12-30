// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Isle of Tango: the window on the game. All rules live in `tango_core`;
//! this crate takes the player's hands to the rover's controls, draws the
//! island, and offers the same game to capture and playtest tools.
//!
//! Where things go. This file only starts the game up. Each part of what
//! is drawn is a module in `parts/` with a `plugin` function that adds its
//! own systems to a `Stage`; to add one, write the file. Nothing lists
//! them. `play` is the session every part reads, `input` the keys, `camera`
//! the views, `things` whatever lies loose (a file per kind under
//! `things/kinds/`), `hud` the instruments and panels (one file each under
//! `hud/`), and `harness` the windowless captures and playtests (commands
//! and report sections under `harness/`). Beside this file are the helpers
//! with no systems of their own.

mod chase;
mod chomp;
mod focus;
mod help;
mod mount;
mod notice_view;
mod osd;
mod pictures;
mod rest;
mod roadside;
mod settings;
mod sight;
mod storage;
mod switchbox;
mod trial;
mod waiting;
mod workbench;

use bevy::prelude::*;
use bevy_egui::EguiPlugin;
use tango_core::game::Game;
use tango_core::rover::Controls;

pub use help::HELP;
pub use play::{CamMode, Island, MainCam, Page, Panel, Play, Shot};

/// The order of a frame. Systems in one stage do not depend on each other
/// unless they say so themselves.
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Stage {
    /// Keys, mouse and playtest requests set what is held.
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

    let mut game = Game::new(seed);
    let world = game.world.clone();
    let ordinary = matches!(launch, harness::Launch::Play);
    // Asked for a place, an hour or a new game: straight to the wheel in one.
    let workshop = args.iter().any(|a| a == "--workshop");
    let fresh = workshop || args.iter().any(|a| matches!(a.as_str(), "--new" | "--minute" | "--at"));
    let slot = match &launch {
        harness::Launch::Play if workshop => storage::Slot::player().map(|s| storage::Slot::new(s.root().join("workshop"))),
        harness::Launch::Play => storage::Slot::player(),
        harness::Launch::Mailbox { root, .. } => Some(storage::Slot::new(root.join("session"))),
        harness::Launch::Capture { .. } => None,
    };
    if let Some(m) = arg_after(&args, "--minute").and_then(|r| r.first()?.parse::<f64>().ok()) {
        game.clock = m * 60.0;
    }
    if !workshop && let Some(rest) = arg_after(&args, "--at")
        && let (Some(x), Some(z)) = (rest.first().and_then(|v| v.parse().ok()), rest.get(1).and_then(|v| v.parse().ok()))
    {
        let heading = rest.get(2).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0).to_radians();
        game.place_rover(Vec2::new(x, z), heading);
    }
    let still = matches!(launch, harness::Launch::Capture { .. });
    if still && !workshop {
        // A still is one paused moment: stand everybody where that minute has
        // them, let the rover settle on its springs, then hold the island
        // there for every view.
        let minute = game.clock;
        game.sail();
        tango_core::people::settle(&mut game.people, &game.errands, &game.world, minute);
        game.look_up();
        for _ in 0..120 {
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
        game.clock = minute;
        game.events.clear();
    }
    let mut play = Play::new(game, slot, windowless);
    play.paused = still;
    play.still = still;
    if ordinary {
        play.settings = play.slot.as_ref().map(settings::Settings::read).unwrap_or_default();
        if fresh {
            play.slot = play.slot.as_ref().map(storage::Slot::another).transpose().unwrap_or_else(|e| {
                eprintln!("Could not start a separate game: {e}");
                std::process::exit(1);
            });
        } else {
            play.open_title();
        }
    }
    if workshop {
        play.game.strip_kit();
        workbench::test_yard(&mut play);
    } else if ordinary && args.iter().any(|a| a == "--at") {
        // Set down somewhere else, it has to have something to drive.
        play.game.strip_kit();
    } else if ordinary && fresh {
        workbench::opening(&mut play);
    }
    println!("Isle of Tango seed {seed}, minute {:.0}", play.game.clock / 60.0);

    let mut plugins = DefaultPlugins.set(WindowPlugin {
        primary_window: (!windowless).then(|| Window {
            title: "Isle of Tango".into(),
            resolution: size.into(),
            ..default()
        }),
        close_when_requested: !ordinary,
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
        .insert_resource(bevy_egui::EguiGlobalSettings { auto_create_primary_context: false, ..default() })
        .add_plugins(plugins)
        .add_plugins(EguiPlugin::default())
        // New letters are drawn into the font sheet in the same frame as the
        // words that need them; unordered, that frame shows blanks instead.
        .configure_sets(PostUpdate, bevy_egui::EguiPostUpdateSet::PostProcessOutput.before(bevy::asset::AssetEventSystems))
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
    if let AppExit::Error(code) = app.run()
        && windowless
    {
        std::process::exit(i32::from(code.get()));
    }
}
