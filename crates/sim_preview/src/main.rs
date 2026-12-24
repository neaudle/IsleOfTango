mod activity;
mod air_service;
mod ambient;
mod args;
mod asset_watch;
mod boat;
mod bridge;
mod cast;
mod cast_data;
mod cc0;
mod chronicle;
mod clouds;
mod construction;
mod cookout;
mod crossings;
mod exterior;
mod falls;
mod feedback;
mod ferry;
mod field_game;
mod figure;
mod finder;
mod frame_bench;
mod free_camera;
mod freight;
mod furniture;
mod gait;
mod goods;
mod hand_objects;
mod harbor_story;
mod hot_springs;
mod household_goods;
mod hydroponics;
mod infra;
mod interior;
mod keepsakes;
mod kenney;
mod landmark;
mod laundry;
mod lights;
mod navigation;
mod observer;
mod occupancy;
mod panel;
mod parcels;
mod pip;
mod playtest;
mod ports;
mod power;
mod props;
mod road_rides;
mod roof_cutaway;
mod room_cutaway;
mod ruins;
mod scenario;
mod scene;
mod services;
#[cfg(test)]
mod sim_scan;
mod smoke;
#[cfg(target_os = "macos")]
mod soundscape;
mod speed_keys;
mod spirit;
mod storage_scenes;
mod storefront;
mod storm_damage;
mod streams;
mod style;
mod surf;
mod table_game;
mod tango_models;
mod target_range;
mod terrain;
mod water;
mod why;
mod wild;
mod wildlife;
mod wind_grass;
mod work_tools;
mod workbenches;
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use bridge::*;
use scene::*;
use sim_core::Act;
use speed_keys::{SPEED_KEYS, speed_for_key};
#[derive(Resource)]
struct View {
    reading_width: f32,
    aim: Vec3,
    focus: Vec3,
    zoom: f32,
    span: f32,
    yaw: f32,
    tilt: f32,
    selected: usize,
    room: Option<usize>,
    ferry: Option<ferry::Crossing>,
    follow: bool,
    sequence_resident: Option<usize>,
    inspect: bool,
    quiet_ui: bool,
    conversation_cues: bool,
    floor: usize,
    roofs: bool,
    cut: bool,
    options: [bool; 12],
    event: Option<u64>,
    event_back: Vec<u64>,
    finder: finder::Finder,
    peek: Option<finder::Target>,
    peek_ferry: Option<ferry::Crossing>,
    embodiment: Option<navigation::Embodiment>,
    navigation: std::collections::VecDeque<navigation::Stop>,
    story_room: Option<usize>,
    story_order: Option<u64>,
    /// The harbor account whose story the Log is following, by report event ID.
    story_report: Option<u64>,
    story_events: Vec<sim_core::Event>,
    history: bool,
    kind: String,
    person: String,
    place: String,
    after: String,
    pointer: bool,
    keyboard: bool,
    fps: f32,
    roads: bool,
    atlas: bool,
    atmosphere: bool,
    #[cfg(target_os = "macos")]
    ambience: bool,
    #[cfg(target_os = "macos")]
    ambience_gain: f32,
}
impl Default for View {
    fn default() -> Self {
        let aim = Vec3::new(86., 0., 347.);
        Self {
            reading_width: 0.,
            aim,
            focus: aim,
            zoom: 316.,
            span: 316.,
            yaw: -0.57,
            tilt: 0.67,
            selected: 0,
            room: None,
            ferry: None,
            follow: false,
            sequence_resident: None,
            inspect: false,
            quiet_ui: false,
            conversation_cues: true,
            floor: 1,
            roofs: true,
            cut: false,
            options: [
                false, false, false, false, false, false, false, false, false, false, false, false,
            ],
            event: None,
            event_back: Vec::new(),
            finder: Default::default(),
            peek: None,
            peek_ferry: None,
            embodiment: None,
            navigation: Default::default(),
            story_room: None,
            story_order: None,
            story_report: None,
            story_events: Vec::new(),
            history: false,
            kind: String::new(),
            person: String::new(),
            place: String::new(),
            after: String::new(),
            pointer: false,
            keyboard: false,
            fps: 0.,
            roads: false,
            atlas: false,
            atmosphere: true,
            #[cfg(target_os = "macos")]
            ambience: false,
            #[cfg(target_os = "macos")]
            ambience_gain: 1.,
        }
    }
}
impl View {
    fn hold_camera(&mut self) {
        self.aim = self.focus;
        self.zoom = self.span;
    }

    fn release_follow(&mut self) {
        if self.follow {
            self.hold_camera();
            self.follow = false;
            self.ferry = None;
        }
    }

    fn reset_camera(&mut self) {
        self.embodiment = None;
        let defaults = Self::default();
        self.aim = defaults.aim;
        self.focus = defaults.focus;
        self.zoom = defaults.zoom;
        self.span = defaults.span;
        self.yaw = defaults.yaw;
        self.tilt = defaults.tilt;
        self.follow = false;
    }

    fn island(&mut self) {
        self.embodiment = None;
        self.aim = Vec3::new(10000., 0., 0.);
        self.focus = self.aim;
        self.zoom = 34000.;
        self.span = self.zoom;
        self.yaw = 0.;
        self.tilt = 0.9;
        self.follow = false;
        self.ferry = None;
        self.inspect = false;
        self.peek = None;
        self.peek_ferry = None;
        self.room = None;
    }
    fn harbor(&mut self) {
        self.embodiment = None;
        self.aim = Vec3::new(39., 0., 323.);
        self.focus = self.aim;
        self.zoom = 165.;
        self.span = self.zoom;
        self.yaw = -0.52;
        self.tilt = 0.69;
        self.follow = false;
        self.ferry = None;
        self.inspect = false;
        self.peek = None;
        self.peek_ferry = None;
        self.room = None;
        self.atlas = false;
        self.options[8] = false;
        self.options[10] = false;
    }
}
const WINDOWLESS_CAPTURE: &str = "--windowless-capture";

fn exact_capture(args: &[String], built: Option<&str>) -> Result<bool, &'static str> {
    let Some(index) = args.iter().position(|arg| arg == WINDOWLESS_CAPTURE) else {
        return Ok(false);
    };
    let sha = args.get(index + 1).map(String::as_str);
    if !sha.is_some_and(playtest::full_sha) || sha != built {
        return Err("windowless capture requires the exact build commit");
    }
    // Still captures use the existing camera setup and save points. Keep
    // interactive modes and scripted simulation changes out of this launch.
    let [seed, minute_flag, minute, camera, rest @ ..] = &args[..index] else {
        return Err("windowless capture requires SEED --minute MINUTE and a still camera");
    };
    let camera_fields = match camera.as_str() {
        "--capture-town" => 3,
        "--capture-harbor" => 0,
        "--capture-pose" => 8,
        _ => return Err("windowless capture requires a town, harbor or free camera still"),
    };
    if index + 2 != args.len()
        || seed.parse::<u64>().is_err()
        || minute_flag != "--minute"
        || minute.parse::<u64>().is_err()
        || rest.len() < camera_fields
        || rest[..camera_fields]
            .iter()
            .any(|arg| arg.starts_with("--"))
        || (camera == "--capture-town"
            && !rest[..3]
                .iter()
                .all(|field| field.parse::<f32>().is_ok_and(f32::is_finite)))
    {
        return Err("invalid windowless capture arguments");
    }
    match &rest[camera_fields..] {
        [] => Ok(true),
        [flag] if flag == "--game-only" && camera == "--capture-pose" => Ok(true),
        [flag, w, h]
            if flag == "--window-size"
                && w.parse::<u32>().is_ok_and(|w| (640..=4096).contains(&w))
                && h.parse::<u32>().is_ok_and(|h| (480..=4096).contains(&h)) =>
        {
            Ok(true)
        }
        _ => Err("invalid windowless capture options"),
    }
}

