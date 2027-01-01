// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Isle of Tango: the window on the game. All rules live in `tango_core`.

mod binds;
mod chomp;
mod focus;
mod help;
mod hurry;
mod mount;
mod rest;
mod roadside;
mod sight;
mod save;
mod shelf;
mod slots;
#[cfg(test)]
#[path = "../../test_island.rs"]
mod test_island;

use bevy::prelude::*;
use tango_core::game::Game;
use tango_core::rover::Controls;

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

/// What the menu wants done once the window has closed.
static THEN: std::sync::Mutex<shelf::Next> = std::sync::Mutex::new(shelf::Next::Quit);

fn arg_after<'a>(args: &'a [String], flag: &str) -> Option<&'a [String]> {
    args.iter().position(|a| a == flag).map(|i| &args[i + 1..])
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{}", help::help());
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

    let give_up = |why: String| -> ! {
        eprintln!("{why}");
        std::process::exit(2)
    };
    let playing = matches!(launch, harness::Launch::Play);
    let still = matches!(launch, harness::Launch::Capture { .. });
    if still && args.iter().any(|a| matches!(a.as_str(), "--islands" | "--open" | "--new")) {
        give_up("Still captures cannot manage islands. Use --from FILE to photograph a save.".into());
    }
    let mut unkept = false;
    let kept = match &launch {
        harness::Launch::Mailbox { root, .. } if !args.iter().any(|a| ["--islands", "--save", "--from"].contains(&a.as_str())) => {
            // A playtest has a shelf of its own, thrown away with it.
            shelf::Shelf::at(root.join("islands")).map(Some)
        }
        _ => shelf::Shelf::from_args(&args, playing),
    };
    let shelf = kept.unwrap_or_else(|why| {
        if !playing || args.iter().any(|a| a == "--islands") {
            give_up(why);
        }
        // Better a visit that is not kept than no island at all.
        eprintln!("{why}");
        unkept = true;
        None
    });
    let managed = shelf.is_some();
    let asked_new = args.iter().any(|a| a == "--new");
    let wanted = arg_after(&args, "--open").and_then(|rest| rest.first()).map(String::as_str);
    let mut trouble = None;
    let (slot, resumed) = match &shelf {
        // A playtest starts afresh unless it says otherwise.
        Some(shelf) => match shelf.open(wanted, asked_new || !playing && wanted.is_none()) {
            Ok(opened) => {
                trouble = opened.trouble;
                (Some(opened.slot), opened.island)
            }
            Err(why) => give_up(why),
        },
        None => slots::start(&args, still).unwrap_or_else(|why| give_up(why)),
    };
    let new = resumed.is_none();
    if resumed.is_some() && shelf.is_none() && args.iter().any(|a| a == "--at" || a == "--minute") {
        eprintln!("--at and --minute only apply to new islands");
        std::process::exit(2);
    }
    let (mut game, saved_view) = match resumed {
        Some((game, session)) => (game, Some(session)),
        None => (Game::new(seed), None),
    };
    let seed = game.world.seed;
    let world = game.world.clone();
    if new && let Some(m) = arg_after(&args, "--minute").and_then(|r| r.first()?.parse::<f64>().ok()) {
        game.clock = m * 60.0;
    }
    if new && let Some(rest) = arg_after(&args, "--at")
        && let (Some(x), Some(z)) = (rest.first().and_then(|v| v.parse().ok()), rest.get(1).and_then(|v| v.parse().ok()))
    {
        let heading = rest.get(2).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0).to_radians();
        game.place_rover(Vec2::new(x, z), heading);
    }
    let (mut play, rig) = start_view(game, saved_view, windowless, still);
    if let (Some(shelf), Some(slot)) = (shelf, &slot) {
        // One that was picked from the menu opens as it was left, paused.
        let title = if new { playing || asked_new } else { playing && wanted.is_none() || trouble.is_some() };
        play.menu.set_up(shelf, &slot.path, new, title, trouble);
    } else if unkept {
        play.menu.title = true;
        play.menu.say("THIS ISLAND WILL NOT BE KEPT");
    }
    println!("Isle of Tango seed {seed},minute {:.0}", play.game.clock / 60.0);

    let mut app = App::new();
    let mut windows = WindowPlugin {
        primary_window: (!windowless).then(|| Window {
            title: "Isle of Tango".into(),
            resolution: size.into(),
            ..default()
        }),
        exit_condition: if windowless { bevy::window::ExitCondition::DontExit } else { bevy::window::ExitCondition::OnAllClosed },
        ..default()
    };
    if playing && slot.is_some() {
        save::protect_window(&mut app, &mut windows);
    }
    let mut plugins = DefaultPlugins.set(windows);
    if windowless {
        // No display server: a paced loop ticks the app and cameras draw to an image.
        plugins = plugins
            .disable::<bevy::winit::WinitPlugin>()
            .set(bevy::render::RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
    }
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
    if let Some(destination) = &slot {
        save::install(&mut app, destination.path.clone(), managed);
    } else {
        save::passing(&mut app);
    }
    if let AppExit::Error(code) = app.run()
        && windowless
    {
        std::process::exit(i32::from(code.get()));
    }
    let next = THEN.lock().map_or(shelf::Next::Quit, |next| next.clone());
    if next == shelf::Next::Quit {
        return;
    }
    let open = slot.as_ref().map(|slot| slot.path.as_str());
    if let (shelf::Next::Discard, Some(path)) = (&next, open)
        && let Err(why) = shelf::remove(std::path::Path::new(path))
        && why.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("Cannot delete {path}: {why}");
    }
    drop(slot);
    if let Err(why) = shelf::go(&args, &next) {
        give_up(format!("Cannot open another island: {why}"));
    }
}

fn start_view(mut game: Game, saved_view: Option<save::Session>, windowless: bool, still: bool) -> (Play, camera::Rig) {
    if let Some(session) = saved_view {
        // Even a single settling tick could finish a throw or shift a load.
        let (mut play, rig) = session.load(game, windowless);
        play.still = still.then_some(play::Still::Restored);
        return (play, rig);
    }
    if still {
        // A still is one paused moment: stand everybody where that minute has
        // them, let the rover settle on its springs, then hold the island
        // there for every view.
        let minute = game.clock;
        game.gather();
        game.look_up();
        for _ in 0..120 {
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
        game.clock = minute;
    }
    let mut play = Play::new(game, windowless);
    if still {
        play.still = Some(play::Still::Fresh);
        play.paused = true;
    } else {
        play.toggle_cinema();
    }
    let rig = camera::Rig::behind(&play.game.rover);
    (play, rig)
}
