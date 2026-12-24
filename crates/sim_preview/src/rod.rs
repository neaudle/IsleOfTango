//! Rod fishing as the observer sees and plays it (`sim_core::angling`).
//!
//! Three parts. [`Strike`] and [`Reel`] are the game the observer plays
//! with a resident's rod in hand: pure state stepped by real seconds, so
//! they can be tested without a window. [`section`] is the card on the
//! resident's panel: what the angler is doing, the button that takes the
//! rod, and the game itself while a fish waits on the observer's hand.
//! [`build`] and [`update`] put the rod, line, float, fish and lantern of
//! every angler on the bank in the world.

use bevy::{light::NotShadowCaster, prelude::*};
use bevy_egui::egui;
use sim_core::angling::{Angling, Fish, Phase, Play, STANDS, Slip, tally};

use crate::{
    Feed, View,
    bridge::{Cmd, RodCmd},
    scene::world,
    style::raw,
    terrain, water,
};

/// One small splitmix step: the fish's own seed decides when it nibbles,
/// takes and runs, so the same fish plays the same for anyone.
fn roll(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_add(0x9e3779b97f4a7c15);
    let mut x = *seed;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// The bite: the float twitches at a nibble or two, then goes under.
/// Strike while it is under. Sooner pulls the bait away; later, it is gone.
#[derive(Clone, Debug)]
pub struct Strike {
    pub t: f32,
    nibbles: Vec<f32>,
    take: f32,
    window: f32,
}

/// How long a nibble shows.
const NIBBLE: f32 = 0.28;

impl Strike {
    pub fn new(fish: &Fish) -> Self {
        let mut seed = fish.seed ^ 0x51ed;
        let count = (roll(&mut seed) * 3.) as usize;
        let mut at = 0.9;
        let mut nibbles = vec![];
        for _ in 0..count {
            at += 0.5 + roll(&mut seed) * 1.3;
            nibbles.push(at);
            at += NIBBLE;
        }
        let take = at + 0.7 + roll(&mut seed) * 1.8;
        // A hard fighter takes fast and lets go fast.
        let window = 1.15 - f32::from(fish.fight) * 0.006;
        Strike { t: 0., nibbles, take, window }
    }

    /// Advance by real seconds. Some when the fish has gone unanswered.
    pub fn step(&mut self, dt: f32) -> Option<Play> {
        self.t += dt;
        (self.t > self.take + self.window).then_some(Play::Missed(Slip::Late))
    }

    /// What striking at this instant does.
    pub fn strike(&self) -> Play {
        if self.t < self.take {
            Play::Missed(Slip::Early)
        } else if self.t <= self.take + self.window {
            Play::Hooked
        } else {
            Play::Missed(Slip::Late)
        }
    }

    pub fn under(&self) -> bool {
        self.t >= self.take && self.t <= self.take + self.window
    }

    /// How far the float is pulled down, 0 to 1.
    pub fn dip(&self) -> f32 {
        if self.under() {
            return 1.;
        }
        self.nibbles
            .iter()
            .find(|&&n| (n..n + NIBBLE).contains(&self.t))
            .map_or(0., |&n| 0.35 * (std::f32::consts::PI * (self.t - n) / NIBBLE).sin())
    }
}

/// A fish on. Reel to bring it in; ease off when it runs, or the strain
/// parts the line; never let the line go slack for long, or it shakes the
/// hook.
#[derive(Clone, Debug)]
pub struct Reel {
    pub t: f32,
    /// Line still out, 1 down to 0 at the bank.
    pub line: f32,
    /// Strain on the line, 0 to 1 where it parts.
    pub tension: f32,
    slack: f32,
    runs: Vec<(f32, f32)>,
    fight: f32,
}

/// Seconds of warning before a run: the rod tip nods.
const TELL: f32 = 0.45;
/// Strain under which the line counts as slack.
pub const SLACK: f32 = 0.1;

impl Reel {
    pub fn new(fish: &Fish) -> Self {
        let fight = f32::from(fish.fight) / 100.;
        let mut seed = fish.seed ^ 0x7ee1;
        let mut at = 1.4;
        let mut runs = vec![];
        while at < 180. {
            let start = at + 1.8 + roll(&mut seed) * 2.4;
            let end = start + 0.6 + roll(&mut seed) * (0.4 + fight);
            runs.push((start, end));
            at = end;
        }
        Reel { t: 0., line: 1., tension: 0.25, slack: 0., runs, fight }
    }

    /// The fish is running: reeling now is what parts lines.
    pub fn running(&self) -> bool {
        self.runs.iter().any(|&(a, b)| (a..b).contains(&self.t))
    }

    /// It is about to run.
    pub fn turning(&self) -> bool {
        self.runs.iter().any(|&(a, _)| (a - TELL..a).contains(&self.t))
    }

    /// Seconds of slack line the hook survives.
    fn grace(&self) -> f32 {
        2.6 - 1.2 * self.fight
    }

    /// How close the hook is to shaking loose, 0 to 1.
    pub fn loosening(&self) -> f32 {
        (self.slack / self.grace()).clamp(0., 1.)
    }

    /// Advance by real seconds with the reel turning or not. Some when it
    /// is over.
    pub fn step(&mut self, dt: f32, reeling: bool) -> Option<Play> {
        self.t += dt;
        let f = self.fight;
        let (line, tension) = match (reeling, self.running()) {
            (true, false) => (-0.16 * (1.1 - 0.4 * f), 0.06 + 0.3 * f),
            (true, true) => (-0.02, 0.2 + 0.9 * f),
            (false, false) => (0.008, -0.55),
            (false, true) => (0.03 + 0.05 * f, -0.3),
        };
        self.line = (self.line + line * dt).min(1.);
        self.tension = (self.tension + tension * dt).max(0.);
        if self.tension < SLACK {
            self.slack += dt * if self.running() { 2. } else { 1. };
        } else {
            self.slack = (self.slack - dt * 0.5).max(0.);
        }
        if self.tension >= 1. {
            Some(Play::Lost(Slip::Snapped))
        } else if self.slack > self.grace() {
            Some(Play::Lost(Slip::Slack))
        } else if self.line <= 0. {
            Some(Play::Landed)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug)]
enum Stage {
    Strike(Strike),
    Reel(Reel),
}

/// The game in progress, kept between frames in egui's memory.
#[derive(Clone, Debug)]
struct Game {
    who: usize,
    seed: u64,
    stage: Stage,
    /// The answer already sent to the island.
    sent: Option<Play>,
}

const WATER: egui::Color32 = egui::Color32::from_rgb(46, 84, 104);
const SKY: egui::Color32 = egui::Color32::from_rgb(28, 40, 52);
const FLOAT: egui::Color32 = egui::Color32::from_rgb(240, 96, 60);
const GOOD: egui::Color32 = egui::Color32::from_rgb(120, 210, 150);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 208, 114);
const BAD: egui::Color32 = egui::Color32::from_rgb(235, 100, 90);

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// A strip of water with the float on it. `dip` 0 to 1 pulls it under,
/// `near` 0 to 1 brings it from far out to the bank at the left.
fn water_strip(ui: &mut egui::Ui, dip: f32, near: f32, shake: f32) {
    let width = ui.available_width().min(360.);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 64.), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let level = rect.top() + 30.;
    p.rect_filled(rect, 4., SKY);
    p.rect_filled(
        egui::Rect::from_min_max(egui::pos2(rect.left(), level), rect.max),
        4.,
        WATER,
    );
    let x = rect.right() - 36. - (rect.width() - 72.) * near + shake;
    let y = level - 5. + dip * 13.;
    // The line from the rod tip at the bank.
    p.line_segment(
        [egui::pos2(rect.left() + 6., rect.top() + 6.), egui::pos2(x, y - 6.)],
        egui::Stroke::new(1_f32, egui::Color32::from_gray(200)),
    );
    if dip < 0.9 {
        p.circle_filled(egui::pos2(x, y), 5., FLOAT);
        p.circle_filled(egui::pos2(x, y - 5.), 2.5, egui::Color32::WHITE);
    } else {
        // Under: only the ring it left.
        p.circle_stroke(
            egui::pos2(x, level + 1.),
            9.,
            egui::Stroke::new(1.5_f32, egui::Color32::from_gray(220)),
        );
    }
}