fn main() {
    frame_bench::mark_launch();
    let mut given: Vec<String> = std::env::args().skip(1).collect();
    let isolated = playtest::mailbox::launch(
        &given,
        option_env!("ISLE_BUILD_COMMIT").or(option_env!("ISLE_CHECKOUT_COMMIT")),
    )
    .unwrap_or_else(|why| {
        eprintln!("{why}");
        std::process::exit(2);
    });
    let (mailbox_session, mailbox) = match isolated {
        Some((session, mailbox)) => {
            given.clear();
            (Some(session), Some(mailbox))
        }
        None => (None, None),
    };
    let exact_capture =
        exact_capture(&given, option_env!("ISLE_CHECKOUT_COMMIT")).unwrap_or_else(|why| {
            eprintln!("{why}");
            std::process::exit(2);
        });
    let windowless = exact_capture || mailbox.as_ref().is_some_and(|mailbox| mailbox.windowless);
    let harbor_story_capture = arg_after(&given, "--capture-harbor-story");
    let boat_scene = given.iter().find(|s| {
        matches!(
            s.as_str(),
            "--boat-assist" | "--boat-assist-control" | "--harbor-news"
        )
    });
    let requested_seed = match args::parse_launch(&given) {
        args::Launch::Run(args::Seed::Fixed(seed)) => seed,
        args::Launch::Run(args::Seed::Random) => rand::random_range(1..=999_999_999),
        args::Launch::Help => {
            print!("{}", args::HELP);
            std::process::exit(0);
        }
        args::Launch::BadSeed(value) => {
            eprintln!("not a seed: {value}");
            eprintln!("{}", args::USAGE);
            std::process::exit(2);
        }
    };
    // A scenario file sets its own seed, people and opening minute, and plays
    // its window before the window opens.
    let mut scenario_launch = arg_after(&given, "--scenario").map(|path| {
        let arm = if given.iter().any(|a| a == "--scenario-control") {
            sim_doctor::scenario::spec::Arm::Control
        } else {
            sim_doctor::scenario::spec::Arm::Intervention
        };
        let asked = arg_after(&given, "--minute").and_then(|m| m.parse::<u64>().ok());
        // A scenario is required world data: Preview never fills a gap in it
        // with made-up state, unlike a missing model (see `asset_watch`).
        scenario::open(path, arm, asked).unwrap_or_else(|why| {
            eprintln!("{why}");
            eprintln!(
                "Preview did not open: the scenario world could not be built. Fix the file, \
                 or open the last playable island without it: cargo run -p sim_preview -- 42"
            );
            std::process::exit(2);
        })
    });
    // A free-camera pose is checked before anything is simulated, so a bad
    // value fails fast instead of falling back to the overhead camera.
    let free_pose = free_camera::from_args(&given).unwrap_or_else(|why| {
        eprintln!("{why}");
        std::process::exit(2);
    });
    // A playtest session is bound to the commit this binary was built from
    // and refuses scene flags, so it can only drive ordinary Preview.
    let playtest = playtest::Session::from_args(&given, option_env!("ISLE_BUILD_COMMIT"))
        .unwrap_or_else(|why| {
            eprintln!("{why}");
            std::process::exit(2);
        })
        .or(mailbox_session);
    let jetty_scene = arg_after(&given, "--capture-jetty-survey");
    let spindle_scene = arg_after(&given, "--capture-spindle-salvage");
    let crowd_scene = arg_after(&given, "--movement-crowd");
    let availability_scene = arg_after(&given, "--service-availability");
    let seed = if let Some(launch) = &scenario_launch {
        launch.seed
    } else if harbor_story_capture.is_some()
        || boat_scene.is_some()
        || crowd_scene.is_some()
        || availability_scene.is_some()
    {
        42
    } else if jetty_scene.is_some() || spindle_scene.is_some() {
        988
    } else {
        requested_seed
    };
    let construction_scene = arg_after(&given, "--construction");
    let cart_scene = arg_after(&given, "--cart-assembly");
    let cart_shot = arg_after(&given, "--capture-cart-assembly");
    let mut args = std::env::args();
    let minute = if let Some(launch) = &scenario_launch {
        launch.minute
    } else if args.any(|s| s == "--minute") {
        args.next()
            .and_then(|s| s.parse::<u64>().ok())
            .expect("--minute requires a nonnegative integer")
    } else if construction_scene.is_some() {
        sim_core::CONSTRUCTION_START
    } else if cart_scene.is_some() || cart_shot.is_some() {
        475
    } else {
        3 * 1440 + 740
    };
    println!("Preview seed: {seed}, minute {minute}");
    let mut app = App::new();
    let capturing = capture_run();
    let benching = frame_bench::requested(&given);
    let transport_capture = arg_after(&given, "--capture-transport").is_some();
    // A benchmark must not drop to the low-power redraw rate if the window
    // loses focus, or its frame times would measure the throttle.
    if !windowless && (capturing || benching || playtest.is_some()) {
        // A hidden or covered window gets no redraw requests on macOS, so keep
        // drawing whether or not the window is focused.
        app.insert_resource(bevy::winit::WinitSettings {
            focused_mode: bevy::winit::UpdateMode::Continuous,
            unfocused_mode: bevy::winit::UpdateMode::Continuous,
        });
    }
    let resolution = given
        .windows(3)
        .find(|args| args[0] == "--window-size")
        .and_then(|args| {
            let (w, h) = (args[1].parse::<u32>().ok()?, args[2].parse::<u32>().ok()?);
            (w >= 640 && h >= 480).then_some((w, h))
        })
        .unwrap_or(playtest::presentation::VIEWPORT);
    let mut plugins = DefaultPlugins.set(WindowPlugin {
        // Bevy's headless renderer pattern: no primary window, so Preview's
        // cameras draw into an image and nothing asks for a display server.
        primary_window: (!windowless).then(|| Window {
            title: match scenario::opened() {
                Some(o) => format!(
                    "Tango / Scenario {} ({} run) - Seed {seed}",
                    o.paired.id,
                    o.arm.name()
                ),
                None => format!("Tango / Island survey - Seed {seed}"),
            },
            resolution: resolution.into(),
            focused: mailbox.is_none(),
            present_mode: frame_bench::present_mode(&given),
            ..default()
        }),
        // With no window at all, the default "exit when every window closed"
        // would end the session on its first frame.
        exit_condition: if windowless {
            bevy::window::ExitCondition::DontExit
        } else {
            bevy::window::ExitCondition::OnAllClosed
        },
        ..default()
    });
    if windowless {
        // Winit needs a display server; a paced loop ticks the app instead.
        plugins = plugins.disable::<bevy::winit::WinitPlugin>();
        // Compile each pipeline before the frame that needs it, as captures
        // do, so a frame is never drawn with the world still missing.
        plugins = plugins.set(bevy::render::RenderPlugin {
            synchronous_pipeline_compilation: true,
            ..default()
        });
        // The same macOS quit hang as captures (below) would keep a finished
        // session alive, so a windowless session also renders on one thread.
        plugins = plugins.disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
    }
    if capturing {
        // The screenshot runs on a fixed frame. On a cold shader cache the UI
        // can already draw while the depth and world pipelines are still queued.
        // Finish compiling each visible pipeline before drawing that frame.
        plugins = plugins.set(bevy::render::RenderPlugin {
            synchronous_pipeline_compilation: true,
            ..default()
        });
        // Pipelined rendering draws on a second thread. When the app quits, the
        // main thread waits for that thread to hand its work back, and on macOS
        // the two sometimes wait on each other forever: the screenshot is saved
        // but the window never closes. A capture does not need the speed, so it
        // renders on the main thread instead.
        plugins = plugins.disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
    }
    let feed = if let Some(launch) = scenario_launch.take() {
        Feed::from_ready(seed, launch.sim, launch.tales)
    } else if let Some(shot) =
        arg_after(&given, "--capture-hydroponics").or_else(|| arg_after(&given, "--hydroponics"))
    {
        hydroponics::feed(seed, shot).unwrap_or_else(|| {
            eprintln!("Hydroponics scene {shot} was not reached");
            std::process::exit(1);
        })
    } else if let Some(shot) = arg_after(&given, "--capture-workbench") {
        workbenches::capture_feed(seed, shot).unwrap_or_else(|| {
            eprintln!("Workbench scene {shot} was not reached");
            std::process::exit(1);
        })
    } else if let Some(shot) = arg_after(&given, "--capture-keepsakes") {
        keepsakes::capture_feed(seed, shot).unwrap_or_else(|| {
            eprintln!("Keepsakes scene {shot} was not reached");
            std::process::exit(1);
        })
    } else if arg_after(&given, "--capture-return-visit").is_some() {
        let mut sim = sim_core::Sim::new(seed, sim_core::ISLAND);
        let mut tales = chronicle::stories::TaleCache::new(&sim);
        loop {
            let now = sim.state().clock.now;
            if now >= 14 * 1440 {
                eprintln!("Pia Vale did not welcome Ana Li back within two weeks (seed {seed})");
                std::process::exit(2);
            }
            sim.advance(now + 1);
            let welcome = sim
                .state()
                .events
                .iter()
                .rev()
                .take_while(|event| event.time >= now)
                .any(|event| observer::pia_return_welcome(&sim.state().data, event));
            if welcome || (now + 1) % 60 == 0 {
                tales.absorb(&sim);
            }
            if welcome {
                break;
            }
        }
        Feed::from_ready(seed, sim, tales)
    } else if harbor_story_capture.is_some() {
        let (sim, _) = harbor_story::mended_scene().unwrap_or_else(|| {
            eprintln!("The told skiff was not mended within a day");
            std::process::exit(2);
        });
        let tales = chronicle::stories::TaleCache::new(&sim);
        Feed::from_ready(seed, sim, tales)
    } else if let Some(scene) = boat_scene {
        let sim = if scene == "--harbor-news" {
            sim_core::Sim::harbor_news_scene().0
        } else {
            sim_core::Sim::boat_assist_scene(scene == "--boat-assist-control")
        };
        let start = sim.state().clock.now;
        Feed::from_sim(seed, sim, minute.max(start))
    } else if cart_scene.is_some() || cart_shot.is_some() {
        let mut sim =
            if cart_scene == Some("freight-cancelled") || cart_shot == Some("freight-cancelled") {
                sim_core::Sim::cart_freight_cancellation_scene(seed).unwrap_or_else(|| {
                    eprintln!("Wheelset loading was not reached before minute 2880");
                    std::process::exit(2);
                })
            } else if cart_scene.is_some_and(|scene| scene.starts_with("freight"))
                || cart_shot.is_some_and(|stage| stage.starts_with("freight-"))
            {
                // The control keeps the same order but leaves the Cooperative without cable.
                sim_core::Sim::cart_freight_scene(
                    seed,
                    matches!(
                        cart_scene,
                        Some("freight-missing-cable" | "freight-missing-wheelset")
                    ),
                )
            } else if cart_scene.is_some_and(|scene| matches!(scene, "habit" | "habit-control"))
                || cart_shot.is_some_and(|stage| stage.starts_with("habit-"))
            {
                sim_core::Sim::cart_method_scene(seed, cart_scene == Some("habit-control"))
            } else {
                sim_core::Sim::cart_assembly_scene(
                    seed,
                    cart_scene == Some("missing-wheelset") || cart_shot == Some("blocked"),
                )
            };
        if let Some(stage) = cart_shot {
            let mut found = false;
            for at in minute.max(sim.state().clock.now)..2880 {
                sim.advance(at);
                if cart_capture_ready(&sim, stage) {
                    if stage == "freight-road"
                        && let Some(driver) = cart_freight_driver(&sim)
                    {
                        let trip = sim.get(driver);
                        sim.advance(trip.start + (trip.end - trip.start) / 2);
                    }
                    if stage == "carry"
                        && let Some(carrier) = cart_carrier(&sim)
                    {
                        let walk = sim.get(carrier);
                        sim.advance(walk.start + (walk.end - walk.start) / 2);
                    }
                    found = true;
                    break;
                }
            }
            if !found {
                eprintln!("No cart assembly stage {stage} before minute 2880");
                std::process::exit(2);
            }
        }
        let at = sim.state().clock.now.max(minute);
        Feed::from_sim(seed, sim, at)
    } else if let Some(stage) = arg_after(&given, "--capture-transport") {
        let mut sim = sim_core::Sim::transport_scene(seed, stage != "control");
        let start = sim.state().clock.now;
        let mut found = false;
        for now in start + 1..12 * 60 {
            sim.advance(now);
            let vehicles = sim.service_vehicles();
            let on_road = |role: sim_core::ServiceRole| {
                vehicles.iter().any(|v| {
                    v.role == role && v.moving_to.is_some() && v.riders.iter().any(|r| r.2)
                })
            };
            let event = |kind: &str| {
                sim.state()
                    .events
                    .iter()
                    .any(|e| e.system == "transport" && e.kind == kind)
            };
            found = match stage {
                // The 07:20 shuttle climbing with two commuters while the
                // works crew is at the downed line.
                "shuttle" => on_road(sim_core::ServiceRole::Shuttle),
                "works" => vehicles.iter().any(|v| {
                    v.role == sim_core::ServiceRole::Works && v.status.starts_with("Crew repairing")
                }),
                // Ada's visit holds the care van while Nora waits at home.
                "care-busy" => {
                    event("care_waiting")
                        && vehicles.iter().any(|v| {
                            v.role == sim_core::ServiceRole::Care
                                && v.status.starts_with("Waiting through")
                        })
                }
                // No spare pole: the 09:20 shuttle turns back at the Ridge.
                "control" => {
                    now >= 9 * 60 + 21
                        && event("works_stood_down")
                        && sim.transport_closure().is_some_and(|closure| {
                            vehicles.iter().any(|v| {
                                v.role == sim_core::ServiceRole::Shuttle
                                    && v.at == closure.from
                                    && v.moving_to.is_some_and(|to| to != closure.to)
                            })
                        })
                }
                _ => false,
            };
            if found {
                break;
            }
        }
        if !found {
            eprintln!(
                "Transport capture stage missing: {stage} by minute {}",
                sim.state().clock.now
            );
            std::process::exit(1);
        }
        let minute = sim.state().clock.now;
        Feed::from_sim(seed, sim, minute)
    } else if let Some(stage) = arg_after(&given, "--capture-exercise") {
        use sim_core::exercise::{Exercise, active};
        let kind = match stage {
            "run" | "buddy-run" => Exercise::Run,
            "workout" => Exercise::Workout,
            _ => {
                eprintln!("Unknown exercise scene {stage}");
                std::process::exit(1);
            }
        };
        let mut sim = sim_core::Sim::new(seed, sim_core::ISLAND);
        let (days, daylight_end) = if stage == "buddy-run" {
            (14, 1259)
        } else {
            (8, 1170)
        };
        let found = (4..=days * 1440).step_by(4).find(|&minute| {
            sim.advance(minute);
            (600..=daylight_end).contains(&(minute % 1440))
                && sim.active_residents().any(|p| {
                    let a = sim.get(p.id);
                    a.start < minute
                        && minute < a.end
                        && active(a) == Some(kind)
                        && (stage != "buddy-run"
                            || a.partner.is_some_and(|buddy| {
                                let other = sim.get(buddy);
                                other.start == a.start
                                    && other.end == a.end
                                    && active(other) == Some(kind)
                                    && sim
                                        .state()
                                        .events
                                        .iter()
                                        .rev()
                                        .take_while(|event| event.time >= a.start)
                                        .any(|event| {
                                            event.system == sim_core::exercise::OFFER
                                                && event.kind == "buddy met"
                                                && ((event.actor == p.id
                                                    && event.peer == Some(buddy))
                                                    || (event.actor == buddy
                                                        && event.peer == Some(p.id)))
                                        })
                            }))
                })
        });
        let Some(minute) = found else {
            eprintln!("Exercise scene {stage} was not reached");
            std::process::exit(1);
        };
        Feed::from_sim(seed, sim, minute)
    } else if let Some(stage) = arg_after(&given, "--capture-field-game") {
        use sim_core::field_game::FieldPhase;
        let mut sim = sim_core::Sim::new(seed, sim_core::ISLAND);
        let mut shot = None;
        let found = (1..=31 * 1440).find(|&minute| {
            sim.advance(minute);
            let Some(game) = sim.field_game() else {
                return false;
            };
            if stage == "shot"
                && game.possession == 0
                && matches!(game.phase, FieldPhase::Shot { .. })
                && minute == game.phase_start + 2
            {
                shot = Some(sim.snapshot());
            }
            matches!(stage, "shot" | "winner") && game.winner().is_some()
        });
        let Some(minute) = found else {
            eprintln!("Hill path football scene {stage} was not reached");
            std::process::exit(1);
        };
        if let Some((state, agents)) = shot {
            let minute = state.clock.now;
            Feed::from_sim(
                seed,
                sim_core::Sim::restore(state, agents).expect("football checkpoint"),
                minute,
            )
        } else {
            Feed::from_sim(seed, sim, minute)
        }
    } else if let Some(stage) = arg_after(&given, "--capture-table-game") {
        use sim_core::table_game::TableStatus;
        let mut sim = sim_core::Sim::new(seed, sim_core::ISLAND);
        let found = (4..=8 * 1440).step_by(4).find(|&minute| {
            sim.advance(minute);
            sim.table_game().is_some_and(|game| match stage {
                "turn" => game.status == TableStatus::Playing && game.last_move.is_some(),
                "winner" => matches!(game.status, TableStatus::Won { .. }),
                _ => false,
            })
        });
        let Some(minute) = found else {
            eprintln!("Table game scene {stage} was not reached");
            std::process::exit(1);
        };
        Feed::from_sim(seed, sim, minute)
    } else if let Some(stage) = availability_scene {
        let interrupted = match stage {
            "control" => false,
            "interrupted" => true,
            _ => {
                eprintln!("Unknown service availability scene {stage}");
                std::process::exit(2);
            }
        };
        let sim = sim_core::Sim::service_availability_scene(interrupted);
        let minute = sim.state().clock.now;
        Feed::from_sim(seed, sim, minute)
    } else if let Some(place) = crowd_scene {
        let ferry = match place {
            "cafe" => false,
            "ferry" => true,
            _ => {
                eprintln!("Unknown movement crowd scene {place}");
                std::process::exit(2);
            }
        };
        let mut sim = sim_core::Sim::movement_crowd_scene(ferry, false);
        let minute = sim.state().clock.now + 1;
        sim.advance(minute);
        Feed::from_sim(seed, sim, minute)
    } else if let Some(stage) = arg_after(&given, "--capture-clinic") {
        let mut sim = sim_core::Sim::clinic_scene(seed, stage == "closed");
        let start = sim.state().clock.now;
        let mut found = false;
        for now in start + 1..12 * 60 {
            sim.advance(now);
            let clinic = sim.clinic_status().expect("Reach Clinic");
            found = match stage {
                "queue" => clinic.staffed && clinic.seen.is_some() && !clinic.waiting.is_empty(),
                "closed" => clinic
                    .latest
                    .is_some_and(|line| line.contains("Uma is away sick")),
                _ => false,
            };
            if found {
                break;
            }
        }
        if !found {
            eprintln!("Clinic scene {stage} was not reached");
            std::process::exit(1);
        }
        let minute = sim.state().clock.now;
        Feed::from_sim(seed, sim, minute)
    } else if let Some(stage) = jetty_scene {
        let mut assisted = sim_core::Sim::gangway_survey_scene(true);
        let start = assisted.state().clock.now;
        let capture = (start + 1..3430).find(|&minute| {
            assisted.advance(minute);
            if stage == "flight" {
                assisted.bay_gangway_survey().is_some_and(|(pilot, _)| {
                    let a = assisted.get(pilot);
                    minute == a.start + (a.end - a.start) / 2
                })
            } else {
                !assisted.bay_gangway_closed()
            }
        });
        let minute = capture.expect("Jetty survey scene reached its capture point");
        let sim = if stage == "shore" {
            sim_core::Sim::gangway_survey_scene(false)
        } else {
            assisted
        };
        Feed::from_sim(seed, sim, minute)
    } else if let Some(stage) = spindle_scene {
        let mut sim = sim_core::Sim::gangway_icons_scene(true, stage != "jack");
        let minute = (sim.state().clock.now + 1..3430)
            .find(|&minute| {
                sim.advance(minute);
                match stage {
                    "lift" => sim.bay_gangway_lift().is_some_and(|(worker, _)| {
                        let a = sim.get(worker);
                        minute == a.start + (a.end - a.start) / 2
                    }),
                    "jack" => sim.bay_gangway_jacking().is_some_and(|(_, left)| left == 4),
                    "open" => !sim.bay_gangway_closed(),
                    _ => false,
                }
            })
            .expect("Spindle salvage scene reached its capture point");
        Feed::from_sim(seed, sim, minute)
    } else if let Some(stage) = arg_after(&given, "--capture-repair-meeting") {
        // `gather`: the meeting in session; `decided`: the chosen repair under
        // way; `control`: no spare pin, so the works van goes to the line.
        let mut sim = sim_core::Sim::repair_meeting_scene(stage != "control");
        let start = sim.state().clock.now;
        let reached = (start + 1..start + 1440).find(|&minute| {
            sim.advance(minute);
            let Some(m) = sim.bay_repair_meeting() else {
                return false;
            };
            match stage {
                "gather" => {
                    m.choice.is_none()
                        && minute + 5 >= m.ends
                        && sim.bay_repair_meeting_present().len() >= 3
                }
                _ => {
                    m.choice.is_some()
                        && (sim.bay_gangway_worker().is_some()
                            || sim.service_vehicles().iter().any(|v| {
                                v.role == sim_core::ServiceRole::Works && v.moving_to.is_some()
                            }))
                }
            }
        });
        let Some(minute) = reached else {
            eprintln!("Repair meeting stage {stage} was not reached");
            std::process::exit(1);
        };
        Feed::from_sim(seed, sim, minute)
    } else if let Some(crew) = arg_after(&given, "--capture-gangway") {
        let (mut state, mut agents) = sim_core::Sim::initial_state(seed, sim_core::VILLAGE);
        if crew == "missing-part" {
            let kinds = &state.data.thing_kinds;
            state
                .things
                .retain(|part| kinds[part.kind].key != "gangway-spare");
        }
        if matches!(crew, "delayed" | "recovery" | "missing-part") {
            for (person, agent) in state.data.people.iter().zip(&mut agents) {
                if state.data.rooms[person.job].key == "bay-ferry" {
                    agent.ill_until = if crew == "delayed" { 3519 } else { 2080 };
                }
            }
        }
        let sim = sim_core::Sim::restore(state, agents).expect("opening gangway scenario");
        Feed::from_sim(seed, sim, minute)
    } else if let Some(branch) = arg_after(&given, "--freight-supper") {
        let missed = match branch {
            "delivered" => false,
            "missed" => true,
            _ => {
                eprintln!("Use --freight-supper delivered or --freight-supper missed");
                std::process::exit(2);
            }
        };
        let sim = sim_core::Sim::freight_supper_scene(seed, missed);
        let start = sim.state().clock.now;
        Feed::from_sim(seed, sim, start)
    } else if let Some(stage) = arg_after(&given, "--capture-market-salt") {
        let mut sim = sim_core::Sim::new(seed, sim_core::VILLAGE);
        let (mut state, agents) = sim.snapshot();
        state.freight_truck_unavailable = stage != "on-time";
        sim = sim_core::Sim::restore(state, agents).expect("opening market scenario");
        let reached = |sim: &sim_core::Sim| {
            let miss = sim.state().missed_freight.as_ref();
            match stage {
                "on-time" => sim
                    .freight_truck()
                    .is_some_and(|truck| freight::capture_stage(truck, "delivered")),
                "waiting" => {
                    miss.is_some_and(|miss| miss.shift.is_some() && miss.delivery.is_none())
                }
                "collected" => {
                    miss.is_some_and(|miss| miss.pickup.is_some() && miss.delivery.is_none())
                }
                "reopened" => miss.is_some_and(|miss| miss.delivery.is_some()),
                "serving" | "no-salt" => miss.is_some_and(|miss| miss.serving.is_some()),
                _ => false,
            }
        };
        let mut control = None;
        for next in 1..=12 * 1440 {
            sim.advance(next);
            if stage == "no-salt"
                && control.is_none()
                && let Some(miss) = sim
                    .state()
                    .missed_freight
                    .as_ref()
                    .filter(|miss| miss.shift.is_some())
            {
                // Branch after the same missed load and lost shift, before
                // anyone collects the retry. Take only the depot's salt away.
                let order = sim.state().orders[(miss.order - 1) as usize];
                let (mut state, agents) = sim.snapshot();
                let depot = state
                    .data
                    .containers
                    .iter()
                    .position(|container| {
                        container.key == "bay-ferry-stores" && container.room == Some(order.depot)
                    })
                    .expect("finding the salt depot");
                state.container_inventory[depot][order.part].count = 0;
                control =
                    Some(sim_core::Sim::restore(state, agents).expect("opening salt control"));
            }
            if reached(&sim) {
                break;
            }
        }
        if !reached(&sim) {
            eprintln!("Market salt scene {stage} was not reached");
            std::process::exit(1);
        }
        if stage == "no-salt" {
            let mut control =
                control.expect("branching the matched salt control after the lost shift");
            control.advance(sim.state().clock.now);
            assert!(control.state().missed_freight.as_ref().is_some_and(|miss| {
                miss.shift.is_some()
                    && miss.pickup.is_none()
                    && miss.delivery.is_none()
                    && miss.serving.is_none()
            }));
            assert!(
                control
                    .salt_counter()
                    .is_some_and(|counter| counter.bags == 0)
            );
            sim = control;
        }
        let minute = sim.state().clock.now;
        Feed::from_sim(seed, sim, minute)
    } else if let Some(stage) = arg_after(&given, "--capture-freight") {
        let mut sim = sim_core::Sim::new(seed, sim_core::ISLAND);
        sim.advance(1440);
        for minute in 1441..=4 * 1440 {
            sim.advance(minute);
            let Some(truck) = sim.freight_truck() else {
                break;
            };
            if freight::capture_stage(truck, stage) {
                if stage == "loaded" || stage == "return" {
                    let driver = sim.get(truck.driver.expect("moving truck"));
                    sim.advance(driver.start + (driver.end - driver.start) / 2);
                }
                break;
            }
        }
        let minute = sim.state().clock.now;
        Feed::from_sim(seed, sim, minute)
    } else if let Some(stage) = arg_after(&given, "--capture-freight-routes") {
        // Both shops short of salt with the depot store full: watch the two
        // roads until the asked view appears, then stop halfway along a drive.
        let mut sim = sim_core::Sim::freight_routes_scene(seed);
        for next in 1..=2 * 1440 {
            sim.advance(next);
            let fleet = sim.freight_fleet();
            let Some(truck) = freight::capture_fleet(&fleet, &sim.freight_routes(), stage) else {
                continue;
            };
            if let Some(i) = truck
                .driver
                .filter(|&i| sim.get(i).act == sim_core::Act::Travel)
            {
                let driver = sim.get(i);
                sim.advance(driver.start + (driver.end - driver.start) / 2);
            }
            break;
        }
        let minute = sim.state().clock.now;
        Feed::from_sim(seed, sim, minute)
    } else if let Some(stock) = construction_scene {
        match stock {
            "ready" | "missing-sailcloth" => Feed::from_sim(
                seed,
                sim_core::Sim::construction_scene(seed, stock == "missing-sailcloth"),
                minute,
            ),
            moment => construction::observe(seed, moment),
        }
    } else if let Some(branch) = arg_after(&given, "--reach-power") {
        let (sim, scene_minute) = match branch {
            "supplied" | "outage" => (
                sim_core::Sim::reach_power_scene(seed, branch == "supplied"),
                sim_core::power::SCENE_MINUTE,
            ),
            "with-part" | "without-part" => (
                sim_core::Sim::reach_repair_scene(seed, branch == "with-part"),
                sim_core::power::REPAIR_SCENE_MINUTE,
            ),
            _ => panic!("--reach-power expects supplied, outage, with-part, or without-part"),
        };
        let opening = if arg_after(&given, "--minute").is_some() {
            minute.max(sim.state().clock.now)
        } else {
            scene_minute
        };
        Feed::from_sim(seed, sim, opening)
    } else if let Some(arm) = arg_after(&given, "--capture-lamp-fog") {
        let empty_cabinet = match arm {
            "stocked" => false,
            "empty-cabinet" => true,
            _ => panic!("--capture-lamp-fog expects stocked or empty-cabinet"),
        };
        let sim = sim_core::Sim::lamp_fog_capture(seed, empty_cabinet);
        let minute = sim.state().clock.now;
        let ferry = sim
            .state()
            .data
            .rooms
            .iter()
            .position(|room| room.key == "bay-ferry")
            .expect("the bay ferry");
        let (delay, full_delay) = sim.ferry_fog_minutes(ferry);
        assert_eq!(
            delay,
            if empty_cabinet {
                full_delay
            } else {
                full_delay / 2
            }
        );
        println!(
            "Lamp fog capture {}",
            serde_json::json!({"minute": minute, "arm": arm, "ferry_delay": delay})
        );
        Feed::from_sim(seed, sim, minute)
    } else if let Some(stage) = arg_after(&given, "--capture-hall-yard-tools") {
        let Some((sim, shot)) = work_tools::hall_yard_capture(seed, stage) else {
            eprintln!("No hall yard tool capture for {stage} in the first 14 days of seed {seed}");
            std::process::exit(1);
        };
        let minute = sim.state().clock.now;
        app.insert_resource(shot);
        Feed::from_sim(seed, sim, minute)
    } else if let Some(stage) = arg_after(&given, "--capture-wash-water") {
        let mut sim = sim_core::Sim::new(seed, sim_core::ISLAND);
        let minute = (1..=14 * 1440).find(|&minute| {
            sim.advance(minute);
            let Some(wash) = sim.wash_house_view() else {
                return false;
            };
            let Some(water) = wash.water else {
                return false;
            };
            match stage {
                "shortage" => water.needs_water && water.fetching,
                "carrying" => {
                    water.needs_water
                        && water.carrying
                        && water.keeper.is_some_and(|i| {
                            let keeper = sim.get(i);
                            keeper.act == sim_core::Act::Travel && keeper.start < minute
                        })
                }
                "restored" => {
                    wash.hot
                        && wash.tubs > 0
                        && water.delivered_at.is_some_and(|at| minute - at < 90)
                }
                _ => false,
            }
        });
        let Some(minute) = minute else {
            eprintln!("Wash-water scene {stage} was not reached");
            std::process::exit(1);
        };
        Feed::from_sim(seed, sim, minute)
    } else if let Some(stage) = arg_after(&given, "--capture-wildlife") {
        let sim = wildlife::capture_scene(seed, stage);
        let start = sim.state().clock.now;
        Feed::from_sim(seed, sim, start)
    } else if given.iter().any(|s| s == "--roster-lifecycle") {
        let (mut state, mut agents) = sim_core::Sim::initial_state(seed, sim_core::VILLAGE);
        if !given.iter().any(|s| s == "--roster-control") {
            sim_core::Sim::edit_roster_scene(&mut state, &mut agents);
        }
        let sim = sim_core::Sim::restore(state, agents).expect("valid edited roster");
        Feed::from_sim(seed, sim, minute)
    } else if given.iter().any(|s| s == "--capture-harbor-help") {
        let (sim, handoff) = sim_core::Sim::harbor_help_scene(seed, true);
        Feed::from_sim(seed, sim, handoff)
    } else {
        // `--frame-bench-roster` compares populations on the same executable.
        let roster = frame_bench::roster(&given).unwrap_or(sim_core::ISLAND);
        Feed::from_sim(seed, sim_core::Sim::new(seed, roster), minute)
    };
    frame_bench::mark_feed_ready();
    if capturing {
        // Started once the world has been simulated up to `minute`, which can
        // take a while for late minutes, so only the drawing is timed.
        start_capture_watchdog(CAPTURE_LIMIT_SECS + CAPTURE_WATCHDOG_SLACK_SECS);
    }
    let mut view = View {
        quiet_ui: given.iter().any(|a| a == "--watch-mode"),
        ..default()
    };
    scenario::frame(&mut view, &feed);
    if !capturing
        && arg_after(&given, "--freight-supper").is_some()
        && let Some(nessa) = feed.data.people.iter().position(|p| p.name == "Nessa Sill")
    {
        panel::select_resident(&mut view, &feed, nessa);
        view.inspect = false;
        view.follow = true;
        view.roofs = false;
        view.zoom = 38.;
        view.span = view.zoom;
        view.aim = location(&feed, nessa) + Vec3::Y;
        view.focus = view.aim;
    }
    if construction_scene.is_some()
        && let Some(site) = feed.view.construction
    {
        construction::frame(&mut view, &feed, site);
    }
    if cart_scene.is_some()
        && !capturing
        && let Some(room) = feed
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-prep-room")
    {
        view.aim = center(&feed.data.rooms[room]);
        view.focus = view.aim;
        view.zoom = 22.;
        view.span = view.zoom;
        view.yaw = feed.data.yaw(room) as f32 + 0.5;
        view.tilt = 0.55;
        view.floor = 0;
        view.room = Some(room);
        view.inspect = true;
    }
    if let Some(place) = crowd_scene.filter(|_| !capturing) {
        let key = if place == "ferry" {
            "reach-harbor"
        } else {
            "reach-cafe"
        };
        if let Some(room) = feed.data.rooms.iter().position(|r| r.key == key) {
            view.aim = center(&feed.data.rooms[room]);
            view.focus = view.aim;
            view.zoom = if place == "ferry" { 80. } else { 22. };
            view.span = view.zoom;
            if place == "cafe" {
                view.yaw = feed.data.yaw(room) as f32 + 0.5;
                view.room = Some(room);
                view.inspect = true;
            }
        }
    }
    if benching {
        let bench = frame_bench::FrameBench::new(&given, feed.data.people.len());
        start_capture_watchdog(bench.deadline_secs());
        app.insert_resource(bench)
            .add_systems(First, frame_bench::stamp_start)
            .add_systems(Last, frame_bench::stamp_end)
            .add_systems(Update, frame_bench::drive.before(control));
    }
    if let Some(pose) = free_pose {
        app.insert_resource(pose);
    }
    if given.iter().any(|a| a == free_camera::GAME_ONLY_FLAG) {
        app.insert_resource(free_camera::GameOnly);
    }
    app.init_resource::<free_camera::Flight>()
        .add_systems(
            Update,
            (
                free_camera::pointer.before(control),
                free_camera::photos.after(control),
            ),
        )
        .add_systems(
            PostUpdate,
            free_camera::hide_ui.after(bevy_egui::EguiPostUpdateSet::ProcessOutput),
        );
    #[cfg(target_os = "macos")]
    {
        view.ambience = given.iter().any(|arg| arg == "--ambience");
        app.insert_non_send_resource(soundscape::Ambience::default())
            .init_resource::<soundscape::Actions>()
            .add_systems(Update, soundscape::update.after(animate));
    }
    let playtesting = playtest.is_some();
    if let Some(session) = playtest {
        app.insert_resource(playtest::Link::start(session, mailbox))
            .add_systems(Update, playtest::drive.after(control));
    }
    let watch = observer::Watch::new(!capturing && !benching && !playtesting);
    if free_camera::ordinary_launch(&given)
        && !capturing
        && !benching
        && !playtesting
        && !windowless
    {
        view.quiet_ui = true;
        app.insert_resource(free_camera::Flight::for_player());
        if feed.view.speed == 0 {
            let _ = feed.input.try_send(Cmd::Rate(10));
        }
    }
    app.insert_resource(feed)
        .insert_resource(view)
        .init_resource::<feedback::Feedback>()
        .init_resource::<activity::Walking>()
        .init_resource::<smoke::Chimneys>()
        // Capture runs neither read nor write the bookmarks file, so they stay
        // reproducible.
        .insert_resource(watch)
        .insert_resource(ClearColor(style::raw(0x6fb4dc)))
        .add_plugins(plugins)
        .insert_resource(Windowless(windowless.then_some(resolution)))
        .add_plugins(water::WaterPlugin)
        .add_plugins(wind_grass::WindGrassPlugin)
        .add_plugins(clouds::CloudsPlugin)
        .add_plugins(cc0::Cc0Plugin)
        .add_plugins(kenney::KenneyPlugin)
        .add_plugins(EguiPlugin::default())
        .insert_resource(bevy_egui::EguiGlobalSettings {
            auto_create_primary_context: false,
            ..default()
        })
        // After egui, which owns the pass the placeholder notice draws in.
        .add_plugins(asset_watch::AssetWatchPlugin)
        .add_systems(Startup, air_service::build)
        .add_systems(Update, air_service::update)
        .add_systems(Update, laundry::show.after(animate))
        .add_systems(
            Startup,
            (
                freight::build,
                road_rides::build,
                services::build,
                hand_objects::build,
                (household_goods::build, household_goods::build_mess),
                keepsakes::build,
                wind_grass::build,
                work_tools::build,
                workbenches::build,
                hydroponics::build,
                power::build,
                (table_game::build, field_game::build, target_range::build),
            ),
        )
        .add_systems(
            Startup,
            // Bevy accepts at most 20 entries per system tuple, so the
            // startup builders are split into two nested groups. Ordering
            // constraints still work across groups.
            (
                (
                    setup,
                    construction::build,
                    interior::build,
                    storage_scenes::build,
                    boat::build,
                    ferry::build,
                    build_roads.after(terrain::build),
                    smoke::build,
                    cookout::build,
                    occupancy::build_yard_tables,
                    lights::build.after(interior::build),
                    storefront::build.after(interior::build),
                    ambient::build,
                    storm_damage::build,
                    clouds::build,
                    wildlife::build,
                ),
                (
                    goods::build,
                    pip::build,
                    terrain::build,
                    infra::build,
                    landmark::build,
                    hot_springs::build,
                    ruins::build,
                    props::build,
                    props::build_apron,
                    streams::build.after(terrain::build),
                    crossings::build.after(streams::build),
                    water::build,
                    terrain::build_roads.after(build_roads),
                    wild::build,
                ),
            ),
        )
        .add_systems(
            Update,
            (
                control,
                refresh_roads,
                terrain::narrow_roads,
                (
                    spawn_residents.after(control),
                    animate,
                    hot_springs::update,
                    boat::update,
                    boat::crew::update,
                    boat::crosswind::update,
                    ferry::update,
                    freight::update,
                    road_rides::update,
                    freight::show_salt_hand_load,
                    services::update,
                )
                    .chain(),
                (
                    activity::swing,
                    hand_objects::update,
                    keepsakes::hang,
                    household_goods::show_equipment,
                )
                    .chain()
                    .after(spawn_residents),
                (activity::carry, props::update_apron).chain(),
                parcels::update.after(animate),
                (
                    smoke::rise,
                    cookout::burn,
                    cookout::aftermath,
                    crossings::show_fords,
                ),
                lights::shine,
                hydroponics::show,
                (
                    goods::stock,
                    goods::home_plates,
                    storage_scenes::groceries,
                    storage_scenes::stock_bins,
                    storage_scenes::pallet_bags,
                    storage_scenes::wood_bundles,
                    (household_goods::stock, household_goods::show_mess),
                    keepsakes::show,
                    scene::show_rain_gear,
                    wild::fruit_stock,
                    work_tools::show,
                    work_tools::hold,
                    work_tools::show_wear,
                    workbenches::show,
                    cast::net_stitch::show,
                    workbenches::carry_loads,
                )
                    .chain(),
                wildlife::animate,
                (
                    ambient::rain,
                    ambient::surge,
                    ambient::dampen,
                    ambient::tint,
                    storm_damage::show,
                    storm_damage::show_bedrolls,
                    terrain::repaint,
                )
                    .chain(),
                pip::follow,
                atmosphere,
                (capture, services::capture.run_if(move || transport_capture)).chain(),
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                feedback::capture.after(capture),
                construction::show.after(control),
                scene::overhead_shadows.after(control),
                (table_game::show, field_game::show).after(control),
            ),
        )
        .add_systems(
            Update,
            (
                water::update,
                clouds::drift,
                falls::flow,
                props::move_floats,
                wind_grass::blow,
                infra::glow,
                (landmark::shine, hot_springs::steam),
                storefront::show,
                show_activity,
                scene::sway.after(animate),
            ),
        )
        .add_systems(
            EguiPrimaryContextPass,
            (
                panel::panel,
                observer::ui,
                hydroponics::ui,
                cookout::label,
                storefront::labels,
                construction::ui,
                feedback::ui,
            )
                .chain(),
        );
    if windowless {
        app.add_plugins(bevy::app::ScheduleRunnerPlugin::run_loop(
            std::time::Duration::from_secs_f64(1. / 60.),
        ));
        playtest::presentation::install(&mut app, resolution);
        if exact_capture {
            app.add_systems(Last, report_windowless_capture);
        }
    }
    // A windowless session has no window to close, so its exit code is the
    // only way the smoke command or Runner learns it failed.
    if let AppExit::Error(code) = app.run()
        && windowless
    {
        std::process::exit(i32::from(code.get()));
    }
}
// Last sees the camera and projection that will be extracted for this shot.
fn report_windowless_capture(
    shots: Query<&Screenshot, Added<Screenshot>>,
    main: Single<(&Camera, &Transform, &Projection), With<pip::MainCam>>,
    view: Res<View>,
    feed: Res<Feed>,
    pose: Option<Res<free_camera::Pose>>,
    adapter: Res<bevy::render::renderer::RenderAdapterInfo>,
) {
    if !shots.iter().any(|shot| {
        matches!(&shot.0, bevy::camera::RenderTarget::Image(image)
            if image.handle == playtest::presentation::OUTPUT)
    }) {
        return;
    }
    let (camera, transform, projection) = main.into_inner();
    let Projection::Perspective(lens) = projection else {
        return;
    };
    let report = serde_json::json!({
        "build": option_env!("ISLE_CHECKOUT_COMMIT"),
        "seed": feed.seed,
        "minute": feed.view.minute,
        "viewport": camera.physical_target_size().map(|size| size.to_array()),
        "camera": {
            "target": pose.as_ref().map_or(view.focus, |pose| pose.target).to_array(),
            "span": view.span,
            "eye": transform.translation.to_array(),
            "forward": transform.forward().as_vec3().to_array(),
            "fov_deg": lens.fov.to_degrees(),
        },
        "adapter": {
            "backend": format!("{:?}", adapter.backend),
            "device_type": format!("{:?}", adapter.device_type),
            "vendor": adapter.vendor,
        },
    });
    println!("Windowless capture: {report}");
}

