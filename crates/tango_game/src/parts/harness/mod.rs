// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Windowless stills and mailbox playtests use the same camera as the window.

mod commands;
mod report;
mod shimmer;
mod strip;

use crate::input::{Finger, Fingers};
use crate::{CamMode, Play, Shot};
use bevy::asset::uuid_handle;
pub use commands::command;
use report::{state, summary};
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const OUTPUT: Handle<Image> = uuid_handle!("4f6c2a7e-31d8-4b0a-9d55-8a3e7c1f2b64");

#[derive(Resource)]
pub struct Target {
    pub windowless: bool,
    pub size: (u32, u32),
}

pub fn camera_target(windowless: bool) -> RenderTarget {
    if windowless {
        RenderTarget::Image(ImageRenderTarget { handle: OUTPUT, scale_factor: 1.0 })
    } else {
        RenderTarget::default()
    }
}

pub fn plugin(app: &mut App) {
    use crate::Stage;
    // A request is read after the player's own hands, so it has the last word.
    app.add_systems(Update, (drive.after(crate::input::hands).in_set(Stage::Input), capture.in_set(Stage::Report)));
    // A stopwatch click between each stage and the next.
    app.add_systems(
        Update,
        (
            mark::<0>.before(Stage::Input),
            mark::<1>.after(Stage::Input).before(Stage::Simulate),
            mark::<2>.after(Stage::Simulate).before(Stage::Show),
            mark::<3>.after(Stage::Show).before(Stage::Camera),
            mark::<4>.after(Stage::Camera).before(Stage::Surroundings),
            mark::<5>.after(Stage::Surroundings).before(Stage::Report),
        ),
    );
    app.add_systems(Last, mark::<6>);
    app.add_systems(Last, census);
}

