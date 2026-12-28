// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Seeing and playing the game without a desk: windowless stills, and a
//! mailbox playtest that holds the same controls a player holds.
//!
//! A windowless run has no window and no display server. The ordinary main
//! camera and interface draw into one image, and screenshots read it. The
//! game underneath is the same code as the windowed one.

use crate::{CamMode, Panel, Play, Shot, terrain};
use bevy::asset::uuid_handle;
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tango_core::game::Driver;
use tango_core::rover::Controls;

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
    /// The game as it opens: chase camera on the rover, instruments showing.
    Harbor,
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
        let list: Vec<Option<[f32; 3]>> = serde_json::from_str(raw).map_err(|_| "invalid capture views")?;
        for (n, entry) in list.into_iter().enumerate() {
            let view = match entry {
                Some([x, z, span]) => View::Town { x, z, span },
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
}

impl Session {
    pub fn new(launch: Launch) -> Session {
        Session { launch, phase: Phase::Opening, index: 0, step: 0, steady: 0, frames: 0, outcome: Ok(String::new()), saved: Saved::default() }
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

fn state(play: &Play) -> Value {
    let r = &play.game.rover;
    let mut state = json!({
        "position": [r.pos.x, r.pos.y, r.pos.z],
        "heading_deg": r.heading().to_degrees().rem_euclid(360.0),
        "speed_kmh": r.vel.length() * 3.6,
        "surface": r.wheels.iter().find(|w| w.grounded).map(|w| w.surface.name()),
        "wheels_down": r.grounded_wheels(),
        "sliding_wheels": r.wheels.iter().filter(|w| w.slip > 0.35).count(),
        "upright": !r.tipped(),
        "flooded": r.flooded,
        "battery": r.charge(),
        "power_w": r.power_w,
        "tyre_kpa": r.tyres.pressure(),
        "target_kpa": r.tyres.target(),
        "odometer_m": r.odometer,
        "jetty_powered": play.game.jetty_powered(),
        "arm": {
            "wrist_deg": play.game.arm.wrist.to_degrees(), "swing_deg": play.game.arm.swing.to_degrees(), "lift_deg": play.game.arm.elev.to_degrees(), "boom_m": play.game.arm.len,
            "claw": play.game.arm.grip(r).to_array(), "closed": play.game.arm.closed,
            "holding": play.game.arm.held.and_then(|h| play.game.items.get(h.item)).map(|it| it.kind.name()),
            "strain": play.game.arm.strain, "pressing": play.game.arm.pressing,
        },
        "cargo": play.game.items.iter().enumerate().map(|(i, it)| json!({
            "kind": it.kind.name(), "kg": it.mass, "position": [it.pos.x, it.pos.y, it.pos.z], "aboard": play.game.aboard(i),
            "reach": play.game.arm.solve(r, it.pos).map(|s| s.2),
        })).collect::<Vec<_>>(),
        "people": play.game.people.iter().map(|p| json!({
            "name": p.name, "position": [p.pos.x, p.pos.y, p.pos.z], "doing": format!("{:?}", p.doing), "met": p.met,
            "carrying": p.carrying.is_some(), "metres_away": p.pos.distance(r.pos),
            "sheltering": p.sheltering,
            "waving": p.wave > 0.0, "nodding": p.nod > 0.0, "shrugging": p.shrug > 0.0, "pointing_at": p.point.map(|at| [at.x, at.z]),
        })).collect::<Vec<_>>(),
        "face": {"sign": format!("{:?}", play.game.face.sign), "read": play.game.face.showing().is_some(), "mood": format!("{:?}", play.game.mood()),
            "about": play.game.in_question().map(|i| play.game.items[i].kind.name())},
        "errands": play.game.errands.iter().map(|e| json!({
            "for": play.game.people[e.who].name, "what": e.what, "found": e.find, "known": e.known, "stage": format!("{:?}", e.stage), "progress": e.progress,
        })).collect::<Vec<_>>(),
        "auklet": play.game.bot.as_ref().map(|b| json!({
            "leg": format!("{:?}", b.leg), "position": [b.rover.pos.x, b.rover.pos.y, b.rover.pos.z], "speed_kmh": b.rover.vel.length() * 3.6,
            "upright": !b.rover.tipped(), "flooded": b.rover.flooded, "battery": b.rover.charge(), "metres_away": b.rover.pos.distance(r.pos),
            "met": b.met, "sign": b.sign.map(|(s, _)| format!("{s:?}")), "mood": format!("{:?}", b.mood(play.game.clock / tango_core::game::TIME_RATE)),
            "rack": play.game.items.iter().filter(|it| b.carries(it)).map(|it| it.kind.name()).collect::<Vec<_>>(),
        })),
        "tins": (0..play.game.tins.len()).map(|t| json!({
            "full": play.game.tins[t].full,
            "shelf": play.game.tin_shelved(t).map(|mast| if mast { "relay" } else { "depot" }),
            "position": play.game.items[play.game.tins[t].item].pos.to_array(),
        })).collect::<Vec<_>>(),
        "flock": play.game.flock.as_ref().map(|f| json!({
            "met": f.met, "followed": f.followed, "penned": f.penned(), "astray": f.astray(),
            "centre": f.centre().to_array(), "metres_away": f.centre().distance(r.pos),
            "sheep": f.sheep.iter().map(|s| json!({
                "position": [s.pos.x, s.pos.z], "doing": format!("{:?}", s.doing), "dark": s.bold, "lamb": s.mother.is_some(),
                "astray": s.astray, "metres_away": s.pos.distance(r.pos),
            })).collect::<Vec<_>>(),
        })),
        "sky": {
            "cover": play.game.sky.cover, "rain": play.game.sky.rain, "fog": play.game.sky.fog, "wet": play.game.sky.wet,
            "wind_ms": play.game.sky.wind.length(), "visibility_m": play.game.sky.visibility(), "word": play.game.sky.word(),
            "forced": play.game.weather.forced.is_some(), "lens_beads": r.glass.spots.iter().filter(|s| s.rain).count(),
        },
        "ferry": {
            "across": play.game.ferry.across, "berth": play.game.ferry.berth.map(|east| if east { "east" } else { "west" }),
            "eastbound": play.game.ferry.eastbound, "ramps": play.game.ferry.ramps, "leaves_in_min": play.game.ferry.leaves_in,
            "next_sailing": tango_core::ferry::hhmm(play.game.ferry.next.1), "warning": play.game.ferry.warning(), "rover_aboard": play.game.on_ferry(),
            "position": play.game.world.deck.as_ref().map(|d| d.centre().to_array()),
        },
        "charging": play.game.charging,
        "held": {"throttle": play.held.throttle, "steer": play.held.steer, "handbrake": play.held.handbrake, "right": play.held.right},
        "driver": play.driver.is_some(),
        "tv": (play.cam == CamMode::Tv).then(|| play.tv.as_ref()).flatten().map(|tv| json!({
            "subject": format!("{:?}", tv.subject), "chosen_by_viewer": tv.pinned, "framing": tv.framing().map(|f| format!("{f:?}")),
            "name": tv.now.as_ref().map(|s| s.name.clone()), "line": tv.now.as_ref().map(|s| s.line.clone()),
            "scene": tv.now.as_ref().map(|s| format!("{:?}", s.scene)), "seconds_with": tv.with_for,
            "on_offer": tango_core::tv::stories(&play.game).iter().take(6).map(|s| json!({"name": s.name, "line": s.line, "pull": s.pull})).collect::<Vec<_>>(),
        })),
        "look": play.look.map(|s| {
            let card = tango_core::inspect::card(&play.game, s);
            json!({"subject": format!("{s:?}"), "title": card.title, "kind": card.kind, "now": card.now, "about": card.about, "past": card.past, "earlier": card.earlier})
        }),
        "signposted": play.game.heard.iter().enumerate().filter(|(i, h)| **h && play.game.found[*i].is_none()).map(|(i, _)| play.game.world.places[i].name).collect::<Vec<_>>(),
        "logged": play.game.found.iter().enumerate().filter(|(_, t)| t.is_some()).map(|(i, _)| play.game.world.places[i].name).collect::<Vec<_>>(),
    });
    state["drive"] = json!(r.drive);
    state["setup"] = json!({
        "holes": play.game.setup, "line": play.game.setup.line(), "at_post": play.game.at_post(), "spanners_out": play.bench.is_some(), "fitting": play.game.fitting,
        "strut_m": r.spec.strut, "belly_cm": (r.spec.ride_height() + r.spec.body_offset.y - r.spec.body_half.y) * 100.0,
        "wheelbase_cm": (r.spec.wheels[2].attach.z - r.spec.wheels[0].attach.z) * 100.0,
    });
    state["wear"] = wear_report(&play.game);
    state["holes"] = play.game.holes.iter().map(|h| json!({
        "in": tango_core::walls::name(&play.game, h.ob), "kmh": h.kmh, "by": if h.by_bot { "auklet" } else { "rover" },
        "keeper": h.keeper.map(|k| play.game.people[k].name), "seen_by": h.seen_by.map(|k| play.game.people[k].name),
        "known": h.known.is_some(), "looked": h.looked.is_some(), "sore": h.sore(), "brought": h.brought,
        "state": match h.fix { tango_core::walls::Fix::Open => "open", tango_core::walls::Fix::Boards { .. } => "boards", tango_core::walls::Fix::Mended { .. } => "mended" },
        "progress": h.progress, "at": h.foot(&play.game.world).to_array(),
    })).collect::<Vec<_>>().into();
    state
}

fn summary(play: &Play, did: &str) -> String {
    let r = &play.game.rover;
    let under = r.wheels.iter().find(|w| w.grounded).map(|w| w.surface.name()).unwrap_or("AIR");
    format!(
        "{did} {}. Rover at {:.1},{:.1} ({:.0} m up) heading {:.0} deg, {:.1} km/h on {under}, {} wheels down{}{}, battery {:.0}%. {} logged.",
        crate::hud::clock_text(play),
        r.pos.x,
        r.pos.z,
        r.pos.y,
        r.heading().to_degrees().rem_euclid(360.0),
        r.vel.length() * 3.6,
        r.grounded_wheels(),
        if r.tipped() { ", OVER" } else { "" },
        if r.flooded { ", FLOODED" } else { "" },
        r.charge() * 100.0,
        play.game.found_count(),
    )
}

/// A typed command, as a playtester would give it. Returns what it did and
/// how many seconds to let the game run before looking.
fn command(play: &mut Play, text: &str) -> Result<(String, f32), String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let number = |i: usize| words.get(i).and_then(|w| w.parse::<f32>().ok());
    let rest = words.get(1..).map(|w| w.join(" ")).unwrap_or_default();
    match words.first().map(|w| w.to_lowercase()).as_deref() {
        Some("pin") if play.panel == Panel::Map => {
            let (Some(x), Some(z)) = (number(1), number(2)) else { return Err("pin X Z".into()) };
            if !(0.0..=tango_core::world::WORLD_W).contains(&x) || !(0.0..=tango_core::world::WORLD_D).contains(&z) {
                return Err("Outside the chart".into());
            }
            play.toggle_pin(Vec2::new(x, z));
            Ok((format!("Pin: {:?}", play.pin), 0.5))
        }
        Some("minimap") => {
            play.toggle_minimap();
            Ok((format!("Minimap: {}", play.minimap), 0.5))
        }
        Some("gps") if play.panel == Panel::Map => {
            play.gps = !play.gps;
            Ok((format!("GPS: {}", play.gps), 0.5))
        }
        Some("look") => {
            // `look` is the I key; `look off` puts the card away; `look
            // rover|auklet|ferry|ewe|NAME|KIND|FIXTURE` looks at that one.
            use tango_core::inspect::Subject;
            use tango_core::world::Look;
            let arg = rest.to_lowercase();
            let near = play.game.rover.pos;
            let fixture = |look: Look| {
                let obs = &play.game.world.obstacles;
                (0..obs.len()).filter(|&k| obs[k].look == look).min_by(|&a, &b| obs[a].centre.distance(near).total_cmp(&obs[b].centre.distance(near))).map(Subject::Fixture)
            };
            let chosen = match arg.as_str() {
                "" => {
                    play.look_closer();
                    play.look
                }
                "off" => None,
                "rover" => Some(Subject::Rover),
                "auklet" => Some(Subject::Bot),
                "ferry" => Some(Subject::Ferry),
                "ewe" => play.game.flock.as_ref().and_then(|f| f.sheep.iter().position(|s| s.bold)).map(Subject::Sheep),
                "house" => fixture(Look::House),
                "depot" => fixture(Look::Depot),
                "bunker" => fixture(Look::Bunker),
                "charger" => fixture(Look::Charger),
                "jetty charger" => fixture(Look::JettyCharger),
                "skiff" => fixture(Look::Skiff),
                "relay" => fixture(Look::Relay),
                "signpost" => fixture(Look::Signpost),
                "timetable" => fixture(Look::Timetable),
                "engine" => fixture(Look::Engine),
                "hut" => fixture(Look::Hut),
                "mast" => fixture(Look::Mast),
                "lean-to" | "leanto" => fixture(Look::Leanto),
                name => {
                    let items = &play.game.items;
                    let person = play.game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).map(Subject::Person);
                    // Or the nearest thing of that kind.
                    let item = (0..items.len()).filter(|&i| items[i].kind.name().eq_ignore_ascii_case(name)).min_by(|&a, &b| items[a].pos.distance(near).total_cmp(&items[b].pos.distance(near))).map(Subject::Item);
                    Some(person.or(item).ok_or("look takes nothing, off, rover, auklet, ferry, ewe, a resident's name, a kind of cargo, or house, depot, bunker, charger, jetty charger, skiff, relay, signpost, timetable, engine, hut, mast")?)
                }
            };
            play.look = chosen;
            let said = match play.look {
                Some(s) => format!("Looking closely at {}.", tango_core::inspect::card(&play.game, s).title),
                None => "Nothing being looked at.".into(),
            };
            Ok((said, 0.3))
        }
        Some("tv") => {
            // Tango TV: `tv` switches it on, `tv off` goes back to the rover,
            // `tv next|prev` steps a channel, `tv auto` lets the island choose,
            // `tv NAME|auklet|flock|ferry|rover` stays with one subject.
            use tango_core::tv::Subject;
            let arg = words.get(1).map(|w| w.to_lowercase());
            if arg.as_deref() == Some("off") {
                if play.cam == CamMode::Tv {
                    play.toggle_tv();
                }
                return Ok(("Tango TV off: back with the rover.".into(), 0.5));
            }
            play.shot = None;
            if play.cam != CamMode::Tv {
                play.toggle_tv();
            }
            let game = &play.game;
            let tv = play.tv.as_mut().ok_or("no set")?;
            match arg.as_deref() {
                None => {}
                Some("auto") => tv.release(),
                Some("next") => tv.step_channel(game, 1),
                Some("prev") => tv.step_channel(game, -1),
                Some("flock") => tv.follow(Subject::Flock),
                Some("ferry") => tv.follow(Subject::Ferry),
                Some("rover") => tv.follow(Subject::Rover),
                Some(name) if name.eq_ignore_ascii_case(tango_core::bot::NAME) => tv.follow(Subject::Bot),
                Some(name) => {
                    let i = game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).ok_or("tv takes off, auto, next, prev, a resident's name, auklet, flock, ferry or rover")?;
                    tv.follow(Subject::Person(i));
                }
            }
            Ok(("Tango TV is on.".into(), 1.5))
        }
        Some("assist") => {
            if matches!(play.cam, CamMode::Free | CamMode::Tv) { return Err("return to the rover first".into()); }
            play.toggle_assist();
            Ok(("Toggled pointer assist.".into(), 0.1))
        }
        Some("point") => {
            let a = play.assist.as_mut().ok_or("enable assist first")?;
            let xy = Vec2::new(number(1).ok_or("point X Y")?, number(2).ok_or("point X Y")?);
            if !xy.is_finite() { return Err("invalid pointer".into()); }
            a.cursor = xy;
            a.active = true;
            Ok(("Moved the pointer.".into(), 0.2))
        }
        Some("stop") => {
            if let Some(a) = &mut play.assist { a.active = false; }
            play.held = Controls::default();
            play.reach = None;
            play.driver = None;
            Ok(("Controls released.".into(), 0.3))
        }
        Some("arm" | "boom" | "reach") if play.assist.is_some() => Err("toggle assist off for manual control".into()),
        Some("arm") => {
            let (swing, lift) = (number(1).ok_or("arm needs SWING LIFT in degrees")?, number(2).ok_or("arm needs SWING LIFT in degrees")?);
            play.reach = None;
            play.game.arm.aim(swing.to_radians(), lift.to_radians());
            Ok((format!("Arm aimed {swing:.0} deg round, {lift:.0} deg up."), 1.5))
        }
        Some("wrist") => {
            play.held.wrist = number(1).ok_or("wrist needs a number from -1 (left) to 1 (right)")?.clamp(-1.0, 1.0);
            Ok((format!("Wrist control held at {}.", play.held.wrist), 0.2))
        }
        Some("boom") => {
            play.reach = None;
            play.held.reach = number(1).ok_or("boom needs a number from -1 (in) to 1 (out)")?.clamp(-1.0, 1.0);
            Ok((format!("Boom control held at {}.", play.held.reach), 0.2))
        }
        Some("reach") => {
            let r = &play.game.rover;
            let target = match (number(1), number(2), number(3)) {
                (Some(x), Some(y), Some(z)) => Vec3::new(x, y, z),
                _ => match rest.to_lowercase().as_str() {
                    "rack" => tango_core::cargo::rack_centre(r) + r.up() * 0.13,
                    "cradle" => {
                        let c = tango_core::island::JETTY_CRADLE;
                        Vec3::new(c.x, play.game.world.height(c.x, c.y) + 0.11, c.y)
                    }
                    name => {
                        let near = |it: &&tango_core::cargo::Item| (it.pos.distance(r.pos) * 1000.0) as i32;
                        play.game.items.iter().filter(|it| it.kind.name().to_lowercase() == name).min_by_key(near).map(|it| it.pos).ok_or("reach takes rack, cradle, a kind of cargo or X Y Z")?
                    }
                },
            };
            if play.game.arm.solve(r, target).is_none() {
                return Err(format!("That is out of the arm's reach from here ({:.2} m from the rover).", target.distance(r.pos)));
            }
            play.held.reach = 0.0;
            play.reach = Some(target);
            Ok(("Working the claw over there.".into(), 3.0))
        }
        Some("grip") => {
            let took = play.claw(true).map(|i| play.game.items[i].kind.name());
            Ok((format!("Claw closed on {}.", took.unwrap_or("nothing")), 0.6))
        }
        Some("release") => {
            let dropped = play.claw(false).map(|i| play.game.items[i].kind.name());
            Ok((format!("Claw opened, letting go of {}.", dropped.unwrap_or("nothing")), 1.0))
        }
        Some("throttle") => {
            play.driver = None;
            play.held.throttle = number(1).ok_or("throttle needs a number from -1 to 1")?.clamp(-1.0, 1.0);
            play.held.handbrake = false;
            Ok((format!("Throttle held at {}.", play.held.throttle), 0.2))
        }
        Some("steer") => {
            play.driver = None;
            play.held.steer = number(1).ok_or("steer needs a number from -1 (left) to 1 (right)")?.clamp(-1.0, 1.0);
            Ok((format!("Steering held at {}.", play.held.steer), 0.2))
        }
        Some("lights") => {
            play.game.toggle_lights();
            Ok(("Headlights switched.".into(), 0.2))
        }
        Some("dash") => {
            play.dash.cycle();
            Ok((format!("Dashboard set to {:?}.", play.dash), 0.2))
        }
        Some("gear") => {
            let drive = &mut play.game.rover.drive;
            drive.cycle();
            Ok((format!("Drive set to {:?}.", drive.mode), 0.2))
        }
        Some("tyres") => {
            let tyres = &mut play.game.rover.tyres;
            tyres.toggle();
            Ok((format!("Tyres set to {} kPa.", tyres.target()), 0.2))
        }
        Some("setup") => {
            // `setup` is the U key. `setup ride|springs|wheelbase|gearing N` turns one N holes.
            use tango_core::setup::Dial;
            let dial = match words.get(1).copied() {
                None => {
                    play.toggle_bench();
                    return Ok((if play.bench.is_some() { "The spanners are out.".into() } else { "No spanners in hand.".into() }, 0.2));
                }
                Some("ride") => Dial::Ride,
                Some("springs") => Dial::Springs,
                Some("wheelbase") => Dial::Wheelbase,
                Some("gearing") => Dial::Gearing,
                Some(other) => return Err(format!("no setting called {other}")),
            };
            if play.bench.is_none() {
                play.toggle_bench();
            }
            if play.bench.is_none() {
                return Err("the spanners hang on charging posts: park beside one".into());
            }
            play.bench = Dial::ALL.iter().position(|d| *d == dial);
            let holes = number(2).ok_or("setup needs a number of holes, negative for back")? as i32;
            let moved = (0..holes.abs().min(4)).filter(|_| play.bench_turn(holes.signum() as i8)).count();
            Ok((format!("{} moved {moved} holes: {}.", dial.name(), play.game.setup.word(dial)), 0.2))
        }
        Some("dial") => {
            // The same clicks the E and G keys give.
            let clicks = number(1).ok_or("dial needs a number of clicks, negative for back")? as i32;
            for _ in 0..clicks.abs().min(8) {
                play.game.face.turn(clicks.signum());
            }
            Ok((format!("The screen's dial rests on {:?}.", play.game.face.sign), 0.2))
        }
        Some("brake") => {
            play.held.handbrake = true;
            play.held.throttle = 0.0;
            Ok(("Handbrake on.".into(), 0.2))
        }
        Some("right") => {
            play.held.right = true;
            Ok(("Righting held.".into(), 0.2))
        }
        Some("recover") => {
            play.game.recover();
            Ok(("Called for recovery.".into(), 1.0))
        }
        Some("glance" | "damping" | "wipe") => {
            let chase = play.cam == CamMode::Chase && words[0].eq_ignore_ascii_case("glance");
            if (!chase && play.cam != CamMode::Mount) || play.assist.is_some() { return Err("use cam mount first".into()); }
            if words[0].eq_ignore_ascii_case("wipe") {
                play.game.rover.glass.wipe();
                return Ok(("Wiper started.".into(), 0.2));
            }
            if words[0].eq_ignore_ascii_case("damping") {
                play.cycle_mount();
            } else if words.get(1) == Some(&"off") {
                play.mount.release();
                play.chase.held = false;
            } else {
                let motion = Vec2::new(number(1).ok_or("glance DX DY [WHEEL]")?, number(2).ok_or("missing DY")?);
                let scroll = number(3).unwrap_or_default();
                if !motion.is_finite() || !scroll.is_finite() { return Err("invalid glance".into()); }
                if chase {
                    play.chase.adjust(true, motion, scroll);
                } else {
                    play.mount.look(motion, scroll);
                }
            }
            Ok(("Adjusted camera.".into(), 0.5))
        }
        Some("cam") => {
            play.mount.release();
            play.cam = match words.get(1).copied() {
                Some("chase") => CamMode::Chase,
                Some("mount") => CamMode::Mount,
                Some("free") => CamMode::Free,
                _ => return Err("cam takes chase, mount or free".into()),
            };
            play.assist = None;
            Ok((format!("Camera: {:?}.", play.cam), 0.5))
        }
        Some("watch") => {
            // A tool: stand a camera in front of somebody, a little to one side.
            let name = words.get(1).copied().unwrap_or_default();
            if name == "off" {
                play.shot = None;
                return Ok(("Back to the rover's camera.".into(), 0.3));
            }
            let (dist, round) = (number(2).unwrap_or(4.0), number(3).unwrap_or(35.0).to_radians());
            if name == "hole" {
                // The newest hole in a wall, from in front and a little to one side.
                let hole = *play.game.holes.iter().max_by(|a, b| a.t.total_cmp(&b.t)).ok_or("no wall has a hole in it")?;
                let ob = &play.game.world.obstacles[hole.ob];
                let sill = hole.sill(ob);
                let eye = sill + Quat::from_rotation_y(-round) * hole.facing(ob).0 * dist + Vec3::Y * (0.5 + 0.22 * dist);
                play.shot = Some(Shot { eye, target: sill + Vec3::Y * 0.5, fov: 0.85 });
                return Ok(("Watching the hole in the wall.".into(), 0.5));
            }
            if name.eq_ignore_ascii_case(tango_core::bot::NAME) {
                let r = &play.game.bot.as_ref().ok_or("no such machine here")?.rover;
                let eye = r.pos + Quat::from_rotation_y(-round) * r.forward() * dist + Vec3::Y * (0.25 + 0.3 * dist);
                play.shot = Some(Shot { eye, target: r.pos + Vec3::Y * 0.1, fov: 0.85 });
                return Ok(("Watching the depot's cooler from the front.".into(), 0.5));
            }
            if name == "ferry" {
                // From off its beam, high enough to see the deck.
                let deck = play.game.world.deck.as_ref().ok_or("no ferry here")?;
                let (c, axis) = (deck.centre(), deck.axis());
                let out = Quat::from_rotation_y(-round) * Vec3::new(-axis.y, 0.0, axis.x);
                let dist = number(2).unwrap_or(22.0);
                let eye = Vec3::new(c.x, deck.height, c.y) + out * dist + Vec3::Y * (2.0 + 0.3 * dist);
                play.shot = Some(Shot { eye, target: Vec3::new(c.x, deck.height + 0.6, c.y), fov: 0.85 });
                return Ok(("Watching the ferry from off its beam.".into(), 0.5));
            }
            if name == "flock" || name == "ewe" {
                // The whole flock from a little above, or the dark ewe from close by.
                let flock = play.game.flock.as_ref().ok_or("no sheep here")?;
                let (target, dist) = match flock.sheep.iter().find(|s| s.bold).filter(|_| name == "ewe") {
                    Some(s) => (s.pos + Vec3::Y * 0.5, number(2).unwrap_or(3.5)),
                    None => (flock.centre() + Vec3::Y * 0.5, number(2).unwrap_or(26.0)),
                };
                let out = Quat::from_rotation_y(-round) * Vec3::Z;
                play.shot = Some(Shot { eye: target + out * dist + Vec3::Y * (0.6 + 0.28 * dist), target, fov: 0.85 });
                return Ok(("Watching the sheep.".into(), 0.5));
            }
            if name == "rover" {
                // From in front of its nose, as somebody it has driven up to would see it.
                let r = &play.game.rover;
                let eye = r.pos + Quat::from_rotation_y(-round) * r.forward() * dist + Vec3::Y * (0.25 + 0.3 * dist);
                play.shot = Some(Shot { eye, target: r.pos + Vec3::Y * 0.1, fov: 0.85 });
                return Ok(("Watching the rover from the front.".into(), 0.5));
            }
            let p = play.game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).ok_or("watch takes a resident's name, rover, or off")?;
            let out = Quat::from_rotation_y(-round) * p.forward();
            let eye = p.pos + out * dist + Vec3::Y * (p.build.height * 0.7);
            play.shot = Some(Shot { eye, target: p.pos + Vec3::Y * p.build.height * 0.6, fov: 0.85 });
            Ok((format!("Watching {}.", p.name), 0.5))
        }
        Some("close") => {
            play.panel = Panel::None;
            Ok(("Panel closed.".into(), 0.3))
        }
        Some("pause") => {
            play.paused = true;
            Ok(("Paused.".into(), 0.2))
        }
        Some("resume") => {
            play.paused = false;
            Ok(("Resumed.".into(), 0.2))
        }
        Some("save") => {
            let slot = play.slot.as_mut().ok_or("No playtest save folder")?;
            slot.save(&play.game)?;
            if !slot.load(&mut play.game)? {
                return Err("Playtest save disappeared".into());
            }
            Ok(("Saved and reloaded in place.".into(), 0.5))
        }
        Some("at") => {
            let (x, z) = (number(1).ok_or("at needs X Z [HEADING]")?, number(2).ok_or("at needs X Z [HEADING]")?);
            play.driver = None;
            play.game.place_rover(Vec2::new(x, z), number(3).unwrap_or(0.0).to_radians());
            Ok((format!("Rover set down at {x:.0},{z:.0}."), 1.0))
        }
        Some("ram") | Some("hole") => {
            // Tools: `ram NAME` sets the rover down fourteen metres out from a wall of the
            // lean-to NAME minds, facing it, with a clear run; `hole NAME` stoves that wall
            // in as if the rover had and sets it down a few metres off.
            use tango_core::walls::{self, Fix, Hole};
            use tango_core::world::Look;
            let world = play.game.world.clone();
            let who = play.game.people.iter().position(|p| p.name.eq_ignore_ascii_case(&rest)).ok_or("takes the name of somebody with a house")?;
            let door = play.game.people[who].door;
            let ob = (0..world.obstacles.len())
                .filter(|&k| world.obstacles[k].look == Look::Leanto && walls::keeper(&world, &play.game.people, &world.obstacles[k]) == Some(who))
                .min_by(|&a, &b| world.obstacles[a].centre.xz().distance(door).total_cmp(&world.obstacles[b].centre.xz().distance(door)))
                .ok_or("they mind no lean-to")?;
            let o = &world.obstacles[ob];
            let probe = |face: u8| Hole { ob, face, along: 0.0, t: 0.0, kmh: 0.0, by_bot: false, keeper: None, seen_by: None, known: None, looked: None, brought: false, fix: Fix::Open, progress: 0.0, times: 1 };
            let clear = |face: u8| {
                let h = probe(face);
                let (sill, out) = (h.sill(o), h.facing(o).0);
                (2..=30).all(|k| {
                    let p = sill + out * (k as f32 * 0.5);
                    (world.height(p.x, p.z) - sill.y).abs() < 1.2 && world.ground(p.x, p.z).water.is_none() && world.obstacles_near(p.x, p.z).all(|b| {
                        let q = b.to_local(Vec3::new(p.x, b.centre.y, p.z)).abs();
                        q.x > b.half.x + 0.6 || q.z > b.half.z + 0.6
                    })
                }) && (world.height(sill.x + out.x * 0.6, sill.z + out.z * 0.6) - sill.y) > -0.25
            };
            let face = [3u8, 2, if o.tint == 1 { 0 } else { 1 }].into_iter().find(|&f| clear(f)).ok_or("no wall of it has a clear run")?;
            let h = probe(face);
            let (sill, out) = (h.sill(o), h.facing(o).0);
            let ram = words[0].eq_ignore_ascii_case("ram");
            play.driver = None;
            play.held = Controls::default();
            play.game.place_rover((sill + out * if ram { 14.0 } else { 4.0 }).xz(), tango_core::people::heading_to(-out.xz()));
            if ram {
                Ok((format!("Rover set down 14 m out from {}, facing it.", walls::name(&play.game, ob)), 1.0))
            } else {
                play.game.break_wall(ob, face, 0.0, 20.0, false).ok_or("that wall is already holed")?;
                Ok((format!("A hole in {}.", walls::name(&play.game, ob)), 1.0))
            }
        }
        Some("keepsakes") => {
            // A tool for looking at them: everything anybody could have given it.
            for what in tango_core::wear::KEEPSAKES {
                if !play.game.wear.has(what) {
                    play.game.wear.gifts.push(tango_core::wear::Gift { what, t: play.game.clock });
                }
            }
            Ok(("The rover wears every keepsake.".into(), 0.2))
        }
        Some("mud") => {
            // A tool: this much road dirt on the rover, 0 clean to 1 caked.
            let mud = number(1).ok_or("mud needs an amount from 0 to 1")?.clamp(0.0, 1.0);
            play.game.wear.mud = mud;
            Ok((format!("Mud set to {mud:.2}."), 0.2))
        }
        Some("tip") => {
            // A tool: the rover rolled onto its side where it stands.
            play.driver = None;
            play.held = Controls::default();
            let rover = &mut play.game.rover;
            rover.rot = Quat::from_rotation_z(1.5) * rover.rot;
            rover.pos.y += 0.1;
            Ok(("The rover is on its side.".into(), 1.0))
        }
        Some("creep") => {
            let (x, z) = (number(1).ok_or("creep needs X Z")?, number(2).ok_or("creep needs X Z")?);
            play.held = Controls::default();
            play.driver = Some(Driver::creep(Vec2::new(x, z)));
            Ok((format!("The stand-in driver is creeping straight to {x:.1},{z:.1}."), 0.3))
        }
        Some("drive") => {
            let target = match (number(1), number(2)) {
                (Some(x), Some(z)) => Vec2::new(x, z),
                _ if rest.eq_ignore_ascii_case(tango_core::bot::NAME) => play.game.bot.as_ref().ok_or("no such machine here")?.at(),
                _ => match play.game.people.iter().find(|p| p.name.eq_ignore_ascii_case(&rest)) {
                    Some(p) => p.at(),
                    None => play.game.world.places[play.game.world.place_named(&rest).ok_or_else(|| format!("no place called {rest}"))?].pos,
                },
            };
            play.driver = Some(Driver::to(&play.game.world, &play.game.rover, target, 4.5));
            Ok((format!("The stand-in driver is heading for {rest} by road."), 0.3))
        }
        Some("flock") | Some("ewe") => {
            // A tool: set the rover down below the flock looking up at it, or beside the dark ewe.
            let flock = play.game.flock.as_ref().ok_or("no sheep here")?;
            let south = tango_core::island::FOLD_SOUTH;
            let (at, heading) = match flock.sheep.iter().find(|s| s.bold).filter(|_| words[0] == "ewe") {
                Some(s) => (s.at() + south * number(1).unwrap_or(3.0), tango_core::people::heading_to(south)),
                None => (flock.centre().xz() + south * number(1).unwrap_or(30.0), tango_core::people::heading_to(-south)),
            };
            play.driver = None;
            play.held = Controls::default();
            play.game.place_rover(at, heading);
            Ok(("Rover set down by the sheep.".into(), 1.0))
        }
        Some("auklet") => {
            // Tools for the depot's cooler: set the rover down beside it, in
            // front of it or behind it, or roll it onto its side.
            let bot = play.game.bot.as_mut().ok_or("no such machine here")?;
            let (f, at) = (bot.rover.forward(), bot.at());
            let (ahead, right) = (Vec2::new(f.x, f.z).normalize_or_zero(), Vec2::new(-f.z, f.x).normalize_or_zero());
            let heading = bot.rover.heading();
            play.driver = None;
            match words.get(1).copied() {
                Some("tip") => {
                    bot.rover.rot = Quat::from_rotation_z(1.5) * bot.rover.rot;
                    bot.rover.pos.y += 0.1;
                    Ok(("The depot's cooler is on its side.".into(), 1.0))
                }
                Some("relay") => {
                    // Set down on the Saddle Road a little short of the mast,
                    // still on its way up, with whatever rides on its rack.
                    let world = play.game.world.clone();
                    let route = world.route(tango_core::bot::BAY, tango_core::bot::MAST_STOP);
                    let (short, mut left, mut i) = (number(2).unwrap_or(30.0), 0.0, route.len() - 1);
                    while i > 1 && left < short {
                        left += route[i].distance(route[i - 1]);
                        i -= 1;
                    }
                    let was = (bot.rover.pos, bot.rover.rot);
                    let riding: Vec<usize> = (0..play.game.items.len()).filter(|&k| bot.carries(&play.game.items[k])).collect();
                    bot.rover = tango_core::rover::Rover::parked(bot.rover.spec.clone(), &world, route[i], tango_core::people::heading_to(route[i + 1] - route[i]));
                    bot.set_out(&world, tango_core::bot::Leg::Up);
                    let now = (bot.rover.pos, bot.rover.rot);
                    for k in riding {
                        let it = &mut play.game.items[k];
                        it.pos = now.0 + now.1 * (was.1.inverse() * (it.pos - was.0)) + Vec3::Y * 0.01;
                        it.rot = now.1 * was.1.inverse() * it.rot;
                        it.vel = Vec3::ZERO;
                        it.ang = Vec3::ZERO;
                    }
                    Ok((format!("The depot's cooler is {left:.0} m short of the relay, on its way up."), 1.0))
                }
                Some("ahead") => {
                    // Nose to nose, a few metres up the road from it.
                    play.game.place_rover(at + ahead * number(2).unwrap_or(4.0), heading + std::f32::consts::PI);
                    Ok(("Rover set down in front of the depot's cooler, facing it.".into(), 1.0))
                }
                Some("behind") => {
                    play.game.place_rover(at - ahead * number(2).unwrap_or(4.0), heading);
                    Ok(("Rover set down behind the depot's cooler.".into(), 1.0))
                }
                _ => {
                    play.game.place_rover(at + right * 1.6 - ahead * 0.3, heading);
                    Ok(("Rover set down beside the depot's cooler.".into(), 1.0))
                }
            }
        }
        Some("ferry") => {
            // Tools for the ferry: the rover set down on its deck, or on the
            // slip it is lying at (or bound for), facing the water.
            let world = play.game.world.clone();
            let deck = world.deck.as_ref().ok_or("no ferry here")?;
            let slip = words.get(1).copied() == Some("slip");
            let east = play.game.ferry.berth.unwrap_or(play.game.ferry.eastbound);
            // On a slip the water is towards the other island; on the deck
            // the way off is the way it is going, or the shore it lies at.
            let to_east = if slip { !east } else { east };
            let course = tango_core::people::heading_to(deck.axis() * if to_east { 1.0 } else { -1.0 });
            play.driver = None;
            play.held = Controls::default();
            if slip {
                play.game.place_rover(tango_core::island::on_slip(east, number(2).unwrap_or(12.0), 0.0), course);
                Ok((format!("Rover set down on the {} slip, facing the water.", if east { "east" } else { "west" }), 1.0))
            } else {
                play.game.place_rover(deck.centre(), course);
                Ok(("Rover set down on the ferry's deck.".into(), 1.0))
            }
        }
        Some("weather") => {
            // A tool for looking at a kind of day: one sky over the whole map.
            use tango_core::weather::Sky;
            let wind = Sky::FAIR.wind;
            let sky = match words.get(1).map(|w| w.to_ascii_lowercase()).as_deref() {
                Some("fair") => Some(Sky::FAIR),
                Some("overcast") => Some(Sky { cover: 0.85, rain: 0.0, fog: 0.0, wet: 0.0, wind: wind * 1.6 }),
                Some("drizzle") => Some(Sky { cover: 0.9, rain: 0.2, fog: 0.1, wet: 0.7, wind: wind * 1.4 }),
                Some("rain") => Some(Sky { cover: 1.0, rain: 0.8, fog: 0.2, wet: 1.0, wind: wind * 2.2 }),
                Some("wet") => Some(Sky { cover: 0.4, rain: 0.0, fog: 0.0, wet: 0.9, wind }),
                Some("fog") => Some(Sky { cover: 0.5, rain: 0.0, fog: 0.85, wet: 0.3, wind: wind * 0.4 }),
                Some("auto") => None,
                _ => return Err("weather fair|overcast|drizzle|rain|wet|fog|auto".into()),
            };
            play.game.force_sky(sky);
            Ok((format!("The sky is {}.", words[1].to_ascii_lowercase()), 1.5))
        }
        Some("wait") => {
            // What holding TAB does: the island runs on while the rover stands.
            if !play.game.parked() {
                return Err("the rover has to be parked to wait".into());
            }
            play.rate = 10;
            let seconds = number(1).unwrap_or(5.0).clamp(1.0, 10.0);
            Ok((format!("Let the time go by for {seconds} s at 10x."), seconds))
        }
        Some("clock") => {
            // A tool for reaching an hour of the day: everybody is stood where their day has them.
            let (h, m) = (number(1).ok_or("clock needs HOUR [MINUTE]")?, number(2).unwrap_or(0.0));
            let day = (play.game.clock / 86_400.0).floor();
            let mut clock = day * 86_400.0 + (h as f64 * 60.0 + m as f64) * 60.0;
            if clock < play.game.clock { clock += 86_400.0; }
            play.game.clock = clock;
            play.game.sail();
            tango_core::people::settle(&mut play.game.people, &play.game.errands, &play.game.world, clock);
            play.game.look_up();
            let minute = play.game.minute_of_day();
            if let Some(flock) = &mut play.game.flock {
                flock.settle(&play.game.world, minute);
            }
            Ok((format!("The island clock now reads {}.", crate::hud::clock_text(play)), 0.5))
        }
        Some("load") => {
            // A tool: the nearest loose thing of a kind, set on the rack as if the arm had put it there.
            let r = &play.game.rover;
            let spot = tango_core::cargo::rack_centre(r);
            let (up, rot, at) = (r.up(), r.rot, r.pos);
            let item = play.game.items.iter_mut().filter(|it| !it.carried && it.kind.name().eq_ignore_ascii_case(&rest)).min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at))).ok_or("load takes a kind of cargo")?;
            // Anything longer than the rack lies on its rails, a little askew so it stays put.
            let long = item.half.z > 0.2;
            item.pos = spot + up * (item.half.y + if long { tango_core::cargo::RAIL_H + 0.02 } else { 0.01 });
            item.rot = if long { rot * Quat::from_rotation_y(0.7) } else { rot };
            item.vel = Vec3::ZERO;
            item.ang = Vec3::ZERO;
            item.wake();
            Ok((format!("A {} is on the rack.", rest.to_lowercase()), 1.0))
        }
        Some(_) if play.game.people.iter().any(|p| p.name.eq_ignore_ascii_case(text.trim())) => {
            let p = play.game.people.iter().find(|p| p.name.eq_ignore_ascii_case(text.trim())).unwrap();
            if !p.outdoors() { return Err(format!("{} is indoors.", p.name)); }
            // Three metres off, to the side they are not facing, nose towards them.
            let off = Vec2::new(-p.forward().z, p.forward().x) * 2.2 - Vec2::new(p.forward().x, p.forward().z) * 2.0;
            let (at, name) = (p.at() + off, p.name);
            play.driver = None;
            play.game.place_rover(at, tango_core::people::heading_to(-off));
            Ok((format!("Rover set down near {name}."), 1.0))
        }
        Some(_) => {
            let i = play.game.world.place_named(text).ok_or_else(|| format!("no place or command called {text}"))?;
            let pos = play.game.world.places[i].pos;
            let heading = play.game.rover.heading();
            play.driver = None;
            play.game.place_rover(pos, heading);
            Ok((format!("Rover set down at {}.", play.game.world.places[i].name), 1.0))
        }
        None => Err("empty command".into()),
    }
}