/// Physical size of the shared image when Preview runs without a window.
#[derive(Resource, Clone, Copy)]
pub struct Windowless(pub Option<(u32, u32)>);
/// Longest a capture may take, in seconds, counted from the first frame on which
/// `capture` runs. A debug build needs a few minutes for the wide views.
const CAPTURE_LIMIT_SECS: u64 = 240;
/// Extra seconds the watchdog thread allows beyond the limit, for slow start-up.
const CAPTURE_WATCHDOG_SLACK_SECS: u64 = 60;
/// Seconds since the capture clock started; zero if `now` is somehow earlier.
fn capture_elapsed(now: std::time::Duration, began: std::time::Duration) -> std::time::Duration {
    now.saturating_sub(began)
}
fn cart_capture_ready(sim: &sim_core::Sim, stage: &str) -> bool {
    use sim_core::Place;
    let data = &sim.state().data;
    let at_bench = |item_key, room_key| {
        sim.things().iter().any(|r| {
            r.item.is_some_and(|item| data.items[item].key == item_key)
                && matches!(r.place, Place::Room(room) if data.rooms[room].key == room_key)
        })
    };
    let method_at_now = |kind| {
        sim.state()
            .events
            .iter()
            .rev()
            .take_while(|event| event.time == sim.state().clock.now)
            .any(|event| event.system == "cart-method" && event.kind == kind)
    };
    match stage {
        "habit-before" | "inspection" | "wheelset" => {
            at_bench("cart-deck", "reach-prep-room")
                && at_bench("cart-wheelset", "reach-repair-room")
        }
        "habit-after" => {
            let wheelset = data.item_id("cart-wheelset");
            at_bench("cart-deck", "reach-repair-room")
                && sim.things().iter().any(|r| {
                    let Place::Carried(i) = r.place else {
                        return false;
                    };
                    let carrier = sim.get(i);
                    r.item == wheelset
                        && sim.cart_batch_workpiece(r.serial) == Some(true)
                        && data.rooms[carrier.room].key == "reach-repair-room"
                        && carrier.act != sim_core::Act::Travel
                })
        }
        "habit-result" => method_at_now("kept"),
        "habit-encounter" => method_at_now("shown"),
        "joining" | "freight-joining" => {
            at_bench("cart-deck", "reach-repair-room")
                && at_bench("cart-wheelset", "reach-repair-room")
        }
        "blocked" => {
            sim.cart_assembly_shortage().is_some()
                && data
                    .rooms
                    .iter()
                    .position(|r| r.key == "reach-repair-room")
                    .is_some_and(|bench| sim.occupants(bench).is_empty())
        }
        "carry" => cart_carrier(sim).is_some(),
        "freight-road" => cart_freight_driver(sim).is_some(),
        "freight-cancelled" => sim
            .cart_freight_events()
            .iter()
            .any(|event| event.kind == "cancelled"),
        "freight-waiting" => sim.cart_assembly_shortage().is_some(),
        _ => false,
    }
}

fn cart_freight_driver(sim: &sim_core::Sim) -> Option<usize> {
    let order = sim.cart_freight()?.order;
    sim.freight_fleet()
        .into_iter()
        .find(|trip| trip.order == Some(order) && freight::capture_stage(*trip, "loaded"))?
        .driver
}

fn cart_carrier(sim: &sim_core::Sim) -> Option<usize> {
    let cart = sim.state().data.item_id("hand-cart")?;
    sim.things().iter().find_map(|piece| match piece.place {
        sim_core::Place::Carried(i)
            if piece.item == Some(cart) && sim.get(i).act == sim_core::Act::Travel =>
        {
            Some(i)
        }
        _ => None,
    })
}

/// True when any flag that makes the preview save images or print and exit is present.
fn capture_run() -> bool {
    std::env::args()
        .any(|s| s.starts_with("--capture") || s == "--sequence" || s.starts_with("--list-"))
}
/// Ends the process after `secs` seconds whatever the app is doing. The deadline
/// check in `capture` runs once per frame, so it cannot fire if frames stop; this
/// thread can, so a capture never sits on screen forever.
fn start_capture_watchdog(secs: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(secs));
        eprintln!("Capture still running after {secs} seconds; ending the process.");
        std::process::exit(2);
    });
}
/// True once a capture run has been going for `limit_secs` seconds or more.
fn capture_deadline_passed(started: std::time::Duration, limit_secs: u64) -> bool {
    started >= std::time::Duration::from_secs(limit_secs)
}

/// Path for a manual (F12) screenshot: `target/tango-s{seed}-m{minute}.png`,
/// or the same with `-2`, `-3` and so on when `taken` says a name is in use.
fn screenshot_name(seed: u64, minute: u64, taken: impl Fn(&str) -> bool) -> String {
    let plain = format!("target/tango-s{seed}-m{minute}.png");
    if !taken(&plain) {
        return plain;
    }
    (2u32..)
        .map(|n| format!("target/tango-s{seed}-m{minute}-{n}.png"))
        .find(|p| !taken(p))
        .expect("some numbered name is free")
}

/// Camera aim, span and yaw for `--capture-falls N SPAN` (N a number or
/// `cascade`): looking up at the Nth falls site from downstream and a little to one side.
fn falls_shot<'a>(
    args: &[String],
    sites: Option<&'a falls::Sites>,
) -> Option<(&'a falls::Site, f32)> {
    let i = args.iter().position(|a| a == "--capture-falls")?;
    let sites = &sites?.0;
    // `cascade` picks the biggest cascade step rather than a number.
    let n = match args.get(i + 1)?.as_str() {
        "cascade" => sites.iter().position(|s| s.kind == falls::Kind::Cascade)?,
        n => n.parse().ok()?,
    };
    let span: f32 = args.get(i + 2)?.parse().ok()?;
    Some((sites.get(n)?, span))
}

fn arg_after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let index = args.iter().position(|arg| arg == flag)?;
    args.get(index + 1).map(String::as_str)
}

#[derive(Default)]
struct NewsSequence {
    start: Option<f64>,
    index: usize,
    last_sample: f64,
    last_minute: u64,
    rate_requested: bool,
    finished_frame: Option<u32>,
    /// `--home-routines`: the routine being sampled (resident, start), the
    /// island minute of its first frame and how many frames it has.
    routine: Option<(String, u64)>,
    routine_first: u64,
    routine_frames: usize,
    households: usize,
}

/// Island speed for `--home-routines`: one island minute per wall second, so
/// a meal plays over half a minute and the 8 s broadcast shot reads it.
const HOME_ROUTINE_RATE: u32 = 60;
/// Households sampled before the home-routine capture ends.
const HOME_ROUTINE_HOUSEHOLDS: usize = 3;
/// Wall seconds after which the capture ends with whatever it has, so a quiet
/// evening reports a short sample instead of running forever.
const HOME_ROUTINE_LIMIT_SECONDS: f64 = 300.;

impl NewsSequence {
    /// `--capture-news --home-routines`: leave the broadcast camera on at an
    /// ordinary speed and save two time-separated frames of each home routine
    /// the director picks by itself: one when it is first framed, one ten
    /// island minutes later (or when it ends). Nothing chooses the household,
    /// the action or the time; the seed and start minute only set the evening.
    #[allow(clippy::too_many_arguments)]
    fn home_routines(
        &mut self,
        frame: u32,
        now: f64,
        feed: &Feed,
        watch: &observer::Watch,
        commands: &mut Commands,
        exit: &mut MessageWriter<AppExit>,
    ) {
        if frame >= 50 && !self.rate_requested {
            self.rate_requested = feed.input.try_send(Cmd::Rate(HOME_ROUTINE_RATE)).is_ok();
            self.start = Some(now);
        }
        if self.finished_frame.is_some_and(|end| frame >= end) {
            exit.write(AppExit::Success);
            return;
        }
        if self.finished_frame.is_some() {
            return;
        }
        if self
            .start
            .is_some_and(|start| now - start > HOME_ROUTINE_LIMIT_SECONDS)
        {
            println!(
                "Home routine capture timed out after {} households and {} frames",
                self.households, self.index
            );
            self.finished_frame = Some(frame + 10);
            return;
        }
        let Some(routine) = watch.capture_routine(feed) else {
            return;
        };
        let key = (
            routine["resident"].as_str().unwrap_or_default().to_owned(),
            routine["start"].as_u64().unwrap_or_default(),
        );
        let live = routine["live"].as_bool() == Some(true);
        let minute = feed.view.minute;
        let shot = if self.routine.as_ref() != Some(&key) {
            if !live {
                return;
            }
            if self.households == HOME_ROUTINE_HOUSEHOLDS {
                self.finished_frame = Some(frame + 10);
                return;
            }
            self.routine = Some(key);
            self.routine_first = minute;
            self.routine_frames = 0;
            self.households += 1;
            "a"
        } else if self.routine_frames == 1 && (!live || minute >= self.routine_first + 10) {
            "b"
        } else {
            return;
        };
        self.routine_frames += 1;
        self.index += 1;
        let image = format!("home-routine-{}{shot}.png", self.households);
        println!(
            "Home routine frame {}",
            serde_json::json!({"image": image, "minute": minute, "routine": routine})
        );
        let mut capture = commands.spawn(Screenshot::primary_window());
        capture.observe(save_to_disk(format!("target/{image}")));
        if self.index == 1 {
            capture.observe(save_to_disk("target/news.png"));
        }
        if let Err(error) = std::fs::create_dir_all(".pipeline-evidence") {
            eprintln!("Cannot prepare screenshot evidence: {error}");
            exit.write(AppExit::error());
            return;
        }
        capture.observe(save_to_disk(format!(
            ".pipeline-evidence/screenshot-{image}"
        )));
    }

    fn capture(
        &mut self,
        frame: u32,
        now: f64,
        feed: &Feed,
        watch: &observer::Watch,
        v: &View,
        commands: &mut Commands,
        exit: &mut MessageWriter<AppExit>,
    ) {
        let minute = feed.view.minute;
        if frame >= 50 && !self.rate_requested {
            self.rate_requested = feed.input.try_send(Cmd::Rate(u32::MAX)).is_ok();
        }
        if self.rate_requested && feed.view.speed == u32::MAX && self.start.is_none() {
            self.start = Some(now);
            self.last_minute = minute;
        }
        if self.finished_frame.is_some_and(|end| frame >= end) {
            exit.write(AppExit::Success);
            return;
        }
        let Some(&delay) = [1., 3., 9.].get(self.index) else {
            return;
        };
        if watch.news
            && watch.auto
            && feed.view.speed == u32::MAX
            && minute > self.last_minute
            && let Some(elapsed) = self.start.map(|start| now - start)
            && elapsed >= delay
            && elapsed >= self.last_sample + 1.
        {
            let (event, phase, subject) = watch.capture_story(feed);
            println!(
                "News Max frame {}",
                serde_json::json!({
                    "image": format!("news-max-{}.png", self.index + 1),
                    "elapsed_seconds": elapsed,
                    "minute": minute,
                    "event": event,
                    "subject": subject,
                    "story_phase": phase,
                    "news": watch.news,
                    "follow_stories": watch.auto,
                    "camera_mode": if v.follow { "resident follow" } else if v.room.is_some() {
                        "room"
                    } else { "news director" },
                    "aim": v.aim.to_array(),
                    "focus": v.focus.to_array(),
                    "span": v.span,
                    "rate": "Max",
                    "achieved_rate": feed.view.achieved,
                })
            );
            for line in watch.describe(feed, v) {
                println!("  watchlist: {line}");
            }
            self.last_minute = minute;
            self.last_sample = elapsed;
            self.index += 1;
            let mut shot = commands.spawn(Screenshot::primary_window());
            shot.observe(save_to_disk(format!("target/news-max-{}.png", self.index)));
            if self.index == 1 {
                shot.observe(save_to_disk("target/news.png"));
                if let Err(error) = std::fs::create_dir_all(".pipeline-evidence") {
                    eprintln!("Cannot prepare screenshot evidence: {error}");
                    exit.write(AppExit::error());
                    return;
                }
                shot.observe(save_to_disk(".pipeline-evidence/screenshot.png"));
            }
            if self.index == 3 {
                self.finished_frame = Some(frame + 10);
            }
        }
    }
}