pub fn install(app: &mut App, (w, h): (u32, u32)) {
    let mut image = Image::new_target_texture(w, h, TextureFormat::bevy_default(), None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    app.world_mut()
        .resource_mut::<Assets<Image>>()
        .insert(OUTPUT.id(), image)
        .expect("the windowless target image could not be stored");
}

#[derive(Clone)]
pub enum View {
    /// The saved camera, or chase on a new island.
    Harbor,
    Rover { offset: Vec3, fov: f32 },
    Town { x: f32, z: f32, span: f32 },
    Pose { eye: Vec3, target: Vec3, fov: f32 },
}

pub enum Launch {
    Play,
    Capture { views: Vec<(View, String)>, sha: String },
    Mailbox { root: PathBuf, sha: String, windowless: bool },
}

impl Launch {
    pub fn windowless(&self) -> bool {
        match self {
            Launch::Play => false,
            Launch::Capture { .. } => true,
            Launch::Mailbox { windowless, .. } => *windowless,
        }
    }
}

fn numbers(args: &[String], flag: &str, count: usize) -> Option<Vec<f32>> {
    let i = args.iter().position(|a| a == flag)?;
    let found: Vec<f32> = args[i + 1..].iter().filter(|a| *a != "at").take(count).filter_map(|a| a.parse().ok()).collect();
    (found.len() == count).then_some(found)
}

pub fn parse(args: &[String]) -> Result<Launch, String> {
    if let Some(i) = args.iter().position(|a| a == "--isolated-playtester-v1") {
        let (Some(root), Some(sha)) = (args.get(i + 1), args.get(i + 2)) else {
            return Err("expected --isolated-playtester-v1 MAILBOX BUILD_SHA [--windowless]".into());
        };
        let root = PathBuf::from(root);
        if !root.is_absolute() || !root.is_dir() {
            return Err("the playtest mailbox must be an existing absolute folder".into());
        }
        return Ok(Launch::Mailbox { root, sha: sha.clone(), windowless: args.get(i + 3).is_some_and(|a| a == "--windowless") });
    }
    let capturing = args.iter().any(|a| a.starts_with("--capture"));
    let Some(i) = args.iter().position(|a| a == "--windowless-capture") else {
        return if capturing { Err("captures need --windowless-capture SHA as the last flag".into()) } else { Ok(Launch::Play) };
    };
    let sha = args.get(i + 1).cloned().ok_or("--windowless-capture needs the build SHA")?;
    let mut views = Vec::new();
    if let Some(j) = args.iter().position(|a| a == "--capture-views") {
        let raw = args.get(j + 1).ok_or("--capture-views needs a JSON list")?;
        #[derive(serde::Deserialize)]
        #[serde(untagged, deny_unknown_fields)]
        enum Entry {
            Town([f32; 3]),
            Relative { rover: [f32; 3], fov: f32 },
        }
        let list: Vec<Option<Entry>> = serde_json::from_str(raw).map_err(|_| "invalid capture views")?;
        for (n, entry) in list.into_iter().enumerate() {
            let view = match entry {
                Some(Entry::Town([x, z, span])) => View::Town { x, z, span },
                Some(Entry::Relative { rover, fov }) => {
                    let offset = Vec3::from_array(rover);
                    if !offset.is_finite() || offset.xz().length() < 0.01 || !fov.is_finite() {
                        return Err("expected a rover camera offset with some forward or sideways distance".into());
                    }
                    View::Rover { offset, fov: fov.clamp(10.0, 120.0).to_radians() }
                }
                None => View::Harbor,
            };
            views.push((view, format!("target/view-{n}.png")));
        }
    } else if let Some(v) = numbers(args, "--capture-town", 3) {
        views.push((View::Town { x: v[0], z: v[1], span: v[2] }, "target/town.png".into()));
    } else if let Some(v) = numbers(args, "--capture-pose", 7) {
        views.push((
            View::Pose { eye: Vec3::new(v[0], v[1], v[2]), target: Vec3::new(v[3], v[4], v[5]), fov: v[6].clamp(10.0, 120.0).to_radians() },
            "target/pose.png".into(),
        ));
    } else {
        views.push((View::Harbor, "target/harbor.png".into()));
    }
    if views.is_empty() {
        return Err("nothing to capture".into());
    }
    Ok(Launch::Capture { views, sha })
}

type Saved = Arc<Mutex<HashMap<String, Result<[u32; 2], String>>>>;

enum Phase {
    /// Waiting for the ground and the first frames.
    Opening,
    Idle,
    /// Letting the game run before the picture.
    Running { frames: u32 },
    Shooting { name: String, waited: u32 },
    Done,
}

#[derive(Resource)]
pub struct Session {
    launch: Launch,
    phase: Phase,
    index: usize,
    step: u64,
    steady: u32,
    frames: u64,
    /// What the last request did, for the reply.
    outcome: Result<String, String>,
    saved: Saved,
    pace: Pace,
    /// A page of pictures being taken instead of one.
    strip: Option<strip::Strip>,
    shimmer: Option<shimmer::Shimmer>,
}

/// How long this machine took over each frame of the last request: where
/// a playtester finds a hitch that a still picture cannot show.
#[derive(Default)]
struct Pace {
    last: Option<std::time::Instant>,
    frames: u32,
    total_ms: f32,
    worst_ms: f32,
    /// Frames that took more than twice the usual one.
    long: u32,
    /// Of that, what each stage of the game's own work took, in the order
    /// of `STAGES`. The rest is the renderer's.
    stage_ms: [f32; 6],
    /// The longest any one frame spent in each.
    stage_worst_ms: [f32; 6],
    mark: Option<std::time::Instant>,
    /// Things put somewhere new, summed over the frames.
    moved: u64,
}

const STAGES: [&str; 6] = ["input", "simulate", "show", "camera", "surroundings", "report"];

fn stages(ms: [f32; 6]) -> Value {
    STAGES.iter().zip(ms).map(|(name, ms)| (name.to_string(), json!((ms * 100.0).round() / 100.0))).collect::<serde_json::Map<_, _>>().into()
}

fn mark<const N: usize>(mut session: ResMut<Session>) {
    if matches!(session.phase, Phase::Running { .. }) {
        let now = std::time::Instant::now();
        if let (Some(last), true) = (session.pace.mark.replace(now), N > 0) {
            let ms = (now - last).as_secs_f32() * 1000.0;
            session.pace.stage_ms[N - 1] += ms;
            session.pace.stage_worst_ms[N - 1] = session.pace.stage_worst_ms[N - 1].max(ms);
        }
    }
}

/// How many things were put somewhere new this frame. Each one is
/// re-placed, re-measured and sent to the renderer again, so a view that
/// writes a place every frame for something standing still shows up here.
fn census(mut session: ResMut<Session>, moved: Query<(), Changed<GlobalTransform>>) {
    if matches!(session.phase, Phase::Running { .. }) {
        session.pace.moved += moved.iter().count() as u64;
    }
}

impl Pace {
    fn frame(&mut self) {
        let now = std::time::Instant::now();
        if let Some(last) = self.last.replace(now) {
            let ms = (now - last).as_secs_f32() * 1000.0;
            if self.frames >= 8 && ms > 2.0 * self.total_ms / self.frames as f32 {
                self.long += 1;
            }
            self.frames += 1;
            self.total_ms += ms;
            self.worst_ms = self.worst_ms.max(ms);
        }
    }

    fn report(&self) -> Value {
        let mean = if self.frames > 0 { self.total_ms / self.frames as f32 } else { 0.0 };
        json!({"frames": self.frames, "mean_ms": (mean * 10.0).round() / 10.0, "worst_ms": (self.worst_ms * 10.0).round() / 10.0, "long_frames": self.long,
            "moved": self.moved / self.frames.max(1) as u64,
            "stage_ms": stages(self.stage_ms.map(|ms| ms / self.frames.max(1) as f32)), "stage_worst_ms": stages(self.stage_worst_ms)})
    }
}

impl Session {
    pub fn new(launch: Launch) -> Session {
        // Going to another island is another run of the game, which answers
        // the request that sent it there.
        let step = match &launch {
            Launch::Mailbox { root, .. } => (0..).find(|n| !root.join(format!("response-{n}.json")).exists()).unwrap_or(0),
            _ => 0,
        };
        Session { launch, phase: Phase::Opening, index: 0, step,steady: 0, frames: 0, outcome: Ok(String::new()), saved: Saved::default(), pace: Pace::default(), strip: None, shimmer: None }
    }
}

fn shoot(commands: &mut Commands, windowless: bool, path: PathBuf, name: String, saved: Saved) {
    commands.spawn(Screenshot(camera_target(windowless))).observe(move |event: On<ScreenshotCaptured>| {
        let outcome = match event.image.clone().try_into_dynamic() {
            Err(_) => Err("could not read the captured frame".to_owned()),
            Ok(image) => {
                let image = image.to_rgb8();
                let temp = path.with_extension("pending.png");
                if image.save(&temp).is_ok() && std::fs::rename(&temp, &path).is_ok() {
                    Ok([image.width(), image.height()])
                } else {
                    Err("could not save the captured frame".to_owned())
                }
            }
        };
        if let Ok(mut saved) = saved.lock() {
            saved.insert(name.clone(), outcome);
        }
    });
}

/// Hold these keys, one handful after another, each ended by how long, s:
/// `W 2 W D 1.5 SPACE D 0.5`.
fn keys(fingers: &mut Fingers, text: &str) -> Result<(String, f32), String> {
    const HOW: &str = "keys takes keys and seconds: keys W 2 W D 1.5 SPACE 1";
    let mut queue = std::collections::VecDeque::new();
    let mut all = 0.0;
    let mut held = Vec::new();
    for word in text.split_whitespace() {
        let Ok(seconds) = word.parse::<f32>() else {
            held.push(Finger::named(word).ok_or(HOW)?);
            continue;
        };
        if !(0.02..=12.0).contains(&seconds) {
            return Err(HOW.into());
        }
        queue.push_back((std::mem::take(&mut held), seconds));
        all += seconds;
    }
    if !held.is_empty() || queue.is_empty() {
        return Err(HOW.into());
    }
    if all > 20.0 {
        return Err("no more than 20 s of keys at once".into());
    }
    fingers.queue = queue;
    Ok((format!("Held {text}."), all))
}

/// Back in the driver's seat, whatever was being looked at.
fn sit_down(play: &mut Play) {
    play.shot = None;
    play.chart.put_away();
    if play.cam == CamMode::Cinema {
        play.toggle_cinema();
    } else if play.cam == CamMode::Free {
        play.cam = CamMode::Chase;
    }
}

fn act(play: &mut Play, fingers: &mut Fingers, request: &Value) -> Result<(String, f32), String> {
    let text = |key: &str| request[key].as_str().map(str::to_owned);
    match request["action"].as_str() {
        Some("still") => Ok(("Looked.".into(), 0.0)),
        Some("observe") => {
            let seconds = request["seconds"].as_u64().filter(|s| (1..=12).contains(s)).ok_or("observe needs seconds from 1 to 12")?;
            play.rate = if request["speed"] == "MAX" { 4 } else { 1 };
            Ok((format!("Watched for {seconds} s at {}x.", play.rate), seconds as f32))
        }
        Some(way @ ("forward" | "back")) => {
            sit_down(play);
            keys(fingers, if way == "forward" { "W 2" } else { "S 2" })
        }
        Some("visit-town") | Some("command") => {
            let text = text("town").or(text("text")).ok_or("missing command text")?;
            match text.trim().strip_prefix("keys ") {
                Some(held) => keys(fingers, held),
                None => command(play, &text),
            }
        }
        Some("watch-now") => {
            play.chart.put_away();
            command(play, "cinema")
        }
        Some("map") => command(play, "map"),
        _ => Err("Unsupported action.".into()),
    }
}

/// Reads the next playtest request, or lines up the next capture view.
pub fn drive(mut session: ResMut<Session>, mut play: ResMut<Play>, mut fingers: ResMut<Fingers>, focus: Res<crate::focus::Focus>, target: Res<Target>, mut exit: MessageWriter<AppExit>) {
    session.frames += 1;
    let session = &mut *session;
    match &session.launch {
        Launch::Play => {}
        Launch::Capture { views, .. } => {
            if matches!(session.phase, Phase::Opening | Phase::Idle)
                && let Some((view, _)) = views.get(session.index)
            {
                let aspect = target.size.0 as f32 / target.size.1 as f32;
                play.shot = match view {
                    View::Harbor => None,
                    View::Rover { offset, fov } => {
                        // Keep the horizon level even when the rover is on its side.
                        let target = play.game.shown_rover().0;
                        let yaw = Quat::from_rotation_y(-play.game.rover.heading());
                        let eye = target + yaw * Vec3::new(offset.x, offset.y, -offset.z);
                        Some(Shot { eye, target, fov: *fov })
                    }
                    View::Town { x, z, span } => {
                        let fov = 0.6f32;
                        let at = Vec3::new(*x, play.game.world.height(*x, *z).max(0.0), *z);
                        let d = span / (2.0 * aspect * (fov * 0.5).tan());
                        Some(Shot { eye: at + Vec3::new(0.0, 0.62, 0.78).normalize() * d, target: at, fov })
                    }
                    View::Pose { eye, target, fov } => Some(Shot { eye: *eye, target: *target, fov: *fov }),
                };
            }
        }
        Launch::Mailbox { root, .. } => {
            if !root.is_dir() || session.frames > 60 * 60 * 40 {
                exit.write(AppExit::Success);
                return;
            }
            // Time only passes while a request is being carried out, so a
            // playtester can think for as long as they like.
            play.waiting = matches!(session.phase, Phase::Idle);
            if !matches!(session.phase, Phase::Idle) {
                if matches!(session.phase, Phase::Running { .. }) {
                    session.pace.frame();
                    if let Some(strip) = &session.strip {
                        strip.aim(&mut play);
                    }
                    if let Some(shimmer) = &session.shimmer {
                        shimmer.aim(&mut play);
                    }
                }
                return;
            }
            let path = root.join(format!("request-{}.json", session.step));
            let Ok(bytes) = std::fs::read(&path) else {
                return;
            };
            let request: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            session.strip = None;
            session.shimmer = None;
            let typed = request["town"].as_str().or(request["text"].as_str()).map_or("", str::trim);
            let did = match typed.strip_prefix("strip ") {
                _ if typed.split(' ').next() == Some("shimmer") => shimmer::Shimmer::new(&play, focus.now().fov, &typed[7..]).map(|shimmer| {
                    let seconds = shimmer.seconds();
                    session.shimmer = Some(shimmer);
                    (String::new(), seconds)
                }),
                Some(text) => {
                    // With keys held meanwhile, to see what they do from outside.
                    let (text, held) = text.split_once(" keys ").map_or((text, None), |(a, b)| (a, Some(b)));
                    strip::Strip::new(&play, text).and_then(|(strip, did)| {
                        if let Some(held) = held {
                            keys(&mut fingers, held)?;
                        }
                        strip.aim(&mut play);
                        let seconds = strip.seconds();
                        session.strip = Some(strip);
                        Ok((did, seconds))
                    })
                }
                None => act(&mut play, &mut fingers, &request),
            };
            match did {
                Ok((did, seconds)) => {
                    session.pace = Pace::default();
                    play.waiting = false;
                    if let Some(shimmer) = &session.shimmer {
                        shimmer.aim(&mut play);
                    }
                    session.outcome = Ok(did);
                    session.phase = Phase::Running { frames: (seconds * 60.0) as u32 + 2 };
                }
                Err(why) => {
                    session.outcome = Err(why);
                    session.phase = Phase::Running { frames: 0 };
                }
            }
        }
    }
}

/// Takes the pictures and answers the mail.
pub fn capture(
    mut commands: Commands,
    mut session: ResMut<Session>,
    mut play: ResMut<Play>,
    focus: Res<crate::focus::Focus>,
    target: Res<Target>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    cam: Single<&Transform, With<crate::MainCam>>,
    mut exit: MessageWriter<AppExit>,
) {
    let session = &mut *session;
    if matches!(session.launch, Launch::Play) {
        return;
    }
    session.steady = if focus.settled() { session.steady + 1 } else { 0 };
    if session.frames > 60 * 60 * 3 && matches!(session.phase, Phase::Opening) {
        eprintln!("The ground never finished drawing.");
        exit.write(AppExit::error());
        return;
    }
    let mailbox = matches!(session.launch, Launch::Mailbox { .. });
    match &mut session.phase {
        Phase::Opening | Phase::Idle if !mailbox => {
            if session.steady >= 45 {
                let Launch::Capture { views, .. } = &session.launch else { return };
                let name = views[session.index].1.clone();
                let _ = std::fs::create_dir_all("target");
                shoot(&mut commands, true, PathBuf::from(&name), name.clone(), session.saved.clone());
                session.phase = Phase::Shooting { name, waited: 0 };
            }
        }
        Phase::Opening => {
            if session.steady >= 60 {
                session.outcome = Ok("Opened.".into());
                session.phase = Phase::Running { frames: 1 };
            }
        }
        Phase::Idle | Phase::Done => {}
        Phase::Running { frames } => {
            if let Some(strip) = &mut session.strip {
                // The camera waits for somewhere new to be drawn before it cuts there.
                if strip.waits(&play, cam.translation) {
                    return;
                }
                strip.step(&mut commands, target.windowless);
            }
            if let Some(shimmer) = &mut session.shimmer {
                shimmer.step(&mut commands, target.windowless);
            }
            if *frames > 0 {
                *frames -= 1;
                return;
            }
            play.rate = 1;
            let Launch::Mailbox { root, .. } = &session.launch else { return };
            if session.outcome.is_ok() {
                let name = format!("frame-{}-1.png", session.step);
                if session.strip.is_none() && session.shimmer.is_none() {
                    shoot(&mut commands, target.windowless, root.join(&name), name.clone(), session.saved.clone());
                }
                session.phase = Phase::Shooting { name, waited: 0 };
            } else {
                session.phase = Phase::Shooting { name: String::new(), waited: 0 };
            }
        }
        Phase::Shooting { name, waited } => {
            *waited += 1;
            if let (Some(strip), Launch::Mailbox { root, .. }) = (&session.strip, &session.launch)
                && let Some(done) = strip.page(&root.join(&*name))
            {
                if let Ok(mut saved) = session.saved.lock() {
                    saved.insert(name.clone(), done);
                }
                session.strip = None;
            }
            if let (Some(shimmer), Launch::Mailbox { root, .. }) = (&session.shimmer, &session.launch)
                && let Some((done, said)) = shimmer.page(&root.join(&*name))
            {
                if let Ok(mut saved) = session.saved.lock() {
                    saved.insert(name.clone(), done);
                }
                session.outcome = Ok(said);
                session.shimmer = None;
                play.shot = None;
            }
            let result = if name.is_empty() { Some(Err(String::new())) } else { session.saved.lock().ok().and_then(|s| s.get(name.as_str()).cloned()) };
            let late = *waited > 900;
            let Some(result) = result.or(late.then(|| Err("the frame was never captured".to_owned()))) else {
                return;
            };
            let name = name.clone();
            match &session.launch {
                Launch::Capture { views, sha } => {
                    if let Err(why) = &result {
                        eprintln!("Capture failed: {why}");
                        exit.write(AppExit::error());
                        return;
                    }
                    let report = json!({
                        "build": sha, "seed": play.game.world.seed, "minute": (play.game.clock / 60.0).floor(),
                        "image": name, "viewport": [target.size.0, target.size.1],
                        "camera": {
                            "target": play.shot.map_or_else(
                                || match play.still {
                                    Some(crate::play::Still::Restored) => cam.translation + cam.forward().as_vec3(),
                                    _ => play.game.rover.pos,
                                },
                                |shot| shot.target,
                            ).to_array(),
                            "span": match &views[session.index].0 {
                                View::Town { span, .. } => *span,
                                _ => cam.translation.distance(play.game.rover.pos),
                            },
                            "eye": cam.translation.to_array(), "forward": cam.forward().as_vec3().to_array(),
                            "fov_deg": focus.now().fov.to_degrees(),
                        },
                        "adapter": adapter.as_ref().map(|a| json!({"name": a.name, "backend": format!("{:?}", a.backend), "device_type": format!("{:?}", a.device_type)})),
                        // The picture is what was asked for. The mailbox tells the whole state.
                        "rover": {"position": play.game.rover.pos.to_array()}, "sky": play.game.sky.word(),
                    });
                    println!("Windowless capture: {report}");
                    session.index += 1;
                    if session.index >= views.len() {
                        session.phase = Phase::Done;
                        exit.write(AppExit::Success);
                    } else {
                        session.steady = 0;
                        session.phase = Phase::Idle;
                    }
                }
                Launch::Mailbox { root, sha, windowless } => {
                    let observed = session.outcome.is_ok() && result.is_ok();
                    let detail = match (&session.outcome, &result) {
                        (Err(why), _) => why.clone(),
                        (_, Err(why)) => why.clone(),
                        (Ok(did), Ok(_)) => summary(&play, did),
                    };
                    let mut reply = json!({
                        "build": sha, "step": session.step, "phase": "ordinary",
                        "status": if observed { "observed" } else { "unavailable" },
                        "summary": if detail.chars().count() >= 8 { detail } else { "The game could not do that.".into() },
                        "presentation": {
                            "mode": if *windowless { "windowless" } else { "window" },
                            "viewport": [target.size.0, target.size.1],
                            "seed": play.game.world.seed, "minute": (play.game.clock / 60.0).floor(),
                            "clock": report::clock_text(&play), "speed": play.rate,
                            "camera": {"mode": format!("{:?}", play.cam), "eye": cam.translation.to_array(), "forward": cam.forward().as_vec3().to_array()},
                            "pacing": session.pace.report(),
                        },
                        "rover": state(&play),
                    });
                    if let (true, Ok(size)) = (observed, &result) {
                        reply["images"] = json!([name]);
                        reply["scene"] = json!("island-preview");
                        reply["presentation"]["frames"] = json!([{"name": name, "size": size}]);
                    }
                    let pending = root.join(format!(".response-{}", session.step));
                    let done = std::fs::write(&pending, reply.to_string()).and_then(|_| std::fs::rename(&pending, root.join(format!("response-{}.json", session.step))));
                    if done.is_err() {
                        exit.write(AppExit::error());
                        return;
                    }
                    session.step += 1;
                    session.phase = Phase::Idle;
                }
                Launch::Play => {}
            }
        }
    }
}