fn bar(ui: &mut egui::Ui, label: &str, value: f32, colour: egui::Color32, marks: &[f32]) {
    ui.horizontal(|ui| {
        ui.add_sized([64., 16.], egui::Label::new(label));
        let width = (ui.available_width() - 8.).clamp(80., 280.);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 14.), egui::Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 3., egui::Color32::from_gray(40));
        let mut fill = rect;
        fill.set_width(rect.width() * value.clamp(0., 1.));
        p.rect_filled(fill, 3., colour);
        for m in marks {
            let x = rect.left() + rect.width() * m;
            p.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(1_f32, egui::Color32::from_gray(230)),
            );
        }
    });
}

/// The strike or the reeling for the fish that waits on the observer.
fn play(ui: &mut egui::Ui, feed: &Feed, i: usize, g: &Angling, fish: Fish) {
    let id = egui::Id::new("rod-game");
    let dt = ui.input(|input| input.stable_dt).min(0.1);
    let fresh = |stage| Game { who: i, seed: fish.seed, stage, sent: None };
    let kept: Option<Game> = ui.data(|d| d.get_temp(id));
    let mut game = match kept {
        Some(game)
            if game.who == i
                && game.seed == fish.seed
                && matches!(
                    (&game.stage, g.phase),
                    (Stage::Strike(_), Phase::Bite) | (Stage::Reel(_), Phase::Reel)
                ) =>
        {
            game
        }
        _ if g.phase == Phase::Bite => fresh(Stage::Strike(Strike::new(&fish))),
        _ => fresh(Stage::Reel(Reel::new(&fish))),
    };
    let mut result = None;
    match &mut game.stage {
        Stage::Strike(strike) => {
            if game.sent.is_none() {
                result = strike.step(dt);
            }
            let twitch = if strike.dip() > 0. && !strike.under() { 1.5 } else { 0. };
            water_strip(ui, strike.dip(), 0., twitch);
            ui.label(if strike.under() {
                egui::RichText::new("It's under. Strike!").color(GOOD).strong()
            } else if strike.dip() > 0. {
                egui::RichText::new("A nibble... not yet.").color(WARN)
            } else {
                egui::RichText::new("Something is at the bait. Wait for the float to go right under.")
            });
            let button = egui::Button::new(egui::RichText::new("Strike").size(18.))
                .min_size(egui::vec2(160., 34.));
            if ui.add_enabled(game.sent.is_none(), button).clicked() {
                result = Some(strike.strike());
            }
        }
        Stage::Reel(reel) => {
            let button = egui::Button::new(egui::RichText::new("Hold to reel").size(18.))
                .min_size(egui::vec2(160., 34.));
            let shake = if reel.running() { (reel.t * 40.).sin() * 3. } else { 0. };
            water_strip(ui, 0.4, 1. - reel.line, shake);
            ui.label(if reel.running() {
                egui::RichText::new("It's running! Let go of the reel.").color(BAD).strong()
            } else if reel.turning() {
                egui::RichText::new("The rod tip nods: it is about to run.").color(WARN)
            } else if reel.tension < SLACK {
                egui::RichText::new("The line is slack. Reel, or it shakes the hook.").color(WARN)
            } else {
                egui::RichText::new(format!("{} on. Reel it in.", capital(&fish.words())))
                    .color(GOOD)
            });
            let strain = if reel.tension > 0.8 {
                BAD
            } else if reel.tension > 0.6 {
                WARN
            } else {
                GOOD
            };
            bar(ui, "Strain", reel.tension, strain, &[SLACK, 0.8]);
            bar(ui, "Line out", reel.line, egui::Color32::from_gray(170), &[]);
            if reel.loosening() > 0.25 {
                bar(ui, "Hook", 1. - reel.loosening(), WARN, &[]);
            }
            let held = ui
                .add_enabled(game.sent.is_none(), button)
                .is_pointer_button_down_on();
            if game.sent.is_none() {
                result = reel.step(dt, held);
            }
        }
    }
    if let Some(play) = result
        && game.sent.is_none()
        && feed.input.try_send(Cmd::Rod(RodCmd::Play(i, play))).is_ok()
    {
        game.sent = Some(play);
    }
    ui.data_mut(|d| d.insert_temp(id, game));
    ui.ctx().request_repaint();
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// "about every 9 minutes just now: the tide is coming in and the light is low".
fn water_words(w: &sim_core::angling::Water) -> String {
    let mut s = format!("Bites come about every {} minutes just now", w.wait);
    match w.signs.as_slice() {
        [] => {}
        [one] => s.push_str(&format!(": {one}")),
        [one, two, ..] => s.push_str(&format!(": {one}, and {two}")),
    }
    s.push('.');
    s
}

/// What an angler is doing, for someone only watching.
pub fn watching(name: &str, g: &Angling) -> String {
    let n = first(name);
    match (g.phase, g.fish) {
        (Phase::Cast, _) => format!("{n} is casting out from the bank."),
        (Phase::Wait, _) => format!("{n} is watching the float."),
        (Phase::Bite, _) => format!("{n}'s float is going under!"),
        (Phase::Reel, Some(fish)) if fish.big() => format!("{n} has something heavy on."),
        (Phase::Reel, _) => format!("{n} has a fish on and is reeling it in."),
        (Phase::Landed, Some(fish)) => format!("{n} has landed {}.", fish.words()),
        (Phase::Landed, None) => format!("{n} has landed one."),
        (Phase::Lost, _) => match g.slip {
            Some(Slip::Snapped) => format!("The line parted. {n} lost it."),
            Some(Slip::Slack) => format!("It shook the hook. {n} lost it."),
            Some(Slip::Early) => format!("{n} struck too soon."),
            Some(Slip::Late) | None => format!("{n} struck too late."),
        },
        (Phase::Rig, _) => format!("{n} is tying on a new hook."),
        (Phase::Pack, _) => format!("{n} is winding in for the day."),
    }
}

/// The fishing card on a resident's panel.
pub fn section(ui: &mut egui::Ui, feed: &Feed, i: usize) {
    let (d, f) = (&feed.data, &feed.view);
    let v = &f.fishing;
    let name = d.people[i].name.as_str();
    let n = first(name);
    let angling = f.poses.get(i).and_then(|p| p.angling);
    let keen = d.people[i].likes == "fishing";
    let Some(g) = angling else {
        // Not fishing: say so only where fishing is part of this life.
        let can = v.bar.is_none();
        if !can && v.log.is_empty() && v.creel.is_empty() && !keen {
            return;
        }
        ui.strong("Fishing");
        if !v.creel.is_empty() {
            ui.label(format!(
                "{n} is carrying {} up to the kitchen.",
                tally(&v.creel)
            ));
        } else if v.urged {
            ui.colored_label(
                WARN,
                format!("The thought of fishing is in {n}'s head. {n} will go down to the shore at the next free moment."),
            );
        } else if can {
            if ui
                .button(format!("Put the thought of fishing in {n}'s head"))
                .clicked()
            {
                let _ = feed.input.try_send(Cmd::Rod(RodCmd::Suggest(i)));
            }
            ui.weak(format!(
                "{n} will take a rod down to the Reach shore when next free. Once there, you can take the rod yourself. {}",
                water_words(&v.water)
            ));
        } else if let Some(bar) = &v.bar {
            ui.weak(format!("{n} cannot go fishing just now. {bar}"));
        }
        log_lines(ui, n, v);
        note(ui, v, i);
        ui.separator();
        return;
    };
    ui.strong("Fishing from the shore");
    let held = g.held && v.hand == Some(i);
    if held {
        ui.colored_label(WARN, format!("You have {n}'s rod."));
        match (g.phase, g.fish) {
            (Phase::Bite | Phase::Reel, Some(fish)) => play(ui, feed, i, &g, fish),
            (Phase::Cast, _) => {
                ui.label("The float is going out.");
            }
            (Phase::Wait, _) => {
                ui.label(format!(
                    "The float is on the water. {} The clock stops by itself when something bites.",
                    water_words(&v.water)
                ));
                if v.skipping {
                    ui.weak("Running on to the next bite...");
                } else if ui.button("Skip to the bite").clicked() {
                    let _ = feed.input.try_send(Cmd::Rod(RodCmd::Skip));
                }
            }
            (Phase::Landed, Some(fish)) => {
                ui.colored_label(
                    GOOD,
                    format!("On the bank: {}. {n} unhooks it for the creel.", fish.words()),
                );
            }
            (Phase::Lost, _) => {
                ui.colored_label(
                    BAD,
                    match g.slip {
                        Some(Slip::Early) => {
                            "Too soon: that was only a nibble, and the bait came away from it."
                        }
                        Some(Slip::Late) | None => "Too late: it took the bait and went.",
                        Some(Slip::Snapped) => {
                            "The line parted. The fish has the hook now, and a new one must be tied on."
                        }
                        Some(Slip::Slack) => "The line went slack and it shook the hook.",
                    },
                );
            }
            _ => {
                ui.label(watching(name, &g));
            }
        }
        if ui.button(format!("Give the rod back to {n}")).clicked() {
            let _ = feed.input.try_send(Cmd::Rod(RodCmd::Drop(i)));
        }
    } else {
        ui.label(watching(name, &g));
        ui.weak(water_words(&v.water));
        if g.phase != Phase::Pack {
            if ui.button(format!("Take {n}'s rod")).clicked() {
                let _ = feed.input.try_send(Cmd::Rod(RodCmd::Take(i)));
            }
            ui.weak(format!(
                "You strike and reel; {n} keeps whatever you land, and it goes to the kitchen like any catch. Give the rod back whenever you like."
            ));
        }
    }
    if v.creel.is_empty() {
        ui.weak("Nothing in the creel yet.");
    } else {
        ui.label(format!("In the creel: {}.", tally(&v.creel)));
    }
    if g.lost > 0 {
        ui.weak(format!(
            "{} got away this outing.",
            match g.lost {
                1 => "One".to_string(),
                n => format!("{n}"),
            }
        ));
    }
    log_lines(ui, n, v);
    note(ui, v, i);
    ui.separator();
}

fn note(ui: &mut egui::Ui, v: &crate::bridge::FishingView, i: usize) {
    if let Some((who, why)) = &v.note
        && *who == i
    {
        ui.colored_label(WARN, why);
    }
}

/// A life with a rod in two lines, for those who have one.
fn log_lines(ui: &mut egui::Ui, n: &str, v: &crate::bridge::FishingView) {
    let log = &v.log;
    if log.outings == 0 {
        return;
    }
    let outings = match log.outings {
        1 => "one outing".to_string(),
        k => format!("{k} outings"),
    };
    let mut s = match log.landed {
        0 => format!("{n} has not landed a fish yet in {outings}."),
        1 => format!("{n} has landed one fish in {outings}."),
        k => format!("{n} has landed {k} fish in {outings}."),
    };
    if let Some((best, at)) = log.best {
        s.push_str(&format!(" Best: {}, on day {}.", best.words(), at / 1440 + 1));
    }
    if let Some((away, at)) = log.away {
        s.push_str(&format!(
            " The one that got away: {}, on day {}.",
            away.words(),
            at / 1440 + 1
        ));
    }
    ui.weak(s);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Rod,
    Line,
    Float,
    Catch,
    Lantern,
}

/// One piece of one stand's tackle.
#[derive(Component)]
pub struct Tackle {
    stand: usize,
    part: Part,
}

const ROD: f32 = 2.7;

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let stick = meshes.add(Cylinder::new(1., 1.));
    let ball = meshes.add(Sphere::new(1.).mesh().ico(2).unwrap());
    let cane = materials.add(StandardMaterial {
        base_color: raw(0x6b4a2b),
        perceptual_roughness: 0.7,
        ..default()
    });
    let gut = materials.add(StandardMaterial {
        base_color: raw(0xe8eef0),
        unlit: true,
        ..default()
    });
    let cork = materials.add(StandardMaterial {
        base_color: raw(0xf0603c),
        emissive: LinearRgba::rgb(0.35, 0.1, 0.05),
        ..default()
    });
    let scales = materials.add(StandardMaterial {
        base_color: raw(0xaebcc4),
        perceptual_roughness: 0.25,
        metallic: 0.4,
        ..default()
    });
    let flame = materials.add(StandardMaterial {
        base_color: raw(0xffd9a0),
        emissive: LinearRgba::rgb(9., 5.5, 2.2),
        ..default()
    });
    for stand in 0..STANDS {
        for (part, mesh, material) in [
            (Part::Rod, &stick, &cane),
            (Part::Line, &stick, &gut),
            (Part::Float, &ball, &cork),
            (Part::Catch, &ball, &scales),
            (Part::Lantern, &ball, &flame),
        ] {
            let mut e = commands.spawn((
                Tackle { stand, part },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ));
            if part == Part::Lantern {
                e.with_children(|c| {
                    c.spawn((
                        PointLight {
                            color: Color::srgb(1., 0.72, 0.42),
                            intensity: 30_000.,
                            range: 9.,
                            radius: 0.1,
                            ..default()
                        },
                        Transform::default(),
                    ));
                });
            }
        }
    }
}