fn capture(
    real: Res<Time<Real>>,
    mut commands: Commands,
    mut frame: Local<u32>,
    mut last: Local<Option<(Act, usize, usize, usize, usize)>>,
    mut seen: Local<u64>,
    mut stamp: Local<u64>,
    mut capture_began: Local<Option<std::time::Duration>>,
    mut news_sequence: Local<NewsSequence>,
    mut claimed: Local<std::collections::HashSet<String>>,
    mut v: ResMut<View>,
    mut watch: ResMut<observer::Watch>,
    keys: Res<ButtonInput<KeyCode>>,
    mut exit: MessageWriter<AppExit>,
    feed: Res<Feed>,
    capture_queries: (
        Query<&Transform, With<landmark::Windsock>>,
        Query<(&Figure, &Transform)>,
        Res<activity::Walking>,
    ),
    sites: (
        Option<Res<falls::Sites>>,
        Option<Res<work_tools::HallYardShot>>,
        Option<Res<free_camera::Pose>>,
        Option<Res<playtest::presentation::Windowless>>,
    ),
) {
    let (falls_sites, yard_shot, free_pose, offscreen) = sites;
    let (socks, figures, walk) = capture_queries;
    let args: Vec<String> = std::env::args().collect();
    // The world is already at the requested minute when the app starts (`Feed::at`
    // fast-forwards it first), but loading the wide views takes a while too. So the
    // clock starts on the first frame this system runs, not at app start.
    let began = *capture_began.get_or_insert(real.elapsed());
    if capture_run()
        && capture_deadline_passed(capture_elapsed(real.elapsed(), began), CAPTURE_LIMIT_SECS)
    {
        eprintln!("Capture timed out after {CAPTURE_LIMIT_SECS} seconds; exiting with an error.");
        exit.write(AppExit::error());
        return;
    }
    // Apply the authored camera on frame one, then let the ordinary world
    // and UI reach the shared offscreen readiness gate around that view.
    if *frame == 1
        && capture_run()
        && offscreen
            .as_ref()
            .is_some_and(|state| state.ready.is_none())
    {
        return;
    }
    *frame += 1;
    // `--capture-pose`: hold the paused world at the requested minute, load the
    // scenery around the target, then save one perspective frame and print the
    // pose actually used.
    if let Some(pose) = free_pose {
        let ground = terrain::surface(&feed.ground, pose.eye.x as f64, pose.eye.z as f64) as f32;
        if *frame == 1 && pose.eye.y < ground + free_camera::MIN_CLEARANCE {
            // Never move the eye: a buried camera is a bad request, not a
            // pose to correct silently.
            eprintln!(
                "{}: eye height {} m is below {} m clearance over the ground at {:.2} m",
                free_camera::FLAG,
                pose.eye.y,
                free_camera::MIN_CLEARANCE,
                ground
            );
            exit.write(AppExit::error());
            return;
        }
        if *frame == 1 {
            v.aim = pose.target;
            v.focus = pose.target;
            v.span = free_camera::scenery_span(&pose);
            v.zoom = v.span;
            v.options[8] = false;
            v.options[10] = false;
        }
        if *frame == 35 {
            commands
                .spawn(playtest::presentation::screenshot(offscreen.is_some()))
                .observe(save_to_disk("target/pose.png"));
            let report = pose.report(feed.seed, feed.view.minute, Some(ground));
            println!("{}{report}", free_camera::REPORT_PREFIX);
        }
        if *frame == 65 {
            exit.write(AppExit::Success);
        }
        return;
    }
    if args.iter().any(|s| s == "--capture-harbor-floats") {
        let at = feed
            .data
            .settlements
            .iter()
            .find(|t| t.key == "reach")
            .and_then(|town| {
                (0..6)
                    .filter(|slot| slot % 2 == 1)
                    .find_map(|slot| props::float_anchor(&feed, town.origin_x as f32, slot))
            });
        let Some(at) = at else {
            eprintln!("No Reach float in navigable water on the southern mooring row");
            exit.write(AppExit::error());
            return;
        };
        if *frame == 1 {
            v.aim = at + Vec3::new(4., 0.8, -5.);
            v.focus = v.aim;
            v.yaw = std::f32::consts::PI + 0.28;
            v.tilt = 0.52;
            v.zoom = 30.;
            v.span = 30.;
            v.options[8] = false;
            v.options[10] = false;
        }
        if *frame == 38 || *frame == 67 {
            let path = if *frame == 38 {
                "target/harbor-floats.png"
            } else {
                "target/harbor-floats-later.png"
            };
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path));
        }
        if *frame == 90 {
            println!(
                "Reach mooring floats: {:.0} km/h visual wind",
                water::wind_kmh(&feed)
            );
            exit.write(AppExit::Success);
        }
        return;
    }
    if args.iter().any(|s| s == "--capture-windsock") {
        let Ok(sock) = socks.single() else {
            eprintln!("Missing the Kittiwake mast");
            exit.write(AppExit::error());
            return;
        };
        if *frame == 1 {
            v.aim = sock.translation - Vec3::Y * 2.;
            v.focus = v.aim;
            v.span = 18.;
            v.zoom = 18.;
            v.tilt = 0.38;
            let drift = smoke::drift(&feed);
            v.yaw = (-drift.y).atan2(drift.x);
            v.options[8] = false;
            v.options[10] = false;
        }
        if *frame == 36 || *frame == 56 {
            let path = if *frame == 36 {
                "target/windsock.png"
            } else {
                "target/windsock-later.png"
            };
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path));
        }
        if *frame == 77 {
            println!(
                "Kittiwake windsock, visible wind {:.0} km/h",
                water::wind_kmh(&feed)
            );
            exit.write(AppExit::Success);
        }
        return;
    }
    if args.iter().any(|s| s == "--capture-finder") {
        let Some(ren) = feed.data.people.iter().position(|p| p.name == "Ren Aras") else {
            exit.write(AppExit::error());
            return;
        };
        let path = match *frame {
            1 => {
                *stamp = feed.view.minute;
                panel::select_resident(&mut v, &feed, ren);
                v.follow = true;
                v.zoom = 36.;
                v.span = 36.;
                v.aim = location(&feed, ren);
                v.focus = v.aim;
                finder::open(&mut v);
                v.finder.query = "paz mo".to_owned();
                None
            }
            35 => Some("target/finder-search.png"),
            45 => {
                let Some(target @ finder::Target::Resident(id)) =
                    finder::first_match(&feed, "paz mo")
                else {
                    exit.write(AppExit::error());
                    return;
                };
                if feed.data.people[id].name != "Paz Moss" {
                    exit.write(AppExit::error());
                    return;
                }
                v.finder.open = false;
                finder::apply(&mut v, &feed, &mut watch, target, finder::Action::Inspect);
                None
            }
            75 => {
                if v.selected != ren
                    || !v.follow
                    || v.peek.and_then(finder::Target::resident) != Some(feed.view.focus.0)
                {
                    exit.write(AppExit::error());
                    return;
                }
                Some("target/finder-inspect.png")
            }
            86 => {
                let Some(target @ finder::Target::Place(id)) =
                    finder::first_match(&feed, "co-op shop")
                else {
                    exit.write(AppExit::error());
                    return;
                };
                if feed.data.rooms[id].key != "reach-co-op-shop" {
                    exit.write(AppExit::error());
                    return;
                }
                finder::apply(&mut v, &feed, &mut watch, target, finder::Action::Locate);
                None
            }
            120 => {
                if !v
                    .room
                    .is_some_and(|id| feed.data.rooms[id].key == "reach-co-op-shop")
                    || v.follow
                    || v.peek.is_some()
                    || feed.view.minute != *stamp
                {
                    exit.write(AppExit::error());
                    return;
                }
                println!(
                    "Finder inspected Paz without leaving Ren, then located Co-op shop without advancing the clock"
                );
                Some("target/finder-locate.png")
            }
            135 => {
                exit.write(AppExit::Success);
                None
            }
            _ => None,
        };
        if let Some(path) = path {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path));
        }
        return;
    }
    if args.iter().any(|s| s == "--capture-view-history") {
        let target = feed
            .data
            .rooms
            .iter()
            .position(|r| r.key == "reach-co-op-shop");
        let Some(room) = target else {
            exit.write(AppExit::error());
            return;
        };
        if feed.data.people.len() <= 58 {
            exit.write(AppExit::error());
            return;
        }
        let path = match *frame {
            1 => {
                *stamp = feed.view.minute;
                panel::select_resident(&mut v, &feed, 58);
                v.follow = true;
                v.zoom = 30.;
                v.span = v.zoom;
                v.aim = center(&feed.data.rooms[feed.view.poses[58].room]);
                v.focus = v.aim;
                None
            }
            30 => Some("target/view-history-before.png"),
            45 => {
                panel::open_room(&mut v, &feed, room, Some(30.));
                None
            }
            80 => Some("target/view-history-room.png"),
            95 => {
                if !navigation::back(&mut v, &feed, &mut watch) {
                    exit.write(AppExit::error());
                }
                None
            }
            130 => {
                if v.selected != 58
                    || !v.follow
                    || v.room.is_some()
                    || feed.view.speed != 0
                    || feed.view.minute != *stamp
                {
                    exit.write(AppExit::error());
                    return;
                }
                println!(
                    "View Back restored resident {}, at minute {} (paused)",
                    v.selected, feed.view.minute
                );
                Some("target/view-history-back.png")
            }
            156 => {
                exit.write(AppExit::Success);
                None
            }
            _ => None,
        };
        if let Some(path) = path {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path));
        }
        return;
    }
    let chart = args.iter().any(|s| s == "--capture-chart");
    if let Some(id) = arg_after(&args, "--capture-cast-views")
        .and_then(|id| id.parse::<usize>().ok())
        .filter(|&id| id < feed.view.poses.len())
    {
        let (pos, heading, _) = sample_pose(&feed, id);
        let now = feed.view.visual_time() as f32;
        let face = heading.map_or_else(
            || {
                feed.view.poses[id].partner.map_or(
                    id as f32 * 1.71 + (now * 0.35 + id as f32 * 2.3).sin() * 0.55,
                    |peer| {
                        let dir = location(&feed, peer) - pos;
                        dir.x.atan2(dir.z)
                    },
                )
            },
            |h| (std::f64::consts::FRAC_PI_2 - h) as f32,
        );
        let cast_person = &feed.data.people[id];
        let tall = cast_person.machine.is_some();
        let relay = cast::enabled() && cast::is_relay_crawler(cast_person) && cast::on_disk("mica");
        if *frame == 1 {
            v.aim = pos
                + Vec3::Y
                    * if relay {
                        2.0
                    } else if tall {
                        4.1
                    } else {
                        0.9
                    };
            v.focus = v.aim;
            v.yaw = face
                + if args.iter().any(|s| s == "--cast-front") {
                    0.
                } else {
                    0.37
                };
            v.tilt = 0.31;
            v.zoom = if relay {
                11.
            } else if tall {
                18.
            } else {
                6.
            };
            v.span = v.zoom;
            v.options[8] = false;
            v.options[10] = false;
        }
        if *frame == 54 {
            v.yaw = face + 1.50;
        }
        if *frame == 36 || *frame == 86 {
            let path = if *frame == 36 {
                if args.iter().any(|s| s == "--cast-front") {
                    "target/cast-front.png"
                } else {
                    "target/cast-quarter.png"
                }
            } else {
                "target/cast-profile.png"
            };
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path));
        }
        if *frame == 108 {
            println!(
                "Cast proof: {} at minute {}, pose {:?}",
                feed.data.people[id].name, feed.view.minute, feed.view.poses[id].act
            );
            exit.write(AppExit::Success);
        }
        return;
    }

    if let Some(shot) = yard_shot {
        if *frame == 1 {
            let mut positions = Vec::new();
            let mut workers = Vec::new();
            for &(i, item) in &shot.workers {
                let (position, _, walking) = sample_pose(&feed, i);
                let pose = &feed.view.poses[i];
                if pose.work_tool != Some(item) || pose.bench.is_some() || walking {
                    eprintln!(
                        "Hall yard capture lost the tool or work pose for {}",
                        feed.data.people[i].name
                    );
                    exit.write(AppExit::error());
                    return;
                }
                workers.push(serde_json::json!({
                    "resident": feed.data.people[i].name,
                    "item": feed.data.items[item].key,
                }));
                positions.push(position);
            }
            println!(
                "Hall yard capture {}",
                serde_json::json!({"minute": feed.view.minute, "workers": workers})
            );
            let first = positions[0];
            let last = positions[positions.len() - 1];
            v.aim = first.lerp(last, 0.5) + Vec3::Y * 0.8;
            v.focus = v.aim;
            v.span = (first.distance(last) * 1.8 + 5.).max(7.);
            v.zoom = v.span;
            v.tilt = 0.42;
            v.floor = usize::from(first.y > 1.);
            v.roofs = false;
        }
        if *frame == 35 {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/resident.png"));
        }
        if *frame == 65 {
            exit.write(AppExit::Success);
        }
        return;
    }

    let capture_ferry = arg_after(&args, "--capture-ferry");
    let harbor_help = args.iter().any(|s| s == "--capture-harbor-help");
    let keepsake_shot = arg_after(&args, "--capture-keepsakes");
    let mut resident = capture_ferry
        .or_else(|| arg_after(&args, "--capture-resident"))
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|&i| i < feed.data.people.len())
        .or_else(|| keepsakes::capture_resident(&feed, keepsake_shot?));
    if let Some(stage) = arg_after(&args, "--capture-exercise") {
        use sim_core::exercise::Exercise;
        let kind = if matches!(stage, "run" | "buddy-run") {
            Exercise::Run
        } else {
            Exercise::Workout
        };
        resident = feed.view.poses.iter().position(|a| {
            a.exercise == Some(kind)
                && (a.start + 1..a.end).contains(&feed.view.minute)
                && (stage != "buddy-run"
                    || a.partner.is_some_and(|buddy| {
                        let other = &feed.view.poses[buddy];
                        other.start == a.start && other.end == a.end && other.exercise == Some(kind)
                    }))
        });
    }
    let cart_shot = arg_after(&args, "--capture-cart-assembly");
    if cart_shot == Some("freight-road") {
        resident = feed.view.cart_freight.as_ref().and_then(|cart| {
            feed.view
                .freight
                .iter()
                .find(|trip| trip.order == Some(cart.order))?
                .driver
        });
    }
    if cart_shot == Some("carry") {
        resident = feed
            .view
            .cart_workpieces
            .iter()
            .find_map(|r| match r.place {
                sim_core::Place::Carried(i) => Some(i),
                _ => None,
            });
    }
    if let Some(stage) = arg_after(&args, "--capture-freight") {
        resident = feed
            .view
            .freight
            .iter()
            .find(|truck| {
                truck.vehicle == sim_core::Vehicle::Truck && freight::capture_stage(**truck, stage)
            })
            .and_then(|truck| truck.driver);
        if resident.is_none() {
            eprintln!("No freight stage {stage} at minute {}", feed.view.minute);
            exit.write(AppExit::error());
            return;
        }
    }
    if let Some(stage) = arg_after(&args, "--capture-freight-routes") {
        resident = freight::capture_fleet(&feed.view.freight, &feed.view.freight_routes, stage)
            .and_then(|truck| truck.driver);
        if resident.is_none() {
            eprintln!(
                "No two-road freight view {stage} at minute {}",
                feed.view.minute
            );
            exit.write(AppExit::error());
            return;
        }
    }
    if harbor_help {
        resident = feed
            .view
            .events
            .iter()
            .find(|e| e.system == "harbor-help" && e.kind == "handoff")
            .and_then(|e| e.peer);
        if resident.is_none() {
            eprintln!("No packed meal handoff at minute {}", feed.view.minute);
            exit.write(AppExit::error());
            return;
        }
    }
    if *frame == 1 && args.iter().any(|s| s == "--list-carriers") {
        for (i, a) in feed.view.poses.iter().enumerate() {
            if a.tools + a.meals + a.clothing > 0 {
                println!(
                    "resident {i} {} room {} {:?} tools {} meals {} clothing {}",
                    feed.data.people[i].name, a.room, a.act, a.tools, a.meals, a.clothing
                );
            }
        }
        for (i, a) in feed.view.poses.iter().enumerate() {
            if let Some(h) = a.hobby.filter(|_| a.act == Act::Personal) {
                println!(
                    "pastime {i} {} {} in room {}",
                    feed.data.people[i].name,
                    feed.data.hobby(h).name,
                    a.room
                );
            }
        }
        exit.write(AppExit::Success);
    }
    let sequence = args.iter().any(|s| s == "--sequence");
    let overview = sequence && args.iter().any(|s| s == "--sequence-overview");
    if overview && *frame == 1 {
        // Pin the same resident for the whole run, even after their walk ends.
        v.sequence_resident = if let Some(id) = arg_after(&args, "--sequence-resident") {
            id.parse::<usize>()
                .ok()
                .filter(|&i| i < feed.view.poses.len() && sample_pose(&feed, i).2)
        } else {
            feed.view
                .poses
                .iter()
                .enumerate()
                .filter(|&(i, pose)| {
                    pose.act == Act::Travel
                        && feed.data.people[i].machine.is_none()
                        && sample_pose(&feed, i).2
                })
                .max_by_key(|&(_, pose)| pose.end)
                .map(|(i, _)| i)
        };
        if v.sequence_resident.is_none() {
            eprintln!("No eligible overview walker at minute {}", feed.view.minute);
            exit.write(AppExit::error());
            return;
        }
    }
    if sequence && (overview || resident.is_some()) {
        let output = arg_after(&args, "--sequence-dir").unwrap_or("target");
        if *frame == 2 {
            if let Err(error) = std::fs::create_dir_all(output) {
                eprintln!("Cannot prepare sequence directory {output}: {error}");
                exit.write(AppExit::error());
                return;
            }
        }
        // Let the overview settle at its starting position before playback.
        if *frame == if overview { 19 } else { 2 } {
            let speed = arg_after(&args, "--sequence-speed")
                .and_then(|s| s.parse::<u32>().ok())
                .filter(|&rate| rate <= 1000)
                .unwrap_or(if overview { 1 } else { 20 });
            let _ = feed.input.try_send(Cmd::Rate(speed));
        }
        let step = arg_after(&args, "--sequence-step")
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|step| *step > 0)
            .unwrap_or(12);
        let last_frame = arg_after(&args, "--sequence-last-frame")
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|last| (20..=3600).contains(last))
            .unwrap_or(120);
        if *frame >= 20 && *frame % step == 0 && *frame <= last_frame {
            let image = format!("seq-{:03}.png", *frame);
            if let Some(i) = v.sequence_resident {
                let Some((_, transform)) = figures.iter().find(|(figure, _)| figure.0 == i) else {
                    eprintln!("Overview walker {i} has no drawn figure");
                    exit.write(AppExit::error());
                    return;
                };
                println!(
                    "Overview sequence frame {}",
                    serde_json::json!({
                        "image": image,
                        "frame": *frame,
                        "elapsed_seconds": real.elapsed_secs_f64(),
                        "rate": feed.view.speed,
                        "minute": feed.view.minute,
                        "resident": i,
                        "position": transform.translation.to_array(),
                        "phase": walk.1[i].phase,
                        "walking": walk.0[i],
                        "drawn_scale": transform.scale.x,
                        "span": v.span,
                    })
                );
            }
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("{output}/{image}")));
        }
        if *frame == last_frame + 20 {
            exit.write(AppExit::Success);
        }
        if overview {
            return;
        }
    }
    // `--scan-social [--until M]` runs the kernel and prints, once per minute,
    // residents who are travelling together (same start, destination and
    // departure) and any room where three or more are Talking.
    if args.iter().any(|s| s == "--scan-social") {
        let until = arg_after(&args, "--until")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(u64::MAX);
        if *frame == 2 {
            let _ = feed.input.try_send(Cmd::Rate(1200));
        }
        if *stamp != feed.view.minute {
            *stamp = feed.view.minute;
            let poses = &feed.view.poses;
            let mut walk = std::collections::BTreeMap::<(usize, usize, u64), Vec<usize>>::new();
            let mut talk = std::collections::BTreeMap::<usize, Vec<usize>>::new();
            for (k, p) in poses.iter().enumerate() {
                if p.act == Act::Travel && p.path.len() > 1 {
                    walk.entry((p.room, p.dest, p.start)).or_default().push(k);
                }
                if p.act == Act::Talk {
                    talk.entry(p.room).or_default().push(k);
                }
            }
            for (key, who) in walk.iter().filter(|(_, w)| w.len() > 1) {
                println!(
                    "m{} WALK together {:?} from {} to {} left m{}",
                    feed.view.minute, who, key.0, key.1, key.2
                );
            }
            for (room, who) in talk.iter().filter(|(_, w)| w.len() > 2) {
                println!("m{} TALK group {:?} in {}", feed.view.minute, who, room);
            }
        }
        if feed.view.minute >= until {
            exit.write(AppExit::Success);
        }
    }
    // `--trace-resident N [--until MINUTE]` runs the kernel at full speed and
    // prints a line whenever that resident's act, room or bag changes, with the
    // newest kernel event naming them, so a journey can be read in text first.
    let trace = arg_after(&args, "--trace-resident")
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|&i| i < feed.data.people.len());
    if let Some(i) = trace {
        let until = arg_after(&args, "--until")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(u64::MAX);
        if *frame == 2 {
            let _ = feed.input.try_send(Cmd::Rate(1200));
        }
        // Every kernel event naming them, oldest first, printed once.
        let mut fresh: Vec<_> = feed
            .view
            .events
            .iter()
            .filter(|e| (e.actor == i || e.peer == Some(i)) && e.id > *seen)
            .collect();
        fresh.sort_by_key(|e| e.id);
        for e in fresh {
            *seen = (*seen).max(e.id);
            if let sim_core::Payload::Object {
                thing, from, to, ..
            } = e.payload
            {
                println!("  object #{thing} {from:?} -> {to:?} at m{}", e.time);
            }
            if e.kind != "choose" {
                println!(
                    "  event #{} m{} {} actor {} peer {:?} {} parents {:?}",
                    e.id, e.time, e.kind, e.actor, e.peer, e.detail, e.parents
                );
            }
        }
        let a = &feed.view.poses[i];
        let key = (a.act, a.room, a.tools, a.meals, a.target);
        if *last != Some(key) {
            *last = Some(key);
            let recent = feed
                .view
                .events
                .iter()
                .find(|e| e.actor == i || e.peer == Some(i))
                .map(|e| {
                    format!(
                        "#{} m{} {} {} parents {:?}",
                        e.id, e.time, e.kind, e.detail, e.parents
                    )
                })
                .unwrap_or_default();
            println!(
                "m{} {:?} in {} -> {} meals {} tools {} | {recent}",
                feed.view.minute,
                a.act,
                feed.data.rooms[a.room].name,
                feed.data.rooms[a.target].name,
                a.meals,
                a.tools
            );
        }
        if feed.view.minute >= until {
            exit.write(AppExit::Success);
        }
    }
    if *frame == 3 && args.iter().any(|s| s == "--list-events") {
        let mut seen = std::collections::BTreeMap::new();
        for e in &feed.view.events {
            *seen.entry((e.system.clone(), e.kind.clone())).or_insert(0) += 1;
        }
        for ((system, kind), n) in seen {
            println!("event {system}/{kind} x{n}");
        }
        exit.write(AppExit::Success);
    }
    if let Some(stage) = arg_after(&args, "--capture-harbor-story") {
        if *frame == 1 {
            v.harbor();
            watch.news = true;
        }
        if *frame == 30 {
            let Some(fault) = observer::open_mended_harbor_news(&mut v, &feed.view) else {
                eprintln!("Village News has no complete Harbor story");
                exit.write(AppExit::error());
                return;
            };
            watch.news = false;
            match stage {
                "log" => {}
                "fault" => v.visit_event(fault),
                _ => {
                    eprintln!("Unknown Harbor story capture: {stage}");
                    exit.write(AppExit::error());
                    return;
                }
            }
        }
        if *frame == 60 {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/harbor-story.png"));
        }
        if *frame == 90 {
            exit.write(AppExit::Success);
        }
    }
    // `--capture-news` opens the news feed with the auto-camera on and shoots it.
    if args.iter().any(|s| s == "--capture-news") {
        let max = args.iter().any(|s| s == "--news-max");
        if *frame == 1 {
            watch.news = true;
            watch.capture_visit = arg_after(&args, "--capture-return-visit").is_some();
            watch.auto = !max
                && !watch.capture_visit
                && arg_after(&args, "--capture-freight") != Some("stalled");
            if args.iter().any(|s| s == "--news-local") {
                watch.show_local_news();
            }
            // Keep News selected and include sample bookmarks in its controls.
            if args.iter().any(|s| s == "--watchlist") && !watch.pin_sample(&feed) {
                eprintln!("--watchlist found nothing to pin");
                exit.write(AppExit::error());
                return;
            }
            v.options[8] = false;
        }
        if *frame == 30
            && arg_after(&args, "--capture-return-visit") == Some("venue")
            && !watch.show_return_visit(&feed, &mut v)
        {
            eprintln!("The return visit camera link is missing or the guests have left");
            exit.write(AppExit::error());
            return;
        }
        // `--news-show then|now` picks the top help story's place or resident.
        if *frame == 30
            && let Some(at) = args.iter().position(|s| s == "--news-show")
            && !watch.show_story(&feed, &mut v, args.get(at + 1).is_some_and(|s| s == "now"))
        {
            eprintln!("--news-show found no top story to show");
            exit.write(AppExit::error());
            return;
        }
        if max {
            // Let the world and UI load before timing the first shot.
            if *frame == 48 {
                watch.auto = true;
            }
            news_sequence.capture(
                *frame,
                real.elapsed_secs_f64(),
                &feed,
                &watch,
                &v,
                &mut commands,
                &mut exit,
            );
        } else if args.iter().any(|s| s == "--home-routines") {
            news_sequence.home_routines(
                *frame,
                real.elapsed_secs_f64(),
                &feed,
                &watch,
                &mut commands,
                &mut exit,
            );
        } else {
            if *frame == 50 {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk("target/news.png"));
            }
            if *frame == 80 {
                exit.write(AppExit::Success);
            }
        }
    }
    if let Some(section) = arg_after(&args, "--capture-island-life") {
        if *frame == 1 {
            use observer::island_life::IslandSection::*;
            let section = match section {
                "supplies" => Supplies,
                "harvests" => Harvests,
                "work" => Work,
                "households" => Households,
                "weather" => Weather,
                _ => {
                    eprintln!("Unknown Island life section: {section}");
                    exit.write(AppExit::error());
                    return;
                }
            };
            watch.island_life.open(section);
            if args.iter().any(|s| s == "--island-life-max") {
                let _ = feed.input.try_send(Cmd::Rate(u32::MAX));
            }
        }
        if *frame == 60 {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/island-life.png"));
        }
        if *frame == 90 {
            exit.write(AppExit::Success);
        }
        return;
    }
    // `--capture-chronicle` opens the island chronicle and shoots it, on its
    // overview, current week, latest incident or latest whole day, paused or
    // (with `--chronicle-max`) while the island runs at Max. `--chronicle-search
    // WORDS` opens the history search, and `--chronicle-trace` with it opens
    // the newest match with a kept cause.
    if args.iter().any(|s| s == "--capture-chronicle") {
        if *frame == 1 {
            watch.news = args.iter().any(|s| s == "--chronicle-with-news");
            v.inspect = false;
            let book = &feed.view.chronicle;
            if let Some(chain) = arg_after(&args, "--chronicle-cause-chain") {
                let id = match chain {
                    "workshop" => observer::power_story::read(&feed)
                        .and_then(|story| story.shifts.first().map(|shift| shift.id)),
                    "lost-found" => feed
                        .view
                        .lost_story_events
                        .iter()
                        .find(|event| observer::news::witnessed_return(event))
                        .map(|event| event.id),
                    _ => None,
                };
                let Some(id) = id else {
                    eprintln!(
                        "No recorded {chain} cause chain at minute {}",
                        feed.view.minute
                    );
                    exit.write(AppExit::error());
                    return;
                };
                if let Some(room) = book.logged(id).map(|event| event.room) {
                    panel::show_room(&mut v, &feed, room, Some(52.));
                    v.inspect = false;
                }
                watch.chronicle.open_page(chronicle::Page::Event(id));
            } else if args.iter().any(|s| s == "--chronicle-logbook") {
                watch.chronicle.open_page(chronicle::Page::Logbook);
            } else if args.iter().any(|s| s == "--chronicle-places") {
                watch.chronicle.open_page(chronicle::Page::Places);
            } else if args.iter().any(|s| s == "--chronicle-incident") {
                match book.incidents.last() {
                    Some(i) => watch.chronicle.open_page(chronicle::Page::Incident(i.id)),
                    None => {
                        eprintln!("--chronicle-incident found no incident to show");
                        exit.write(AppExit::error());
                        return;
                    }
                }
            } else if args.iter().any(|s| s == "--chronicle-week") {
                let week = feed.view.minute / chronicle::DAY / chronicle::WEEK_DAYS;
                watch.chronicle.open_page(chronicle::Page::Week(week));
            } else if args.iter().any(|s| s == "--chronicle-day") {
                let today = feed.view.minute / chronicle::DAY;
                match (0..today).rev().find(|d| book.day(*d).is_some()) {
                    Some(day) => watch.chronicle.open_page(chronicle::Page::Day(day)),
                    None => {
                        eprintln!("--chronicle-day found no finished day to show");
                        exit.write(AppExit::error());
                        return;
                    }
                }
            } else if let Some(people) = arg_after(&args, "--chronicle-people") {
                let record = &feed.view.tales.social;
                let page = match people {
                    "village" => Some(chronicle::Page::People),
                    "pair" => record.events.values().rev().find_map(|e| {
                        if let sim_core::Payload::Amends { .. } = e.payload {
                            let (a, b) = chronicle::social::pair(e.actor, e.peer?);
                            Some(chronicle::Page::Pair(a, b))
                        } else {
                            None
                        }
                    }),
                    "news" => record
                        .tellings
                        .iter()
                        .filter(|(id, _)| {
                            record.events.get(*id).is_some_and(|e| {
                                matches!(e.payload, sim_core::Payload::Quarrel { .. })
                            })
                        })
                        .max_by_key(|(id, events)| (events.len(), **id))
                        .map(|(&id, _)| chronicle::Page::News(id)),
                    _ => None,
                };
                let Some(page) = page else {
                    eprintln!("--chronicle-people found no {people} view to show");
                    exit.write(AppExit::error());
                    return;
                };
                watch.chronicle.open_page(page);
            } else if args.iter().any(|s| s == "--chronicle-stories") {
                watch.chronicle.open_page(chronicle::Page::Stories(None));
            } else if let Some(who) = args
                .iter()
                .position(|s| s == "--chronicle-life")
                .and_then(|i| args.get(i + 1))
                .and_then(|n| n.parse::<usize>().ok())
            {
                watch.chronicle.open_life(who);
            } else if let Some(text) = args
                .iter()
                .position(|s| s == "--chronicle-search")
                .and_then(|i| args.get(i + 1))
            {
                watch.chronicle.open_search(text);
                if args.iter().any(|s| s == "--chronicle-trace") {
                    // Open the newest match with a kept cause and consequence.
                    let rec = chronicle::search::Record::new(book, &feed.view.events);
                    let found = rec.search(&feed.data, &watch.chronicle.query());
                    match found.hits.iter().find(|h| {
                        rec.causes(h.event).is_some_and(|causes| {
                            causes
                                .iter()
                                .any(|cause| matches!(cause, chronicle::search::Link::Kept(..)))
                        }) && !rec.effects(h.event).is_empty()
                    }) {
                        Some(h) => watch.chronicle.open_result(h.event),
                        None => {
                            eprintln!(
                                "--chronicle-trace found no match with a kept cause and consequence"
                            );
                            exit.write(AppExit::error());
                            return;
                        }
                    }
                }
            } else {
                watch.chronicle.open = true;
            }
            println!(
                "Chronicle at minute {}: {} moments, {} seasons",
                feed.view.minute,
                book.total,
                book.seasons.len()
            );
            if args.iter().any(|s| s == "--chronicle-max") {
                let _ = feed.input.try_send(Cmd::Rate(u32::MAX));
            }
        }
        if *frame == 60 {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/chronicle.png"));
        }
        if *frame == 90 {
            exit.write(AppExit::Success);
        }
    }
    if *frame == 1 && args.iter().any(|s| s == "--pip") {
        watch.pip = true;
    }
    let roads = args.iter().any(|s| s == "--capture-roads");
    let bench_learner = if args.iter().any(|s| s == "--capture-bench-lesson") {
        let learner = feed
            .view
            .poses
            .iter()
            .position(|pose| pose.chisel_lesson.is_some_and(|lesson| !lesson.mentor));
        let Some(learner) = learner else {
            eprintln!("No active chisel lesson at minute {}", feed.view.minute);
            exit.write(AppExit::error());
            return;
        };
        Some(learner)
    } else {
        None
    };
    let cart_room = match cart_shot {
        Some("inspection") => Some("reach-prep-room"),
        Some("freight-cancelled") => Some("reach-harbor"),
        Some("habit-encounter") => Some("reach-workshop"),
        Some("habit-before" | "habit-after" | "habit-result") => Some("reach-repair-room"),
        Some("wheelset" | "joining" | "blocked" | "freight-waiting" | "freight-joining") => {
            Some("reach-repair-room")
        }
        _ => None,
    };
    if let Some(stage) = arg_after(&args, "--capture-wildlife") {
        if *frame == 1 {
            if stage.starts_with("hunt-") {
                use sim_core::ecology::HuntStage;
                let resident = match stage {
                    "hunt-outbound" => feed
                        .view
                        .poses
                        .iter()
                        .position(|p| p.hunt == Some(HuntStage::Outbound)),
                    "hunt-cargo" => feed
                        .view
                        .poses
                        .iter()
                        .position(|p| p.hunt == Some(HuntStage::CarryingHome)),
                    "hunt-delivery" => feed
                        .view
                        .events
                        .iter()
                        .find(|e| e.system == "hunting" && e.kind == "delivery")
                        .map(|e| e.actor),
                    _ => None,
                };
                if let Some(i) = resident {
                    v.selected = i;
                    v.follow = true;
                    v.inspect = true;
                    v.aim = location(&feed, i);
                    v.zoom = 32.;
                    watch.news = stage == "hunt-delivery";
                    let _ = feed.input.try_send(Cmd::Select(i));
                } else if matches!(stage, "hunt-closed" | "hunt-sparse")
                    && let Some((room, _, _)) = feed.view.meadow_hunt
                {
                    panel::open_room(&mut v, &feed, room, Some(32.));
                } else {
                    eprintln!("Meadow hunt did not reach {stage}");
                    exit.write(AppExit::error());
                    return;
                }
            } else {
                let fauna = wildlife::capture_fauna(stage);
                let Some(&(site, visibility)) = feed
                    .view
                    .wildlife
                    .iter()
                    .find(|(site, _)| site.fauna == fauna)
                else {
                    eprintln!("Missing {} habitat", fauna.name());
                    exit.write(AppExit::error());
                    return;
                };
                let expected_visible = stage != "spring";
                if matches!(visibility, sim_core::ecology::Visibility::Visible(_))
                    != expected_visible
                {
                    eprintln!("Unexpected visibility for {}: {visibility:?}", fauna.name());
                    exit.write(AppExit::error());
                    return;
                }
                if matches!(stage, "outbound" | "sighting") {
                    let act = if stage == "outbound" {
                        Act::Travel
                    } else {
                        Act::Personal
                    };
                    let Some(i) = feed
                        .view
                        .poses
                        .iter()
                        .position(|pose| pose.act == act && pose.wildwatch == Some(site.room))
                    else {
                        eprintln!("No wildlife watcher at stage {stage}");
                        exit.write(AppExit::error());
                        return;
                    };
                    v.selected = i;
                    v.follow = true;
                    v.inspect = true;
                    v.aim = location(&feed, i);
                    v.zoom = 32.;
                    watch.news = stage == "sighting";
                    let _ = feed.input.try_send(Cmd::Select(i));
                } else {
                    panel::open_room(&mut v, &feed, site.room, Some(32.));
                    v.aim = wildlife::center(site);
                }
            }
            v.focus = v.aim;
            v.span = v.zoom;
            v.tilt = 0.68;
            v.options[0] = false;
        }
        if *frame == 35 {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk("target/wildlife.png"));
        }
        if *frame == 65 {
            exit.write(AppExit::Success);
        }
        return;
    }
    let field_shot = arg_after(&args, "--capture-field-game").is_some();
    let table_shot = arg_after(&args, "--capture-table-game").is_some();
    let hydro_capture = arg_after(&args, "--capture-hydroponics").is_some();
    let hydro_shot =
        arg_after(&args, "--capture-hydroponics").or_else(|| arg_after(&args, "--hydroponics"));
    let hydro_room = hydro_shot
        .is_some()
        .then(|| feed.view.beds.first())
        .flatten();
    let room = arg_after(&args, "--capture-room")
        .or(cart_room)
        .and_then(|s| {
            s.parse::<usize>()
                .ok()
                .filter(|&i| i < feed.data.rooms.len())
                .or_else(|| feed.data.rooms.iter().position(|room| room.key == s))
        })
        .or_else(|| {
            (keepsake_shot == Some("shelf"))
                .then(|| keepsakes::capture_home(&feed))
                .flatten()
        })
        .or_else(|| hydro_room.map(|bed| bed.room))
        .or_else(|| bench_learner.map(|i| feed.view.poses[i].room))
        .or_else(|| {
            field_shot
                .then(|| feed.view.field_game.map(|game| game.room))
                .flatten()
        })
        .or_else(|| {
            table_shot
                .then(|| feed.view.table_game.map(|game| game.room))
                .flatten()
        })
        .or_else(|| {
            arg_after(&args, "--capture-clinic")?;
            feed.view.clinic.as_ref().map(|clinic| clinic.room)
        });
    let mut town: Vec<f32> = args
        .iter()
        .skip_while(|s| *s != "--capture-town")
        .skip(1)
        .take(3)
        .filter_map(|s| s.parse().ok())
        .collect();
    // Frame the berth and its land approach together even when the generated
    // waterline moves. Positive Z is seaward at both ports.
    let waterfront = arg_after(&args, "--capture-waterfront").and_then(|port| {
        let origin = match port {
            "reach" => 0.,
            "bay" => 20000.,
            _ => return None,
        };
        let pier = feed.fleet.piers.origin(origin)?;
        let street = center(&feed.data.rooms[pier.room]);
        let head = pier.head();
        let aim = street.lerp(head, 0.5);
        let span = (head.z - street.z + 50.).max(160.);
        let yaw = if args.iter().any(|arg| arg == "--from-water") {
            -0.85
        } else {
            -std::f32::consts::PI + 0.85
        };
        Some((aim, span, yaw))
    });
    if let Some((aim, span, yaw)) = waterfront {
        town = vec![aim.x, aim.z, span, yaw];
    }
    let gangway = arg_after(&args, "--capture-gangway").is_some()
        || arg_after(&args, "--capture-jetty-survey").is_some()
        || arg_after(&args, "--capture-spindle-salvage").is_some();
    if gangway
        && !chart
        && let Some(pier) = feed.fleet.piers.origin(20000.)
    {
        let head = pier.head();
        town = vec![head.x, head.z - 7., 42.];
    }
    // The repair meeting stands on the Pier walk, between the broken
    // gangway and the works yard; frame the walk wide enough to show both.
    if arg_after(&args, "--capture-repair-meeting").is_some()
        && !chart
        && let Some(walk) = feed.data.rooms.iter().find(|r| r.key == "bay-pier-walk")
    {
        let c = center(walk);
        town = vec![c.x, c.z, 70.];
    }
    // `--capture-building KIND N SPAN` frames the Nth ground-floor room whose
    // building name contains KIND ("home" = household halls, "any" = all).
    let pick: Vec<String> = args
        .iter()
        .skip_while(|s| *s != "--capture-building")
        .skip(1)
        .take(4)
        .cloned()
        .collect();
    if let [kind, n, span, ..] = &pick[..] {
        let homes: Vec<&sim_core::Room> = feed
            .data
            .rooms
            .iter()
            .enumerate()
            .filter(|(_, r)| r.building != "outside" && r.z == 0.)
            .filter(|(j, r)| match kind.as_str() {
                "home" => feed.data.is_home(*j),
                "any" => true,
                k => r.building.contains(k) || r.key.contains(k),
            })
            .map(|(_, room)| room)
            .collect();
        if let (Some(r), Ok(span)) = (
            homes.get(n.parse::<usize>().unwrap_or(0) % homes.len().max(1)),
            span.parse::<f32>(),
        ) {
            let c = center(r);
            town = vec![c.x, c.z, span];
        }
    }
    // `--capture-settlement KEY [wide]` frames a settlement as its toolbar
    // button does (`landmark::shot`).
    let arrival = arg_after(&args, "--capture-settlement").and_then(|key| {
        let town = feed.data.settlements.iter().position(|t| t.key == key)?;
        let wide = args.iter().any(|s| s == "wide");
        let shot = landmark::shot(&feed.data, &feed.ground, town, wide)?;
        Some(
            if key == "light" && args.iter().any(|s| s == "--from-water") {
                landmark::cape_from_sea(shot)
            } else {
                shot
            },
        )
    });
    if let Some(shot) = arrival {
        town = vec![shot.aim.x, shot.aim.z, shot.span];
    }
    // `--capture-falls N SPAN` looks up the Nth waterfall or cascade
    // (`--print-falls` prints them, biggest falls first) from downstream.
    let falls_shot = falls_shot(&args, falls_sites.as_deref());
    if let Some((site, span)) = falls_shot {
        let (aim, _, _) = site.shot(span);
        town = vec![aim.x, aim.z, span];
    }
    if let [x, z, span, ..] = town[..] {
        if *frame == 1 {
            v.atmosphere = !gangway;
            v.options[8] = false;
            v.options[10] = false;
            v.aim = Vec3::new(x, 0., z);
            v.focus = v.aim;
            v.span = span;
            v.zoom = span;
            v.tilt = 0.75;
            if let [_, _, _, yaw] = town[..] {
                v.yaw = yaw;
                println!("Waterfront camera: x {x} z {z} span {span} yaw {yaw}");
            }
            if arg_after(&args, "--construction").is_some()
                && let Some(site) = feed.view.construction
            {
                construction::frame(&mut v, &feed, site);
            }
            if !pick.is_empty() {
                v.yaw = pick.get(3).and_then(|s| s.parse().ok()).unwrap_or(-0.6);
                v.tilt = 0.8;
            }
            if let Some(shot) = arrival {
                shot.apply(&mut v);
                v.focus = v.aim;
                v.span = shot.span;
            }
            if let Some((site, span)) = falls_shot {
                site.frame(&mut v, span);
                let aim = v.aim;
                println!(
                    "Falls shot at x {:.0} z {:.0}, height {:.0} m, span {span}",
                    aim.x, aim.z, aim.y
                );
            }
        }
        if *frame == 35 {
            commands
                .spawn(playtest::presentation::screenshot(offscreen.is_some()))
                .observe(save_to_disk("target/town.png"));
        }
        if *frame == 65 {
            exit.write(AppExit::Success);
        }
    }
    if let Some(j) = room {
        if *frame == 1 {
            v.inspect = true;
            v.cut = true;
            v.room = Some(j);
            if let Some(i) = bench_learner {
                v.selected = i;
                let _ = feed.input.try_send(Cmd::Select(i));
            }
            v.aim = bench_learner
                .and_then(|i| activity::station(&feed, i).map(|(at, _, _)| at))
                .unwrap_or_else(|| room_cutaway::room_aim(&feed.data, j));
            if let Some(bed) = hydro_room {
                v.selected = bed.keeper;
                let _ = feed.input.try_send(Cmd::Select(bed.keeper));
                let target = if matches!(
                    hydro_shot,
                    Some("cut" | "salad" | "dinner" | "household-kitchen" | "household-dinner")
                ) {
                    hydroponics::table_position(&feed, j)
                } else {
                    hydroponics::position(&feed, bed)
                };
                v.aim = target.lerp(center(&feed.data.rooms[j]), 0.5);
            }
            if field_shot {
                v.aim = field_game::pitch(&feed.data, j);
            }
            if table_shot {
                v.aim = table_game::point(&feed.data, j, Vec3::Y * 1.25);
            }
            // `--capture-close vise` frames the authored vise on the repair
            // bench closely enough to confirm the model, not just the room.
            let vise = (arg_after(&args, "--capture-close") == Some("vise"))
                .then(|| interior::repair_vise_point(&feed.data, j))
                .flatten();
            if let Some(at) = vise {
                v.aim = at;
            }
            v.focus = v.aim;
            v.zoom = if vise.is_some() {
                7.
            } else if field_shot {
                56.
            } else if arg_after(&args, "--capture-clinic").is_some() {
                37.
            } else {
                22.
            };
            v.span = v.zoom;
            v.tilt = if vise.is_some() { 0.45 } else { 0.55 };
            v.yaw = feed.data.yaw(j) as f32 + 0.5;
            v.floor = 0;
            v.options[0] = false;
        }
        if hydro_room.is_none() || hydro_capture {
            if *frame == 35 {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk("target/room.png"));
            }
            if *frame == 65 {
                exit.write(AppExit::Success);
            }
        }
    }
    let harbor = args.iter().any(|s| s == "--capture-harbor");
    if chart || roads || harbor || resident.is_some() {
        if harbor && *frame == 1 {
            v.harbor();
        }
        if roads && *frame == 1 {
            v.roads = true;
            v.atmosphere = false;
            v.options[8] = false;
            v.options[10] = false;
            v.aim = Vec3::new(440., 0., 370.);
            v.focus = v.aim;
            v.span = 925.;
            v.zoom = 925.;
            v.tilt = 1.56;
            v.yaw = 0.;
        }
        if chart && *frame == 1 {
            panel::toggle_overview(&mut v, &feed, &mut watch);
        }
        if let Some(i) = resident
            && *frame == 1
        {
            v.inspect = true;
            v.follow = true;
            v.selected = i;
            v.zoom = if matches!(
                arg_after(&args, "--capture-freight"),
                Some("stalled" | "roadside-help")
            ) {
                30.
            } else {
                38.
            };
            // `--plain`: survey lighting, no name labels, no rain streaks.
            if args.iter().any(|a| a == "--plain") {
                v.atmosphere = false;
                v.options[8] = false;
                v.options[10] = false;
            }
            if args.iter().any(|a| a == "--close") {
                v.zoom = 7.;
                v.span = 7.;
                v.tilt = 0.25;
                v.yaw = if args.iter().any(|a| a == "--behind") {
                    1.2
                } else {
                    1.2 + std::f32::consts::PI
                };
                v.roofs = false;
            }
            if let Some(shot @ ("backpack" | "tote" | "postcard")) = keepsake_shot {
                let (_, heading, _) = sample_pose(&feed, i);
                let face = heading.map_or(i as f32 * 1.71, |h| {
                    (std::f64::consts::FRAC_PI_2 - h) as f32
                });
                // Behind for the pack, the bag's side, and in front on the
                // card hand's side for the postcard.
                v.yaw = face
                    + match shot {
                        "backpack" => 2.7,
                        "tote" => -1.3,
                        _ => 0.6,
                    };
            }
            if capture_ferry.is_some() {
                let Some((s, _)) = feed.fleet.passenger(i) else {
                    eprintln!(
                        "Resident {i} has no live ferry at minute {}",
                        feed.view.minute
                    );
                    exit.write(AppExit::error());
                    return;
                };
                panel::follow_ferry(&mut v, &feed, s);
            } else {
                let _ = feed.input.try_send(Cmd::Select(i));
            }
        }
        if *frame == 35 && !args.iter().any(|s| s == "--sequence") {
            commands
                .spawn(playtest::presentation::screenshot(offscreen.is_some()))
                .observe(save_to_disk(if harbor {
                    "target/harbor.png"
                } else if roads {
                    "target/roads.png"
                } else if chart {
                    "target/chart.png"
                } else if capture_ferry.is_some() {
                    "target/ferry.png"
                } else if harbor_help {
                    "target/harbor-help.png"
                } else {
                    "target/resident.png"
                }));
        }
        if *frame == 65 && !args.iter().any(|s| s == "--sequence") {
            exit.write(AppExit::Success);
        }
    }
    let test = args.iter().any(|s| s == "--capture");
    if test && matches!(*frame, 55 | 115 | 170 | 235 | 300 | 370 | 430) {
        // Scripted shot names stay fixed: scripts/capture-visual.py and the
        // docs look for them.
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/tango-{}.png", *frame)));
    } else if keys.just_pressed(KeyCode::F12) {
        // A shot is written a frame or two after it is asked for, so names
        // asked for this session count as taken even before the file exists.
        let path = screenshot_name(feed.seed, feed.view.minute, |p| {
            claimed.contains(p) || std::path::Path::new(p).exists()
        });
        claimed.insert(path.clone());
        println!("saved {path}");
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    }
    if test {
        match *frame {
            62 => {
                v.inspect = true;
                v.follow = true;
                v.zoom = 38.;
                v.options[0] = true;
                let _ = feed.input.try_send(Cmd::Rate(100));
            }
            122 => {
                v.follow = false;
                v.inspect = false;
                panel::toggle_overview(&mut v, &feed, &mut watch);
                v.history = true;
            }
            178 => {
                v.atlas = false;
                v.history = false;
                v.inspect = true;
                let cafe = feed
                    .data
                    .objects
                    .iter()
                    .find(|o| o.key == "reach-main")
                    .unwrap()
                    .room;
                v.room = Some(cafe);
                v.aim = center(&feed.data.rooms[cafe]);
                v.options[0] = false;
                v.zoom = 37.;
                v.floor = 0;
                v.cut = true;
            }
            242 => {
                v.inspect = false;
                v.room = None;
                v.zoom = 780.;
                v.floor = 1;
                v.cut = false;
                v.aim = Vec3::new(20420., 0., 350.);
                v.focus = v.aim;
                v.options[2] = true;
            }
            310 => {
                v.selected = 50;
                v.follow = true;
                v.inspect = true;
                v.zoom = 22.;
                v.span = 22.;
                v.focus = location(&feed, 50);
                v.yaw = (50.0 * 1.71) + 0.98;
                v.tilt = 0.28;
                v.options[2] = false;
                v.options[8] = false;
                v.options[10] = false;
                let _ = feed.input.try_send(Cmd::Select(50));
                let _ = feed.input.try_send(Cmd::Rate(0));
            }
            390 => {
                v.follow = false;
                v.inspect = false;
                v.history = true;
                let _ = feed.input.try_send(Cmd::Rate(0));
                v.event = feed.view.events.iter().find_map(|e| {
                    e.parents
                        .iter()
                        .find(|&&p| feed.view.events.iter().any(|row| row.id == p))
                        .copied()
                });
            }
            455 => {
                exit.write(AppExit::Success);
            }
            _ => {}
        }
    }
}