fn act(play: &mut Play, request: &Value) -> Result<(String, f32), String> {
    let text = |key: &str| request[key].as_str().map(str::to_owned);
    match request["action"].as_str() {
        Some("still") => Ok(("Looked.".into(), 0.0)),
        Some("observe") => {
            let seconds = request["seconds"].as_u64().filter(|s| (1..=12).contains(s)).ok_or("observe needs seconds from 1 to 12")?;
            play.rate = if request["speed"] == "MAX" { 4 } else { 1 };
            Ok((format!("Watched for {seconds} s at {}x.", play.rate), seconds as f32))
        }
        Some("forward") => {
            play.driver = None;
            play.held.throttle = 1.0;
            play.held.handbrake = false;
            Ok(("Throttle held forward.".into(), 0.2))
        }
        Some("back") => {
            play.driver = None;
            play.held.throttle = -1.0;
            play.held.handbrake = false;
            Ok(("Throttle held in reverse.".into(), 0.2))
        }
        Some("map") => {
            play.panel = Panel::Map;
            Ok(("Map opened.".into(), 0.8))
        }
        Some("chronicle") => {
            play.panel = if request["open"] == true { Panel::Log } else { Panel::None };
            Ok(("Logbook toggled.".into(), 0.5))
        }
        Some("visit-town") | Some("command") => command(play, &text("town").or(text("text")).ok_or("missing command text")?),
        Some("watch-now") => command(play, "tv"),
        _ => Err("Unsupported action.".into()),
    }
}