/// A thin cylinder from `a` to `b`.
fn span(a: Vec3, b: Vec3, radius: f32) -> Transform {
    let d = b - a;
    let length = d.length().max(1e-3);
    Transform {
        translation: (a + b) / 2.,
        rotation: Quat::from_rotation_arc(Vec3::Y, d / length),
        scale: Vec3::new(radius, length, radius),
    }
}

/// Where an angler stands, in the world.
pub fn stand_point(feed: &Feed, g: &Angling) -> Vec3 {
    let at = world(g.spot.stand);
    at.with_y(terrain::surface(&feed.ground, at.x.into(), at.z.into()) as f32)
}

/// Where everything of one angler's tackle is at this instant: the hand,
/// the rod tip, the float, and how far under the float is.
/// `size` is how large the figures are drawn at this zoom.
fn tackle(feed: &Feed, g: &Angling, t: f32, now: f32, size: f32) -> (Vec3, Vec3, Vec3) {
    let foot = stand_point(feed, g);
    let level = water::surface_height(feed.view.minute);
    let out = world(g.spot.float).with_y(level);
    let flat = (out - foot).with_y(0.).normalize_or_zero();
    let hand = foot + (Vec3::Y * 1.05 + flat * 0.32) * size;
    // The rod's lean above the water, in radians.
    let lean = match g.phase {
        // Back over the shoulder, then forward.
        Phase::Cast => 2.2 - 1.5 * crate::style::fade(0.15, 0.6, t),
        Phase::Bite => 0.62 + (now * 9.).sin() * 0.05,
        Phase::Reel => 1.0 + (now * 6.).sin() * 0.12,
        Phase::Landed => 1.35,
        Phase::Rig | Phase::Pack => 1.45,
        Phase::Wait | Phase::Lost => 0.7,
    };
    let tip = hand + (flat * lean.cos() + Vec3::Y * lean.sin()) * ROD * size;
    let bob = (now * 2.1 + g.stand as f32).sin() * 0.03;
    let near = foot + flat * 2.4 * size;
    let float = match g.phase {
        Phase::Cast => {
            let fly = crate::style::fade(0.45, 1., t);
            tip.lerp(out, fly) + Vec3::Y * (fly * (1. - fly) * 9.)
        }
        Phase::Wait => out + Vec3::Y * bob,
        Phase::Bite => out - Vec3::Y * (0.1 + 0.08 * (now * 11.).sin().abs()),
        Phase::Reel => {
            let side = flat.cross(Vec3::Y) * ((now * 3.1).sin() * 1.6 * (1. - t));
            out.lerp(near.with_y(level), t) + side - Vec3::Y * 0.06
        }
        Phase::Landed | Phase::Lost | Phase::Rig | Phase::Pack => hand + (flat * 0.25 - Vec3::Y * 0.35) * size,
    };
    (hand, tip, float)
}