fn control(
    mut feed: ResMut<Feed>,
    mut v: ResMut<View>,
    mut watch: ResMut<observer::Watch>,
    real: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    cam: Single<(&mut Transform, &mut Projection), With<pip::MainCam>>,
    free_pose: Option<Res<free_camera::Pose>>,
    staged: Option<Res<playtest::Staged>>,
    mut flight: ResMut<free_camera::Flight>,
    mut clearance: Local<CameraClearance>,
) {
    feed.refresh();
    let dt = real.delta_secs().min(0.1);
    v.fps = v.fps * 0.93 + 0.07 / dt.max(0.001);
    let held = |k| if keys.pressed(k) { 1.0 } else { 0.0 };
    let (mut camera, mut proj) = cam.into_inner();
    if !v.keyboard && !v.finder.open {
        use KeyCode::*;
        if keys.just_pressed(KeyF)
            && !keys.any_pressed([ControlLeft, ControlRight, SuperLeft, SuperRight])
        {
            let resident = v
                .peek
                .and_then(finder::Target::resident)
                .unwrap_or(v.selected);
            navigation::go(
                &mut v,
                &feed,
                &mut watch,
                navigation::Destination::Follow(resident, None),
                navigation::Source::Scene,
            );
        }
    }
    // Trackpad deltas arrive in pixels and wheel deltas arrive in lines.
    let wheel = if v.pointer {
        0.
    } else {
        match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / 40.,
        }
    };
    v.peek_ferry = v.peek_ferry.filter(|id| feed.fleet.live.contains_key(id));
    // An expired sailing falls back to the selected passenger.
    v.ferry = v.ferry.filter(|id| feed.fleet.live.contains_key(id));
    if v.follow && watch.auto {
        watch.auto = false;
        v.story_room = None;
    }
    let was_embodied = v.embodiment.is_some();
    if let Some(active) = &v.embodiment {
        let plain = !keys.any_pressed([
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
            KeyCode::SuperLeft,
            KeyCode::SuperRight,
        ]);
        let shortcuts = !v.keyboard && !v.finder.open && plain;
        if active.subject.anchor(&feed).is_none()
            || shortcuts && keys.any_just_pressed([KeyCode::Escape, KeyCode::KeyC])
        {
            navigation::leave(&mut v, &feed, &mut watch);
        } else if shortcuts && keys.just_pressed(KeyCode::Backspace) {
            navigation::back(&mut v, &feed, &mut watch);
        }
    }
    // The player's free camera: C or the toolbar button switches to it and
    // back, Escape also returns. Scripted frames (a capture pose or a
    // playtest's staged frame) take precedence and leave it alone.
    if v.embodiment.is_some() && flight.active() {
        *proj = scene::main_projection();
    }
    if v.embodiment.is_none() && staged.is_none() && free_pose.is_none() {
        use KeyCode::*;
        let typing = v.keyboard || v.finder.open;
        let plain = !keys.any_pressed([ControlLeft, ControlRight, SuperLeft, SuperRight]);
        let mut asked = flight.request.take();
        if !was_embodied && !typing && plain && keys.just_pressed(KeyC) {
            asked = Some(!flight.active());
        }
        if !was_embodied && !typing && flight.active() && keys.just_pressed(Escape) {
            asked = Some(false);
        }
        match asked {
            Some(true) if !flight.active() => {
                flight.save_preference(true);
                watch.stop_tour(&mut v);
                flight.enter(&mut v, &feed, &mut proj);
            }
            Some(false) if flight.active() => {
                flight.save_preference(false);
                // Return this frame, so the Escape that left the flight
                // does not also unfollow or close the Inspector.
                flight.leave(&mut v, &feed, &mut proj);
                *camera = camera_at_tilt(&v, (v.tilt + clearance.lift).min(1.57), &mut proj);
                return;
            }
            _ => {}
        }
        flight.open_player_view(&mut v, &feed, &mut proj);
        if flight.active() && watch.auto {
            flight.hand_over(&mut proj);
        }
        if flight.active() {
            if !typing {
                sim_keys(&feed, &keys);
                if plain && keys.just_pressed(KeyP) {
                    flight.photo_request = true;
                }
            }
            if std::mem::take(&mut flight.photo_request) {
                flight.photo(&feed);
            }
            let input = if typing {
                free_camera::Controls::default()
            } else {
                free_camera::keys(&keys, flight.looking(), motion.delta, wheel, dt)
            };
            if let Some(transform) = flight.frame(&mut v, &feed, &mut proj, input, dt) {
                *camera = transform;
                return;
            }
            // Something else moved the ordinary camera; it takes over now.
        }
    }
    if !v.keyboard && keys.just_pressed(KeyCode::KeyR) {
        navigation::change_camera(&mut v, View::reset_camera);
        watch.auto = false;
    }
    if !v.keyboard && !v.finder.open {
        use KeyCode::*;
        sim_keys(&feed, &keys);
        if keys.just_pressed(KeyM) {
            panel::toggle_overview(&mut v, &feed, &mut watch);
        }
        if !was_embodied && keys.just_pressed(Backspace) {
            navigation::back(&mut v, &feed, &mut watch);
        }
        if !was_embodied && keys.just_pressed(Escape) {
            watch.stop_tour(&mut v);
            v.release_follow();
            v.inspect = false;
            v.peek = None;
            v.peek_ferry = None;
            v.ferry = None;
            v.room = None;
        }
        let drag = mouse.pressed(MouseButton::Middle) && !v.pointer;
        let orbit = drag && keys.any_pressed([ShiftLeft, ShiftRight]);
        let mut yaw = (held(KeyQ) - held(KeyE)) * dt * 1.7;
        let mut tilt = (held(ArrowUp) - held(ArrowDown)) * dt;
        if orbit {
            yaw -= motion.delta.x * 0.005;
            tilt += motion.delta.y * 0.005;
        }
        v.yaw += yaw;
        v.tilt = (v.tilt + tilt).clamp(0.2, 1.57);
        let mut pan = Vec3::new(held(KeyD) - held(KeyA), 0., held(KeyS) - held(KeyW)) * dt;
        if drag && !orbit {
            pan -= Vec3::new(
                motion.delta.x,
                0.,
                motion.delta.y / (v.tilt + clearance.lift).sin(),
            ) / 800.;
        }
        if v.embodiment.is_some() {
            pan = Vec3::ZERO;
        }
        if pan != Vec3::ZERO || yaw != 0. || tilt != 0. {
            watch.stop_tour(&mut v);
            v.release_follow();
            watch.defer_broadcast(real.elapsed_secs_f64());
            let pan_offset = Quat::from_rotation_y(v.yaw) * pan * v.span;
            v.aim += pan_offset;
        }
    }
    if wheel != 0. {
        watch.stop_tour(&mut v);
        watch.defer_broadcast(real.elapsed_secs_f64());
        // The centre of the world camera stays on the same point during a zoom.
        v.zoom = if v.embodiment.is_some() {
            (v.zoom * wheel_factor(wheel)).clamp(2.5, 16.)
        } else {
            wheel_span(v.zoom, wheel)
        };
    }
    let alpha = 1. - (-12. * dt).exp();
    watch.direct(real.elapsed_secs_f64(), alpha, &feed, &mut v);
    let anchor = v
        .embodiment
        .as_ref()
        .and_then(|active| active.subject.anchor(&feed));
    if let Some(anchor) = anchor {
        v.aim = anchor;
    }
    let mut span = v.zoom;
    if v.follow {
        if let Some(id) = v.ferry {
            v.aim = feed.fleet.live[&id].deck() + Vec3::Y;
        } else {
            v.aim = location(&feed, v.selected);
            v.aim.y += if feed.data.people[v.selected].machine.is_some() {
                5.6
            } else {
                1.0
            };
        }
    }
    if v.follow
        && v.ferry.is_none()
        && let Some((site, sim_core::ecology::Visibility::Visible(_))) =
            wildlife::observed(&feed.view, v.selected)
    {
        let animal = wildlife::center(site);
        span = span.max(v.aim.distance(animal) * 1.4 + 18.);
        v.aim = v.aim.lerp(animal, 0.5);
    }
    // A camera easing toward a moving ferry can lag by several boat lengths.
    // A followed subject across the island is jumped to, not glided toward:
    // easing over kilometres leaves them off screen for the first seconds.
    let jump = v.follow && follow_jumps(v.focus, v.aim);
    if let Some(i) = v.sequence_resident {
        v.aim = location(&feed, i);
        v.focus = v.aim;
    } else if anchor.is_some()
        || jump
        || v.follow && (v.ferry.is_some() || feed.fleet.passenger(v.selected).is_some())
    {
        v.focus = v.aim;
    } else {
        v.focus = v.focus.lerp(v.aim, alpha);
    }
    if jump || (span - v.span).abs() < span * 0.0001 {
        v.span = span;
    } else {
        // Ease in the same proportional units as the wheel.
        v.span *= ((span / v.span).ln() * alpha).exp();
    }
    if let Some(staged) = staged {
        // A playtest's scripted frame; the session swapped the lens itself
        // and restores it when the frame is dropped.
        *camera = staged.0.transform();
        return;
    }
    if let Some(pose) = free_pose {
        // Screenshot-only pose: swap the lens once, then hold the pose.
        // The overhead lens is perspective too, so tell them apart by the
        // pose's own field of view and far plane.
        if !matches!(&*proj, Projection::Perspective(p)
            if p.fov == pose.fov_deg.to_radians() && p.far == 30_000.)
        {
            *proj = pose.projection();
        }
        *camera = pose.transform();
        return;
    }
    // At a low tilt the overhead eye can stand behind a hill that hides the
    // subject. Raise it just enough to see over, quickly so the slope barely
    // shows, and settle back slowly once the ground falls away again.
    let mut wanted = 0.;
    if let Projection::Perspective(p) = &*proj
        && p.fov == scene::OVERHEAD_FOV
    {
        let distance = scene::overhead_distance(v.span, p.fov);
        let ground = free_camera::floor(&feed);
        wanted = scene::clear_tilt(v.focus, v.yaw, v.tilt, distance, ground) - v.tilt;
    }
    let pose = (v.focus, v.yaw, v.tilt);
    // Zooming in can move the eye in front of a ridge. Keep the established
    // angle until the player pans or orbits, but still lift for new terrain.
    if clearance.pose != Some(pose) {
        clearance.minimum = 0.;
        clearance.pose = Some(pose);
    } else if clearance.span != v.span {
        clearance.minimum = clearance.minimum.max(clearance.lift);
    }
    clearance.span = v.span;
    wanted = wanted.max(clearance.minimum);
    let rate = if wanted > clearance.lift { 20. } else { 3. };
    clearance.lift += (wanted - clearance.lift) * (1. - (-rate * dt).exp());
    *camera = camera_at_tilt(&v, (v.tilt + clearance.lift).min(1.57), &mut proj);
}

