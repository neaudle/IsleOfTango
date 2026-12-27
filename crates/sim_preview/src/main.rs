mod activity;
mod ambient;
mod args;
mod asset_watch;
mod balance;
mod bedding;
mod belongings;
mod boat;
mod bridge;
mod business;
mod cast;
mod cast_data;
mod chronicle;
mod cladding;
mod clouds;
mod console;
mod cooking;
mod dice;
mod crossings;
mod exterior;
mod falls;
mod ferry;
mod camp;
mod field_game;
mod evening;
mod tug;
mod tideline;
mod ring;
mod figure;
mod finder;
mod free_camera;
mod freight;
mod furniture;
mod gait;
mod goods;
mod hand_objects;
mod fold;
mod haul;
mod plank;
mod portage;
mod gust;
mod snatch;
mod spill;
mod standing_meal;
mod sweep;
mod gangway;
mod landing;
mod ice;
mod picnic;
mod crowd;
mod dropped;
mod lifts;
mod mire;
mod passing;
mod hall_yard;
mod hot_springs;
mod household_goods;
mod hydroponics;
mod icons;
mod infra;
mod interior;
mod keepsakes;
mod set_down;
mod legend_mug;
mod kenney;
mod landmark;
mod school;
mod labour;
mod tempo;
mod laundry;
mod lights;
mod navigation;
mod observer;
mod occupancy;
mod panel;
mod parcels;
mod playtest;
mod ports;
mod presence;
mod power;
mod props;
mod road_rides;
mod cycling;
mod icon_places;
mod rehearse;
mod render_guard;
mod roadbed;
mod rod;
mod rover;
mod town_bots;
mod tracks;
mod roof_cutaway;
mod room_cutaway;
mod mast_landing;
mod ramp;
mod shed;
mod wrecks;
mod ruins;
mod runaway;
mod plot;
mod saves;
mod scene;
mod scene_pick;
mod screening;
mod services;
mod smoke;
mod snow;
mod cords;
#[cfg(target_os = "macos")]
mod soundscape;
mod speed_keys;
mod spirit;
mod storage_scenes;
mod storefront;
mod streams;
mod sunbeam;
mod style;
mod shore;
mod surf;
mod table_game;
mod tango_models;
mod target_range;
mod throwing;
mod tumble;
mod turf;
mod terrain;
mod theme;
mod water;
mod why;
mod wild;
mod wildlife;
mod wind_grass;
mod wiki;
mod work_tools;
mod workbenches;
mod workshop_floor;
mod nook;
mod yard;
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
    saves: saves::Desk,
    rover: rover::Rover,
    rod_game: Option<rod::Game>,
    rod_camera: Option<usize>,
    reading_width: f32,
    aim: Vec3,
    focus: Vec3,
    zoom: f32,
    span: f32,
    yaw: f32,
    tilt: f32,
    clearance: CameraClearance,
    selected: usize,
    fridge: Option<usize>,
    room: Option<usize>,
    ferry: Option<ferry::Crossing>,
    follow: bool,
    sequence_resident: Option<usize>,
    inspect: bool,
    quiet_ui: bool,
    /// A Chronicle story the player asked to be shown again (`screening`).
    screen: Option<sim_core::stories::Told>,
    /// Resident picked when the viewer opened the TV guide.
    screen_subject: Option<usize>,
    conversation_cues: bool,
    show_upper: bool,
    roofs: bool,
    cut: bool,
    finder: finder::Finder,
    peek: Option<finder::Target>,
    peek_ferry: Option<ferry::Crossing>,
    embodiment: Option<navigation::Embodiment>,
    navigation: std::collections::VecDeque<navigation::Stop>,
    forward: std::collections::VecDeque<navigation::Stop>,
    story_room: Option<usize>,
    pointer: bool,
    keyboard: bool,
    fps: f32,
    atlas: bool,
    atmosphere: bool,
    #[cfg(target_os = "macos")]
    ambience: bool,
    #[cfg(target_os = "macos")]
    ambience_gain: f32,
    /// The quick menu, while Escape has it open.
    menu: Option<panel::join::QuickMenu>,
    /// The "Join in" list is open.
    join: bool,
    /// The last search result the camera has already gone to.
    found_seen: u64,
    watch_whispers: bool,
    whisper_scene: Option<u32>,
    /// The trouble whose card is up: who to point it out to (`panel::pointing`).
    pointing: Option<sim_core::pointing::Fix>,
    /// The quick menu's Quit was pressed.
    quit: bool,
    /// The island wiki's window and its news (`wiki`).
    wiki: wiki::Desk,
}
impl Default for View {
    fn default() -> Self {
        let aim = Vec3::new(86., 0., 347.);
        Self {
            saves: default(),
            rover: default(),
            rod_game: None,
            rod_camera: None,
            reading_width: 0.,
            aim,
            focus: aim,
            zoom: 316.,
            span: 316.,
            yaw: -0.57,
            tilt: 0.67,
            clearance: default(),
            selected: 0,
            fridge: None,
            room: None,
            ferry: None,
            follow: false,
            sequence_resident: None,
            inspect: false,
            quiet_ui: false,
            screen: None,
            screen_subject: None,
            conversation_cues: true,
            show_upper: true,
            roofs: true,
            cut: false,
            finder: Default::default(),
            peek: None,
            peek_ferry: None,
            embodiment: None,
            navigation: Default::default(),
            forward: Default::default(),
            story_room: None,
            pointer: false,
            keyboard: false,
            fps: 0.,
            atlas: false,
            atmosphere: true,
            #[cfg(target_os = "macos")]
            ambience: false,
            #[cfg(target_os = "macos")]
            ambience_gain: 1.,
            menu: None,
            join: false,
            found_seen: 0,
            watch_whispers: false,
            whisper_scene: None,
            pointing: None,
            quit: false,
            wiki: default(),
        }
    }
}
impl View {
    /// Whether upper storeys are drawn and can be clicked. The floor switch
    /// decides, except that a storey over a yard the lens is close on lifts
    /// by itself (`roof_cutaway::over_yard`).
    pub(crate) fn upper(&self, d: &sim_core::Content) -> bool {
        self.show_upper && !roof_cutaway::over_yard(d, self.focus, self.span)
    }

    fn hold_camera(&mut self) {
        self.tilt = self.camera_tilt();
        self.clearance.tilt = 0.;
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
        self.clearance = default();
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
        self.clearance = default();
        self.follow = false;
        self.ferry = None;
        self.inspect = false;
        self.peek = None;
        self.peek_ferry = None;
        self.room = None;
    }
    /// Frame the Kettle Reach pier, from the shore to its head.
    fn harbor(&mut self, feed: &Feed) {
        let Some(pier) = feed.fleet.piers.origin(0.) else {
            return;
        };
        self.embodiment = None;
        self.aim = pier.shore.midpoint(pier.head()).with_y(0.);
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
    }
}
const WINDOWLESS_CAPTURE: &str = "--windowless-capture";

// Each entry is a town [x, z, span] or null for the harbor. No caller paths.
const VIEWS: &str = "--capture-views";

#[derive(Resource)]
struct Views(Vec<Option<[f32; 3]>>);

fn capture_views(raw: &str) -> Result<Views, &'static str> {
    let views: Vec<Option<[f32; 3]>> =
        serde_json::from_str(raw).map_err(|_| "invalid capture views")?;
    if views.is_empty()
        || views.iter().flatten().any(|[x, z, span]| {
            x.abs() > 100_000. || z.abs() > 100_000. || !(10.0..=100_000.).contains(span)
        })
    {
        return Err("invalid capture coordinates");
    }
    Ok(Views(views))
}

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
        VIEWS => {
            capture_views(rest.first().ok_or("missing capture views")?)?;
            1
        }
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

fn ordinary_launch(args: &[String]) -> bool {
    let mut args = args.iter().peekable();
    if args.peek().is_some_and(|a| *a == "random" || a.parse::<u64>().is_ok()) {
        args.next();
    }
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--watch-mode" | "--ambience" => {}
            "--window-size" if args.next().is_some() && args.next().is_some() => {}
            _ => return false,
        }
    }
    true
}