pub fn update(
    feed: Res<Feed>,
    view: Res<View>,
    time: Res<Time>,
    mut parts: Query<(&Tackle, &mut Transform, &mut Visibility)>,
) {
    let f = &feed.view;
    let mut stands: [Option<(&Angling, f32)>; STANDS] = [None; STANDS];
    for pose in &f.poses {
        if let Some(g) = &pose.angling
            && let Some(slot) = stands.get_mut(g.stand as usize)
        {
            *slot = Some((g, crate::progress(f, pose) as f32));
        }
    }
    let now = time.elapsed_secs();
    let size = crate::cast::ground_scale(1.24, view.span, false, view.follow);
    for (piece, mut transform, mut visibility) in &mut parts {
        let Some((g, t)) = stands[piece.stand] else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let (hand, tip, float) = tackle(&feed, g, t, now, size);
        let grip = hand - (tip - hand).normalize_or_zero() * 0.35 * size;
        let shown = match piece.part {
            Part::Rod => {
                *transform = span(grip, tip, 0.016 * size);
                true
            }
            Part::Line => {
                *transform = span(tip, float, 0.006 * size);
                true
            }
            Part::Float => {
                *transform = Transform::from_translation(float).with_scale(Vec3::splat(0.075 * size));
                !matches!(g.phase, Phase::Landed)
            }
            Part::Catch => {
                let grams = g.fish.map_or(500, |fish| fish.grams) as f32;
                let long = (0.16 + (grams / 7000.).sqrt() * 0.45) * size;
                *transform = Transform::from_translation(float - Vec3::Y * long * 0.6)
                    .with_scale(Vec3::new(long * 0.22, long * 0.5, long * 0.12));
                g.phase == Phase::Landed
            }
            Part::Lantern => {
                let foot = stand_point(&feed, g);
                let side = (float - foot).with_y(0.).normalize_or_zero().cross(Vec3::Y);
                *transform = Transform::from_translation(foot + (side * 0.7 + Vec3::Y * 0.22) * size)
                    .with_scale(Vec3::splat(0.07 * size));
                f.fishing.lantern
            }
        };
        *visibility = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::angling::Kind;

    fn fish(fight: u8, seed: u64) -> Fish {
        Fish { kind: Kind::Cod, grams: 2000, fight, seed }
    }

    #[test]
    fn strike_has_one_right_moment() {
        for seed in 0..200 {
            let mut s = Strike::new(&fish((seed % 90) as u8 + 5, seed));
            assert_eq!(s.strike(), Play::Missed(Slip::Early));
            let mut hooked = false;
            let mut end = None;
            for _ in 0..(60 * 12) {
                end = s.step(1. / 60.);
                if end.is_some() {
                    break;
                }
                // A nibble never reads as the take.
                if s.dip() > 0. && !s.under() {
                    assert_eq!(s.strike(), Play::Missed(Slip::Early));
                }
                if s.under() {
                    assert_eq!(s.strike(), Play::Hooked);
                    hooked = true;
                }
            }
            assert!(hooked, "seed {seed} never went under");
            assert_eq!(end, Some(Play::Missed(Slip::Late)), "seed {seed}");
            assert!(s.window >= 0.5, "half a second at least to strike");
        }
    }

    /// Reels the way a careful hand does, reacting a fifth of a second late.
    fn careful(f: Fish) -> (Play, f32) {
        let mut r = Reel::new(&f);
        let mut seen = false;
        let mut lag = 0.;
        loop {
            if r.running() != seen {
                lag += 1. / 60.;
                if lag >= 0.2 {
                    seen = r.running();
                    lag = 0.;
                }
            }
            let reeling = if seen { r.tension < 0.25 } else { r.tension < 0.7 };
            if let Some(end) = r.step(1. / 60., reeling) {
                return (end, r.t);
            }
            assert!(r.t < 170., "never ended: fight {}", f.fight);
        }
    }

    #[test]
    fn a_careful_hand_lands_most_fish() {
        let mut landed = 0;
        let mut longest: f32 = 0.;
        for seed in 0..300u64 {
            let (end, took) = careful(fish((seed % 91) as u8 + 5, seed * 7919));
            if end == Play::Landed {
                landed += 1;
                longest = longest.max(took);
            }
        }
        assert!(landed >= 270, "only {landed} of 300 landed");
        assert!(longest < 75., "a fight lasted {longest} s");
    }

    #[test]
    fn a_heavy_hand_parts_the_line_and_an_idle_one_loses_the_hook() {
        let (mut snapped, mut slack) = (0, 0);
        for seed in 0..100u64 {
            let f = fish((seed % 60) as u8 + 35, seed * 104729);
            let mut r = Reel::new(&f);
            let end = loop {
                if let Some(end) = r.step(1. / 60., true) {
                    break end;
                }
            };
            snapped += usize::from(end == Play::Lost(Slip::Snapped));
            let mut r = Reel::new(&f);
            let end = loop {
                if let Some(end) = r.step(1. / 60., false) {
                    break end;
                }
            };
            slack += usize::from(end == Play::Lost(Slip::Slack));
        }
        assert!(snapped >= 90, "{snapped} of 100 snapped");
        assert_eq!(slack, 100);
    }

    /// A small fish forgives: reeling flat out lands it.
    #[test]
    fn small_fish_forgive() {
        let mut landed = 0;
        for seed in 0..100u64 {
            let mut r = Reel::new(&fish(8, seed * 31));
            let end = loop {
                if let Some(end) = r.step(1. / 60., true) {
                    break end;
                }
            };
            landed += usize::from(end == Play::Landed);
        }
        assert!(landed >= 60, "{landed} of 100");
    }
}