/// Reads the next playtest request, or lines up the next capture view.
pub fn drive(mut session: ResMut<Session>, mut play: ResMut<Play>, target: Res<Target>, mut exit: MessageWriter<AppExit>) {
    session.frames += 1;
    let session = &mut *session;
    match &session.launch {
        Launch::Play => {}
        Launch::Capture { views, .. } => {
            if matches!(session.phase, Phase::Opening | Phase::Idle)
                && let Some((view, _)) = views.get(session.index)
            {
                let aspect = target.size.0 as f32 / target.size.1 as f32;
                play.panel = Panel::None;
                (play.shot, play.hide_hud) = match view {
                    View::Harbor => (None, false),
                    View::Town { span, .. } if *span >= 90_000.0 => {
                        play.panel = Panel::Map;
                        (None, false)
                    }
                    View::Town { x, z, span } => {
                        let fov = 0.6f32;
                        let at = Vec3::new(*x, play.game.world.height(*x, *z).max(0.0), *z);
                        let d = span / (2.0 * aspect * (fov * 0.5).tan());
                        (Some(Shot { eye: at + Vec3::new(0.0, 0.62, 0.78).normalize() * d, target: at, fov }), true)
                    }
                    View::Pose { eye, target, fov } => (Some(Shot { eye: *eye, target: *target, fov: *fov }), true),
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
                return;
            }
            let path = root.join(format!("request-{}.json", session.step));
            let Ok(bytes) = std::fs::read(&path) else {
                return;
            };
            let request: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            match act(&mut play, &request) {
                Ok((did, seconds)) => {
                    play.waiting = false;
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
    ground: Res<terrain::Ground>,
    target: Res<Target>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    cam: Single<&Transform, With<crate::MainCam>>,
    mut exit: MessageWriter<AppExit>,
) {
    let session = &mut *session;
    if matches!(session.launch, Launch::Play) {
        return;
    }
    let settled = terrain::all_ready(&ground) && !ground.busy;
    session.steady = if settled { session.steady + 1 } else { 0 };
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
            if *frames > 0 {
                *frames -= 1;
                return;
            }
            play.rate = 1;
            let Launch::Mailbox { root, .. } = &session.launch else { return };
            if session.outcome.is_ok() {
                let name = format!("frame-{}-1.png", session.step);
                shoot(&mut commands, target.windowless, root.join(&name), name.clone(), session.saved.clone());
                session.phase = Phase::Shooting { name, waited: 0 };
            } else {
                session.phase = Phase::Shooting { name: String::new(), waited: 0 };
            }
        }
        Phase::Shooting { name, waited } => {
            *waited += 1;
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
                            "target": match &views[session.index].0 {
                                View::Town { x, z, .. } => [*x, play.game.world.height(*x, *z).max(0.0), *z],
                                View::Pose { target, .. } => target.to_array(),
                                View::Harbor => play.game.rover.pos.to_array(),
                            },
                            "span": match &views[session.index].0 {
                                View::Town { span, .. } => *span,
                                _ => cam.translation.distance(play.game.rover.pos),
                            },
                            "eye": cam.translation.to_array(), "forward": cam.forward().as_vec3().to_array(),
                            "fov_deg": play.shot.map_or(1.05f32, |s| s.fov).to_degrees(),
                        },
                        "adapter": adapter.as_ref().map(|a| json!({"name": a.name, "backend": format!("{:?}", a.backend), "device_type": format!("{:?}", a.device_type)})),
                        "rover": state(&play),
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
                            "clock": crate::hud::clock_text(&play), "speed": play.rate,
                            "camera": {"mode": format!("{:?}", play.cam), "eye": cam.translation.to_array(), "forward": cam.forward().as_vec3().to_array()},
                            "panels": {"chart": play.panel == Panel::Map, "minimap": play.minimap, "gps": play.gps, "chronicle": play.panel == Panel::Log},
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

/// What the rover's body shows: dirt, scrapes and keepsakes.
fn wear_report(game: &tango_core::game::Game) -> serde_json::Value {
    let wear = &game.wear;
    json!({
        "mud": wear.mud,
        "scuffs": wear.scuffs.iter().map(|s| json!({"on": tango_core::wear::Wear::side(&game.rover.spec, s), "kmh": s.kmh})).collect::<Vec<_>>(),
        "keepsakes": wear.gifts.iter().map(|g| json!({"from": game.people[g.what.who()].name, "what": g.what.name()})).collect::<Vec<_>>(),
    })
}