fn main() {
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
    let batch = if given.iter().any(|a| a == VIEWS) {
        if !exact_capture || given.get(3).is_none_or(|a| a != VIEWS) {
            eprintln!("capture views require a verified windowless launch");
            std::process::exit(2);
        }
        Some(capture_views(&given[4]).expect("validated capture views"))
    } else {
        None
    };
    let restored = if given == ["--resume-island"] && !windowless {
        given.clear();
        Some(saves::read(std::io::stdin().lock()).expect("verified island save"))
    } else { None };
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
    let seed = restored.as_ref().map_or(requested_seed, |(sim, _)| sim.state().seed);
    let mut args = std::env::args();
    let minute = if args.any(|s| s == "--minute") {
        args.next()
            .and_then(|s| s.parse::<u64>().ok())
            .expect("--minute requires a nonnegative integer")
    } else {
        3 * 1440 + 740
    };
    let minute = restored.as_ref().map_or(minute, |(sim, _)| sim.state().clock.now);
    println!("Preview seed: {seed}, minute {minute}");
    let mut app = App::new();
    let capturing = capture_run();
    if !windowless && (capturing || playtest.is_some()) {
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
            title: format!("Isle of Tango - Seed {seed}"),
            resolution: resolution.into(),
            focused: mailbox.is_none(),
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
    if let Some(views) = batch {
        app.insert_resource(views);
    }
    // A still needs no past; a game opens with yesterday's stories on film.
    let opening = std::time::Instant::now();
    let (world, place) = match restored {
        Some((world, place)) => (world, Some(place)),
        None => (sim_core::Sim::new(seed, sim_core::EVERYONE), None),
    };
    let feed = if capturing { Feed::from_sim(seed, world, minute) } else { Feed::from_sim_filmed(seed, world, minute) };
    if capturing {
        if exact_capture {
            eprintln!(
                "Capture simulation and feed ready in {} ms",
                opening.elapsed().as_millis()
            );
        }
        // Started once the world has been simulated up to `minute`, which can
        // take a while for late minutes, so only the drawing is timed.
        start_capture_watchdog(CAPTURE_LIMIT_SECS + CAPTURE_WATCHDOG_SLACK_SECS);
    }
    let mut view = View {
        quiet_ui: given.iter().any(|a| a == "--watch-mode"),
        ..default()
    };
    if let Some(pose) = free_pose {
        app.insert_resource(pose);
    }
    if given.iter().any(|a| a == free_camera::GAME_ONLY_FLAG) {
        app.insert_resource(free_camera::GameOnly);
    }
    if let Some(rehearsal) = rehearse::load(&given) {
        app.insert_resource(rehearsal).add_systems(Update, rehearse::frame.before(capture));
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
            .add_systems(Update, playtest::drive.after(control))
            .add_systems(Update, screening::rig.after(playtest::drive));
    }
    let mut watch = observer::Watch::new(!capturing && !playtesting);
    view.saves.enabled = !capturing && !playtesting && !windowless && ordinary_launch(&given);
    if let Some(place) = place {
        place.install(&mut view, &feed);
    } else if ordinary_launch(&given)
        && !capturing
        && !playtesting
        && !windowless
    {
        watch.play_stories(&mut view, &feed);
        watch.cinema = true;
    }
    // Feedback mode: the ? button on the rail. Scripted runs have none.
    if !capturing && !playtesting && !windowless {
        app.insert_resource(panel::asked::Asked::from_launch(&given));
    }
    // Resolve contacts in order between spawning residents and posing them.
    let incidents = (
        spill::run,
        gust::run,
        runaway::run,
        snatch::run,
        sweep::run,
        gangway::run,
        landing::run,
        ice::run,
    ).chain();

    let traffic = (
        passing::run,
        cycling::run,
        crowd::run,
    ).chain();

    // A fall can release what the resident was carrying.
    let falls = (tumble::run, dropped::run).chain();

    app.insert_resource(feed)
        .insert_resource(view)
        .init_resource::<screening::Screening>()
        .init_resource::<activity::Walking>()
        .init_resource::<set_down::Rests>()
        .init_resource::<evening::Lit>()
        .init_resource::<evening::Switches>()
        .init_resource::<belongings::Kept>()
        .init_resource::<balance::Stoop>()
        .init_resource::<cast::skin::Skins>()
        .init_resource::<cast::eyes::Lids>()
        .init_resource::<cast::face::Faces>()
        .init_resource::<cast::acting::Stage>()
        .init_resource::<cast::acting::Folds>()
        .init_resource::<cast::tail::Tails>()
        .init_resource::<labour::Labours>()
        .add_systems(First, tempo::tick)
        .init_resource::<cast::stance::Stances>()
        .init_resource::<smoke::Chimneys>()
        // Capture runs neither read nor write the bookmarks file, so they stay
        // reproducible.
        .insert_resource(watch)
        .insert_resource(presence::Presence::new(exact_capture))
        .insert_resource(ClearColor(style::raw(0x6fb4dc)))
        .add_plugins(plugins)
        .insert_resource(Windowless(windowless.then_some(resolution)))
        .add_plugins(water::WaterPlugin)
        .add_plugins(cladding::CladdingPlugin)
        .add_plugins(wind_grass::WindGrassPlugin)
        .add_plugins(clouds::CloudsPlugin)
        .add_plugins(turf::TurfPlugin)
        .add_plugins(snow::SnowPlugin)
        .add_plugins(ice::IcePlugin)
        .add_plugins(picnic::PicnicPlugin)
        .add_plugins(wiki::WikiPlugin)
        .add_plugins(cords::CordsPlugin)
        .add_plugins(tracks::TracksPlugin)
        .add_plugins(roadbed::RoadPlugin)
        .add_plugins(render_guard::RenderGuardPlugin)
        .add_plugins(kenney::KenneyPlugin)
        .add_plugins(EguiPlugin::default())
        // New letters are drawn into the font sheet in the same frame as the
        // words that need them. Unordered, the sheet's change could be
        // announced a frame late, and that frame drew the words without
        // them: empty label boxes and a clock reading "1 :20".
        .configure_sets(
            PostUpdate,
            bevy_egui::EguiPostUpdateSet::PostProcessOutput.before(bevy::asset::AssetEventSystems),
        )
        .insert_resource(bevy_egui::EguiGlobalSettings {
            auto_create_primary_context: false,
            ..default()
        })
        // After egui, which owns the pass the placeholder notice draws in.
        .add_plugins(asset_watch::AssetWatchPlugin)
        .add_systems(
            PostUpdate,
            (
                cast::dragon::restore.before(bevy::app::AnimationSystems),
                (
                    cast::dragon::act,
                    activity::cups,
                    scene::steady_umbrellas,
                    keepsakes::hang,
                    household_goods::show_equipment,
                )
                    .chain()
                    .after(bevy::app::AnimationSystems)
                    // `cups` builds mug meshes here. Their commands must land
                    // before Bevy lists the meshes to specialise, or a mug
                    // that is visible this frame panics the renderer
                    // (see render_guard.rs).
                    .before(bevy::pbr::check_entities_needing_specialization::<StandardMaterial>)
                    .before(bevy::transform::TransformSystems::Propagate),
            ),
        )
        .add_systems(
            PostUpdate,
            dropped::carry
                .after(bevy::transform::TransformSystems::Propagate)
                .before(bevy::camera::visibility::VisibilitySystems::CheckVisibility),
        )
        .add_systems(Startup, (rover::build, town_bots::build))
        .add_systems(Update, town_bots::update.after(control))
        .init_resource::<shed::Sheds>()
        .add_systems(PostUpdate, (
            rover::sight::<StandardMaterial>,
            rover::sight::<cladding::CladMaterial>,
        ).after(bevy::transform::TransformSystems::Propagate))
        .add_systems(Update, (rover::draw, ramp::stake, rover::relics, rover::beam, shed::draw).after(control))
        .add_systems(Startup, (wrecks::build.after(roadbed::build), rover::beam_build))
        .add_systems(Startup, shore::build.after(terrain::build))
        .add_systems(Startup, evening::build.after(roadbed::build))
        .add_systems(Update, laundry::show.after(animate))
        .add_systems(
            Startup,
            (
                freight::build,
                road_rides::build,
                services::build,
                hand_objects::build,
                (household_goods::build, household_goods::build_mess),
                (keepsakes::build, legend_mug::build, set_down::build),
                wind_grass::build,
                work_tools::build,
                workbenches::build,
                hydroponics::build,
                power::build,
                (table_game::build, field_game::build, tug::build, ring::build, target_range::build, throwing::build),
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
                    interior::build,
                    storage_scenes::build,
                    boat::build,
                    landing::build,
                    ferry::build,
                    roadbed::build.after(terrain::build),
                    smoke::build,
                    hall_yard::build,
                    lights::build.after(interior::build),
                    lights::hang_lamps,
                    storefront::build.after(interior::build),
                    ambient::build,
                    clouds::build,
                    wildlife::build,
                ),
                (
                    goods::build,
                    terrain::build,
                    infra::build,
                    landmark::build,
                    school::build,
                    (hot_springs::build, rod::build),
                    ruins::build,
                    ramp::build,
                    mast_landing::build,
                    icon_places::build.after(terrain::build),
                    props::build,
                    props::build_apron,
                    streams::build.after(terrain::build),
                    ice::ponds.after(streams::build),
                    crossings::build.after(streams::build).after(roadbed::build),
                    water::build,
                    terrain::build_roads.after(terrain::build),
                    wild::build,
                ),
            ),
        )
        .add_systems(
            Update,
            (
                control,
                roadbed::refresh,
                terrain::narrow_roads,
                (labour::act, labour::equip).chain(),
                (haul::loads, fold::linen, plank::boards, portage::carry),
                (spill::loads, standing_meal::serve),
                (
                    spawn_residents.after(control),
                    (incidents, traffic, falls).chain(),
                    animate,
                    hot_springs::update,
                    boat::update,
                    boat::crew::update,
                    ferry::update,
                    gangway::draw_line,
                    landing::draw,
                    freight::update,
                    road_rides::update,
                    lifts::update,
                    mire::update,
                    cycling::update,
                    freight::show_salt_hand_load,
                    services::update,
                )
                    .chain(),
                (cast::acting::read, activity::swing, hand_objects::update, legend_mug::update)
                    .chain()
                    .after(spawn_residents),
                (activity::carry, props::update_apron).chain(),
                parcels::update.after(animate),
                (
                    smoke::rise,
                    crossings::show_fords,
                ),
                lights::shine,
                lights::light_rooms,
                lights::carry_lamps,
                hydroponics::show,
                (
                    goods::stock,
                    (goods::home_plates, hall_yard::serve),
                    storage_scenes::groceries,
                    storage_scenes::stock_bins,
                    storage_scenes::pallet_bags,
                    storage_scenes::wood_bundles,
                    (household_goods::stock, household_goods::show_mess),
                    (set_down::show, keepsakes::show).chain(),
                    scene::show_rain_gear,
                    wild::fruit_stock,
                    work_tools::show,
                    work_tools::hold,
                    work_tools::show_wear,
                    workbenches::show,
                    cast::net_stitch::show,
                    cast::skin::bind,
                    cast::skin::bend,
                    cast::skin::stand.after(animate),
                    (
                        cast::face::update,
                        cast::brows::split,
                        cast::brows::animate,
                        cast::eyes::animate,
                        cast::muzzle::animate,
                        cast::watch_cap::show,
                    )
                        .chain(),
                    workbenches::carry_loads,
                )
                    .chain(),
                (wildlife::animate, wildlife::animate_seals, wildlife::animate_gulls),
                (
                    ambient::rain,
                    ambient::surge,
                    ambient::dampen,
                    ambient::tint,
                    terrain::repaint,
                    terrain::woodland::turn_leaves,
                )
                    .chain(),
                atmosphere,
                capture,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                scene::overhead_shadows.after(control),
                (table_game::show, field_game::show, tug::show, ring::show).after(control),
            ),
        )
        .add_systems(Update, camp::show.after(control))
        .add_systems(Update, tideline::show.after(control))
        .add_systems(Update, gust::show.after(control))
        .add_systems(Update, runaway::show.after(control))
        .add_systems(Update, snatch::show.after(control).after(wildlife::animate_gulls))
        .add_systems(Update, (evening::show, evening::stand_lanterns).chain().after(control).before(lights::carry_lamps))
        .add_systems(Update, nook::show.after(control))
        .add_systems(
            Update,
            (
                water::update,
                clouds::drift,
                falls::flow,
                streams::flow,
                props::move_floats,
                wind_grass::blow,
                infra::glow,
                (landmark::shine, mast_landing::shine, hot_springs::steam, rod::update, throwing::update, quit),
                storefront::show,
                show_activity.after(animate),
                bedding::tuck.after(animate),
                (scene::sway, cast::skin::spine::pose).after(animate),
                (sunbeam::kindle, sunbeam::act.after(scene::sway)),
                tumble::apply
                    .after(animate)
                    .after(scene::sway)
                    .after(cast::skin::spine::pose)
                    .after(cast::skin::bend)
                    .after(activity::swing),
            ),
        )
        .add_systems(
            EguiPrimaryContextPass,
            (
                panel::panel,
                observer::ui,
                town_bots::labels,
                belongings::labels,
                presence::speak,
                snow::labels,
                cords::hand,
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
    main: Single<(&Camera, &Transform, &Projection), With<scene::MainCam>>,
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
            "target": pose.as_ref().map_or(view.camera_focus(), |pose| pose.target).to_array(),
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
/// True when a flag that makes the preview save one still and exit is present.
fn capture_run() -> bool {
    std::env::args().any(|s| s.starts_with("--capture"))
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

fn arg_after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let index = args.iter().position(|arg| arg == flag)?;
    args.get(index + 1).map(String::as_str)
}

/// Saves the stills asked for on the command line (`--capture-pose`,
/// `--capture-town`, `--capture-harbor`, `--capture-resident`, `--capture-room`)
/// and the player's own F12 screenshots.
#[allow(clippy::too_many_arguments)]
fn capture(
    real: Res<Time<Real>>,
    mut commands: Commands,
    mut frame: Local<u32>,
    views: Option<Res<Views>>,
    mut index: Local<usize>,
    mut capture_began: Local<Option<std::time::Duration>>,
    mut claimed: Local<std::collections::HashSet<String>>,
    mut v: ResMut<View>,
    keys: Res<ButtonInput<KeyCode>>,
    mut exit: MessageWriter<AppExit>,
    feed: Res<Feed>,
    free_pose: Option<Res<free_camera::Pose>>,
    offscreen: Option<Res<playtest::presentation::Windowless>>,
    rehearsal: Option<Res<rehearse::Rehearsal>>,
) {
    if keys.just_pressed(KeyCode::F12) {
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
    if !capture_run() {
        return;
    }
    // The world is already at the requested minute when the app starts, but
    // loading the wide views takes a while too. So the clock starts on the
    // first frame this system runs, not at app start.
    let began = *capture_began.get_or_insert(real.elapsed());
    if capture_deadline_passed(capture_elapsed(real.elapsed(), began), CAPTURE_LIMIT_SECS) {
        eprintln!("Capture timed out after {CAPTURE_LIMIT_SECS} seconds; exiting with an error.");
        exit.write(AppExit::error());
        return;
    }
    // Apply the camera on frame one, then let the ordinary world and UI reach
    // the shared offscreen readiness gate around that view.
    if *frame == 1
        && offscreen
            .as_ref()
            .is_some_and(|state| state.ready.is_none())
    {
        return;
    }
    // A rehearsal aims the town view first, so that the people there are
    // drawn, and holds the shot until its own camera stands beside them.
    if *frame >= 1 && rehearsal.is_some_and(|r| !r.ready) {
        return;
    }
    *frame += 1;
    let args: Vec<String> = std::env::args().collect();
    let camera = views.as_ref().map(|list| list.0[*index]);
    let town: Vec<f32> = if let Some(entry) = camera {
        if *frame == 1 {
            // Reset map, room cutaway, yaw and zoom without advancing the world.
            *v = View::default();
        }
        entry.map(Vec::from).unwrap_or_default()
    } else {
        args.iter()
            .skip_while(|s| *s != "--capture-town")
            .skip(1)
            .take(3)
            .filter_map(|s| s.parse().ok())
            .collect()
    };
    let resident = arg_after(&args, "--capture-resident")
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|&i| i < feed.data.people.len());
    let room = arg_after(&args, "--capture-room").and_then(|s| {
        s.parse::<usize>()
            .ok()
            .filter(|&i| i < feed.data.rooms.len())
            .or_else(|| feed.data.rooms.iter().position(|room| room.key == s))
    });
    // `--capture-pose`: hold the paused world at the requested minute, load the
    // scenery around the target, then save one perspective frame and print the
    // pose actually used.
    let image = if let Some(pose) = free_pose.filter(|_| *frame > 1 || town.is_empty()) {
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
        }
        if *frame == 35 {
            let report = pose.report(feed.seed, feed.view.minute, Some(ground));
            println!("{}{report}", free_camera::REPORT_PREFIX);
        }
        if town.is_empty() { "target/pose.png" } else { "target/town.png" }
    } else if let [x, z, span] = town[..] {
        if *frame == 1 {
            // Towns are framed from sea level; on high ground the view is
            // aimed at the ground itself, or it would look under the hill.
            let ground = terrain::surface(&feed.ground, x as f64, z as f64) as f32;
            v.aim = Vec3::new(x, if ground > 8. { ground } else { 0. }, z);
            v.focus = v.aim;
            v.span = span;
            v.zoom = span;
            v.tilt = 0.75;
            // A close look aimed inside a building opens its roof, so a
            // capture can check a room without a resident to follow.
            if span <= 24. {
                let inside = feed.data.rooms.iter().position(|r| {
                    !r.outdoor
                        && r.z == 0.
                        && (r.x as f32 - x).hypot(r.y as f32 - z)
                            < (r.width.min(r.depth) as f32) / 2.
                });
                if let Some(j) = inside {
                    v.cut = true;
                    v.room = Some(j);
                }
            }
            // A span wider than any island asks for the island map instead.
            if span >= 90000. {
                panel::frame_overview(&mut v, &feed);
                // 90000 + S: the map itself, S metres across at X,Z.
                if span > 90000. && span < 100000. {
                    v.aim = Vec3::new(x, 0., z);
                    v.focus = v.aim;
                    v.zoom = span - 90000.;
                    v.span = v.zoom;
                }
            }
        }
        "target/town.png"
    } else if camera == Some(None) || args.iter().any(|s| s == "--capture-harbor") {
        if *frame == 1 {
            v.harbor(&feed);
        }
        "target/harbor.png"
    } else if let Some(i) = resident {
        if *frame == 1 {
            v.inspect = true;
            v.follow = true;
            v.selected = i;
            v.zoom = 38.;
            let _ = feed.input.try_send(Cmd::Select(i));
        }
        "target/resident.png"
    } else if let Some(j) = room {
        if *frame == 1 {
            v.inspect = true;
            v.cut = true;
            v.room = Some(j);
            v.aim = room_cutaway::room_aim(&feed.data, j);
            v.focus = v.aim;
            v.zoom = 22.;
            v.span = v.zoom;
            v.tilt = 0.55;
            v.yaw = feed.data.yaw(j) as f32 + 0.5;
            v.show_upper = false;
        }
        "target/room.png"
    } else {
        eprintln!("Unknown capture; see --help");
        exit.write(AppExit::error());
        return;
    };
    if *frame == 35 {
        commands
            .spawn(playtest::presentation::screenshot(offscreen.is_some()))
            .observe(save_to_disk(if views.is_some() {
                format!("target/view-{}.png", *index)
            } else {
                image.to_owned()
            }));
    }
    if *frame == 65 {
        if views.as_ref().is_some_and(|list| *index + 1 < list.0.len()) {
            *index += 1;
            *frame = 0;
            return;
        }
        exit.write(AppExit::Success);
    }
}

/// The quick menu's Quit.
fn quit(view: Res<View>, mut exit: MessageWriter<AppExit>) {
    if view.quit {
        exit.write(AppExit::Success);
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
    cam: Single<(&mut Transform, &mut Projection), With<scene::MainCam>>,
    free_pose: Option<Res<free_camera::Pose>>,
    staged: Option<Res<playtest::Staged>>,
    mut flight: ResMut<free_camera::Flight>,
) {
    feed.refresh();
    if v.saves.open {
        if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::F5) {
            saves::close(&mut v, &feed);
        }
        return;
    }
    if keys.just_pressed(KeyCode::F5) && v.saves.enabled && feed.screened.is_none() {
        saves::open(&mut v, &feed);
        return;
    }
    let filtered;
    let keys = if watch.reveal_controls(&keys, &mouse) {
        filtered = watch.without_directions(&keys);
        &filtered
    } else {
        &*keys
    };
    let dt = real.delta_secs().min(0.1);
    v.fps = v.fps * 0.93 + 0.07 / dt.max(0.001);
    // Escape belongs to the quick menu while it is open, and is spent once
    // something has answered it.
    let mut escape = keys.just_pressed(KeyCode::Escape);
    if v.menu.is_some() {
        if escape {
            panel::join::close_menu(&mut v, &feed);
        }
        escape = false;
    }
    let held = |k| if keys.pressed(k) { 1.0 } else { 0.0 };
    let (mut camera, mut proj) = cam.into_inner();
    if rover::drive(&mut v, &feed, &mut watch, keys, dt, &mut camera, &mut proj, &mut flight) {
        return;
    }
    // With a rod in hand, A, D, the side arrows and Space work the rod.
    let rod_keys;
    let keys = if v.follow && feed.view.fishing.hand == Some(v.selected) {
        rod_keys = rod::without_rod_keys(keys);
        &rod_keys
    } else {
        keys
    };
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
    let step_history = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        navigation::forward
    } else {
        navigation::back
    };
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
            || shortcuts && (escape || keys.just_pressed(KeyCode::KeyC))
        {
            escape = false;
            navigation::leave(&mut v, &feed, &mut watch);
        } else if shortcuts && keys.just_pressed(KeyCode::Backspace) {
            step_history(&mut v, &feed, &mut watch);
        }
    }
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
        if !was_embodied && !typing && flight.active() && escape {
            escape = false;
            flight.unlock();
            panel::join::open_menu(&mut v, &feed);
        }
        if !typing && flight.active() && keys.just_pressed(KeyL) {
            flight.toggle_lock();
        }
        match asked {
            Some(true) if !flight.active() => {
                watch.stop_tour(&mut v);
                flight.enter(&mut v, &feed, &mut proj);
            }
            Some(false) if flight.active() => {
                flight.leave(&mut v, &feed, &mut proj);
                *camera = v.place_overhead(&mut proj, false, 0., free_camera::floor(&feed));
                return;
            }
            _ => {}
        }
        if flight.active() && watch.auto {
            flight.hand_over(&mut proj);
        }
        if flight.active() {
            if !typing {
                sim_keys(&feed, keys);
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
                free_camera::keys(keys, flight.looking(), motion.delta, wheel, dt)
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
        sim_keys(&feed, keys);
        if keys.just_pressed(KeyM) {
            panel::toggle_overview(&mut v, &feed, &mut watch);
        }
        if !was_embodied && keys.just_pressed(Backspace) {
            step_history(&mut v, &feed, &mut watch);
        }
        if !was_embodied && escape {
            // Escape first lets go of whatever is being followed or
            // inspected; with nothing to let go of, it opens the quick menu.
            let busy = watch.auto
                || v.follow
                || v.inspect
                || v.peek.is_some()
                || v.peek_ferry.is_some()
                || v.ferry.is_some()
                || v.room.is_some()
                || v.rover.directing();
            if busy {
                v.rover.stop_directing();
                watch.stop_tour(&mut v);
                v.release_follow();
                v.inspect = false;
                v.peek = None;
                v.peek_ferry = None;
                v.ferry = None;
                v.room = None;
            } else {
                panel::join::open_menu(&mut v, &feed);
            }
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
            pan -= Vec3::new(motion.delta.x, 0., motion.delta.y / v.camera_tilt().sin()) / 800.;
        }
        if v.embodiment.is_some() {
            pan = Vec3::ZERO;
        }
        // Orbit changes the angle around a moving subject. Only a pan
        // chooses a different point on the island.
        if pan != Vec3::ZERO {
            watch.pan_away(&mut v);
            v.release_follow();
            let pan_offset = Quat::from_rotation_y(v.yaw) * pan * v.span;
            v.aim += pan_offset;
        }
    }
    if wheel != 0. {
        watch.keep_shot_zoom();
        v.zoom = if v.embodiment.is_some() {
            (v.zoom * wheel_factor(wheel)).clamp(2.5, 16.)
        } else if watch.subtitle().is_some() {
            (v.zoom * wheel_factor(wheel)).clamp(2.5, 45_000.)
        } else {
            wheel_span(v.zoom, wheel)
        };
        // A film shot sits low. Pulling back from one climbs as it goes, so
        // a wide view never ends up grazing the ground from far away.
        if v.embodiment.is_none() {
            let wide = ((v.zoom / 12.).ln() / (90f32 / 12.).ln()).clamp(0., 1.);
            v.tilt = v.tilt.max(0.15 + 0.47 * wide);
        }
    }
    let alpha = 1. - (-12. * dt).exp();
    watch.direct(real.elapsed_secs_f64(), &feed, &mut v);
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
    if feed.view.fishing.hand != v.rod_camera {
        v.rod_camera = None;
    }
    if v.follow && feed.view.fishing.hand == Some(v.selected)
        && let Some(g) = feed.view.poses[v.selected].angling
    {
        let float = world(g.spot.float).with_y(water::surface_height(feed.view.minute));
        // Look out over the angler's shoulder so the line runs away up the
        // picture and a fish going left or right goes left or right.
        // Set the lens once, leaving orbit and zoom in the player's hands.
        let wide = (v.aim.distance(float) * 0.82 + 4.).max(10.);
        let out = (float - v.aim).with_y(0.).normalize_or_zero();
        if v.rod_camera.is_none() {
            v.rod_camera = Some(v.selected);
            // Stand behind the angler's shoulder, whichever way this bank
            // faces, far enough round that the catch comes in beside them.
            v.yaw = (-out.x).atan2(-out.z) + 0.5;
            v.tilt = 0.59;
            v.zoom = wide;
        }
        let size = cast::ground_scale(1.24, v.span, false, v.follow);
        let close = v.aim + out * 0.65;
        if let Some((at, frame)) = rod::shot(&feed, &g, v.rod_game.as_ref(), size) {
            // A bite or a fight: the lens goes out to the fish and stays
            // on it, coming back to the bank as the fish does.
            span = (v.zoom / wide * frame).max(2.5);
            v.aim = at;
        } else {
            let line = rod::framing(&g, v.rod_game.as_ref());
            span = (v.zoom * (5. + (wide - 5.) * line) / wide).max(2.5);
            // Favour the water: the float is the thing to watch.
            v.aim = close.lerp(v.aim.lerp(float, 0.58), line);
        }
    } else if v.follow
        && v.ferry.is_none()
        // A close shot already looks past the watcher at what they see.
        && v.zoom > 12.
        && let Some((site, sim_core::ecology::Visibility::Visible(_))) =
            wildlife::observed(&feed.view, v.selected)
    {
        let animal = wildlife::center(site);
        span = span.max(v.aim.distance(animal) * 1.4 + 18.);
        v.aim = v.aim.lerp(animal, 0.5);
    }
    // Ease small movements, but cut if a new subject or an accelerated
    // runner would already be near the edge of the intended frame.
    let jump = v.follow && v.focus.distance(v.aim) > (span * 0.4).min(panel::JUMP_DISTANCE);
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
    if jump {
        v.clearance = default();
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
    let tracking = v.follow || watch.auto || anchor.is_some() || v.sequence_resident.is_some();
    *camera = v.place_overhead(&mut proj, tracking, dt, free_camera::floor(&feed));
}

#[derive(Default)]
struct CameraClearance {
    tilt: f32,
    height: f32,
}

impl View {
    fn camera_tilt(&self) -> f32 {
        (self.tilt + self.clearance.tilt).min(1.57)
    }

    fn camera_focus(&self) -> Vec3 {
        self.focus + Vec3::Y * self.clearance.height
    }

    fn place_overhead(
        &mut self,
        proj: &mut Projection,
        tracking: bool,
        dt: f32,
        ground: impl Fn(f32, f32) -> f32,
    ) -> Transform {
        let Projection::Perspective(p) = proj else {
            unreachable!("overhead camera requires a perspective lens");
        };
        let distance = scene::overhead_distance(self.span, p.fov);
        p.near = (distance * 0.01).clamp(0.05, 50.);
        p.far = distance * 4. + 5000.;

        // Only a tracked subject needs a clear sightline. A pan's focus
        // can be deep inside a mountain while the eye is kilometres above it.
        let lift = if tracking {
            scene::clear_tilt(self.focus, self.yaw, self.tilt, distance, &ground) - self.tilt
        } else {
            0.
        };
        let rate = if lift > self.clearance.tilt { 20. } else { 3. };
        self.clearance.tilt += (lift - self.clearance.tilt) * (1. - (-rate * dt).exp());

        let tilt = self.camera_tilt();
        let back = Quat::from_rotation_y(self.yaw) * Vec3::new(0., tilt.sin(), tilt.cos());
        let eye = self.focus + back * distance;
        // Ease through a small buffer, with a hard floor for sudden jumps.
        let floor = ground(eye.x, eye.z) + p.near - eye.y;
        let wanted = (floor + 2.).max(0.);
        let height = &mut self.clearance.height;
        let rate = if wanted > *height { 12. } else { 4. };
        *height += (wanted - *height) * (1. - (-rate * dt).exp());
        *height = height.max(floor + free_camera::MIN_CLEARANCE);

        Transform::from_translation(eye + Vec3::Y * *height).looking_to(-back, Vec3::Y)
    }
}

fn wheel_span(span: f32, scroll: f32) -> f32 {
    (span * wheel_factor(scroll)).clamp(7., 45_000.)
}

fn wheel_factor(scroll: f32) -> f32 {
    (-scroll.clamp(-6., 6.) * 0.16).exp()
}

/// Pause, speed and step: the simulation keys, which work the same in the
/// ordinary camera and the free camera. Space is not one of them: it lifts
/// the free camera, and must never stop the island by accident.
fn sim_keys(feed: &Feed, keys: &ButtonInput<KeyCode>) {
    use KeyCode::*;
    if keys.just_pressed(KeyT) {
        let _ = feed.input.try_send(feed.view.pause_or_resume());
    }
    if let Some(speed) = keys.get_just_pressed().copied().find_map(speed_for_key) {
        let _ = feed.input.try_send(Cmd::Rate(speed));
    }
    if keys.just_pressed(ArrowRight) {
        let _ = feed.input.try_send(Cmd::Step);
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
    tumble::pose(feed, i, base_pose(feed, i))
}

/// Where someone is while nothing has pushed them off it.
fn base_pose(feed: &Feed, i: usize) -> (Vec3, Option<f64>, bool) {
    // Walking into a scene being shown again: the film has them.
    if let Some(step) = screening::entering(feed, i) {
        return (step.at, step.heading, step.walking);
    }
    // Going into the sea after something the tide has lifted off the sand.
    if let Some(pose) = tideline::pose(feed, i) {
        return pose;
    }
    // In the middle of an armful going down in the lane.
    if let Some(pose) = spill::pose(feed, i) {
        return pose;
    }
    // After an umbrella the wind has, or in the way of one.
    if let Some(pose) = gust::pose(feed, i) {
        return pose;
    }
    // After a load that got away on a hill, or in the way of one.
    if let Some(pose) = runaway::pose(feed, i) {
        return pose;
    }
    // Up off the bench after a gull that has their dinner.
    if let Some(pose) = snatch::pose(feed, i) {
        return pose;
    }
    // Left standing over the water at a landing, or on the line for them.
    if let Some(pose) = gangway::pose(feed, i) {
        return pose;
    }
    // In a boat, on a ladder or on the pier with a basket of fish.
    if let Some(pose) = landing::pose(feed, i) {
        return pose;
    }
    // Turning to go with a tail that is about to find somebody.
    if let Some(pose) = sweep::pose(feed, i) {
        return pose;
    }
    // At a slide on the lane: waiting a turn, or in the middle of one.
    if let Some(pose) = ice::pose(feed, i) {
        return pose;
    }
    // On a blanket out of doors, or up after one of its corners.
    if let Some(pose) = picnic::pose(feed, i) {
        return pose;
    }
    // Off a bicycle that went from under them.
    if let Some(pose) = cycling::pose(feed, i) {
        return pose;
    }
    // Coming level with somebody on the lane.
    if let Some(pose) = passing::pose(feed, i) {
        return pose;
    }
    // Beside whoever was already standing there, or round whoever is in
    // the way.
    crowd::stand(feed, i, island_base(feed, i))
}

/// Where the island has someone, whatever is being played over it.
fn island_base(feed: &Feed, i: usize) -> (Vec3, Option<f64>, bool) {
    let mut pose = island_pose(feed, i);
    // Feet go on the road where one is built, not in it.
    pose.0 = roadbed::stand(feed, pose.0);
    if let Some(helping) = town_bots::helper_pose(feed, i, pose) {
        return helping;
    }
    if let Some(out) = rover::taking(feed, i) {
        return (out.at, Some(out.heading), out.walking);
    }
    match rover::halted(feed, i) {
        Some(halt) => halt.pose(feed, pose),
        None => pose,
    }
}

/// Where the island has someone, before anyone stops for the bot.
fn island_pose(feed: &Feed, i: usize) -> (Vec3, Option<f64>, bool) {
    if let Some(pose) = camp::pose(feed, i) {
        return pose;
    }
    if let Some(pose) = landmark::keeper_pose(feed, i)
        .or_else(|| landmark::weather_round_pose(feed, i))
        .or_else(|| icon_places::pose(feed, i))
        .or_else(|| services::rider_pose(feed, i))
    {
        return pose;
    }
    let (at, heading, walking) = sample_resident_pose(feed, i);
    if let Some(pose) = wildlife::watcher_pose(feed, i, at) {
        return pose;
    }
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
    if a.ferry_wait.is_some()
        && let Some(pose) = feed.fleet.pose(d, i)
    {
        return pose;
    }
    if let Some(g) = &a.angling {
        // On the bank, facing the float.
        let at = rod::stand_point(feed, g);
        let out = world(g.spot.float) - world(g.spot.stand);
        return (at, Some(f64::from(out.z.atan2(out.x))), false);
    }
    if let Some((point, heading, walking)) = a
        .road_patch
        .and_then(|patch| patch.pose(d, a.room, progress(f, a)))
    {
        return (ground_walker(feed, world(point)), Some(heading), walking);
    }
    if let Some(pose) = freight::roadside_pose(feed, i) {
        return pose;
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
        if let Some((at, heading, _, walking)) = cycling::rider(feed, i) {
            return (at, Some(heading), walking);
        }
        if let Some((at, heading, _, walking)) = road_rides::rider(feed, i) {
            return (at, Some(heading), walking);
        }
        if let Some((at, heading, _, walking)) = lifts::rider(feed, i) {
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
    if let Some((at, heading, walking)) =
        ring::pose(feed, i)
            .or_else(|| field_game::pose(feed, i))
            .or_else(|| tug::pose(feed, i))
            .or_else(|| school::chase_pose(feed, i))
    {
        return (at, Some(heading), walking);
    }
    if let Some(at) = target_range::pose(feed, i) {
        return (at, Some(0.), false);
    }
    if let Some((at, heading)) = table_game::seat(feed, i) {
        return (at, Some(heading), false);
    }
    if let Some((at, heading)) = dice::seat(feed, i) {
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
    if let Some((at, h)) = hydroponics::tending(feed, i) {
        return (at, Some(h), false);
    }
    if let Some((at, h, moving)) = activity::station(feed, i) {
        return (at, Some(h), moving);
    }
    // An hour on the strand is spent by the water, off what was set down.
    if let Some(pose) = tideline::standing(feed, i) {
        return pose;
    }
    if let Some(claim) = a.activity_spot {
        let mut at = claim.at;
        if claim.kind == occupancy::ActivityKind::LegacyShore {
            // The walk west to the water is the same every time it is
            // asked, and it is asked several times a frame: kept by spot.
            type Shores = std::collections::HashMap<(u64, i32, i32), Vec3>;
            static SHORES: std::sync::Mutex<Option<Shores>> = std::sync::Mutex::new(None);
            let key = (feed.seed, (at.x * 4.).round() as i32, (at.z * 4.).round() as i32);
            let known = SHORES.lock().ok().and_then(|shores| shores.as_ref()?.get(&key).copied());
            at = known.unwrap_or_else(|| {
                let edge = at.x - 600.;
                while at.x > edge && feed.ground.kernel.height(at.x as f64, at.z as f64) > -0.3 {
                    at.x -= 2.;
                }
                at.x += 6.;
                at = ground_walker(feed, at);
                if let Ok(mut shores) = SHORES.lock() {
                    let shores = shores.get_or_insert_with(Shores::new);
                    if shores.len() > 512 {
                        shores.clear();
                    }
                    shores.insert(key, at);
                }
                at
            });
        } else if d.rooms[a.room].outdoor || d.rooms[a.room].building == "outside" {
            at = ground_walker(feed, at);
        }
        return (at, Some(claim.heading), false);
    }
    if let Some((at, h)) = activity::seat(feed, i) {
        return (at, Some(h), false);
    }
    if let Some((at, h)) = bedding::perch(feed, i) {
        return (at, Some(h), false);
    }
    if a.act == Act::Sleep
        && let Some((room, slot)) = f.inn_beds[i]
        && room == a.room
        && let Some(point) = d.guest_bed_pose(room, slot)
    {
        return (world(point), None, false);
    }
    let bed = if d.bed_location(i).is_some_and(|(room, _)| room == a.room) {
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
        // A bench seat is sat on square to the table; anyone else in the
        // yard turns to whoever they are with.
        let heading = if hall_yard::seat(d, a) {
            hall_yard::heading(d, a)
        } else {
            None
        };
        return (ground_walker(feed, spot(i)), heading, false);
    }
    // Keep the adult on their clear spot. Bring the smaller player within
    // arm's reach along the line between their two spots, facing the adult.
    if a.act == Act::Personal && d.people[i].born_at.is_some()
        && let Some(&adult) = d.people[i].family.caregivers.iter().find(|&&j| {
            f.poses[j].family_care == Some(i) && f.poses[j].room == a.room
        })
    {
        let lead = spot(adult);
        let away = (spot(i) - lead).try_normalize().unwrap_or(Vec3::X);
        let heading = (-away.z as f64).atan2(-away.x as f64);
        return (lead + away * 0.8, Some(heading), false);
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
        // Far enough that two snouts, two pairs of big feet and a step
        // taken in anger all fit between them. The side is theirs, turned
        // only as far as it takes to stand on clear floor and not inside
        // a neighbour who was there before the talk began.
        let others: Vec<Vec3> = f
            .poses
            .iter()
            .enumerate()
            .filter(|&(k, b)| {
                k != i && k != j && b.room == a.room && b.start <= a.start && b.act != Act::Travel
            })
            .map(|(k, _)| spot(k))
            .collect();
        let stand = |turn: f32| lead + Vec3::new((t + turn).cos(), 0., (t + turn).sin()) * 1.0;
        let floor = screening::clear_floor(d, a.room);
        let clear = |at: Vec3| {
            floor(at)
                && others.iter().all(|other| other.distance_squared(at) > 0.85 * 0.85)
        };
        let at = (0..7)
            .flat_map(|k| [k as f32 * 0.45, -(k as f32) * 0.45])
            .map(stand)
            .find(|&at| clear(at))
            .unwrap_or_else(|| stand(0.));
        return (at, None, false);
    }
    (spot(i), None, false)
}
/// The uniform scale a resident's figure is drawn at this frame. The free
/// overview can enlarge small silhouettes; Follow stays literal. `animate`
/// sizes the figure and its stride from this one value so feet stay planted.
fn drawn_scale(feed: &Feed, v: &View, cast: Option<&cast::Scales>, i: usize) -> f32 {
    let (a, p) = (&feed.view.poses[i], &feed.data.people[i]);
    if a.voyage.is_some() || feed.fleet.passenger(i).is_some() {
        return 1.;
    }
    cast::ground_scale(true_scale(feed, cast, i), v.span, p.machine.is_some(), v.follow)
}
/// The size someone really is, before the overview enlarges them.
fn true_scale(feed: &Feed, cast: Option<&cast::Scales>, i: usize) -> f32 {
    let (d, p) = (&feed.data, &feed.data.people[i]);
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
    base * age
}
/// The lines being acted, and how their speakers stand.
#[derive(bevy::ecs::system::SystemParam)]
struct Acting<'w> {
    stage: Res<'w, cast::acting::Stage>,
    stances: ResMut<'w, cast::stance::Stances>,
    rehearsal: Option<Res<'w, rehearse::Rehearsal>>,
    tracks: ResMut<'w, tracks::Tracks>,
}

fn animate(
    feed: Res<Feed>,
    mut poses: Local<Vec<(Vec3, Option<f64>, bool)>>,
    mut walk: ResMut<activity::Walking>,
    mut cursors: Local<Vec<gait::Cursor>>,
    mut stops: Local<Vec<Option<gait::Frame>>>,
    mut bodies: Local<(Vec<balance::Body>, Vec<Vec2>, Vec<f32>, f32, Vec<balance::Facing>)>,
    mut stoops: ResMut<balance::Stoop>,
    v: Res<View>,
    mut acting: Acting,
    (cast, time, labours): (Option<Res<cast::Scales>>, Res<Time>, Res<labour::Labours>),
    #[cfg(target_os = "macos")] mut sounds: Option<ResMut<soundscape::Actions>>,
    mut dragon_players: Query<&mut AnimationPlayer>,
    mut people: Query<
        (
            &Figure,
            &mut Transform,
            &mut Visibility,
            Option<&mut cast::dragon::Rig>,
            Option<&cast::skin::spine::Spine>,
        ),
        (Without<Part>, Without<scene::MainCam>),
    >,
    mut limbs: Query<(&Limb, &mut Transform), (Without<Figure>, Without<scene::MainCam>)>,
    camera: Single<&Transform, With<scene::MainCam>>,
    mut parts: Query<
        (&Part, &Transform, &mut Visibility, Has<HomeDoor>),
        (Without<Figure>, Without<Limb>),
    >,
) {
    let d = &feed.data;
    let now = tempo::beat();
    let framed_room = room_cutaway::framed_room(d, &v, &feed.view.poses);
    poses.clear();
    poses.extend((0..feed.view.poses.len()).map(|i| sample_pose(&feed, i)));
    if let Some((i, pose)) = acting.rehearsal.as_deref().and_then(|r| rehearse::walker(r, |i| poses[i].0)) {
        poses[i] = pose;
    }
    #[cfg(target_os = "macos")]
    if let Some(sounds) = sounds.as_deref_mut() {
        sounds.begin(v.ambience, poses.len());
    }
    let camera_back = -camera.forward().as_vec3().with_y(0.);
    let upper = v.upper(d);
    for (part, wall_pose, mut vis, home_door) in &mut parts {
        let r = &d.rooms[part.room];
        let inspecting = roof_cutaway::same_building(d, framed_room, part.room);
        let hide_roof = roof_cutaway::roof_hidden(
            (r.z as f32) > 0.,
            !upper,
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
    walk.2.resize(poses.len(), activity::Sitting::default());
    cursors.resize(poses.len(), gait::Cursor::default());
    stops.clear();
    // Whoever is on their own feet in lying snow is sunk in it, and leaves
    // prints (`tracks`).
    let legs = |i: usize| {
        let (person, a) = (&d.people[i], &feed.view.poses[i]);
        let room = &d.rooms[a.room];
        let afoot = person.is_active()
            && person.machine.is_none()
            && (room.outdoor || room.building == "outside" || poses[i].2)
            && a.voyage.is_none()
            && feed.fleet.passenger(i).is_none()
            && !freight::riding(&feed, i)
            && !services::riding(&feed, i)
            && road_rides::rider(&feed, i).is_none()
            && lifts::rider(&feed, i).is_none_or(|(_, _, seated, _)| seated == 0.)
            && cycling::rider(&feed, i).is_none_or(|(_, _, seated, _)| seated == 0.)
            && !tumble::busy(&feed, i);
        afoot.then(|| {
            let hip = cast.as_ref().and_then(|c| c.1.get(i).copied()).unwrap_or(0.7);
            hip * true_scale(&feed, cast.as_deref(), i)
        })
    };
    let still = acting.rehearsal.as_deref().is_some_and(rehearse::held);
    acting.tracks.tread(&feed, v.atmosphere, &poses, legs, if still { 0. } else { time.delta_secs() });
    acting.tracks.roll(&feed, v.atmosphere, &v.rover);
    for (i, (at, _, walking)) in poses.iter().copied().enumerate() {
        cursors[i].deep = acting.tracks.deep(i);
        // Stride follows the size the figure is drawn at, not its literal
        // size: the overview enlarges silhouettes, and a literal stride under
        // a 2.5x body cycles the legs 2.5x too often for the ground covered,
        // so the feet slide back and the figure seems to wade.
        let drawn = drawn_scale(&feed, &v, cast.as_deref(), i);
        let hip = cast
            .as_ref()
            .and_then(|c| c.1.get(i).copied())
            .unwrap_or(0.7);
        let running = walking && (feed.view.poses[i].exercise == Some(sim_core::exercise::Exercise::Run)
            || school::playing(&feed.view, i).is_some()
            || field_game::player(&feed.view, i).is_some());
        walk.1.push(cursors[i].observe(Vec2::new(at.x, at.z), walking, hip, drawn, running));
        stops.push(cursors[i].take_stop());
    }
    // What each body has to balance against this frame: the wind the grass
    // and smoke show, the slope under a walker, and its own change of pace.
    let (bodies, leans, bends, gust_clock, facings) = &mut *bodies;
    facings.resize_with(poses.len(), Default::default);
    let rate = if feed.view.speed == u32::MAX { 0. } else { feed.view.speed as f32 };
    if rate > 0. {
        *gust_clock += time.delta_secs();
        acting.stances.clock += time.delta_secs();
    }
    let sector = smoke::sector(&feed);
    let air = smoke::drift(&feed) * water::wind_kmh(&feed) / 3.6;
    bodies.resize_with(poses.len(), Default::default);
    bends.resize(poses.len(), f32::NAN);
    stoops.0.resize(poses.len(), 0.);
    leans.clear();
    for (i, (at, heading, walking)) in poses.iter().copied().enumerate() {
        let person = &d.people[i];
        if !person.is_active()
            || person.machine.is_some()
            || figure::resident_kind(d, person) == figure::FigureKind::Dragon
        {
            leans.push(Vec2::ZERO);
            continue;
        }
        let flat = Vec2::new(at.x, at.z);
        let ahead = heading.filter(|_| walking).map(|h| Vec2::new(h.cos() as f32, h.sin() as f32));
        let height = |p: Vec2| terrain::surface(&feed.ground, p.x as f64, p.y as f64) as f32;
        let on_ground = (at.y - height(flat)).abs() < 0.35;
        let grade = ahead.filter(|_| on_ground).map_or(0., |ahead| {
            (height(flat + ahead * 0.6) - height(flat - ahead * 0.6)) / 1.2
        });
        let open = bodies[i].exposure(flat, sector, || {
            if on_ground || feed.fleet.passenger(i).is_some() {
                wind_grass::exposure(&feed, flat, sector)
            } else {
                0.
            }
        });
        let lean = bodies[i].step(balance::Push {
            at,
            heading: ahead,
            grade,
            wind: air * open,
            gust: balance::gust(*gust_clock, i),
            dt: time.delta_secs(),
            rate,
        });
        if let Some(ahead) = ahead {
            // A walker leans from the hip, and the legs keep the ground.
            walk.1[i].lean = lean.dot(ahead);
        }
        // In the rope the lean is the push: weight out past the feet.
        leans.push(lean + ring::lean(&feed, i).unwrap_or_default());
    }
    // A rehearsed moment holds still once it is reached.
    let held = acting.rehearsal.as_deref().is_some_and(rehearse::held);
    let feet_dt = if held { 0. } else { time.delta_secs() };
    for (Figure(i), mut tr, mut vis, dragon, spine) in &mut people {
        let i = *i;
        let a = &feed.view.poses[i];
        let (p, heading, walking) = poses[i];
        *vis = if !d.people[i].is_active()
            || freight::riding(&feed, i)
            || services::riding(&feed, i)
            || !a.springs_soak
                && p.y > 3.9
                && !upper
                && !(d.rooms[a.room].outdoor || d.rooms[a.room].building == "outside")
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
        let at_home_bed = d.bed_location(i).is_some_and(|(room, _)| room == a.room)
            || a.act == Act::Sleep && feed.view.inn_beds[i].is_some_and(|(room, _)| room == a.room);
        // In a trip's camp the camp says how they hold themselves.
        // So does a blanket out of doors.
        let camped = camp::posture(&feed, i).or_else(|| picnic::posture(&feed, i)).filter(|_| !walking && dragon.is_none());
        let on_bedroll = camped == Some(camp::Posture::Lie);
        let lying = bedding::lying(&feed, i, walking) || on_bedroll;
        let perch = !walking && bedding::perch(&feed, i).is_some();
        let roped = ring::at_rope(&feed.view, i).is_some();
        let bench = !walking
            && !roped
            && !snatch::up(i)
            && (hall_yard::seat(d, a)
                || icon_places::seated(&feed, i)
                || yard::seated(&feed, i)
                || nook::seated(&feed, i));
        let yaw = if on_bedroll && let Some(h) = heading {
            (std::f64::consts::FRAC_PI_2 - h) as f32
        } else if lying {
            d.yaw(a.room) as f32 + bedding::turn(i)
        } else if !walking && matches!(a.act, Act::Wake | Act::Sleep) && at_home_bed {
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
        } else if let Some(j) = acting
            .stage
            .cue(i)
            .and_then(|cue| cue.with)
            .filter(|&j| j != i && feed.view.poses[j].room == a.room && poses[j].0.distance(p) > 0.2)
        {
            // A line on screen is said to someone: turn to them, not the camera.
            let dir = poses[j].0 - p;
            dir.x.atan2(dir.z)
        } else {
            // Standing about, a resident glances around rather than staring one way.
            // They face one way for a while and then come round to another,
            // on their feet, instead of swivelling to and fro like a lamp.
            i as f32 * 1.71 + ((now * 0.35 + i as f32 * 2.3).sin() * 2.5).clamp(-1., 1.) * 0.45
        };
        let p_ = &d.people[i];
        let modelled = cast.as_ref().and_then(|c| c.0.get(i).copied().flatten());
        let relay = modelled.is_some() && cast::is_relay_crawler(p_);
        // A wash-house bather sits low in the tub, a waiter on the settle.
        let wash_seat = occupancy::wash_house_seat(d, a).filter(|_| !walking);
        let settle = table_game::seated(&feed, i)
            .or_else(|| dice::seated(&feed, i))
            .map(|_| 1.)
            .or_else(|| dining_settle(&feed, a))
            .or_else(|| feed.fleet.seated(i))
            .or_else(|| wash_seat.map(|_| 1.))
            .or_else(|| perch.then_some(1.))
            .or_else(|| (!walking && school::seated(&feed, i)).then_some(1.))
            .or_else(|| (!walking && occupancy::crafting(a)).then_some(1.))
            .or_else(|| bench.then_some(1.))
            .or_else(|| matches!(camped, Some(camp::Posture::Sit(_))).then_some(1.))
            .filter(|_| !roped);
        let riding = road_rides::rider(&feed, i)
            .map(|(_, _, seated, _)| seated)
            .or_else(|| cycling::rider(&feed, i).map(|(_, _, seated, _)| seated).filter(|seated| *seated > 0.))
            .or_else(|| lifts::rider(&feed, i).map(|(_, _, seated, _)| seated).filter(|seated| *seated > 0.));
        let dragon_seat = dragon.is_some()
            && !walking
            && (settle.is_some() || activity::seat(&feed, i).is_some());
        let stitching = workbenches::stitching(d, a);
        let washing = laundry::washing(&feed.view, i).and_then(|_| laundry::motion(&feed.view));
        let thrown = tumble::busy(&feed, i);
        let (pitch, h) = match a.act {
            // Fighting for balance or on the ground: nothing else is acted.
            // Unless they are bending for what the fall shook out of a hand.
            _ if thrown && dragon.is_none() => (labours.get(i).filter(|_| tumble::stooping(&feed, i).is_some()).map_or(0., |bent| bent.stoop), 0.),
            // Over the bars of a bicycle, further on a climb.
            _ if let Some(lean) = cycling::lean(i).filter(|_| dragon.is_none()) => (lean, 0.),
            // Up on other people's hands after the whistle, and in the air.
            _ if let Some((air, flat)) = field_game::aloft(&feed, i) => {
                let size = drawn_scale(&feed, &v, cast.as_deref(), i);
                (-std::f32::consts::FRAC_PI_2 * flat * 0.92, air * size)
            }
            // On the rope: as far over as their weight really is.
            _ if let Some(lean) = tug::lean(&feed, i) => lean,
            // Shoulder to a truck that is down to its axles.
            Act::Travel if let Some(lean) = lifts::lean(&feed, i, now, cast.as_ref().map_or(0.7, |c| c.1[i]) * tr.scale.y) => lean,
            _ if let Some(set) = ring::stance(&feed, i) => set,
            _ if let Some(row) = washing => {
                let hip = cast.as_ref().map_or(0.7, |c| c.1[i]);
                (row.trunk_pitch.to_radians(), -row.hip_drop * hip)
            }
            _ if stitching => (0., 0.),
            _ if dragon_seat => (0., 0.),
            // The work their duty's line names, bent to it with the stroke.
            _ if let Some(work) = labours.get(i).filter(|_| dragon.is_none() && !walking) => {
                (work.stoop, 0.)
            }
            // Bent to the bag the bot has set down for them.
            _ if let Some(stoop) = v.rover.stooping(i) => (stoop, 0.),
            // Bent over the grow bed, shifting as the hands move along it.
            _ if !walking && hydroponics::tending(&feed, i).is_some() => {
                (0.30 + (now * 0.9 + i as f32).sin() * 0.07, 0.)
            }
            _ if walking && dragon.is_none() && !relay => (walk.1[i].pitch(), 0.),
            _ if a.exercise.is_some() => {
                let bend = activity::squat(now, a.start);
                (0.3 * bend, -0.22 * bend)
            }
            _ if relay || walking || settle.is_some() => (0.0, 0.0),
            _ if camped == Some(camp::Posture::Stand) => (0., 0.),
            _ if activity::sunbeam_watch(d, a, i) => (0., 0.),
            Act::Sleep if p_.born_at.is_some() => (-std::f32::consts::FRAC_PI_2, 0.72),
            Act::Personal if p_.born_at.is_some() => (0.22 + 0.18 * (now * 2.).sin(), 0.),
            _ if a.family_care.is_some() => (0.2, 0.),
            _ if lying => (-std::f32::consts::FRAC_PI_2, 0.),
            Act::Sleep | Act::Wake if at_home_bed => (-std::f32::consts::FRAC_PI_2, 1.15),
            Act::Wake if d.people[i].machine.is_some() => (0., 0.),
            Act::Sleep | Act::Wake => (1.57, 0.36),
            Act::Work if activity::cafe_server(d, a) => (0., 0.),
            // Over a bench or a hull the back is bent to it. Anyone else on
            // shift with no stroke of their own to make stands up straight:
            // minding a counter is not done in a crouch.
            Act::Work | Act::Assist | Act::MendBoat
                if a.act == Act::MendBoat
                    || matches!((a.act, activity::stance(d, a)), (Act::Work, None) | (_, Some("bench"))) =>
            {
                (0.16 + (now * 1.7 + i as f32).sin() * 0.04, 0.)
            }
            Act::Work | Act::Assist => (0.035 + (now * 0.9 + i as f32).sin() * 0.012, 0.),
            Act::Talk if spine.is_some() || dragon.is_some() => (0., 0.),
            Act::Talk => ((now * 2.3 + i as f32).sin() * 0.06, 0.),
            _ if occupancy::waiting_for_activity(d, a) => (0., 0.),
            Act::Rest | Act::Eat if dragon.is_some() => (0., 0.),
            Act::Eat if standing_meal::on(&feed, i) => (0., 0.),
            Act::Rest | Act::Eat => (0.13, -0.35),
            Act::Personal if activity::seat(&feed, i).is_some() => (0.13, -0.35),

            // The spine lifts the chest independently of the feet.
            _ if spine.is_some() || dragon.is_some() => (0., 0.),
            // Breathing.
            _ => (0., (now * 1.8 + i as f32).sin() * 0.012),
        };
        // Someone bent over work on their feet bends at the waist, hips set
        // back over the feet, rather than tipping forward whole from the
        // ankles. The bend eases in and out.
        let on_feet = !lying && settle.is_none() && riding.is_none() && !dragon_seat;
        let bent = spine.is_some()
            && on_feet
            && !walking
            && washing.is_none()
            && a.exercise.is_none()
            && h == 0.
            && (0.02..0.7).contains(&pitch);
        let target = if bent { pitch } else { 0. };
        bends[i] = if bends[i].is_nan() {
            target
        } else {
            bends[i] + (target - bends[i]) * (1. - (-7. * time.delta_secs()).exp())
        };
        let hinge = spine.filter(|_| bends[i] > 0.002 && on_feet).map(|spine| {
            let hip = cast.as_ref().map_or(0.7, |c| c.1[i]);
            balance::Hinge::new(bends[i], hip, spine.waist_height())
        });
        stoops.0[i] = hinge.map_or(0., |h| h.stoop);
        // Upright on both feet with nothing else to do with the legs.
        let plain_stand = pitch == 0. && h == 0. && spine.is_some() && dragon.is_none();
        let pitch = if bent { 0. } else { pitch };
        let astride = gangway::astride(i);
        let ferry = feed.fleet.passenger(i).is_some() || gangway::playing(i) || landing::playing(i);
        tr.scale = Vec3::splat(drawn_scale(&feed, &v, cast.as_deref(), i));
        let cast_machine = p_.machine.is_some() && modelled.is_some();
        let mut lift = if washing.is_some() {
            0.
        } else if camped.is_some() {
            0.02
        } else if ring::at_rope(&feed.view, i).is_some() {
            0.
        } else if field_game::player(&feed.view, i).is_some() {
            field_game::TURF
        } else if stitching {
            interior::FLOOR
        } else if ferry || cast_machine {
            0.
        } else if dragon.is_some() {
            // The rig's soles are at zero. Inside, the room origin is
            // below the boards, including for the authored sitting clip.
            let room = &d.rooms[a.room];
            if room.outdoor || room.building == "outside" {
                0.
            } else {
                interior::FLOOR
            }
        } else {
            interior::FLOOR
        } + h;
        let seat_drop = if let Some(settle) = settle.filter(|_| !relay && !dragon_seat) {
            let hip = cast.as_ref().map_or(0.7, |c| c.1[i]);
            let cushion = wash_seat
                .map(|seat| interior::FLOOR + seat)
                .or(perch.then(|| {
                    if bedding::on_settle(&feed, i) {
                        interior::FLOOR + furniture::SETTLE_SEAT
                    } else {
                        bedding::TOP
                    }
                }))
                .or(match camped {
                    Some(camp::Posture::Sit(seat)) => Some(seat),
                    _ => None,
                })
                .or(bench.then_some(interior::FLOOR + hall_yard::BENCH))
                .unwrap_or(furniture::CHAIR_CUSHION);
            let seated_lift = cushion - hip * tr.scale.y;
            Some((seated_lift - lift) * settle)
        } else {
            None
        };
        // Lowered onto the seat and raised off it over a moment, not a frame.
        walk.2[i].step(seat_drop, time.delta_secs());
        lift += walk.2[i].lowered();
        if let Some(seated) = riding {
            let hip = cast.as_ref().map_or(0.7, |c| c.1[i]);
            let seat = cycling::saddle(i)
                .or_else(|| lifts::seat(&feed, i).map(|(up, standing)| if standing { up + hip * tr.scale.y } else { up }))
                .unwrap_or(0.95);
            lift += (seat - hip * tr.scale.y - lift) * seated;
        }
        if on_bedroll {
            lift = 0.07 + 0.24 * tr.scale.y;
        } else if lying {
            lift = bedding::lie_height(tr.scale.y);
        }
        tr.translation = p + Vec3::Y * lift;
        // Sunk in the snow they stand in.
        if on_feet && !lying {
            let hip = cast.as_ref().map_or(0.7, |c| c.1[i]);
            tr.translation.y -= acting.tracks.deep(i) * hip * tr.scale.y;
        }
        if lying && !on_bedroll {
            // Up the mattress until the head is on the pillow.
            let slide = bedding::to_pillow(tr.scale.y);
            tr.translation += Quat::from_rotation_y(d.yaw(a.room) as f32) * Vec3::NEG_Z * slide;
        }
        let striding = walking && dragon.is_none() && !relay;
        // Driven into by the delivery bot, they reel and then turn on it;
        // a crash nearby turns the heads of whoever is standing about.
        let knocked = tumble::shown(&feed, i);
        let free = !walking && !lying && settle.is_none() && riding.is_none();
        let yaw = v
            .rover
            .bang(p)
            .filter(|_| free && knocked.is_none())
            .map_or(yaw, |to| (to.x - p.x).atan2(to.z - p.z));
        // On their feet again, they come round to look at what hit them.
        let yaw = match knocked.as_ref().and_then(|k| k.face) {
            Some((to, weight)) if !lying && settle.is_none() => {
                let turn = (to.x - p.x).atan2(to.z - p.z) - yaw;
                yaw + turn.sin().atan2(turn.cos()) * weight
            }
            _ => yaw,
        };
        let yaw = if free && knocked.is_none() && v.rover.bang(p).is_none()
            && let Some((bot, weight, _)) = v.rover.wave_back(i)
        {
            let turn = (bot.x - p.x).atan2(bot.z - p.z) - yaw;
            yaw + turn.sin().atan2(turn.cos()) * weight
        } else {
            yaw
        };
        // People come round to face someone; the dragons' rig turns itself.
        let yaw = if dragon.is_none() {
            let cut = lying || *vis == Visibility::Hidden || rate > 120.;
            facings[i].turn(yaw, p, walking, cut, feet_dt)
        } else {
            yaw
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
        let yaw = yaw + labours.get(i).filter(|_| !walking && !lying).map_or(0., |work| work.twist);
        // Balance: a walker's forward lean is already in the stride (from
        // the hip); everyone on their feet sways from the soles.
        let upright = on_feet && washing.is_none() && pitch.abs() < 0.7 && !ferry;
        let (sway, roll) = if upright { balance::split(leans[i], yaw) } else { (0., 0.) };
        let pitch = if striding { pitch } else { pitch + sway };
        let level = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
        tr.rotation = Quat::from_rotation_y(yaw)
            * Quat::from_rotation_z(roll)
            * Quat::from_rotation_x(pitch);
        if let Some(h) = hinge {
            let size = tr.scale.y;
            tr.translation += (Quat::from_rotation_y(yaw) * Vec3::Z * h.step - Vec3::Y * h.drop) * size;
        }
        // Standing on their own feet, the legs take the weight: the last
        // step of a walk, the steps a turn or a line of talk asks for, and
        // the shift from one leg to the other of anyone left standing. The
        // hips, and so the whole figure, travel over the feet.
        let standing = plain_stand
            && free
            && on_feet
            && !relay
            && !thrown
            && knocked.is_none()
            && washing.is_none()
            && a.exercise.is_none()
            && hinge.is_none()
            && !stitching
            && (!ferry || astride.is_some())
            && !matches!(a.act, Act::Sleep | Act::Wake)
            && !bench
            && school::playing(&feed.view, i).is_none()
            && tug::puller(&feed.view, i).is_none()
            && field_game::player(&feed.view, i).is_none()
            && ring::at_rope(&feed.view, i).is_none();
        let want = standing.then(|| {
            cast::stance::target(acting.stage.cue(i), i, cast::acting::hand(i), acting.stances.clock)
        });
        let leg = tr.scale.y * cast.as_ref().map_or(0.7, |c| c.1[i]);
        let body = acting.stances.body(i);
        if let Some(stride) = stops[i].filter(|_| standing) {
            // The walk ends where its feet were: the last step is taken
            // from there, not from a pose with the feet already together.
            body.land(stride);
        }
        body.carried(yaw, p, leg);
        match astride.filter(|_| standing) {
            // One foot on the pier and one on the gangway that is leaving it.
            Some(feet) => body.astride(feet.map(|metres| metres / leg.max(0.1)), feet_dt),
            None => body.step(want, feet_dt),
        }
        let hips = body.root();
        if hips != Vec3::ZERO {
            tr.translation += Quat::from_rotation_y(yaw) * hips * leg;
        }
        if let Some(k) = knocked {
            tumble::faced(&feed, i, yaw);
            tr.rotation = k.lean * tr.rotation;
            tr.translation += k.shift;
        }
        if striding {
            let offset = walk.1[i].body_offset(level) * tr.scale.y;
            tr.translation += offset;
        }
    }
    for (l, mut tr) in &mut limbs {
        let a = &feed.view.poses[l.0];
        if poses[l.0].2 {
            let step = walk.1[l.0];
            let relay = cast.as_ref().is_some_and(|c| c.0[l.0].is_some())
                && cast::is_relay_crawler(&d.people[l.0]);
            step.place_leg(&mut tr, l.1, relay);
            continue;
        }
        let mut lift = 0.;
        let asked = match a.act {
            _ if cast.as_ref().is_some_and(|c| c.0[l.0].is_some())
                && cast::is_relay_crawler(&d.people[l.0]) =>
            {
                0.
            }
            _ if let Some(held) = camp::posture(&feed, l.0).or_else(|| picnic::posture(&feed, l.0)) => match held {
                camp::Posture::Sit(_) => -1.32,
                _ => 0.,
            },
            _ if let Some(settled) = feed.fleet.seated(l.0) => -1.32 * settled,
            Act::Travel if let Some((angle, up)) = cycling::leg(l.0, l.1) => {
                lift = up;
                angle
            }
            Act::Travel if let Some(angle) = lifts::leg(&feed, l.0, l.1) => angle,
            Act::Travel => road_rides::rider(&feed, l.0)
                .zip(road_rides::rider_phase(&feed, l.0))
                .map_or(0., |((_, _, seated, _), (phase, _))| {
                    road_rides::leg(phase, seated, l.1)
                }),
            Act::Personal if table_game::seated(&feed, l.0).is_some() => -1.32,
            Act::Personal if dice::seated(&feed, l.0).is_some() => -1.32,
            _ if occupancy::wash_house_seat(d, a).is_some() => -1.32,
            _ if occupancy::crafting(a) => -1.32,
            // Up off the bench after a gull.
            _ if snatch::up(l.0) => 0.,
            _ if hall_yard::seat(d, a)
                || icon_places::seated(&feed, l.0)
                || yard::seated(&feed, l.0)
                || nook::seated(&feed, l.0) =>
            {
                -1.32
            }
            Act::Eat if a.seat.is_some() => -1.32 * dining_settle(&feed, a).unwrap_or(0.),
            // A meal with no chair is eaten standing.
            Act::Eat if standing_meal::on(&feed, l.0) => 0.,
            _ if a.exercise.is_some() => -0.82 * activity::squat(now, a.start),
            Act::Eat | Act::Rest => -1.32,
            Act::Talk if bedding::on_settle(&feed, l.0) => -1.32,
            Act::Personal => field_game::kick(&feed, l.0)
                .filter(|kick| kick.side == l.1)
                .map_or(0., |kick| {
                    let hip = walk.1[l.0].hip;
                    let thigh = kick.thigh(hip);
                    lift = kick.lift(hip, thigh);
                    thigh
                }),
            _ => 0.,
        };
        // The knees fold as the hips go down to a seat, and unfold on the
        // way up, in step with the body.
        let angle = walk.2.get(l.0).map_or(asked, |sit| sit.thigh(asked));
        // Standing bent at the waist, the legs tilt back from the feet.
        let angle = if angle == 0. { -balance::COUNTER * stoops.0[l.0] } else { angle };
        tr.rotation = Quat::from_rotation_x(angle);
        tr.translation.y = 0.7 - 0.35 * angle.cos() + lift;
        tr.translation.z = -0.35 * angle.sin();
    }
}

#[test]
fn story_opening_reveals_controls_before_a_pan() {
    assert!(ordinary_launch(&[]));
    assert!(ordinary_launch(&["random", "--window-size", "960", "540"].map(String::from)));
    assert!(!ordinary_launch(&["42", "--minute", "750"].map(String::from)));
    assert!(!ordinary_launch(&["--capture-harbor".into()]));

    let mut watch = observer::Watch::default();
    watch.auto = true;
    watch.cinema = true;
    let mouse = ButtonInput::default();
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::KeyW);
    keys.press(KeyCode::ArrowRight);
    for _ in 0..3 {
        assert!(watch.reveal_controls(&keys, &mouse));
        assert!(!watch.cinema && watch.auto);
        let filtered = watch.without_directions(&keys);
        assert!(!filtered.pressed(KeyCode::KeyW));
        assert!(!filtered.just_pressed(KeyCode::ArrowRight));
        keys.clear();
    }
    keys.reset_all();
    assert!(!watch.reveal_controls(&keys, &mouse));
    keys.press(KeyCode::KeyW);
    assert!(!watch.reveal_controls(&keys, &mouse));
}

#[test]
fn overhead_pan_holds_height_across_island_relief() {
    let mut app = App::new();
    app.insert_resource(Feed::at(42, 0))
        .init_resource::<observer::Watch>()
        .init_resource::<free_camera::Flight>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<AccumulatedMouseScroll>()
        .init_resource::<Time<Real>>()
        .add_systems(Update, control);
    let start = Vec3::new(-2000., 0., 435.);
    app.insert_resource(View {
        focus: start,
        aim: start,
        yaw: 0.,
        span: 2000.,
        zoom: 2000.,
        ..default()
    });
    let world = app.world_mut();
    let cam = world
        .spawn((scene::MainCam, Transform::default(), scene::main_projection()))
        .id();
    world
        .resource_mut::<Time<Real>>()
        .advance_by(std::time::Duration::from_secs_f32(1. / 60.));
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyD);
    let baseline =
        scene::overhead_distance(2000., scene::OVERHEAD_FOV) * View::default().tilt.sin();
    let mut peak = 0_f32;
    let mut drift = 0_f32;
    let mut lowest = f32::MAX;
    for _ in 0..360 {
        app.update();
        let world = app.world();
        let v = world.resource::<View>();
        let ground = free_camera::floor(world.resource::<Feed>());
        let eye = world.get::<Transform>(cam).unwrap().translation;
        peak = peak.max(ground(v.focus.x, v.focus.z));
        lowest = lowest.min(eye.y - ground(eye.x, eye.z));
        assert_eq!(v.span, 2000.);
        assert_eq!(v.focus.y, 0.);
        drift = drift.max((eye.y - baseline).abs());
    }
    assert!(app.world().resource::<View>().focus.x > 9000.);
    assert!(peak > 500. && lowest > 100.);
    assert!(drift < 0.01, "vertical drift of {drift} m");
}

#[test]
fn overhead_clears_the_eye_and_eases_back_to_the_pan_plane() {
    let mut v = View::default();
    let mut lens = scene::main_projection();
    let mut frame = |ground| {
        v.place_overhead(&mut lens, false, 1. / 60., |_, _| ground)
            .translation
            .y
    };
    let base = frame(0.);
    let raised = frame(base + 10.);
    assert!(raised > base + 10.);
    let next = frame(0.);
    assert!(next < raised && next > base);
    for _ in 0..180 {
        frame(0.);
    }
    assert!((frame(0.) - base).abs() < 0.001);
}

#[test]
fn follow_tilts_over_a_ridge_and_releasing_holds_the_angle() {
    let mut v = View {
        follow: true,
        ..default()
    };
    let mut lens = scene::main_projection();
    let focus = v.focus;
    let ridge = |x: f32, z: f32| {
        if (x - focus.x).hypot(z - focus.z) < 40. {
            12.
        } else {
            0.
        }
    };
    let followed = v.place_overhead(&mut lens, true, 0.1, ridge);
    assert!(v.camera_tilt() > v.tilt);
    assert!(
        followed
            .forward()
            .dot((v.focus - followed.translation).normalize())
            > 0.9999
    );
    v.release_follow();
    let released = v.place_overhead(&mut lens, false, 0.1, ridge);
    assert_eq!(followed, released);
}

#[cfg(test)]
mod camera_tests;

#[cfg(test)]
mod capture_views_tests {
    use super::*;

    #[test]
    fn only_verified_views_with_finite_geometry() {
        let sha = "a".repeat(40);
        let launch = |raw: &str| {
            let args = ["42", "--minute", "5060", VIEWS, raw, WINDOWLESS_CAPTURE, &sha]
                .map(str::to_owned);
            assert!(exact_capture(&args, Some(&"b".repeat(40))).is_err());
            exact_capture(&args, Some(&sha))
        };
        assert_eq!(launch("[[86,347,165],null]"), Ok(true));
        for raw in ["[]", "[[1,2]]", "[[1,2,9]]", "[[1e99,0,10]]", "[--watch-mode]"] {
            assert!(launch(raw).is_err());
        }
    }
}