#[derive(Default)]
struct CameraClearance {
    pose: Option<(Vec3, f32, f32)>,
    span: f32,
    lift: f32,
    minimum: f32,
}

fn wheel_span(span: f32, scroll: f32) -> f32 {
    (span * wheel_factor(scroll)).clamp(7., 45_000.)
}

fn wheel_factor(scroll: f32) -> f32 {
    (-scroll.clamp(-6., 6.) * 0.16).exp()
}

/// Whether the follow camera should jump to `aim` rather than ease toward it.
fn follow_jumps(focus: Vec3, aim: Vec3) -> bool {
    focus.distance(aim) > panel::JUMP_DISTANCE
}

/// Pause, speed and step: the simulation keys, which work the same in the
/// ordinary camera and the free camera.
fn sim_keys(feed: &Feed, keys: &ButtonInput<KeyCode>) {
    use KeyCode::*;
    if keys.just_pressed(Space) {
        let _ = feed
            .input
            .try_send(Cmd::Rate(if feed.view.speed == 0 { 10 } else { 0 }));
    }
    if let Some(speed) = keys.get_just_pressed().copied().find_map(speed_for_key) {
        let _ = feed.input.try_send(Cmd::Rate(speed));
    }
    if keys.just_pressed(ArrowRight) {
        let _ = feed.input.try_send(Cmd::Step);
    }
}

/// The overhead eye for this view. With the perspective overhead lens the
/// eye stands back far enough that `v.span` metres fill the view's height at
/// the focus, so the subject keeps the size every zoom and named framing gave
/// it under the old orthographic lens.
fn main_camera_transform(v: &View, proj: &mut Projection) -> Transform {
    camera_at_tilt(v, v.tilt, proj)
}

/// `main_camera_transform` with the eye raised to `tilt`, which `control`
/// lifts over a hill standing between the eye and the subject.
fn camera_at_tilt(v: &View, tilt: f32, proj: &mut Projection) -> Transform {
    let distance = match proj {
        Projection::Perspective(p) => {
            let distance = scene::overhead_distance(v.span, p.fov);
            // Bevy's perspective depth is infinite reverse-Z, so the near
            // plane sets precision and `far` only culls. Nothing stands
            // within a hundredth of the eye's distance from it.
            p.near = (distance * 0.01).clamp(0.05, 50.);
            p.far = distance * 4. + 5000.;
            distance
        }
        Projection::Orthographic(p) => {
            p.far = v.span * 3. + 5000.;
            p.scaling_mode = bevy::camera::ScalingMode::FixedVertical {
                viewport_height: v.span,
            };
            v.span * 0.95 + 20.
        }
        _ => v.span * 0.95 + 20.,
    };
    let dir = Quat::from_rotation_y(v.yaw) * Vec3::new(0., tilt.sin(), tilt.cos());
    Transform::from_translation(v.focus + dir * distance).looking_at(v.focus, Vec3::Y)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::observer::Watch;
    use std::time::Duration;

    #[test]
    fn windowless_still_launch_requires_exact_build_and_ordinary_camera() {
        let sha = "a".repeat(40);
        let parse = |command: &str, built: Option<&str>| {
            let command = command.replace("BUILD", &sha);
            let args: Vec<_> = command.split_whitespace().map(str::to_owned).collect();
            exact_capture(&args, built)
        };
        let town = "42 --minute 5100 --capture-town 20030 620 200 --windowless-capture BUILD";
        assert_eq!(parse(town, Some(&sha)), Ok(true));
        assert_eq!(parse("42 --minute 5060", None), Ok(false));
        assert!(parse(town, Some(&"b".repeat(40))).is_err());
        assert!(parse(town, None).is_err());
        for command in [
            "42 --minute 5100 --capture-town 20030 620 200 --sequence --windowless-capture BUILD",
            "42 --minute 5100 --capture-town 20030 620 NaN --windowless-capture BUILD",
            "42 --minute 5100 --capture-harbor --window-size 800 0 --windowless-capture BUILD",
            "42 --minute 5100 --capture-news --windowless-capture BUILD",
        ] {
            assert!(parse(command, Some(&sha)).is_err(), "{command}");
        }
    }

    #[test]
    fn follow_jumps_across_the_island_but_eases_along_a_road() {
        // Kettle Reach's default view to a truck on a Lantern Bay road.
        let reach = Vec3::new(440., 0., 370.);
        let bay = Vec3::new(20040., 0., 370.);
        assert!(follow_jumps(reach, bay));
        // A driver a few metres ahead along the same road keeps the glide.
        assert!(!follow_jumps(bay, bay + Vec3::new(6., 0., 2.)));
    }

    #[test]
    fn streetzoom_keeps_ground_and_buildings_in_view() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let data = &sim.state().data;
        let ground = terrain::Surface::new(42, data, sim.drainage());
        let focus = Vec3::new(560., 0., 330.);
        let terrain = focus.with_y(terrain::surface(&ground, 560., 330.) as f32);
        let street = data
            .streets()
            .iter()
            .map(|s| world(s.a).midpoint(world(s.b)))
            .min_by_key(|p| p.distance_squared(focus) as u32)
            .unwrap();
        let mut points = vec![terrain, street];
        for key in ["reach-red", "reach-workshop"] {
            let j = data.rooms.iter().position(|r| r.key == key).unwrap();
            let r = &data.rooms[j];
            let ridge = interior::wall_height(data, j) + exterior::Role::of(data, j).rise(r);
            points.extend([
                center(r),
                world(data.door(j).unwrap()),
                center(r) + Vec3::Y * ridge,
            ]);
        }
        let mut projection = main_projection();
        for span in (140..=300).rev() {
            let view = View {
                focus,
                span: span as f32,
                tilt: 0.75,
                ..default()
            };
            let camera = main_camera_transform(&view, &mut projection);
            projection.update(1440., 900.);
            let clip = projection.get_clip_from_view() * camera.to_matrix().inverse();
            for &point in &points {
                let ndc = clip.project_point3(point);
                assert!(
                    ndc.x.abs() < 1. && ndc.y.abs() < 1. && (0.0..1.).contains(&ndc.z),
                    "span {span}, point {point}, ndc {ndc}"
                );
            }
        }
    }

    #[test]
    fn reset_camera_restores_defaults_and_keeps_ui_state() {
        let defaults = View::default();
        let options = defaults.options.map(|enabled| !enabled);
        // Enter through navigation so the fixture has a real visit origin.
        let feed = Feed::at(42, 0);
        let mut watch = Watch::default();
        let mut visiting = View::default();
        assert!(navigation::embody(
            &mut visiting,
            &feed,
            &mut watch,
            spirit::Subject::Generator,
        ));
        // Every field is listed on purpose, so a new `View` field fails to
        // compile here until its author sets a non-default value and asserts
        // below whether a camera reset keeps it.
        let mut view = View {
            aim: Vec3::X,
            focus: Vec3::Z,
            zoom: 38.,
            span: 42.,
            yaw: 0.,
            tilt: 1.,
            floor: 0,
            follow: true,
            roofs: false,
            ferry: None,
            selected: 3,
            room: Some(2),
            inspect: true,
            quiet_ui: true,
            conversation_cues: false,
            cut: true,
            options,
            roads: true,
            atlas: true,
            atmosphere: false,
            #[cfg(target_os = "macos")]
            ambience: true,
            #[cfg(target_os = "macos")]
            ambience_gain: 1.,
            history: true,
            event: Some(12),
            event_back: vec![7],
            finder: Default::default(),
            peek: None,
            peek_ferry: None,
            navigation: Default::default(),
            story_room: None,
            story_order: None,
            story_report: None,
            story_events: Vec::new(),
            kind: "work".into(),
            person: "3".into(),
            place: "harbor".into(),
            after: "100".into(),
            pointer: true,
            keyboard: true,
            fps: 60.,
            reading_width: 320.,
            sequence_resident: Some(4),
            embodiment: visiting.embodiment,
        };

        navigation::remember(&mut view);
        view.reset_camera();
        assert!(view.embodiment.is_none());
        assert_eq!(view.navigation.len(), 1);
        assert_eq!(view.reading_width, 320.);

        assert_eq!(view.aim, defaults.aim);
        assert_eq!(view.focus, defaults.focus);
        assert_eq!(view.zoom, defaults.zoom);
        assert_eq!(view.span, defaults.span);
        assert_eq!(view.yaw, defaults.yaw);
        assert_eq!(view.tilt, defaults.tilt);
        assert_eq!(view.floor, 0);
        assert!(!view.follow && !view.roofs);
        assert_eq!(view.selected, 3);
        assert_eq!(view.room, Some(2));
        assert!(view.inspect && view.cut);
        assert_eq!(view.options, options);
        assert!(view.roads && view.atlas && !view.atmosphere);
        #[cfg(target_os = "macos")]
        assert!(view.ambience);
        assert!(view.history);
        assert_eq!(view.event, Some(12));
        assert_eq!(view.event_back, [7]);
        assert_eq!(view.kind, "work");
        assert_eq!(view.person, "3");
        assert_eq!(view.place, "harbor");
        assert_eq!(view.after, "100");
        assert!(view.pointer && view.keyboard);
        assert_eq!(view.fps, 60.);
        assert!(view.quiet_ui);
        assert!(!view.conversation_cues);
        assert_eq!(view.sequence_resident, Some(4));

        assert!(navigation::back(&mut view, &feed, &mut watch));
        assert_eq!(
            view.embodiment.as_ref().map(|visit| visit.subject),
            Some(spirit::Subject::Generator)
        );
    }

    #[test]
    fn arg_after_returns_value_of_first_matching_flag() {
        let args = ["--trace-resident", "2", "--until", "60", "--until", "90"].map(String::from);
        assert_eq!(arg_after(&args, "--until"), Some("60"));
    }

    #[test]
    fn arg_after_missing_flag() {
        let args = ["--trace-resident", "2"].map(String::from);
        assert_eq!(arg_after(&args, "--until"), None);
    }

    #[test]
    fn arg_after_flag_without_value() {
        let args = ["--until"].map(String::from);
        assert_eq!(arg_after(&args, "--until"), None);
    }

    #[test]
    fn screenshot_name_is_seed_and_minute_when_free() {
        assert_eq!(
            screenshot_name(42, 5060, |_| false),
            "target/tango-s42-m5060.png"
        );
    }

    #[test]
    fn screenshot_name_numbers_repeats_without_overwriting() {
        let mut taken = std::collections::HashSet::new();
        let mut names = Vec::new();
        for _ in 0..3 {
            let name = screenshot_name(7, 100, |p| taken.contains(p));
            taken.insert(name.clone());
            names.push(name);
        }
        assert_eq!(
            names,
            [
                "target/tango-s7-m100.png",
                "target/tango-s7-m100-2.png",
                "target/tango-s7-m100-3.png",
            ]
        );
        // A different minute starts again from the plain name.
        assert_eq!(
            screenshot_name(7, 101, |p| taken.contains(p)),
            "target/tango-s7-m101.png"
        );
    }

    #[test]
    fn capture_deadline_not_passed_before_limit() {
        assert!(!capture_deadline_passed(Duration::from_secs(10), 50));
        assert!(!capture_deadline_passed(Duration::from_millis(49_999), 50));
    }

    #[test]
    fn capture_deadline_passed_at_and_after_limit() {
        assert!(capture_deadline_passed(Duration::from_secs(50), 50));
        assert!(capture_deadline_passed(Duration::from_secs(120), 50));
    }

    #[test]
    fn capture_limit_is_at_least_240_seconds() {
        assert!(CAPTURE_LIMIT_SECS >= 240);
        assert!(!capture_deadline_passed(
            Duration::from_secs(239),
            CAPTURE_LIMIT_SECS
        ));
    }

    #[test]
    fn capture_elapsed_ignores_time_before_the_clock_started() {
        let began = Duration::from_secs(300);
        let now = Duration::from_secs(310);
        assert_eq!(capture_elapsed(now, began), Duration::from_secs(10));
        assert!(!capture_deadline_passed(
            capture_elapsed(now, began),
            CAPTURE_LIMIT_SECS
        ));
    }

    #[test]
    fn capture_elapsed_never_goes_negative() {
        assert_eq!(
            capture_elapsed(Duration::from_secs(1), Duration::from_secs(5)),
            Duration::ZERO
        );
    }

    #[test]
    fn capture_deadline_passes_once_counted_time_reaches_limit() {
        let began = Duration::from_secs(1000);
        let now = began + Duration::from_secs(CAPTURE_LIMIT_SECS);
        assert!(capture_deadline_passed(
            capture_elapsed(now, began),
            CAPTURE_LIMIT_SECS
        ));
    }
}
fn progress(f: &Frame, a: &Pose) -> f64 {
    ((f.visual_time() - a.start as f64) / (a.end - a.start) as f64).clamp(0., 1.)
}
/// Lower and raise the diner while the path is parked at the reserved chair.
fn dining_settle(feed: &Feed, a: &Pose) -> Option<f32> {
    feed.data.seat_path(a.room, a.seat?)?;
    let phase = feed.data.dining_phase(a.room, progress(&feed.view, a))?;
    let blend = ((phase - 1.) * 4.).clamp(0., 1.) as f32;
    Some(blend * blend * (3. - 2. * blend))
}

fn location(feed: &Feed, i: usize) -> Vec3 {
    sample_pose(feed, i).0
}
/// How far a walker keeps to the right of a leg's centre line, in metres.
const KEEP_RIGHT: f32 = 0.4;
fn ground_walker(feed: &Feed, mut at: Vec3) -> Vec3 {
    at.y = feed
        .ground
        .reach_walk_height(at.x.into(), at.z.into(), at.y);
    at
}

fn sample_pose(feed: &Feed, i: usize) -> (Vec3, Option<f64>, bool) {
    if let Some(pose) = landmark::keeper_pose(feed, i)
        .or_else(|| landmark::weather_round_pose(feed, i))
        .or_else(|| services::rider_pose(feed, i))
    {
        return pose;
    }
    let (at, heading, walking) = sample_resident_pose(feed, i);
    if let Some(arrival) = feed.service_arrivals.get(&i) {
        let t = ((feed.view.visual_time() - arrival.minute as f64) / 2.).clamp(0., 1.) as f32;
        let direction = at - arrival.curb;
        if direction.length_squared() > 0.01 && t < 1. {
            let point = arrival.curb.lerp(at, t);
            return (
                ground_walker(feed, point),
                Some(f64::from(direction.z.atan2(direction.x))),
                true,
            );
        }
    }
    (at, heading, walking)
}

fn sample_resident_pose(feed: &Feed, i: usize) -> (Vec3, Option<f64>, bool) {
    let f = &feed.view;
    let a = &f.poses[i];
    let d = &feed.data;
    if laundry::washing(f, i).is_some() {
        return laundry::washer_pose(feed);
    }
    if a.springs_soak {
        return hot_springs::pose(feed, i, progress(f, a) as f32);
    }
    if let Some(swim) = a.swim {
        use sim_core::swimming::SwimPhase;
        let exit = world(swim.spot.exit);
        let water = world(swim.spot.water);
        let t = progress(f, a) as f32;
        let (fraction, south, separation) = match swim.phase {
            SwimPhase::Out => (t, true, 0.),
            SwimPhase::Back | SwimPhase::Recover => (1. - t, false, 0.),
            SwimPhase::Distress => (1., false, 0.),
            SwimPhase::Rescue => ((2. - 2. * t).min(1.), false, 0.),
            SwimPhase::Helping => (1. - (2. * t - 1.).abs(), t < 0.5, 1.3),
        };
        let mut at = exit.lerp(water, fraction) + Vec3::X * separation;
        let ground = terrain::surface(&feed.ground, at.x.into(), at.z.into()) as f32;
        let bob = (f.visual_time() as f32 * 3.).sin() * 0.13;
        at.y = ground.max(water.y - 0.55 + bob);
        let heading = if south {
            std::f64::consts::FRAC_PI_2
        } else {
            -std::f64::consts::FRAC_PI_2
        };
        return (at, Some(heading), ground > water.y);
    }
    if let Some((point, heading, walking)) = a
        .road_patch
        .and_then(|patch| patch.pose(d, a.room, progress(f, a)))
    {
        return (ground_walker(feed, world(point)), Some(heading), walking);
    }
    if let Some(pose) = freight::roadside_pose(feed, i).or_else(|| props::salvage_pose(feed, i)) {
        return pose;
    }
    if let Some((pilot, ferry)) = f.bay_gangway_survey
        && pilot == i
        && let Some(pier) = feed.fleet.piers.room(ferry)
    {
        let runway = world(d.anchor(a.room));
        let center = pier.head() + Vec3::new(0., 7., 3.);
        let t = progress(f, a) as f32;
        let (at, direction) = if (0.3..=0.7).contains(&t) {
            let angle = (t - 0.3) / 0.4 * std::f32::consts::TAU;
            let offset = Vec3::new(-angle.cos(), 0., angle.sin()) * 12.;
            (center + offset, Vec3::new(angle.sin(), 0., angle.cos()))
        } else {
            let turn = center - Vec3::X * 12.;
            let (from, to, u) = if t < 0.3 {
                (runway, turn, t / 0.3)
            } else {
                (turn, runway, (t - 0.7) / 0.3)
            };
            let cruise = Vec3::Y * (160. * (std::f32::consts::PI * u).sin());
            (from.lerp(to, u) + cruise, to - from)
        };
        return (at, Some(f64::from(direction.z.atan2(direction.x))), false);
    }
    if f.bay_gangway_worker == Some(i)
        && a.act == Act::Wait
        && let Some(pier) = feed.fleet.piers.room(a.room)
    {
        return (pier.head() + Vec3::new(1.9, 0., 0.8), Some(0.), false);
    }
    if let Some(kind) = a.exercise {
        use sim_core::exercise::Exercise;
        let t = progress(f, a);
        if kind == Exercise::Run
            && let Some(turn) = sim_core::exercise::ridge_turn(d, a.room)
        {
            let (from, to, u) = if t < 0.5 {
                (a.room, turn, t * 2.)
            } else {
                (turn, a.room, t * 2. - 1.)
            };
            let (point, h) = d.leg(from, to).sample(u);
            let side = a
                .partner
                .filter(|&j| f.poses[j].exercise == Some(kind))
                .map_or(0., |j| if i < j { -0.55 } else { 0.55 });
            let offset = Vec3::new(-h.sin() as f32, 0., h.cos() as f32)
                * side
                * (std::f64::consts::PI * u).sin() as f32;
            return (ground_walker(feed, world(point) + offset), Some(h), true);
        }
        let angle = i as f32 * 2.39996;
        let spot = a.spot.map_or_else(
            || world(d.anchor(a.room)) + 3. * Vec3::new(angle.cos(), 0., angle.sin()),
            |(_, at)| at,
        );
        return (spot, Some(angle as f64), false);
    }
    if let Some(point) = a.roadside_position {
        return (ground_walker(feed, world(point)), None, false);
    }
    if a.act == Act::Travel {
        if let Some((at, heading, _, walking)) = road_rides::rider(feed, i) {
            return (at, Some(heading), walking);
        }
        if let Some(ride) = freight::ride_pose(feed, i).or_else(|| feed.fleet.pose(d, i)) {
            return ride;
        }
        let leg = d.travel_leg(a.room, a.target, a.crossing);
        let haul_leg = workbenches::haul_leg(d, a, leg);
        let (point, h) = haul_leg.as_ref().unwrap_or(leg).sample(progress(f, a));
        if let Some(v) = a.voyage.filter(|v| v.underway()) {
            let mut at = world(point);
            let deck = water::surface_height(f.minute) + boat::crew_height(feed, v.boat);
            at.y = deck;
            let progress = progress(f, a) as f32;
            let from_sea = v.stage == sim_core::VoyageStage::Returning;
            let offshore = if from_sea { 1. - progress } else { progress };
            let (port_room, sea_room) = (v.harbor, v.water);
            let berth = boat::work_berth(feed, port_room, v.boat).or_else(|| {
                feed.fleet
                    .piers
                    .room(port_room)
                    .map(|pier| pier.head() - Vec3::X * 7.)
            });
            let crosswind = berth.and_then(|berth| {
                feed.fleet.piers.crosswind_leg(
                    port_room,
                    berth,
                    *d.rooms[sea_room].trail.get(1)?,
                    d.anchor(sea_room),
                )
            });
            let heading = if let Some(channel) = crosswind {
                let (point, heading) = channel.sample(f64::from(offshore));
                at = world(point).with_y(deck);
                heading + if from_sea { std::f64::consts::PI } else { 0. }
            } else if let Some(berth) = berth {
                let head = berth.with_y(deck);
                let end = world(d.anchor(sea_room)).with_y(deck);
                let turn = if boat::is_bay_fishing_boat(feed, v.boat) {
                    // Clear the east side of the mooring row before heading offshore.
                    head + Vec3::new(8., 0., 4.)
                } else {
                    let channel = d.rooms[sea_room]
                        .trail
                        .get(1)
                        .filter(|_| d.rooms[sea_room].trail.len() > 2);
                    channel
                        .map(|&p| world(p).with_y(deck))
                        .filter(|p| {
                            p.z > head.z || p.x < head.x && d.rooms[port_room].key == "kitt-landing"
                        })
                        .unwrap_or(head)
                };
                let inlet = head.distance(turn);
                let run = turn.distance(end);
                let distance = offshore * (inlet + run);
                let (from, to, fraction) = if distance < inlet {
                    (head, turn, distance / inlet)
                } else {
                    (turn, end, (distance - inlet) / run.max(f32::EPSILON))
                };
                at = from.lerp(to, fraction);
                let delta = if from_sea { from - to } else { to - from };
                delta.z.atan2(delta.x) as f64
            } else {
                h
            };
            at += boat::offshore_offset(v.boat) * offshore.powi(8);
            return (at, Some(heading), false);
        }
        // Walk abreast on a shared leg, even when passengers leaving the
        // same landing have different final destinations.
        let party: Vec<usize> = (0..f.poses.len())
            .filter(|&k| {
                let b = &f.poses[k];
                b.act == Act::Travel && (b.room, b.target, b.start) == (a.room, a.target, a.start)
            })
            .collect();
        let side = if party.len() > 1 {
            let rank = party.iter().position(|&k| k == i).unwrap_or(0) as f32;
            (rank - (party.len() - 1) as f32 / 2.) * 0.9
        } else {
            0.
        };
        // Everyone keeps to the same hand of a leg's centre line, so two
        // people meeting in a doorway or lane pass side by side instead of
        // walking through one another.
        let side = side - KEEP_RIGHT;
        let abreast = Vec3::new(-(h.sin() as f32), 0., h.cos() as f32) * side;
        return (ground_walker(feed, world(point) + abreast), Some(h), true);
    }
    // A resident remains aboard the same vessel while working offshore.
    if let Some(v) = a.voyage {
        let mut at = world(d.anchor(v.water));
        at.y = water::surface_height(f.minute) + boat::crew_height(feed, v.boat);
        at += boat::offshore_offset(v.boat);
        return (at, None, false);
    }
    if let Some((_, room, slot)) = a.visitor_story {
        let angle = (slot as f32 - 2.) * 0.8;
        let center = world(d.anchor(room));
        let offset = if slot == 0 {
            Vec3::ZERO
        } else {
            Vec3::new(angle.cos(), 0., angle.sin()) * 1.8
        };
        let heading = if slot == 0 {
            0.
        } else {
            f64::from(angle + std::f32::consts::PI)
        };
        let at = center + offset;
        let at = if d.rooms[room].outdoor {
            ground_walker(feed, at)
        } else {
            at
        };
        return (at, Some(heading), false);
    }
    if let Some(place) = a.potluck_place {
        // Up to six households sit round the cookout fire.
        let angle = place as f32 * std::f32::consts::TAU / 6.;
        let center = world(d.anchor(a.room));
        let at = center + Vec3::new(angle.cos(), 0., angle.sin()) * 2.5;
        return (at, Some(f64::from(angle + std::f32::consts::PI)), false);
    }
    if let Some((at, heading, walking)) = field_game::pose(feed, i) {
        return (at, Some(heading), walking);
    }
    if let Some(at) = target_range::pose(feed, i) {
        return (at, Some(0.), false);
    }
    if let Some((at, heading)) = table_game::seat(feed, i) {
        return (at, Some(heading), false);
    }
    let t = progress(f, a);
    if let Some((point, heading, walking)) = a.seat.and_then(|slot| d.dining_pose(a.room, slot, t))
    {
        return (world(point), Some(heading), walking);
    }
    if a.counter_joined.is_some()
        && let Some((_, at)) = a.spot
    {
        return (at, Some(std::f64::consts::FRAC_PI_2 - d.yaw(a.room)), false);
    }
    if let Some((at, h, moving)) = activity::station(feed, i) {
        return (at, Some(h), moving);
    }
    if let Some(claim) = a.activity_spot {
        let mut at = claim.at;
        if claim.kind == occupancy::ActivityKind::LegacyShore {
            let edge = at.x - 600.;
            while at.x > edge && feed.ground.kernel.height(at.x as f64, at.z as f64) > -0.3 {
                at.x -= 2.;
            }
            at.x += 6.;
            at = ground_walker(feed, at);
        } else if d.rooms[a.room].outdoor || d.rooms[a.room].building == "outside" {
            at = ground_walker(feed, at);
        }
        return (at, Some(claim.heading), false);
    }
    if let Some((at, h)) = activity::seat(feed, i) {
        return (at, Some(h), false);
    }
    if a.act == Act::Sleep
        && let Some((room, slot)) = f.inn_beds[i]
        && room == a.room
        && let Some(point) = d.guest_bed_pose(room, slot)
    {
        return (world(point), None, false);
    }
    let bed = if let Some(bed) = a
        .storm_lodging
        .filter(|bed| a.act == Act::Sleep && bed.room == a.room)
    {
        d.storm_bed_pose(bed, t, (a.end - a.start) as f64)
    } else if d.bed_location(i).is_some_and(|(room, _)| room == a.room) {
        if d.people[i].born_at.is_some() && a.act == Act::Sleep {
            d.bed_pose(i, Act::Sleep, 0.5, 360.)
        } else {
            d.bed_pose(i, a.act, t, (a.end - a.start) as f64)
        }
    } else {
        None
    };
    if let Some((point, h, walking)) = bed {
        return (world(point), Some(h), walking);
    }
    if let Some(at) = construction::visitor(feed, i) {
        return (at, None, false);
    }
    // Everyone else in the room stands at the spot they hold in the Preview's
    // occupancy table (`occupancy.rs`): one owner per spot, kept until they
    // leave. A pose read without the table falls back to the room's anchor.
    let spot = |k: usize| {
        f.poses[k]
            .spot
            .filter(|_| f.poses[k].room == a.room)
            .map_or_else(|| world(d.anchor(a.room)), |(_, at)| at)
    };
    if let Some((event, peer, _)) = activity::kindness(f, i)
        && event.kind == "supper"
        && let Some(at) = activity::supper_spot(f, i, peer)
    {
        return (at, None, false);
    }
    if d.rooms[a.room].key == sim_core::HALL_YARD {
        let heading = if a.act == Act::Talk {
            None
        } else {
            occupancy::yard_heading(d, a)
        };
        return (ground_walker(feed, spot(i)), heading, false);
    }
    // Café conversations keep both claimed spots, clear of seats and the line.
    // The figure turns to the partner's drawn position below.
    if a.act == Act::Talk && d.rooms[a.room].key == sim_core::table_game::VENUE {
        return (spot(i), None, false);
    }
    // Two residents who are talking to each other stand a short pace apart,
    // face to face, at the spot the lower-numbered of them holds. Spots are
    // about 1.4 m apart, so the partner stays clear of the neighbours.
    if a.act == Act::Talk
        && let Some(j) = a.partner
        && let Some(b) = f.poses.get(j)
        && b.act == Act::Talk
        && b.partner == Some(i)
        && b.room == a.room
    {
        let lead = spot(i.min(j));
        if i < j {
            return (lead, None, false);
        }
        let t = i.min(j) as f32 * 1.13;
        return (lead + Vec3::new(t.cos(), 0., t.sin()) * 0.75, None, false);
    }
    (spot(i), None, false)
}
/// The uniform scale a resident's figure is drawn at this frame. The free
/// overview can enlarge small silhouettes; Follow stays literal. `animate`
/// sizes the figure and its stride from this one value so feet stay planted.
fn drawn_scale(feed: &Feed, v: &View, cast: Option<&cast::Scales>, i: usize) -> f32 {
    let (d, a, p) = (&feed.data, &feed.view.poses[i], &feed.data.people[i]);
    if a.voyage.is_some() || feed.fleet.passenger(i).is_some() {
        return 1.;
    }
    let base = cast
        .and_then(|c| c.0.get(i).copied().flatten())
        .unwrap_or_else(|| {
            if p.machine.is_some() {
                4.
            } else if figure::resident_kind(d, p) == figure::FigureKind::Human {
                1.
            } else {
                1.24
            }
        });
    let age = if p.ready_for_floor_play(feed.view.minute) {
        0.52
    } else if p.born_at.is_some() {
        0.45
    } else {
        1.
    };
    cast::ground_scale(base * age, v.span, p.machine.is_some(), v.follow)
}
fn animate(
    feed: Res<Feed>,
    mut poses: Local<Vec<(Vec3, Option<f64>, bool)>>,
    mut walk: ResMut<activity::Walking>,
    mut cursors: Local<Vec<gait::Cursor>>,
    v: Res<View>,
    cast: Option<Res<cast::Scales>>,
    #[cfg(target_os = "macos")] mut sounds: Option<ResMut<soundscape::Actions>>,
    time: Res<Time>,
    mut dragon_players: Query<&mut AnimationPlayer>,
    mut people: Query<
        (
            &Figure,
            &mut Transform,
            &mut Visibility,
            Option<&mut cast::dragon::Rig>,
        ),
        (Without<Part>, Without<pip::MainCam>),
    >,
    mut limbs: Query<(&Limb, &mut Transform), (Without<Figure>, Without<pip::MainCam>)>,
    camera: Single<&Transform, With<pip::MainCam>>,
    mut parts: Query<
        (&Part, &Transform, &mut Visibility, Has<HomeDoor>),
        (Without<Figure>, Without<Limb>),
    >,
) {
    let d = &feed.data;
    let now = feed.view.visual_time() as f32;
    let framed_room = room_cutaway::framed_room(d, &v, &feed.view.poses);
    poses.clear();
    poses.extend((0..feed.view.poses.len()).map(|i| sample_pose(&feed, i)));
    #[cfg(target_os = "macos")]
    if let Some(sounds) = sounds.as_deref_mut() {
        sounds.begin(v.ambience, poses.len());
    }
    let camera_back = -camera.forward().as_vec3().with_y(0.);
    for (part, wall_pose, mut vis, home_door) in &mut parts {
        let r = &d.rooms[part.room];
        let inspecting = roof_cutaway::same_building(d, framed_room, part.room);
        let hide_roof = roof_cutaway::roof_hidden(
            (r.z as f32) > 0.,
            v.floor == 0,
            part.roof,
            v.roofs,
            inspecting,
        );
        // The door export combines the leaf and frame. Clear the opening
        // while a resident crosses so the closed leaf never masks the walk.
        let crossing = home_door
            && poses
                .iter()
                .zip(&feed.view.poses)
                .any(|(&(at, _, walking), pose)| {
                    walking
                        && (pose.room == part.room || pose.target == part.room)
                        && at.distance_squared(wall_pose.translation) < 6.25
                });
        #[cfg(target_os = "macos")]
        if crossing && let Some(sounds) = sounds.as_deref_mut() {
            sounds.door(part.room, wall_pose.translation);
        }
        let hide = hide_roof
            || crossing
            || part.wall && inspecting && (wall_pose.translation - center(r)).dot(camera_back) > 0.;
        vis.set_if_neq(if hide {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    walk.0.clear();
    walk.0.extend(poses.iter().map(|p| p.2));
    walk.1.clear();
    cursors.resize(poses.len(), gait::Cursor::default());
    for (i, (at, _, walking)) in poses.iter().copied().enumerate() {
        // Stride follows the size the figure is drawn at, not its literal
        // size: the overview enlarges silhouettes, and a literal stride under
        // a 2.5x body cycles the legs 2.5x too often for the ground covered,
        // so the feet slide back and the figure seems to wade.
        let drawn = drawn_scale(&feed, &v, cast.as_deref(), i);
        let hip = cast
            .as_ref()
            .and_then(|c| c.1.get(i).copied())
            .unwrap_or(0.7);
        let mut step = cursors[i].observe(Vec2::new(at.x, at.z), walking, hip, drawn);
        step.running = feed.view.poses[i].exercise == Some(sim_core::exercise::Exercise::Run);
        walk.1.push(step);
    }
    for (Figure(i), mut tr, mut vis, dragon) in &mut people {
        let i = *i;
        let a = &feed.view.poses[i];
        let (p, heading, walking) = poses[i];
        let surveying = feed
            .view
            .bay_gangway_survey
            .is_some_and(|(pilot, _)| pilot == i);
        let salvaging = feed
            .view
            .bay_gangway_lift
            .is_some_and(|(worker, _)| worker == i);
        *vis = if !d.people[i].is_active()
            || freight::riding(&feed, i)
            || services::riding(&feed, i)
            || a.air_trip == Some(sim_core::TripStage::Away)
            || !surveying
                && !a.springs_soak
                && p.y > 3.9
                && v.floor == 0
                && !landmark::tending_lamp(d, a, i)
        {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        #[cfg(target_os = "macos")]
        if let Some(sounds) = sounds.as_deref_mut() {
            sounds.resident(&feed, i, p, walking, *vis, walk.1[i]);
        }
        let guest_asleep =
            a.act == Act::Sleep && a.storm_lodging.is_some_and(|bed| bed.room == a.room);
        let at_home_bed = d.bed_location(i).is_some_and(|(room, _)| room == a.room)
            || a.act == Act::Sleep && feed.view.inn_beds[i].is_some_and(|(room, _)| room == a.room);
        let yaw = if !walking
            && (guest_asleep || matches!(a.act, Act::Wake | Act::Sleep) && at_home_bed)
        {
            d.yaw(a.room) as f32
        } else if let Some(child) = a.family_care {
            let dir = poses[child].0 - p;
            dir.x.atan2(dir.z)
        } else if let Some(h) = heading {
            (std::f64::consts::FRAC_PI_2 - h) as f32
        } else if let Some((site, sim_core::ecology::Visibility::Visible(_))) =
            wildlife::observed(&feed.view, i)
        {
            let dir = wildlife::center(site) - p;
            dir.x.atan2(dir.z)
        } else if let Some(j) = a.partner {
            let dir = poses[j].0 - p;
            dir.x.atan2(dir.z)
        } else {
            // Standing about, a resident glances around rather than staring one way.
            i as f32 * 1.71 + (now * 0.35 + i as f32 * 2.3).sin() * 0.55
        };
        let p_ = &d.people[i];
        let modelled = cast.as_ref().and_then(|c| c.0.get(i).copied().flatten());
        let relay = modelled.is_some() && cast::is_relay_crawler(p_);
        // A wash-house bather sits low in the tub, a waiter on the settle.
        let wash_seat = occupancy::wash_house_seat(d, a).filter(|_| !walking);
        let settle = table_game::seated(&feed, i)
            .map(|_| 1.)
            .or_else(|| dining_settle(&feed, a))
            .or_else(|| wash_seat.map(|_| 1.));
        let riding = road_rides::rider(&feed, i).map(|(_, _, seated, _)| seated);
        let dragon_seat = dragon.is_some()
            && !walking
            && (settle.is_some() || activity::seat(&feed, i).is_some());
        let stitching = workbenches::stitching(d, a);
        let washing = laundry::washing(&feed.view, i).and_then(|_| laundry::motion(&feed.view));
        let (pitch, h) = match a.act {
            _ if let Some(row) = washing => {
                let hip = cast.as_ref().map_or(0.7, |c| c.1[i]);
                (row.trunk_pitch.to_radians(), -row.hip_drop * hip)
            }
            _ if stitching => (0., 0.),
            _ if dragon_seat => (0., 0.),
            _ if a.swim.is_some() && !walking => (1.1, 0.45),
            _ if walk.1[i].running => (0.26, walk.1[i].flight()),
            _ if a.exercise.is_some() => {
                let bend = activity::squat(now, a.start);
                (0.3 * bend, -0.22 * bend)
            }
            _ if relay || walking || settle.is_some() => (0.0, 0.0),
            _ if salvaging => (0., 0.),
            _ if activity::sunbeam_watch(d, a, i) => (0., 0.),
            Act::Sleep if p_.born_at.is_some() => (-std::f32::consts::FRAC_PI_2, 0.72),
            Act::Personal if p_.born_at.is_some() => (0.22 + 0.18 * (now * 2.).sin(), 0.),
            _ if a.family_care.is_some() => (0.2, 0.),
            Act::Sleep if guest_asleep => (-std::f32::consts::FRAC_PI_2, 0.26),
            Act::Sleep | Act::Wake if at_home_bed => (-std::f32::consts::FRAC_PI_2, 1.15),
            Act::Wake if d.people[i].machine.is_some() => (0., 0.),
            Act::Sleep | Act::Wake => (1.57, 0.36),
            Act::Work if activity::cafe_server(d, a) => (0., 0.),
            Act::Work | Act::Assist | Act::MendBoat => {
                (0.16 + (now * 1.7 + i as f32).sin() * 0.04, 0.)
            }
            Act::Talk => ((now * 2.3 + i as f32).sin() * 0.06, 0.),
            Act::Eat if a.potluck_place.is_some() => (0.06, 0.),
            _ if occupancy::waiting_for_activity(d, a) => (0., 0.),
            Act::Rest | Act::Eat if dragon.is_some() => (0., 0.),
            Act::Rest | Act::Eat => (0.13, -0.35),
            Act::Personal if activity::seat(&feed, i).is_some() => (0.13, -0.35),

            // Breathing.
            _ => (0., (now * 1.8 + i as f32).sin() * 0.012),
        };
        let ferry = feed.fleet.passenger(i).is_some();
        tr.scale = Vec3::splat(drawn_scale(&feed, &v, cast.as_deref(), i));
        let cast_machine = p_.machine.is_some() && modelled.is_some();
        let mut lift = if washing.is_some() {
            0.
        } else if stitching {
            interior::FLOOR
        } else if ferry || salvaging || cast_machine || dragon.is_some() {
            0.
        } else {
            0.19
        } + h;
        if let Some(settle) = settle.filter(|_| !relay && !dragon_seat) {
            let hip = cast.as_ref().map_or(0.7, |c| c.1[i]);
            let cushion = wash_seat.map_or(furniture::CHAIR_CUSHION, |seat| interior::FLOOR + seat);
            let seated_lift = cushion - hip * tr.scale.y;
            lift += (seated_lift - lift) * settle;
        }
        if let Some(seated) = riding {
            let hip = cast.as_ref().map_or(0.7, |c| c.1[i]);
            lift += (0.95 - hip * tr.scale.y - lift) * seated;
        }
        tr.translation = p + Vec3::Y * lift;
        let bank = if surveying && (0.3..=0.7).contains(&progress(&feed.view, a)) {
            -0.3
        } else {
            0.
        };
        let yaw = dragon.map_or(yaw, |mut rig| {
            rig.pose(
                &mut dragon_players,
                yaw,
                walking.then_some(walk.1[i].phase),
                dragon_seat.then_some(settle.unwrap_or(1.)),
                time.delta_secs(),
            )
        });
        let yaw = yaw + washing.map_or(0., |row| row.turn.to_radians());
        tr.rotation =
            Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(bank);
    }
    for (l, mut tr) in &mut limbs {
        let a = &feed.view.poses[l.0];
        if poses[l.0].2 {
            let (angle, lift) = walk.1[l.0].foot(l.1);
            tr.rotation = Quat::from_rotation_x(angle);
            tr.translation.y = 0.7 - 0.35 * angle.cos() + lift;
            tr.translation.z = -0.35 * angle.sin();
            continue;
        }
        let angle = match a.act {
            _ if cast.as_ref().is_some_and(|c| c.0[l.0].is_some())
                && cast::is_relay_crawler(&d.people[l.0]) =>
            {
                0.
            }
            Act::Travel => road_rides::rider(&feed, l.0)
                .zip(road_rides::rider_phase(&feed, l.0))
                .map_or(0., |((_, _, seated, _), (phase, _))| {
                    road_rides::leg(phase, seated, l.1)
                }),
            Act::Personal if table_game::seated(&feed, l.0).is_some() => -1.32,
            _ if occupancy::wash_house_seat(d, a).is_some() => -1.32,
            Act::Eat if a.potluck_place.is_some() => 0.,
            Act::Eat if a.seat.is_some() => -1.32 * dining_settle(&feed, a).unwrap_or(0.),
            _ if a.swim.is_some() => (now * 3. + l.1 * std::f32::consts::PI).sin() * 0.3,
            _ if a.exercise.is_some() => -0.82 * activity::squat(now, a.start),
            Act::Eat | Act::Rest => -1.32,
            _ => 0.,
        };
        tr.rotation = Quat::from_rotation_x(angle);
        tr.translation.y = 0.7 - 0.35 * angle.cos();
        tr.translation.z = -0.35 * angle.sin();
    }
}
